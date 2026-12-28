"""Finds pictures whose moving parts do not fit together: a circle that wobbles, a mark that lights up before the line is at its center, a dot that
runs over a box, and dots that should arrive together but do not.

    python check_timing.py              # every word
    python check_timing.py autoscaling  # only these words

`check_motion.py` measures how fast one part moves. This one compares the parts with each other, four rules in all:
  wobble   something that turns all the way round keeps its center in one place, and that is the center of what it goes around
  line     on a `timeline`, a mark is faint until the line is at its center, not at its edge, and full right after
  over     a dot goes behind a box, never over it, unless the line it follows is drawn on top of that box
  arrive   dots that leave one box, or go into one box, arrive at the same moment
The first three are measured in Chrome, on the picture as it is drawn. A picture that breaks a rule for a good reason goes in ALLOWED.
"""
import glob
import math
import re
import sys
from concurrent.futures import ProcessPoolExecutor

import yaml
from playwright.sync_api import sync_playwright

sys.path.insert(0, "lib")
import art  # noqa: E402
from check_motion import loops  # noqa: E402

ALLOWED = {"over": "cache-locality"}  # {rule: words}. Here the dot is the reader: it goes from item to item on purpose
LATE = {"line": .3, "arrive": .08}  # seconds a mark may take to light up once the line is at its center, and between two dots, that nobody sees

