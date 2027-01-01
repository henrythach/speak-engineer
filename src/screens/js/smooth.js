// What keeps the list smooth with every word on one page. Counts work and measures no time, so a slow computer gives the same answer.
// v: the view to try, or "" for what is the same in every view. Returns what is wrong, or "".
async v => {
  const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)], frame = () => new Promise(requestAnimationFrame), nap = ms => new Promise(r => setTimeout(r, ms)), out = [];
  const box = e => e.getBoundingClientRect(), all = $$("#l-list .it").length;
  if (v) {
    scrollTo(0, 20000); await frame();
    $(`[data-view-to=${v}]`).click(); document.getAnimations().filter(a => a.effect.getComputedTiming().iterations !== Infinity).forEach(a => a.cancel());
    /* Scrolling up right away, past topics whose height was a guess. */
    for (let n = 0; n < 15; n++) {
      const i = $$("#l-list .items:not(.off) .it").find(i => box(i).top > 250 && box(i).top < innerHeight), y = i && box(i).top, from = scrollY;
      scrollBy(0, -200); const by = from - scrollY; await frame(); await frame();
      if (i && Math.abs(box(i).top - y - by) > 1) { out.push(`${v}: the list jumps by ${Math.round(box(i).top - y - by)}px while you scroll up after a switch`); break; }
    }
    for (let n = 0; n < 80 && $(".items.rough"); n++) await nap(100);
    const awake = $$("#l-list .it").filter(i => i.checkVisibility({ contentVisibilityAuto: true })).length, off = $$("#l-list .items.off");
    if (awake > all / 2) out.push(`${v}: the browser works out the place of ${awake} of the ${all} words, also far from the screen, so every change is slow`);
    const kept = off.map(g => box(g).height), wrong = off.filter((g, i) => { g.classList.remove("off"); const h = box(g).height; g.classList.add("off"); return Math.abs(h - kept[i]) > .1; });
    if (wrong.length) out.push(`${v}: ${wrong.length} topics far from the screen keep the wrong height free, the first is ${wrong[0].parentNode.dataset.k}`);
    return out.join("; ");
  }
  const w = getComputedStyle($("#l-list .it"));
  if (w.getPropertyValue("--side") || w.getPropertyValue("--pane")) out.push("the widths of the panels reach every word, so each step of dragging a panel works out the look of all of them again");
  let most = 0, now = 0; const o = new MutationObserver(ms => { now += ms.filter(m => m.target.matches?.(".pic") && m.addedNodes.length).length; }); o.observe($("#l-list"), { childList: true, subtree: true });
  for (let n = 0; n < 40; n++) { scrollBy(0, 700); await frame(); if (n > 3) most = Math.max(most, now); now = 0; }  // the first step is a jump, and a jump may draw all at once
  o.disconnect(); if (most > 8) out.push(`${most} pictures are drawn in one frame of a fast scroll`);
  return out.join("; ");
}
