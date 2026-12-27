"""Measure the contrast of every word, and of every part that matters, in every illustration, on light and on dark cards.

    pip install -r requirements.txt -r site/check-requirements.txt && playwright install chromium
    python check_art.py                  # all pictures, light and dark, about a minute
    python check_art.py debounce retry   # only these words

Each word is compared with what is really drawn behind it, at several moments of the animation. It has to reach
4.5 : 1 (WCAG AA for small text) at one of them at least. Any word that does not makes this exit with 1.

A drawing has to reach 3 : 1 (WCAG 1.4.11, for graphics you need to understand) when it is what the picture teaches. Three signs of that:
  color   blue, red, green, and amber mean "look here". So the fill or the outline of a colored part stands out, or something on it does
  label   a colored word next to plain bars, such as a red "1.0", is about those bars. So they stand out, also when they are gray
  all     a picture where no drawing stands out at all has nothing to look at
Other gray parts are context, and may be pale. Whether a gray part is really only context needs a person to look: see preview.py.
"""
import concurrent.futures, glob, os, sys, tempfile, yaml

from playwright.sync_api import sync_playwright

ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ROOT, "lib"))
import art  # noqa: E402

LEAST = 4.5
# Words that are hard to read on purpose, because that is the lesson.
MEANT = {("contrast-ratio", "Helper text"), ("dark-pattern", "cancel anyway")}
LEAST_PART = 3
# Parts that are hard to see for a good reason: {rule: {word: why}}. A word that is no longer found there has to go.
MEANT_PARTS = {
    "color": {
        "focal-point": "a ring that spreads and fades, around a dot that stands out",
        "progressive-image-loading": "the blur is the lesson",
    },
}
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

