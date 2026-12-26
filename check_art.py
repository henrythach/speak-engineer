"""Measure the contrast of every word in every illustration, on light and on dark cards.

    pip install -r requirements.txt -r site/check-requirements.txt && playwright install chromium
    python check_art.py                  # all pictures, light and dark, about a minute
    python check_art.py debounce retry   # only these words

Each word is compared with what is really drawn behind it, at several moments of the animation. It has to reach
4.5 : 1 (WCAG AA for small text) at one of them at least. Any word that does not makes this exit with 1.
It judges words only. Whether a colour means the right thing still needs a person to look: see preview.py.
"""
import concurrent.futures, glob, os, sys, tempfile, yaml

from playwright.sync_api import sync_playwright

ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ROOT, "lib"))
import art  # noqa: E402

LEAST = 4.5
# Words that are hard to read on purpose, because that is the lesson.
MEANT = {("contrast-ratio", "Helper text"), ("dark-pattern", "cancel anyway")}
JOBS = min(4, os.cpu_count() or 1)

# Draws one picture and returns [word, contrast, colour behind it] for each of its words.
MEASURE = r"""([svg, LEAST]) => {
  document.querySelector("#pic").innerHTML = svg;
  const root = document.querySelector("#pic svg"), moments = 12;
  const rgba = c => { const n = c.match(/[\d.]+/g).map(Number); return n.length > 3 ? n : [...n, 1]; };
  const light = c => { const [r, g, b] = c.map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
  const contrast = (a, b) => { const [x, y] = [light(a), light(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
  const opacity = e => { let o = 1; for (; e !== root; e = e.parentNode) o *= getComputedStyle(e).opacity; return o; };
  const inStroke = (e, s, x, y) => s.stroke !== "none" && parseFloat(s.strokeWidth) > 0 && e.isPointInStroke(new DOMPoint(x, y).matrixTransform(e.getScreenCTM().inverse()));
  const behind = (word, x, y) => {
    const shapes = document.elementsFromPoint(x, y).filter(e => e instanceof SVGGeometryElement && word.compareDocumentPosition(e) & 2);
    return shapes.reverse().reduce((under, e) => {
      const s = getComputedStyle(e), paint = inStroke(e, s, x, y) ? s.stroke : s.fill;
      if (paint === "none") return under;
      const c = rgba(paint), o = c[3] * opacity(e);
      return under.map((v, i) => c[i] * o + v * (1 - o));
    }, [255, 255, 255]);
  };
  const moving = document.getAnimations(); moving.forEach(a => a.pause());
  const loop = Math.max(1, ...moving.map(a => { const t = a.effect.getTiming(); return t.duration + Math.max(0, t.delay); }));
  const words = [...root.querySelectorAll("text")].filter(e => e.textContent.trim() && e.getClientRects().length);  // not what only the question side shows
  const best = words.map(e => [e.textContent, 0, ""]);
  for (let m = 0; m < moments && best.some(b => b[1] < LEAST); m++) {  // one readable moment is enough, so stop there
    moving.forEach(a => { a.currentTime = loop * (m + .5) / moments; });
    words.forEach((e, i) => {
      if (best[i][1] >= LEAST || opacity(e) < .05) return;
      const r = e.getBoundingClientRect(), ink = rgba(getComputedStyle(e).fill).slice(0, 3), seen = [];
      for (let a = 0; a < 14; a++) for (let b = 0; b < 3; b++) {
        const under = behind(e, r.left + r.width * (a + .5) / 14, r.top + r.height * (.42 + .15 * b));
        seen.push([contrast(ink, under), under]);
      }
      const [c, under] = seen.sort((p, q) => p[0] - q[0])[4];  // near the worst spot, but a line that only grazes a letter is fine
      if (c > best[i][1]) best[i] = [e.textContent, c, `rgb(${under.map(Math.round)})`];
    });
  }
  return best;
}"""


def pictures(only):
    for path in sorted(glob.glob(os.path.join(ROOT, "words", "*.yaml"))):
        for w in yaml.load(open(path), getattr(yaml, "CSafeLoader", yaml.SafeLoader))["words"]:
            if not only or w["id"] in only:
                yield w["id"], art.render(w["id"], w["art"])
                if w.get("back_art"):
                    yield w["id"], art.render(w["id"] + ":back", w["back_art"])


def measure(job):
    mode, pics = job
    css = open(os.path.join(ROOT, "templates", "style.css")).read().replace('url("_', f'url("file://{ROOT}/media/_')
    bad = []
    with sync_playwright() as p, tempfile.TemporaryDirectory() as tmp:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH"))
        page = browser.new_page(viewport={"width": 400, "height": 700}, color_scheme="light")
        html = os.path.join(tmp, "pic.html")
        with open(html, "w") as f:
            f.write(f'<!doctype html><meta charset="utf-8"><style>{css}#pic{{width:340px}}</style><body class="card{" nightMode" if mode == "dark" else ""}"><div id="pic"></div>')
        page.goto(f"file://{html}")
        for word_id, svg in pics:
            bad += [(word_id, mode, *r) for r in page.evaluate(MEASURE, [svg, LEAST]) if r[1] < LEAST and (word_id, r[0]) not in MEANT]
        browser.close()
    return bad


def main(only):
    pics = list(pictures(set(only)))
    assert pics, f"no such word: {only}"
    jobs = [(mode, pics[k::JOBS]) for mode in ("light", "dark") for k in range(JOBS) if pics[k::JOBS]]
    with concurrent.futures.ProcessPoolExecutor(JOBS) as pool:
        bad = sorted(set(sum(pool.map(measure, jobs), [])))
    for word_id, mode, word, c, under in bad:
        print(f"{word_id}, {mode}: “{word}” has contrast {c:.1f} : 1 on {under}, needs {LEAST} : 1")
    print(f"{len(pics)} pictures, light and dark: {f'{len(bad)} words are hard to read' if bad else 'every word is readable'}")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