JS = """(timeline) => {
  const svg = document.querySelector("svg"), anims = document.getAnimations(), found = [];
  anims.forEach(a => a.pause());
  const at = t => anims.forEach(a => { const { duration, delay } = a.effect.getTiming(); a.currentTime = delay + ((t - delay) % duration + duration) % duration + (delay < 0 ? duration : 0); });
  const near = (p, q) => Math.hypot(p.x - q.x, p.y - q.y);
  const middle = b => ({ x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 });
  const frames = a => a.effect.getKeyframes(), long = a => a.effect.getTiming().duration;
  const shown = e => { let o = 1; for (; e && e !== svg; e = e.parentElement) o *= +getComputedStyle(e).opacity; return o; };

  // wobble
  for (const a of anims) {
    if (!frames(a).some(f => /rotate\\(360deg\\)/.test(f.transform || ""))) continue;
    const el = a.effect.target, round = [];
    for (const e of [el, ...el.querySelectorAll("*")]) {
      if (e.tagName === "circle") round.push([+e.getAttribute("r"), +e.getAttribute("cx"), +e.getAttribute("cy"), e]);
      const arc = e.tagName === "path" && /A ?([\\d.]+)/.exec(e.getAttribute("d"));
      if (arc) {  // the center of the circle through three points of the arc
        const [p, q, r] = [0, .3, .6].map(k => e.getPointAtLength(e.getTotalLength() * k)), d = 2 * (p.x * (q.y - r.y) + q.x * (r.y - p.y) + r.x * (p.y - q.y));
        const s = v => v.x * v.x + v.y * v.y;
        round.push([+arc[1], (s(p) * (q.y - r.y) + s(q) * (r.y - p.y) + s(r) * (p.y - q.y)) / d, (s(p) * (r.x - q.x) + s(q) * (p.x - r.x) + s(r) * (q.x - p.x)) / d, e]);
      }
    }
    if (!round.length) { found.push(["wobble", "turns, but has no round part to measure"]); continue; }
    const [r, x, y, e] = round.sort((p, q) => q[0] - p[0])[0], spots = [];
    for (let k = 0; k < 8; k++) { a.currentTime = long(a) * k / 8; const m = e.getScreenCTM(); spots.push({ x: m.a * x + m.c * y + m.e, y: m.b * x + m.d * y + m.f }); }
    const off = Math.max(...spots.map(p => near(p, spots[0])));
    if (off > .6) found.push(["wobble", `its center moves ${off.toFixed(1)} units while it turns`]);
    const scale = Math.hypot(e.getScreenCTM().a, e.getScreenCTM().b) * r;
    const mid = { x: spots.reduce((s, p) => s + p.x, 0) / 8, y: spots.reduce((s, p) => s + p.y, 0) / 8 };
    const inside = [...svg.querySelectorAll("circle, path, line, rect, text")].filter(s => !el.contains(s) && !s.closest("clipPath, [data-mark]")).map(s => s.getBoundingClientRect())
      .filter(b => b.width + b.height > 0 && near(middle(b), mid) < scale && b.width < 2 * scale && b.height < 2 * scale && b.left > mid.x - scale && b.right < mid.x + scale && b.top > mid.y - scale && b.bottom < mid.y + scale);
    if (inside.length) {
      const all = middle({ left: Math.min(...inside.map(b => b.left)), right: Math.max(...inside.map(b => b.right)), top: Math.min(...inside.map(b => b.top)), bottom: Math.max(...inside.map(b => b.bottom)) });
      if (near(all, mid) > 1) found.push(["wobble", `turns around a point ${near(all, mid).toFixed(1)} units from the middle of what is inside it`]);
    }
  }

  // line
  const line = timeline && anims.find(a => a.effect.target.tagName === "line" && /translateX/.test(frames(a)[0].transform));
  if (line) {
    const L = long(line), marks = [...svg.querySelectorAll("[data-mark]")], where = marks.map(m => middle(m.getBoundingClientRect()).x), log = marks.map(() => []);
    const n = Math.ceil(L / 50);
    for (let k = 0; k < n; k++) {
      at(L * k / n);
      const x = middle(line.effect.target.getBoundingClientRect()).x;
      marks.forEach((m, i) => log[i].push([k * L / n / 1000, x, +getComputedStyle(m).opacity]));
    }
    log.forEach((l, i) => {
      const faint = Math.min(...l.map(([, , o]) => o)), there = l.find(([, x]) => x >= where[i] - .5), starts = l.find(([, , o]) => o > faint + .05), lit = l.find(([, , o]) => o > .9);
      if (!there || !lit) return;
      if (starts[0] < there[0]) found.push(["line", starts[0] - there[0]]);  // on its way before the line is at the center
      else found.push(["line", lit[0] - there[0]]);
    });
  }

  // over
  const dots = anims.filter(a => (a.effect.target.tagName === "circle" ? +a.effect.target.getAttribute("r") <= 9 : a.effect.target.matches("g[data-mark]")) && frames(a).some(f => /translate/.test(f.transform || "")));
  for (const a of dots) {
    const dot = a.effect.target, L = long(a), n = Math.ceil(L / 80), on = new Map();
    let out = 0;
    for (let k = 0; k < n; k++) {
      a.currentTime = L * k / n + (a.effect.getTiming().delay < 0 ? 0 : a.effect.getTiming().delay);
      if (shown(dot) < .5) continue;
      const p = middle(dot.getBoundingClientRect()), pile = document.elementsFromPoint(p.x, p.y), k0 = pile.findIndex(e => dot.contains(e));
      if (k0 < 0) { out++; continue; }  // cut off by a clip path
      const box = e => e.tagName === "rect" && e.getAttribute("fill") !== "none" && +e.getAttribute("height") > 14 && +e.getAttribute("width") > 14 && +e.getAttribute("width") < 200;
      if (pile.slice(0, k0).some(box)) { out++; continue; }  // behind it
      const below = pile.slice(k0 + 1).filter(e => !dot.contains(e)), under = below.find(e => box(e) || (e.tagName === "rect" && e.getAttribute("fill") !== "none")), b = under && under.getBoundingClientRect();
      const drawn = under && below.slice(0, below.indexOf(under)).some(e => e.tagName === "line" || e.tagName === "path");  // it follows a line that is drawn there
      if (under && box(under) && !drawn && Math.min(p.x - b.left, b.right - p.x, p.y - b.top, b.bottom - p.y) > 3) on.set(under, (on.get(under) || 0) + 1); else out++;
    }
    for (const [e, times] of on) if (out > 2 && times > 1) found.push(["over", `a dot runs over a box for ${(times * .08).toFixed(1)} s`]);
  }
  return found;
}"""


def measured(words):
    """What the browser finds: [(id, rule, what)]."""
    found = []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": 340, "height": 700})
        for w in words:
            svg = art.render(w["id"], w["art"])
            if "animation:" not in svg:
                continue
            page.set_content(f"<style>*{{margin:0}} svg{{display:block;width:340px}} .ans-gap{{display:none}}</style>{svg}")
            faults = page.evaluate(JS, w["art"].get("kind") == "timeline")
            late = [t for rule, t in faults if rule == "line" and (t < 0 or t > LATE["line"])]
            found += [(w["id"], rule, what) for rule, what in faults if rule != "line"]
            if late:
                worst = max(late, key=abs)
                found.append((w["id"], "line", f"{len(late)} marks light up at the wrong moment, up to {abs(worst):.1f} s too {'late' if worst > 0 else 'early'}"))
        browser.close()
    return found