# Returns [rule, contrast, what it is] for each part of the picture on the page that should stand out, and does not.
PARTS = r"""([LEAST]) => {
  const root = document.querySelector("#pic svg");
  const rgba = c => { const n = c.match(/[\d.]+/g).map(Number); return n.length > 3 ? n : [...n, 1]; };
  const light = c => { const [r, g, b] = c.map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
  const contrast = (a, b) => { const [x, y] = [light(a), light(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
  const opacity = e => { let o = 1; for (; e !== root; e = e.parentNode) o *= getComputedStyle(e).opacity; return o; };
  // Colors as the recipe has them, so light and dark mode agree. An exact color (`keep`) is written as rgb(), and is the lesson itself.
  const colored = c => {
    if (!/^#/.test(c || "")) return false;
    const v = (c.length < 7 ? [...c.slice(1)].map(x => x + x) : c.slice(1).match(/../g)).map(x => parseInt(x, 16) / 255), a = Math.max(...v), b = Math.min(...v), l = (a + b) / 2;
    return a > b && l < .985 && (a - b) / (1 - Math.abs(2 * l - 1)) > .4;
  };
  const kept = e => /rgb|url/.test(e.getAttribute("fill") + e.getAttribute("stroke"));
  const outlined = s => s.stroke !== "none" && parseFloat(s.strokeWidth) > 0;
  const shapes = [...root.querySelectorAll("rect,circle,ellipse,path,line")].slice(1).filter(e => e.getClientRects().length && !e.closest("clipPath,defs"));
  const words = [...root.querySelectorAll("text")].filter(e => e.textContent.trim() && e.getClientRects().length);
  const behind = (e, [x, y]) => document.elementsFromPoint(x, y).filter(f => f instanceof SVGGeometryElement && f !== e && e.compareDocumentPosition(f) & 2).reverse().reduce((under, f) => {
    const s = getComputedStyle(f), onLine = outlined(s) && f.isPointInStroke(new DOMPoint(x, y).matrixTransform(f.getScreenCTM().inverse())), paint = onLine ? s.stroke : s.fill;
    if (!/^rgb/.test(paint)) return under;
    const c = rgba(paint), o = c[3] * opacity(f);
    return under.map((v, i) => c[i] * o + v * (1 - o));
  }, [255, 255, 255]);
  const moving = document.getAnimations(); moving.forEach(a => a.pause());
  const loop = Math.max(1, ...moving.map(a => { const t = a.effect.getTiming(); return t.duration + Math.max(0, t.delay); }));
  const best = shapes.map(() => 0), seen = shapes.map(() => 0), box = [], at = [];
  const look = (some, moments) => { for (let m = 0; m < moments; m++) {
    moving.forEach(a => { a.currentTime = loop * (m + .5) / moments; });
    some.forEach(i => {
      const e = shapes[i];
      if (!box[i]) box[i] = e.getBoundingClientRect();
      if (best[i] >= LEAST) return;
      const s = getComputedStyle(e), o = opacity(e);
      seen[i] = Math.max(seen[i], o);
      if (o < .05) return;
      const M = e.getScreenCTM(), long = e.getTotalLength(), wide = outlined(s) ? parseFloat(s.strokeWidth) / 2 : 0, spots = [];
      for (let k = 0; k < 23; k++) {  // just beside the edge and a little further, on both sides
        const d = long * (k + .5) / 23, p = e.getPointAtLength(d), q = e.getPointAtLength(Math.min(long, d + .1)), r = e.getPointAtLength(Math.max(0, d - .1));
        const n = Math.hypot(q.x - r.x, q.y - r.y) || 1, sides = [1.5, 4, -1.5, -4].map(w => w + Math.sign(w) * wide).map(w => new DOMPoint(p.x - (q.y - r.y) / n * w, p.y + (q.x - r.x) / n * w));
        spots.push(sides.map(v => ({out: e.tagName === "line" || !e.isPointInFill(v), under: behind(e, (v => [v.x, v.y])(v.matrixTransform(M)))})));
      }
      const score = (paint, where) => {
        const c = rgba(paint), a = c[3] * o;
        return spots.map(sides => Math.max(0, ...sides.filter(where).map(({under}) => contrast(under, under.map((v, k) => c[k] * a + v * (1 - a)))))).sort((p, q) => q - p)[11];  // half of its edge is enough
      };
      best[i] = Math.max(best[i], e.tagName !== "line" && /^rgb/.test(s.fill) ? score(s.fill, v => v.out) : 0, wide ? score(s.stroke, () => true) : 0);
    });
  } };
  const all = shapes.map((_, i) => i), moves = new Set(all.filter(i => moving.some(a => a.effect.target.contains(shapes[i]))));
  look(all, 2);
  look([...moves], 12);
  look([...moves].filter(i => best[i] < LEAST && seen[i] < .95), 97);  // a dot is only full for a moment
  words.forEach((w, i) => { at[i] = w.getBoundingClientRect(); });
  const holds = (a, b) => b.left >= a.left - 1 && b.right <= a.right + 1 && b.top >= a.top - 1 && b.bottom <= a.bottom + 1;
  const on = (a, w) => w.left + w.width / 2 > a.left && w.left + w.width / 2 < a.right && w.top + w.height / 2 > a.top && w.top + w.height / 2 < a.bottom;
  const away = (a, b) => Math.hypot(Math.max(a.left - b.right, b.left - a.right, 0), Math.max(a.top - b.bottom, b.top - a.bottom, 0));
  const name = i => { const e = shapes[i], b = e.getBBox(); return `${e.tagName} ${[e.getAttribute("fill"), e.getAttribute("stroke")].filter(c => c && c !== "none").join(" with ")} at ${b.x.toFixed()}, ${b.y.toFixed()}`; };
  const out = [];
  shapes.forEach((e, i) => {
    if (best[i] >= LEAST || seen[i] < .35 || kept(e)) return;  // .35: the faint copies of `onion` only show where something was
    if (!(e.tagName !== "line" && colored(e.getAttribute("fill")) || outlined(getComputedStyle(e)) && colored(e.getAttribute("stroke")))) return;
    if (!at.some(w => on(box[i], w)) && !shapes.some((_, j) => j > i && best[j] >= LEAST && holds(box[i], box[j]))) out.push(["color", best[i], name(i)]);
  });
  const bars = shapes.map((e, i) => i).filter(i => shapes[i].tagName === "rect" && !outlined(getComputedStyle(shapes[i])) && !kept(shapes[i]) && !at.some(w => on(box[i], w)) && box[i].height < 20 && !/^#fff/.test(shapes[i].getAttribute("fill")) && !shapes[i].closest("[clip-path]"));  // in a window, part of it is out of sight
  words.forEach((w, k) => {
    if (!colored(w.getAttribute("fill"))) return;
    const near = bars.map(i => [away(at[k], box[i]), i]).sort((a, b) => a[0] - b[0]);
    if (!near.length || near[0][0] > 14 || shapes.some((_, j) => best[j] >= LEAST && away(at[k], box[j]) <= near[0][0] + 10)) return;
    const i = near[0][1];
    if (best[i] < LEAST) out.push(["label", best[i], `“${w.textContent}” is about ${name(i)}`]);
  });
  if (bars.length && !words.some(w => parseFloat(w.getAttribute("font-size")) >= 14) && !best.some(b => b >= LEAST)) out.push(["all", Math.max(...best), "no drawing in it"]);
  return out;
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
    bad, faint = [], []
    with sync_playwright() as p, tempfile.TemporaryDirectory() as tmp:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH"))
        page = browser.new_page(viewport={"width": 400, "height": 700}, color_scheme="light")
        html = os.path.join(tmp, "pic.html")
        with open(html, "w") as f:
            f.write(f'<!doctype html><meta charset="utf-8"><style>{css}#pic{{width:340px}}</style><body class="card{" nightMode" if mode == "dark" else ""}"><div id="pic"></div>')
        page.goto(f"file://{html}")
        for word_id, svg in pics:
            bad += [(word_id, mode, *r) for r in page.evaluate(MEASURE, [svg, LEAST]) if r[1] < LEAST and (word_id, r[0]) not in MEANT]
            faint += [(word_id, mode, *r) for r in page.evaluate(PARTS, [LEAST_PART])]
        browser.close()
    return bad, faint


def main(only):
    pics = list(pictures(set(only)))
    assert pics, f"no such word: {only}"
    jobs = [(mode, pics[k::JOBS]) for mode in ("light", "dark") for k in range(JOBS) if pics[k::JOBS]]
    with concurrent.futures.ProcessPoolExecutor(JOBS) as pool:
        found = list(pool.map(measure, jobs))
    bad, faint = (sorted(set(sum(some, []))) for some in zip(*found))
    for word_id, mode, word, c, under in bad:
        print(f"{word_id}, {mode}: “{word}” has contrast {c:.1f} : 1 on {under}, needs {LEAST} : 1")
    used = {(rule, word_id) for word_id, _, rule, *_ in faint}
    faint = [f for f in faint if f[0] not in MEANT_PARTS.get(f[2], {})]
    for word_id, rule in sorted({(f[0], f[2]) for f in faint}):
        same = sorted((c, mode, what) for i, mode, r, c, what in faint if (i, r) == (word_id, rule))
        c, mode, what = same[0]
        print(f"{word_id}, {rule}: {what} has contrast {c:.1f} : 1 ({mode}), needs {LEAST_PART} : 1" + (f", and {len(same) - 1} more" if same[1:] else ""))
    stale = [] if only else sorted((rule, i) for rule, some in MEANT_PARTS.items() for i in some if (rule, i) not in used)
    for rule, i in stale:
        print(f"MEANT_PARTS: {rule}, {i} is no longer found, so take it out")
    print(f"{len(pics)} pictures, light and dark: {f'{len(bad)} words are hard to read' if bad else 'every word is readable'}, "
          + (f"{len({f[0] for f in faint})} pictures hide what they teach" if faint else "every part that matters stands out"))
    return bool(bad or faint or stale)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
