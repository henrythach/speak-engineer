// Returns [rule, contrast, what it is] for each part of the picture that should stand out, and does not.
(svg) => {
  const LEAST = 3;
  document.querySelector("#pic").innerHTML = svg;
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
}
