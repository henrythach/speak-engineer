// Runs in the page and returns a list of what is wrong. The names in quotes are the few places that may break a rule.
() => {
  const wrong = [], W = document.documentElement.clientWidth, H = innerHeight;
  const dlg = document.querySelector("dialog[open]"), root = dlg || document.body;
  const name = e => { const t = (e.getAttribute("aria-label") || e.textContent).trim().replace(/\s+/g, " ").slice(0, 40); return `<${e.localName}${e.id ? "#" + e.id : e.classList.length ? "." + e.classList[0] : ""}>${t ? ` “${t}”` : ""}`; };
  const seen = e => e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !e.closest("[inert], [aria-hidden=true], .sr");
  /* Safari works out what it skipped again for every question about a topic that sleeps far from the screen (AROUND in library.js): minutes for all words. Chrome looks at those. */
  const far = new Set(navigator.vendor.startsWith("Apple") ? [...document.querySelectorAll(".items.off")].filter(g => { const r = g.parentNode.getBoundingClientRect(); return r.bottom < 0 || r.top > innerHeight; }) : []);
  const all = [root, ...root.querySelectorAll("*")].filter(e => !(e instanceof SVGElement) && !far.has(e.closest(".items")));

  /* Nothing is tilted or skewed. */
  for (const e of all) {
    if (e.closest(".wall, #fx, .theme")) continue;
    const s = getComputedStyle(e), m = new DOMMatrix(s.transform);
    if (Math.abs(m.b) > .001 || Math.abs(m.c) > .001 || !/^(none|0deg)$/.test(s.rotate || "none")) wrong.push(`tilted: ${name(e)}`);
  }

  /* The page, or an open word, does not scroll sideways. */
  for (const e of [document.scrollingElement, dlg]) if (e && e.scrollWidth > e.clientWidth + 1) wrong.push(`scrolls sideways by ${e.scrollWidth - e.clientWidth}px: ${e === dlg ? "the open word" : "the page"}`);

  /* Text and controls end inside the screen. Two rows on the front page are meant to scroll sideways. */
  const text = e => [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim());
  for (const e of all) {
    if (!(text(e) || e.matches("button, input, select")) || !seen(e) || e.closest(".strip, .chips")) continue;
    const r = e.getBoundingClientRect(); if (r.width < 2 || r.height < 2) continue;
    if (r.left < -1 || r.right > W + 1) wrong.push(`runs off the side of the screen: ${name(e)}`);
    else if (e.matches("button:not([data-tip]), .btn") && e.scrollWidth > e.clientWidth + 1) wrong.push(`words do not fit the button: ${name(e)}`);
  }

  /* Nothing lies on top of a control. Content sliding under a bar that stays put is fine, because it scrolls back out. */
  const stuck = e => { for (; e && e !== dlg && e !== document.body; e = e.parentElement) if (/fixed|sticky/.test(getComputedStyle(e).position)) return true; return false; };
  for (const e of root.querySelectorAll("a[href], button, input, select")) {
    if (!seen(e)) continue;
    const r = e.getClientRects()[0]; if (!r || r.width < 2) continue;
    const x = r.x + r.width / 2, y = r.y + r.height / 2; if (x < 0 || y < 0 || x >= W || y >= H) continue;
    const list = e.closest("#l-index, #l-pane")?.getBoundingClientRect(); if (list && (y < list.top || y > list.bottom)) continue;  // scrolled out of its own panel
    const top = document.elementFromPoint(x, y);
    if (!top || e.contains(top) || top.contains(e) && !stuck(top) || e.labels?.[0]?.contains(top)) continue;
    if (stuck(top) && !stuck(e)) continue;
    wrong.push(`covered by ${name(top)}: ${name(e)}`);
  }
  return wrong;
}
