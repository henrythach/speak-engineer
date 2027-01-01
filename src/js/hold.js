// Stops the picture on the page at the given moment, as a part of its loop, or at its clearest one. Returns that in ms, or null when the picture just rests.
// A fault is a word that lies on another word, or is hidden by something drawn over it.
set => {
  const root = document.querySelector(".pic svg"), moving = root.getAnimations({ subtree: true }), moments = 24;
  const opacity = e => { let o = 1; for (; e !== root; e = e.parentNode) o *= getComputedStyle(e).opacity; return o; };
  const words = [...root.querySelectorAll("text")].filter(e => e.textContent.trim() && getComputedStyle(e).display !== "none");
  const parts = [...root.querySelectorAll("text, rect, circle, ellipse, path, line, polygon")].slice(1);
  const look = () => {
    const seen = words.map(e => [e, e.getBoundingClientRect(), opacity(e)]).filter(([, r, o]) => o > .15 && r.width > 1);
    let faults = 0;
    seen.forEach(([a, r, o], i) => {
      seen.slice(i + 1).forEach(([, q]) => {
        const w = Math.min(r.right, q.right) - Math.max(r.left, q.left), h = Math.min(r.bottom, q.bottom) - Math.max(r.top, q.top);
        if (w > 4 && h > .35 * Math.min(r.height, q.height)) faults++;
      });
      let hidden = 0;
      for (let k = 0; k < 9; k++) {
        for (const e of document.elementsFromPoint(r.left + r.width * (k + .5) / 9, r.top + r.height * .5)) {
          if (e === a || !(a.compareDocumentPosition(e) & 4)) break;
          const s = getComputedStyle(e), fill = s.fill.match(/[\d.]+/g);
          if (e instanceof SVGGeometryElement && s.fill !== "none" && (fill?.[3] ?? 1) * s.fillOpacity * opacity(e) > .5) { hidden++; break; }
        }
      }
      if (hidden > 1) faults++;
    });
    const o = parts.map(opacity), half = o.filter(v => v > .1 && v < .85).length;
    return { faults, half, shown: o.reduce((a, b) => a + b, 0) };
  };
  const rest = () => moving.forEach(a => a.cancel());
  rest();
  if (set === null && (!moving.length || !look().faults)) return null;
  const loop = Math.max(...moving.map(a => { const t = a.effect.getTiming(); return t.duration + Math.max(0, t.delay); }));
  let best = null;  // of equally good moments the last one, because an animation ends with its point
  if (set !== null) best = { at: loop * set };
  else for (let m = 0; m < moments; m++) {
    const at = loop * (m + .5) / moments; moving.forEach(a => { a.currentTime = at; });
    const l = look(), bad = 20 * l.faults + l.half - l.shown;
    if (!best || bad <= best.bad + .01) best = { bad, at, faults: l.faults };
  }
  if (best.faults >= (rest(), look().faults)) return null;
  /* Written into the picture as plain styles: a screenshot can miss an animation that was just moved to another moment. */
  moving.forEach(a => { a.currentTime = best.at; });
  const keep = moving.flatMap(a => { const e = a.effect.target, s = getComputedStyle(e);
    return [...new Set(a.effect.getKeyframes().flatMap(Object.keys))].filter(k => !/^(offset|computedOffset|easing|composite)$/.test(k)).map(k => [e, k, s[k]]); });
  rest();
  keep.forEach(([e, k, v]) => { e.style[k] = v; });
  return Math.round(best.at);
}
