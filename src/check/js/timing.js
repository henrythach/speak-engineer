// Returns [rule, what] for moving parts that do not fit together. For the rule “line” it is how many seconds a mark is off.
(pic, timeline) => {
  document.querySelector("#pic").innerHTML = pic;
  const svg = document.querySelector("svg"), anims = document.getAnimations(), found = [];
  anims.forEach(a => a.pause());
  const at = t => anims.forEach(a => { const { duration, delay } = a.effect.getTiming(); a.currentTime = delay + ((t - delay) % duration + duration) % duration + (delay < 0 ? duration : 0); });
  const near = (p, q) => Math.hypot(p.x - q.x, p.y - q.y);
  const middle = b => ({ x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 });
  const frames = a => a.effect.getKeyframes(), long = a => a.effect.getTiming().duration;
  const shown = e => { let o = 1; for (; e && e !== svg; e = e.parentElement) o *= +getComputedStyle(e).opacity; return o; };

  // wobble
  for (const a of anims) {
    if (!frames(a).some(f => /rotate\(360deg\)/.test(f.transform || ""))) continue;
    const el = a.effect.target, round = [];
    for (const e of [el, ...el.querySelectorAll("*")]) {
      if (e.tagName === "circle") round.push([+e.getAttribute("r"), +e.getAttribute("cx"), +e.getAttribute("cy"), e]);
      const arc = e.tagName === "path" && /A ?([\d.]+)/.exec(e.getAttribute("d"));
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
}
