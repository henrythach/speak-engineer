// Presses a button and follows the place on screen of every word and heading you see until all is still. offsetTop leaves out the effect of a transform,
// so words may rise and fade in. It counts from the nearest parent that has one, so all parents are added up. Each word has to be in its final place from the first frame on.
// What is off the screen may move: the height of a topic far away is a guess at first (AROUND in library.js), and the page then scrolls along.
b => new Promise(done => {
  document.querySelector(b).click();
  const seen = e => { const r = e.getBoundingClientRect(); return r.bottom > 0 && r.top < innerHeight; };
  const all = [...document.querySelectorAll("#l-list > section")].filter(seen).flatMap(s => [...s.querySelectorAll(".it, .hd")]).filter(seen);
  const at = () => all.map(e => { let x = 0, y = -scrollY; for (; e; e = e.offsetParent) { x += e.offsetLeft; y += e.offsetTop; } return [x, y]; }), first = at(), y = scrollY, start = performance.now(), end = start + 1200;
  const f = () => {
    const now = at(), moved = all.filter((_, i) => Math.abs(now[i][0] - first[i][0]) > 1 || Math.abs(now[i][1] - first[i][1]) > 1);
    if (moved.length) return done(`${moved.length} words and headings move after the switch, the first is “${moved[0].querySelector("b, h2").textContent}”, ${Math.round(performance.now() - start)} ms after it. The list scrolled from ${y} to ${scrollY}, and the browser ${CSS.supports("overflow-anchor", "auto") ? "can" : "can't"} scroll along by itself`);
    performance.now() < end || document.getAnimations().some(a => a.playState === "running" && a.effect.target?.closest(".items") && a.effect.getComputedTiming().iterations !== Infinity) ? requestAnimationFrame(f) : done("");
  };
  f(); })
