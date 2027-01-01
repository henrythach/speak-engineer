// Where the open word's card is in the list: how far its middle is from the middle of the part you can see.
() => { const c = document.querySelector("#l-list .it[aria-current]"), t = document.querySelector("#l-tools").offsetHeight; if (!c) return null;
  const r = c.getBoundingClientRect(); return { off: Math.round((r.top + r.bottom) / 2 - (t + innerHeight) / 2), seen: r.top >= t - 1 && r.bottom <= innerHeight + 1, id: c.dataset.id }; }
