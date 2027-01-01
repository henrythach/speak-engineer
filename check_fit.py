"""Measures every word and mark in every picture: does it stay inside its box, on the canvas, and clear of the others?

    python check_fit.py              # every word, about 20 seconds
    python check_fit.py cargo-cult   # only these words

Plays each picture in Chrome with the bundled font and looks at several moments, on the answer side and on the question side, where the word itself is a blank.
  canvas   a word that runs off the picture
  box      a word that crosses the border of the box it belongs to, or a box that moves away while its word stays behind
  words    two words that touch, or lie on top of each other
  mark     a check or a cross that sticks out of its own circle
What is tight on purpose is in ALLOWED. Whether a label is well placed still needs a person to look: see preview.py.
"""
import concurrent.futures
import os
import sys
import tempfile

from playwright.sync_api import sync_playwright

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "lib"))
import art  # noqa: E402
from speak import ROOT, load_words  # noqa: E402

ALLOWED = {
    # the part travels, and passes over something on its way; or the box is meant to be too small, or to run through its words
    "box": "accordion card-sorting cooldown in-place-algorithm lateral-move move-function moving-the-goalposts overflow parking-lot polyfill scrollspy slack span throwaway-prototype",
    # one word takes the place of another, or both are the same slot; in text-expansion the crowding is the lesson.
    # Or the pieces are parts of one word or number, so there is no space between them
    "words": "hash-map polyfill text-expansion toast cve dirty-state floating-point-error kerning letter-spacing path-traversal tabular-figures typeahead x-height",
}
JOBS = min(4, os.cpu_count() or 1)
MOMENTS = [0, .13, .31, .5, .68, .87]

JS = r"""([svg, side, MOMENTS]) => {
  const pic = document.querySelector("#pic"); pic.className = side; pic.innerHTML = svg;
  const root = pic.querySelector("svg"), anims = document.getAnimations(), found = new Map(), H = root.viewBox.baseVal.height, W = 340;
  anims.forEach(a => a.pause());
  const loop = Math.max(1, ...anims.map(a => a.effect.getTiming().duration)), o = root.getBoundingClientRect();
  const opacity = e => { let v = 1; for (; e !== root; e = e.parentNode) v *= getComputedStyle(e).opacity; return v; };
  const all = [...root.querySelectorAll("text")].filter(e => e.textContent.trim() && e.getClientRects().length);
  const boxes = [...root.querySelectorAll("rect")].slice(1).filter(e => !e.closest("clipPath, defs, [data-mark]") && getComputedStyle(e).stroke !== "none" && +e.getAttribute("height") >= 14 && +e.getAttribute("width") >= 14);
  const put = (rule, key, what) => { if (!found.has(rule + key)) found.set(rule + key, [rule, what]); };
  const clean = e => e.textContent.trim().slice(0, 40);
  const size = e => { const r = e.getBoundingClientRect(); return { l: r.left - o.left, r: r.right - o.left, t: r.top - o.top, b: r.bottom - o.top, w: r.width, h: r.height }; };
  /* the letters themselves, without the empty space above and below a line */
  const ink = e => { const s = size(e), f = s.h * .22; return { ...s, t: s.t + f, b: s.b - f }; };
  /* a row that scrolled out of its window is not there */
  const shown = (e, r) => {
    const g = e.closest("[clip-path]"), c = g && root.querySelector(g.getAttribute("clip-path").slice(4, -1) + " rect"), M = g && g.getCTM();
    if (!c) return true;
    const x = +c.getAttribute("x") * M.a + M.e, y = +c.getAttribute("y") * M.d + M.f;
    return Math.min(r.r, x + c.getAttribute("width") * M.a) - Math.max(r.l, x) > 2 && Math.min(r.b, y + c.getAttribute("height") * M.d) - Math.max(r.t, y) > 2;
  };
  const home = new Map();
  for (const m of anims.length ? MOMENTS : [0]) {
    anims.forEach(a => { a.currentTime = loop * m; });
    const words = all.map(e => [e, ink(e), opacity(e)]).filter(([, , v]) => v > .3), rects = boxes.map(e => [e, size(e), opacity(e)]).filter(([e, r, v]) => v > .3 && shown(e, r));
    for (const [e, t] of words) {
      const clipped = e.closest("[clip-path]");
      if (!clipped && (t.l < -.5 || t.r > W + .5 || t.t < -1 || t.b > H + 1)) put("canvas", clean(e), `“${clean(e)}” runs off the picture by ${Math.max(-t.l, t.r - W, -t.t, t.b - H).toFixed(0)}`);
      if (clipped) continue;
      const cx = (t.l + t.r) / 2, cy = (t.t + t.b) / 2;
      for (const [b, r] of rects) {
        const inside = cx > r.l && cx < r.r && cy > r.t && cy < r.b;
        if (inside && !home.has(e)) home.set(e, b);
        const over = Math.max(r.l - t.l, t.r - r.r);
        if (inside && over > .5 && b.compareDocumentPosition(e) & 4) put("box", clean(e), `“${clean(e)}” is ${over.toFixed(0)} wider than its box`);
        else if (inside && Math.max(r.t - t.t, t.b - r.b) > 1.5 && b.compareDocumentPosition(e) & 4) put("box", clean(e), `“${clean(e)}” crosses the top or bottom of its box`);
        else if (!inside && home.get(e) === b && b.compareDocumentPosition(e) & 4) put("box", clean(e), `“${clean(e)}” stays behind while its box moves away`);
        else if (!inside && !home.has(e) && t.t < r.b - 2 && t.b > r.t + 2 && (t.l < r.l - 1 && t.r > r.l + 3 || t.r > r.r + 1 && t.l < r.r - 3) && !rects.some(([c, q]) => c !== b && b.compareDocumentPosition(c) & 4 && q.l < t.l && q.r > t.r)) put("box", clean(e), `“${clean(e)}” runs over the border of a box`);
      }
    }
    for (let i = 0; i < words.length; i++) for (let j = i + 1; j < words.length; j++) {
      const [a, p, va] = words[i], [b, q, vb] = words[j], x = Math.min(p.r, q.r) - Math.max(p.l, q.l), y = Math.min(p.b, q.b) - Math.max(p.t, q.t);
      if (x > -1 && y > 1.5 && Math.min(va, vb) > .45 && a.textContent !== b.textContent) put("words", clean(a) + clean(b), `“${clean(a)}” and “${clean(b)}” ${x > 1.5 ? "are on top of each other" : "touch"}`);
    }
  }
  for (const g of root.querySelectorAll("circle + path, circle + line")) {
    const c = g.previousElementSibling, r = +c.getAttribute("r"), d = g.getAttribute("d") || "";
    if (r < 3 || r > 16 || !/^M[-\d. ,]+L[-\d. ,]+L?[-\d. ,]*(M[-\d. ,]+L[-\d. ,]+)?$/.test(d) || g.getAttribute("stroke") === "none") continue;
    const p = g.getBBox(), x = +c.getAttribute("cx"), y = +c.getAttribute("cy");
    if (Math.hypot(p.x + p.width / 2 - x, p.y + p.height / 2 - y) > r / 2) continue;
    const n = 12, len = g.getTotalLength(), out = Math.max(...Array.from({ length: n + 1 }, (_, k) => { const q = g.getPointAtLength(len * k / n); return Math.hypot(q.x - x, q.y - y); })) - r;
    if (out > -.4) put("mark", x + "," + y, `a mark sticks out of its circle by ${(out + 1).toFixed(1)}`);
  }
  return [...found.values()];
}"""


