// Draws one picture and returns [word, contrast, color behind it] for each word that is hard to read at every moment.
(svg) => {
  const LEAST = 4.5;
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
  return best.filter(b => b[1] < LEAST);
}
