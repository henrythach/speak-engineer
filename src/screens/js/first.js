// Runs before the page. shown: how the page looked at the moment it appeared. jumps: everything that moved by itself after that (only Chrome reports it).
// On a busy computer the fonts can take longer than the second the page waits for them, and it then rightly appears without them. So here it waits longer.
window.jumps = []; window.shown = "";
  { const real = window.setTimeout; window.setTimeout = (f, ms, ...a) => real(f, ms === 1000 ? 20000 : ms, ...a); }
  try { new PerformanceObserver(l => l.getEntries().forEach(e => { if (!e.hadRecentInput && e.value > .0005) window.jumps.push(e.value.toFixed(4) + " " + e.sources.map(s => s.node && (s.node.id || s.node.className || s.node.nodeName)).join()); })).observe({ type: "layout-shift", buffered: true }); } catch { }
  { const r = () => document.documentElement; let held = false; const look = () => { if (!r()) return; if (r().classList.contains("hold")) held = true; else if (held && !window.shown) window.shown = document.fonts.size && [...document.fonts].every(f => f.status === "loaded") ? "with its fonts" : "without its fonts"; };
    new MutationObserver(look).observe(document, { attributes: true, childList: true, subtree: true }); addEventListener("DOMContentLoaded", () => { if (!held) window.shown = "without waiting for its fonts"; }); }