def measure(pics):
    css = open(os.path.join(ROOT, "templates", "style.css"), encoding="utf-8").read().replace('url("_', f'url("file://{ROOT}/media/_')
    found = []
    with sync_playwright() as p, tempfile.TemporaryDirectory() as tmp:
        # without this setting, letters are up to 1 px wider or narrower on another computer
        browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH"), args=["--font-render-hinting=none"])
        page = browser.new_page(viewport={"width": 400, "height": 700})
        path = os.path.join(tmp, "pic.html")
        with open(path, "w", encoding="utf-8") as f:
            f.write(f'<!doctype html><meta charset="utf-8"><style>{css}#pic{{width:340px}}#pic svg{{width:340px;height:auto;display:block}}</style><body class="card"><div id="pic">'
                    + "".join(f'<b style="font:{w} 9px Inter">a</b><b style="font:{w} 9px \'Bricolage Grotesque\'">a</b>' for w in (500, 800)) + "</div>")
        page.goto(f"file://{path}")
        page.evaluate("document.fonts.ready")
        for i, svg in pics:
            for side in ("", "ask-art") if 'ans-gap' in svg else ("",):
                found += [(i, rule, what) for rule, what in page.evaluate(JS, [svg, side, MOMENTS])]
        browser.close()
    return found


def main(only=()):
    pics = [(w["id"], art.render(w["id"], w["art"], "", w["term"])) for c in load_words() for w in c["words"] if not only or w["id"] in only]
    with concurrent.futures.ProcessPoolExecutor(JOBS) as pool:
        found = [x for part in pool.map(measure, [pics[k::JOBS] for k in range(JOBS)]) for x in part]
    bad = {}
    for i, rule, what in dict.fromkeys(found):
        if i not in ALLOWED.get(rule, "").split():
            bad.setdefault((i, rule), []).append(what)
    for (i, rule), what in sorted(bad.items()):
        print(f"{i}, {rule}: " + "; ".join(what[:3]))
    seen = {(rule, i) for i, rule, _ in found}
    stale = [] if only else [(rule, i) for rule, some in ALLOWED.items() for i in some.split() if (rule, i) not in seen]
    for rule, i in stale:
        print(f"check_fit.py: {rule}, {i} is no longer found, so take it out of ALLOWED")
    print(f"{len(pics)} pictures, {len(bad)} where something does not fit")
    return bool(bad or stale)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
