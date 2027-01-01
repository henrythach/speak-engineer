// Returns [what, share of the loop] for each part that is nearly invisible for a while.
(pic) => {
  const FAINT = .3, LONG = .04;  // opacity below which a part counts as hidden, and the share of the loop it may be
  document.querySelector("#pic").innerHTML = pic;
  const svg = document.querySelector("svg"), anims = document.getAnimations(), steps = 50;
  anims.forEach(a => a.pause());
  const loop = Math.max(0, ...anims.map(a => a.effect.getTiming().duration));
  const parts = [...svg.querySelectorAll("text, rect, circle, path, line, ellipse")].filter(e =>
    !e.closest("clipPath, defs, [data-mark]") && !(e.tagName === "circle" && +e.getAttribute("r") <= 6)).slice(1);
  const seen = parts.map(() => []);
  for (let k = 0; k < steps; k++) {
    anims.forEach(a => a.currentTime = loop * k / steps);
    parts.forEach((e, i) => {
      let opacity = 1;
      for (let x = e; x !== svg; x = x.parentElement) opacity *= +getComputedStyle(x).opacity;
      seen[i].push(opacity);
    });
  }
  return parts.map((e, i) => [e.textContent || e.tagName, seen[i].filter(o => o < FAINT).length / steps, Math.max(...seen[i])])
    .filter(([, hidden, most]) => most >= FAINT && hidden > LONG).map(([name, hidden]) => [name, hidden]);
}
