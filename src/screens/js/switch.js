// Presses a button and follows the place of every word and heading until all is still. offsetTop leaves out the effect of a transform,
// so words may rise and fade in. It counts from the nearest parent that has one, so all parents are added up. Each word has to be in its final place from the first frame on.
b => new Promise(done => {
  document.querySelector(b).click();
  const all = [...document.querySelectorAll("#l-list .it, #l-list .hd")], at = () => all.map(e => { let x = 0, y = 0; for (; e; e = e.offsetParent) { x += e.offsetLeft; y += e.offsetTop; } return [x, y]; }), first = at(), y = scrollY, start = performance.now(), end = start + 700, tall = document.documentElement.scrollHeight;
  const f = () => {
    const now = at(), moved = all.filter((_, i) => Math.abs(now[i][0] - first[i][0]) > 1 || Math.abs(now[i][1] - first[i][1]) > 1);
    if (moved.length) return done(`${moved.length} words and headings move after the switch, the first is “${moved[0].querySelector("b, h2").textContent}”`);
    if (Math.abs(scrollY - y) > 1) return done(`the list scrolls by ${Math.round(scrollY - y)}px, ${Math.round(performance.now() - start)} ms after the switch, from ${y} to ${scrollY}. The page was ${tall} high and is ${document.documentElement.scrollHeight}, and the browser ${CSS.supports("overflow-anchor", "auto") ? "can" : "can't"} scroll along by itself`);
    performance.now() < end || document.getAnimations().some(a => a.playState === "running" && a.effect.target?.closest(".items") && a.effect.getComputedTiming().iterations !== Infinity) ? requestAnimationFrame(f) : done("");
  };
  f(); })