def arrivals(svg, dots):
    """Per dot, in drawing order: a function that gives the seconds at which it reaches the given box, one for every trip; its loop; and its delay."""
    css = {name: (L, frames) for name, L, _, frames in loops(svg)}
    wait = dict(re.findall(r"animation:(\w+) [^}]*?animation-delay:(-?[\d.]+)s", svg))

    def one(name):
        L, frames = css[name]
        at = re.search(rf'class="{name}"(?: data-mark="")?(?: cx="([-\d.]+)" cy="([-\d.]+)")?(?:><rect x="([-\d.]+)" y="([-\d.]+)" width="([\d.]+)" height="([\d.]+)")?', svg)
        x0, y0 = (float(at[1]), float(at[2])) if at[1] else (float(at[3]) + float(at[5]) / 2, float(at[4]) + float(at[6]) / 2)
        stops = [(p / 100 * L, x0 + (q := art.pose(d))["x"], y0 + q["y"], q.get("opacity", 1)) for p, d in frames]

        def reach(box):
            """`box`: (left, top, right, bottom). A dot that stops in front of it arrives when it stops."""
            out, was = [], None
            for (t, x, y, o), (u, x2, y2, o2) in zip(stops, stops[1:]):
                if o < .5 <= o2:
                    was = "outside"
                for k in range(401):
                    px, py = x + (x2 - x) * k / 400, y + (y2 - y) * k / 400
                    if was == "away" and o >= .5 and o2 >= .5 and box[0] <= px <= box[2] and box[1] <= py <= box[3]:
                        out.append(t + (u - t) * k / 400)
                        was = "in"
                    elif was == "outside" and not (box[0] <= px <= box[2] and box[1] <= py <= box[3]):
                        was = "away"
                if o >= .5 > o2:
                    if was == "away":
                        out.append(u if math.hypot(x2 - x, y2 - y) > 1 else t)
                    was = None
            return out
        return reach, L, float(wait.get(name, 0))
    return [one(name) for name in dots]


