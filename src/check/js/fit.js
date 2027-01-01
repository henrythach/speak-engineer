// Returns [rule, what] for everything that does not stay inside its box, on the canvas, and clear of the others. Its `side` is “ask-art” for the question side.
(svg, side) => {
  const MOMENTS = [0, .13, .31, .5, .68, .87];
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
}
