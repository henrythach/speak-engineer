/* The first screen of the library. The build puts this into the page itself, at its end, and it runs before anything is painted.
   It makes the page look right away the way library.js will leave it: your view, your panel widths, the word or topic of the address in
   its place. What only the word list can tell, such as the results of a search, shows as gray bars until it is there (.waiting in library.css).
   library.js takes over what is on screen without drawing it again. `speak screens` ("First screen") fails when the two differ. */
const first = (() => {
  "use strict";
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const body = document.body, root = document.documentElement, wide = matchMedia("(min-width:1240px)"), narrow = matchMedia("(max-width:860px)");
  const list = $("#l-list"), side = $("#l-index"), tools = $("#l-tools"), pane = $("#l-pane"), dlg = $("#l-word"), box = $("#l-q"), own = dlg.open && $(".entry .pic", dlg).dataset.art;
  const phone = matchMedia("(max-width:640px)").matches;
  body.classList.add("settling");

  /* The view you chose last time. */
  try { const v = localStorage.getItem("se-view"); if (/^(words|both|pictures)$/.test(v)) body.dataset.view = v; } catch { }
  $$("[data-view-to]").forEach(b => { const on = b.dataset.viewTo === body.dataset.view; b.setAttribute("aria-pressed", on); if (on) b.prepend($(".views i")); });

  /* ---------- the width of the side panels ----------
     want is the width you chose; fit() shows as much of it as the window has room for, so a small window never loses your choice. */
  const LIST = 370, PANELS = { side: { min: 180, max: 360, start: 226, dir: 1 }, pane: { min: 340, max: 1000, start: 400, dir: -1 } };  // LIST: always left for the words
  const want = {}, now = {}, sized = [$(".cols"), $(".logo", tools), $("#l-top")];
  try { const v = JSON.parse(localStorage.getItem("se-panels")) || {}; for (const k in PANELS) if (Number.isFinite(v[k])) want[k] = v[k]; } catch { }
  const limit = k => Math.min(PANELS[k].max, root.clientWidth - LIST - (k === "pane" ? now.side : wide.matches ? PANELS.pane.min : 0));
  const within = (k, w) => Math.round(Math.max(PANELS[k].min, Math.min(w, limit(k))));
  const fit = () => {
    for (const k in PANELS) {  // the side panel first: the pane gets what it leaves
      now[k] = within(k, want[k] ?? PANELS[k].start);
      sized.forEach(e => e.style.setProperty("--" + k, now[k] + "px"));
      const g = $(`[data-panel=${k}]`), aria = { min: PANELS[k].min, max: Math.max(PANELS[k].min, limit(k)), now: now[k], text: now[k] + " pixels" };
      for (const n in aria) g.setAttribute("aria-value" + n, aria[n]);
    }
  };
  fit();

  /* Where the list becomes visible: below the toolbar and, on narrow screens, the heading that sticks under it. */
  const under = () => tools.getBoundingClientRect().bottom + (narrow.matches ? $(".hd", list)?.offsetHeight || 0 : 0);
  /* The part of a scroll that the page has room for, at the very top and the very bottom. In whole pixels that are all there: in the last,
     half pixel of a page the panels beside the list would move along. */
  const room = d => Math.max(-scrollY, Math.min(d, Math.floor(root.getBoundingClientRect().height) - innerHeight - scrollY));
  /* How far to scroll to bring a card into sight, asked again on every frame of a slide, or null when it is in sight. It lands in the middle,
     or higher near the start of a topic, so that the topic marked at the side is the word's own. */
  const toCard = i => {
    const off = () => { const r = i.getBoundingClientRect(); return r.top + r.height / 2 - under(); }, high = innerHeight - under();
    if (off() > 0 && off() < high) return null;
    return () => room(Math.max(off() - high / 2, i.closest("section").getBoundingClientRect().top - under()));
  };
  /* How far the topic list has to scroll to show the marked topic. */
  const toMark = b => { const r = b.getBoundingClientRect(), n = side.getBoundingClientRect(); return r.top < n.top + 60 || r.bottom > n.bottom - 20 ? r.top - n.top - n.height / 2 : 0; };
  const markTopic = k => $$("button", side).forEach(b => { b.toggleAttribute("aria-current", b.dataset.k === k); if (b.dataset.k === k) side.scrollTop += toMark(b); });

  /* ---------- what the address asks for ----------
     place() needs the final sizes of everything, so it waits for the fonts (drawn() in partials.html). */
  /* A topic got another name in version 1.16: links to the old one still work. */
  if (location.hash === "#topic-interaction-game-feel") history.replaceState(history.state, "", "#topic-interaction");
  let hash = ""; try { hash = decodeURIComponent(location.hash.slice(1)); } catch { }
  const q = (new URLSearchParams(location.search).get("q") || "").trim(), topic = hash.startsWith("topic-") && $$("button", side).find(b => b.dataset.k === hash.slice(6));
  let placed = false;
  if (own) {
    /* The page of a word has the word's own topic in the list. On a wide screen the word belongs in the panel beside it. */
    history.scrollRestoration = "manual";
    if (wide.matches) { pane.dataset.id = own; pane.replaceChildren($(".entry", dlg)); dlg.removeAttribute("open"); dlg.replaceChildren(); }
  } else if (q || topic || /^[\w-]+$/.test(hash)) {
    body.classList.add("waiting");
    if (topic) { $("#l-jump").value = topic.dataset.k; $(".hd h2", list).textContent = $("span", topic).textContent; $(".hd span", list).textContent = parseInt($("small", topic).textContent); }
    else { body.classList.add("unknown"); if (q) { box.value = q; body.classList.add("searching"); } }
  }
  if (wide.matches && !body.classList.contains("waiting")) $(`[data-id="${pane.dataset.id}"]`, list)?.setAttribute("aria-current", "");

  const place = () => {
    if (placed) return; placed = true; if (own && phone) return;  // there the word covers the list
    if (own || topic || q) markTopic(own ? $("section", list).dataset.k : topic ? topic.dataset.k : "");
    /* Back to top is there from the start when the topic is far down for sure. */
    if (body.dataset.view !== "words" && $$("button", side).findIndex(b => b.hasAttribute("aria-current")) > 2) body.classList.add("far");
    if (own) scrollTo(0, 0);  // after a reload the browser goes back to where you were in the whole list, and here is only one topic yet
    const gap = own && toCard($(`[data-id="${own}"]`, list)); if (gap) scrollBy(0, gap());
  };

  /* About. The browser opens it by itself where it knows commandfor. The cursor leaves the search box first, or closing About would put it back there, with the keyboard of a phone. */
  const about = $("#l-about"); $$(".info, .who").forEach(b => b.addEventListener("click", () => { box.blur(); if (!about.open) about.showModal(); })); closeBeside(about, () => about.close());
  /* The note is a page of its own in About. Back and Escape lead to the menu, and About always opens on the menu. */
  const row = $("#l-letter"), letter = $(".letter", about), turn = on => { letter.hidden = !on; $(".menu", about).hidden = on; about.scrollTop = 0; };
  row.addEventListener("click", () => { turn(true); $(".back", about).focus(); });
  $(".back", about).addEventListener("click", () => { turn(false); row.focus(); });
  about.addEventListener("cancel", e => { if (!letter.hidden) { e.preventDefault(); turn(false); row.focus(); } });
  about.addEventListener("close", () => turn(false));
  /* The offline switch stands right from the start. library.js makes it work, with offline.js. It is not there when site/offline.yaml says off. */
  const offlineSwitch = $("#l-offline");
  if (offlineSwitch) {
    const at = offlineSwitch.parentNode; at.hidden = !("serviceWorker" in navigator && "caches" in window);
    if (navigator.standalone || matchMedia("(display-mode:standalone)").matches) { offlineSwitch.hidden = true; at.dataset.now = "app"; $("b", at).textContent = "Works offline"; }
    else try { if (localStorage.getItem("se-offline") === "on") { offlineSwitch.checked = true; at.dataset.now = "on"; } } catch { }
  }

  /* What you press before library.js is ready happens as soon as it is. */
  let early = null;
  const keep = e => {
    if (e.type === "change") { if (e.target.id === "l-jump") early = `#l-index [data-k="${e.target.value}"]`; return; }
    const b = e.target.closest("button"); if (!b) return;
    for (const a of ["data-view-to", "data-sort", "data-k", "data-lucky"]) if (b.hasAttribute(a)) early = `[${a}="${b.getAttribute(a)}"]`;
  };
  document.addEventListener("click", keep); document.addEventListener("change", keep);
  const ready = () => { document.removeEventListener("click", keep); document.removeEventListener("change", keep); if (early) $(early)?.click(); };

  return { own, phone, PANELS, want, now, within, fit, under, room, toCard, toMark, place, ready };
})();
