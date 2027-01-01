// What keeps the list smooth with every word on one page. Counts work and measures no time, so a slow computer gives the same answer.
// v: the view to switch to, "rest" for how it is after that, or "" for what is the same in every view. Returns what is wrong, or "".
async v => {
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)], frame = () => new Promise(requestAnimationFrame), out = [];
  const box = e => e.getBoundingClientRect(), all = $$("#l-list .it").length;
  if (v && v !== "rest") {
    scrollTo(0, 20000); await frame();
    $(`[data-view-to=${v}]`).click(); document.getAnimations().filter(a => a.effect.getComputedTiming().iterations !== Infinity).forEach(a => a.cancel());
    /* Scrolling up right away, past topics whose height was a guess. */
    for (let n = 0; n < 10; n++) {
      const i = $$("#l-list .items:not(.off)").filter(g => box(g).bottom > 250).flatMap(g => [...g.children]).find(i => box(i).top > 250 && box(i).top < innerHeight), y = i && box(i).top, from = scrollY;
      scrollBy(0, -200); const by = from - scrollY; await frame(); await frame();
      if (i && Math.abs(box(i).top - y - by) > 1) { out.push(`${v}: the list jumps by ${Math.round(box(i).top - y - by)}px while you scroll up after a switch`); break; }
    }
    return out.join("; ");
  }
  if (v) {
    const awake = $$("#l-list .items").filter(g => g.firstElementChild.checkVisibility({ contentVisibilityAuto: true })).reduce((n, g) => n + g.childElementCount, 0), off = $$("#l-list .items.off");
    if (awake > all / 2) out.push(`${document.body.dataset.view}: the browser works out the place of ${awake} of the ${all} words, also far from the screen, so every change is slow`);
    const tall = () => off.map(g => box(g.parentNode).height), kept = tall(); off.forEach(g => g.classList.remove("off")); const real = tall(); off.forEach(g => g.classList.add("off"));
    const wrong = off.filter((g, i) => Math.abs(real[i] - kept[i]) > .1);
    if (wrong.length) out.push(`${document.body.dataset.view}: ${wrong.length} topics far from the screen keep the wrong height free, the first is ${wrong[0].parentNode.dataset.k}`);
    return out.join("; ");
  }
  const w = getComputedStyle($("#l-list .it"));
  if (w.getPropertyValue("--side") || w.getPropertyValue("--pane")) out.push("the widths of the panels reach every word, so each step of dragging a panel works out the look of all of them again");
  scrollTo(0, 3000);  // far from the end of the list: once it stands still, all that is left may come at once
  let most = 0, now = 0; const o = new MutationObserver(ms => { now += ms.filter(m => m.target.matches?.(".pic") && m.addedNodes.length).length; }); o.observe($("#l-list"), { childList: true, subtree: true });
  /* The last steps act as a slow computer, where a frame takes longer than the pause that means you stopped scrolling. */
  for (let n = 0; n < 40; n++) { scrollBy(0, 700); if (n > 25) for (const end = performance.now() + 130; performance.now() < end;); await frame(); if (n > 3) most = Math.max(most, now); now = 0; }  // the first step is a jump, and a jump may draw all at once
  o.disconnect(); if (most > 8) out.push(`${most} pictures are drawn in one frame of a fast scroll`);
  return out.join("; ");
}