def pairs(recipe, svg):
    """Two dots that belong together, with the seconds between their arrivals: [(name, name, seconds)]."""
    kind = recipe.get("kind")
    out = []
    apart = lambda a, b, L: abs((a - b + L / 2) % L - L / 2)
    if kind == "flow":
        edges = recipe.get("edges", [])
        by_hand = {id(e): e["step"] if isinstance(e["step"], list) else [e["step"]] for e in edges if e.get("step")}
        order = art.edge_order(edges)
        steps = by_hand or (order if recipe.get("order") else {})
        live = [e for e in edges if id(e) in steps or not steps and e.get("dots")]
        names = re.findall(r'<(?:circle|g) class="(\w+)"(?: data-mark="")?(?: cx="[-\d.]+" cy="[-\d.]+" r="4\.5"|><rect)', svg)
        count = [1 if steps else e["dots"] for e in live]
        if len(names) < sum(count):
            raise ValueError("cannot find every dot")
        trips = arrivals(svg, names[:sum(count)])
        mine = {id(e): trips[sum(count[:k]):sum(count[:k + 1])] for k, e in enumerate(live)}

        def frame(n):
            n = {"w": 80, "h": 40, **next(m for m in recipe["nodes"] if m["id"] == n)}
            x, w = art.tower(n["x"], n["w"], n["h"]) if n.get("shape") == "server" else (n["x"], n["w"])
            return x, n["y"], x + w, n["y"] + n["h"]

        rate = {id(e): (e.get("dots") or 1) / e.get("dur", 1) for e in live}

        def turns(e, seen=()):
            """Traffic that is shared out: this line gets less than comes in, so its dots take turns with the ones of the other lines."""
            came = [c for c in live if c["to"] == e["from"] and id(c) not in seen and order.get(id(c), [0])[0] < order.get(id(e), [0])[0]]
            return any(rate[id(c)] > 1.4 * rate[id(e)] or turns(c, (*seen, id(e))) for c in came)

        for i, a in enumerate(live):
            for b in live[i + 1:]:
                if a.get("blocked") or b.get("blocked"):
                    continue
                name = f'{a["from"]} to {a["to"]}', f'{b["from"]} to {b["to"]}'
                if steps:
                    for m, s in enumerate(sorted(steps[id(a)], key=abs)):
                        for n, t in enumerate(sorted(steps[id(b)], key=abs)):
                            ends = [(e["to"], e["from"]) if k < 0 else (e["from"], e["to"]) for e, k in ((a, s), (b, t))]
                            if abs(s) == abs(t) and (ends[0][0] == ends[1][0] or ends[0][1] == ends[1][1]):
                                nth = [sum(k * s > 0 for k in sorted(steps[id(e)], key=abs)[:j]) for e, s, j in ((a, s, m), (b, t, n))]  # which of its trips in this direction
                                there = [mine[id(e)][0][0](frame(end[1]))[j] for e, end, j in zip((a, b), ends, nth)]
                                out.append((*name, abs(there[0] - there[1])))
                elif order[id(a)] == order[id(b)] and rate[id(a)] == rate[id(b)] and (a["from"] == b["from"] or a["to"] == b["to"]) and not turns(a) and not turns(b):
                    (ra, L, wa), (rb, _, wb) = mine[id(a)][0], mine[id(b)][0]
                    out.append((*name, apart(ra(frame(a["to"]))[0] + wa, rb(frame(b["to"]))[0] + wb, L / a["dots"])))
    if kind == "scene":
        els = list(art.flat(recipe["els"]))
        lines = [d for e in els if e.get("dot") for d in art.strokes(e)]
        if len(lines) > 1:
            trips = arrivals(svg, ["".join(m) for m in re.findall(r'<circle data-mark="" class="(\w+)" cx="0" cy="0"|<g class="(\w+)" data-mark=""><rect', svg)][-len(lines):])
            ends = [(art.sample_path(d)[0], art.sample_path(d)[-1]) for d in lines]
            boxes = [(e["x"], e["y"], e["x"] + e["w"], e["y"] + e.get("h", 20)) for e in els if "w" in e and "x" in e and e["w"] < 200 and e["p"] not in ("bars", "gradient")]
            away = lambda b, q: math.hypot(max(b[0] - q[0], 0, q[0] - b[2]), max(b[1] - q[1], 0, q[1] - b[3]))

            def place(q):
                b = min(boxes, key=lambda b: away(b, q), default=None)
                return b if b and away(b, q) <= 24 else tuple(round(v / 12) for v in q)

            def turn(k, seen):
                return 1 + max((turn(j, seen + [j]) for j in range(len(lines)) if j not in seen and place(ends[j][1]) == place(ends[k][0])), default=0)

            for i in range(len(lines)):
                for j in range(i + 1, len(lines)):
                    if turn(i, [i]) == turn(j, [j]) and (place(ends[i][0]) == place(ends[j][0]) or place(ends[i][1]) == place(ends[j][1])):
                        there = [trips[k][0](b if len(b := place(ends[k][1])) == 4 and away(b, ends[k][1]) else (0, 0, 0, 0))[0] for k in (i, j)]  # a line that ends inside a window: where it stops
                        out.append((f"line {i + 1}", f"line {j + 1}", abs(there[0] - there[1])))
    return out


def arrive(word):
    recipe = word["art"]
    if recipe.get("kind") == "split":
        cx = art.render(word["id"], recipe)
        parts = [(p, cx) for p in recipe["panels"]]
        if sum(p.get("kind") in ("flow", "scene") for p in recipe["panels"]) > 1:  # each half on its own, so its dots can be told apart
            parts = [(p, art.render(word["id"], p)) for p in recipe["panels"]]
    else:
        parts = [(recipe, art.render(word["id"], recipe))]
    late = [(s, a, b) for p, svg in parts for a, b, s in pairs(p, svg) if s > LATE["arrive"]]
    return [(word["id"], "arrive", f"{len(late)} pairs of dots arrive apart, at most {max(late)[0]:.2f} s ({max(late)[1]}, and {max(late)[2]})")] if late else []


def every():
    return [w for f in sorted(glob.glob("words/*.yaml")) for w in yaml.load(open(f, encoding="utf-8"), getattr(yaml, "CSafeLoader", yaml.SafeLoader))["words"]]


if __name__ == "__main__":
    words = [w for w in every() if not sys.argv[1:] or w["id"] in sys.argv[1:]]
    with ProcessPoolExecutor(4) as pool:
        found = [x for part in pool.map(measured, [words[k::4] for k in range(4)]) for x in part] + [x for w in words for x in arrive(w)]
    bad = sorted({f for f in found if f[0] not in ALLOWED.get(f[1], "").split()}, key=lambda f: (f[1], f[0]))
    for i, rule, what in bad:
        print(f"{rule:7} {i}: {what}")
    print(f"{len(words)} pictures, " + ", ".join(f"{len({i for i, r, _ in bad if r == rule})} {rule}" for rule in ("wobble", "line", "over", "arrive")))
    sys.exit(bool(bad))
