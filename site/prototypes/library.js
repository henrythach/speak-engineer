/* The library: glossary and picture wall as one page.
   Every word is drawn once; the Words / Both / Pictures switch only changes how much of each you see.
   Routes: #<word id>, #topic-<slug>, #test, #test-<slug>, #all. */
{
  SE.link = sub => "#" + (sub || "all");
  SE.go = sub => { location.hash = SE.link(sub); };
  const app = $("#app"), VIEWS = [["words", "Words"], ["both", "Both"], ["pictures", "Pictures"]];
  const wide = matchMedia("(min-width:1240px)");
  let view = "both", sort = "topic", q = "", shown = [], io, dlg, dlgOpen = false, test = null, current = null, homeY = 0;
  try { view = VIEWS.some(v => v[0] === localStorage.getItem("se-view")) ? localStorage.getItem("se-view") : view; } catch { }

  const topics = () => SE.GROUPS.flatMap(g => g[1]);
  const letter = w => /[a-z]/i.test(w.term[0]) ? w.term[0].toUpperCase() : "#";
  const item = w => `<a class="it" href="${SE.link(w.id)}" data-id="${w.id}">${SE.art(w)}<b>${esc(w.term)}</b><span>${w.def}</span></a>`;
  const sections = () => {
    if (q) return [{ key: "found", name: "", list: SE.search(q, 80) }];
    if (sort === "topic") return topics().map(c => ({ key: c, name: SE.topicBy[c].name, list: inTopic(c), test: true }));
    const by = {}; [...SE.words].sort((a, b) => a.term.localeCompare(b.term, "en", { sensitivity: "base" })).forEach(w => (by[letter(w)] ||= []).push(w));
    return Object.keys(by).map(k => ({ key: k, name: k, list: by[k] }));
  };

  /* ---------- list ---------- */
  const draw = () => {
    const ss = sections(); shown = ss.flatMap(s => s.list); io.disconnect();
    $("#l-list").innerHTML = ss.map(s => `<section data-k="${s.key}"><div class="hd"><h2>${q ? shown.length ? `${shown.length === 80 ? "Top 80" : shown.length} for “${esc(q)}”` : `Nothing for “${esc(q)}” yet` : esc(s.name)}</h2><span>${q ? "" : s.list.length}</span>${s.test ? `<a href="#test-${s.key}">Test this topic</a>` : ""}</div><div class="items">${s.list.map(item).join("")}</div></section>`).join("")
      + (q && !shown.length ? `<p class="none">Try one plain word, such as “slow”, “retry” or “review”.</p>` : "");
    $$(".it", app).forEach(i => io.observe(i));
    index(); mark(); spy();
  };
  /* Only pictures near the screen exist, so a phone never animates a thousand at once. */
  io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting && view !== "words") SE.fill(e.target); else $(".pic", e.target).replaceChildren(); }), { rootMargin: "400px" });

  const index = () => {
    const keys = sort === "topic" ? null : [...new Set([...SE.words].map(letter))].sort((a, b) => a.localeCompare(b));
    $("#l-index").className = keys ? "abc" : "";
    $("#l-index").innerHTML = keys ? keys.map(k => `<button type="button" data-k="${k}">${k}</button>`).join("")
      : SE.GROUPS.map(([g, cs]) => `<h2>${g}</h2>` + cs.map(c => `<button type="button" data-k="${c}">${esc(SE.topicBy[c].name)}</button>`).join("")).join("");
    $("#l-jump").innerHTML = keys ? keys.map(k => `<option>${k}</option>`).join("") : SE.GROUPS.map(([g, cs]) => `<optgroup label="${g}">${cs.map(c => `<option value="${c}">${esc(SE.topicBy[c].name)}</option>`).join("")}</optgroup>`).join("");
    $$("[data-sort]", app).forEach(b => b.setAttribute("aria-pressed", b.dataset.sort === sort));
  };
  const top = () => $("#l-tools").getBoundingClientRect().bottom;
  const spy = () => {
    if (q) return $$("#l-index [aria-current]").forEach(b => b.removeAttribute("aria-current"));
    const s = $$("#l-list section").filter(s => s.getBoundingClientRect().top < top() + 60).pop() || $("#l-list section");
    if (!s) return;
    $("#l-jump").value = s.dataset.k;
    $$("#l-index button").forEach(b => { const on = b.dataset.k === s.dataset.k; if (on === b.hasAttribute("aria-current")) return; b.toggleAttribute("aria-current", on); if (on && wide.matches) { const r = b.getBoundingClientRect(), n = $("#l-side").getBoundingClientRect(); if (r.top < n.top + 60 || r.bottom > n.bottom - 20) $("#l-side").scrollTop += r.top - n.top - n.height / 2; } });
  };
  const jump = k => { if (q) { q = ""; $("#l-q").value = ""; draw(); } const s = $$("#l-list section").find(s => s.dataset.k === k); if (s) scrollBy(0, s.getBoundingClientRect().top - $("#l-tools").offsetHeight - 4); spy(); };

  /* Changing the view keeps the word you were looking at in place. */
  const setView = v => {
    const a = scrollY > 80 && $$(".it", app).find(i => i.getBoundingClientRect().bottom > top() + 10), y = a && a.getBoundingClientRect().top;
    view = v; app.dataset.view = v; try { localStorage.setItem("se-view", v); } catch { }
    $$("[data-view-to]", app).forEach(b => b.setAttribute("aria-pressed", b.dataset.viewTo === v));
    if (a) scrollBy(0, a.getBoundingClientRect().top - y);
    $$(".it", app).forEach(i => { io.unobserve(i); io.observe(i); }); spy();
  };

  /* ---------- one word ---------- */
  const mark = () => $$(".it", app).forEach(i => i.toggleAttribute("aria-current", wide.matches && i.dataset.id === current?.id));
  const pane = w => { if (!wide.matches) return; const p = $("#l-pane"); if (p.dataset.id === w.id) return; p.dataset.id = w.id; p.innerHTML = SE.entry(w); SE.fill(p); p.scrollTop = 0; };
  const shut = () => { if (test) { SE.cards.unmount(); test.remove(); test = null; $("#l-page").inert = false; document.body.style.overflow = ""; } if (dlgOpen) { dlg.hide(); dlgOpen = false; } };
  const route = () => {
    let sub = ""; try { sub = decodeURIComponent(location.hash.slice(1)); } catch { }
    const w = SE.byId[sub];
    if (w) {
      current = w;
      if (test) shut();
      if (wide.matches) { shut(); pane(w); mark(); const i = $$(".it", app).find(i => i.dataset.id === w.id), r = i?.getBoundingClientRect(); if (r && (r.bottom < top() || r.top > innerHeight)) scrollBy(0, r.top - top() - 60); }
      else { dlg.show(w); dlgOpen = true; }
      return;
    }
    if (/^test(-|$)/.test(sub)) {
      shut(); const t = SE.topicBy[sub.slice(5)] ? sub.slice(5) : "";
      test = document.createElement("div"); test.className = "p-cards l-test"; test.setAttribute("role", "dialog"); test.setAttribute("aria-label", "Test yourself"); app.append(test);
      $("#l-page").inert = true; document.body.style.overflow = "hidden"; SE.cards.mount(test, { topic: t, close: t ? "#topic-" + t : "#all" }); $(".shut", test).focus(); return;
    }
    const was = test || dlgOpen; shut();
    if (sub.startsWith("topic-") && !(was && test === null && $$("#l-list section").some(s => s.dataset.k === sub.slice(6) && s.getBoundingClientRect().top < innerHeight && s.getBoundingClientRect().bottom > top()))) { if (sort !== "topic") { sort = "topic"; draw(); } jump(sub.slice(6)); }
  };

  const mount = () => {
    app.className = "lib"; app.dataset.view = view;
    app.innerHTML = `<div id="l-page"><header><a class="logo" href="#all" id="l-home">Speak Engineer</a><nav><a href="${SE.DECK}">Anki deck</a><a href="${SE.REPO}">GitHub</a><a class="btn" href="#test">Test yourself</a></nav></header>
      <div class="intro"><h1>${SE.words.length.toLocaleString("en")} engineering words, drawn and explained.</h1><p>Look around until something fits, then use its name.</p></div>
      <div id="l-tools"><label class="find"><span class="sr">Search words</span><input id="l-q" type="search" placeholder="Search" autocomplete="off"></label>
        <label class="jump"><span class="sr">Jump to</span><select id="l-jump"></select></label>
        <div class="seg" role="group" aria-label="Order"><button type="button" data-sort="topic">By topic</button><button type="button" data-sort="az">A to Z</button></div>
        <div class="seg views" role="group" aria-label="Show">${VIEWS.map(([k, n]) => `<button type="button" data-view-to="${k}" aria-pressed="${k === view}">${n}</button>`).join("")}</div></div>
      <div class="cols"><nav id="l-side" aria-label="Jump to"><div id="l-index"></div></nav><main id="l-list"></main><aside id="l-pane" aria-label="Word"></aside></div>${SE.foot()}</div>`;
    dlg = SE.dialog(app, () => SE.go(""), w => shown.includes(w) ? shown : inTopic(w.c));
    app.addEventListener("click", e => {
      const b = e.target.closest("button"); if (!b) return;
      if (b.dataset.viewTo) setView(b.dataset.viewTo);
      if (b.dataset.sort && b.dataset.sort !== sort) { sort = b.dataset.sort; q = ""; $("#l-q").value = ""; draw(); jump(sections()[0].key); }
      if (b.dataset.k && b.closest("#l-index")) jump(b.dataset.k);
    });
    $("#l-home").addEventListener("click", () => { if (q) { q = ""; $("#l-q").value = ""; draw(); } scrollTo(0, 0); });
    $("#l-jump").addEventListener("change", e => jump(e.target.value));
    let t; $("#l-q").addEventListener("input", e => { clearTimeout(t); t = setTimeout(() => { if (!q) homeY = scrollY; const had = q; q = e.target.value.trim(); draw(); const y = $("#l-list").getBoundingClientRect().top + scrollY - $("#l-tools").offsetHeight - 8; scrollTo(0, q ? Math.min(scrollY, y) : had ? homeY : scrollY); }, 160); });
    /* In a wide window, pointing at a word plays its picture in the side panel. */
    let h; $("#l-list").addEventListener("pointerover", e => { clearTimeout(h); const i = e.pointerType === "mouse" && e.target.closest(".it"); if (i && view === "words") h = setTimeout(() => pane(SE.byId[i.dataset.id]), 90); });
    $("#l-list").addEventListener("pointerleave", () => { clearTimeout(h); if (view === "words" && current) pane(current); });
    addEventListener("keydown", e => {
      if (e.key === "Escape" && test) location.hash = $(".shut", test).getAttribute("href");
      if (e.key === "/" && !test && !/INPUT|SELECT|TEXTAREA/.test(e.target.tagName)) { e.preventDefault(); $("#l-q").focus(); }
    });
    let f; addEventListener("scroll", () => { f ||= requestAnimationFrame(() => { f = 0; spy(); }); }, { passive: true });
    wide.addEventListener("change", () => { if (dlgOpen) shut(); if (wide.matches) pane(current || SE.byId.debounce); mark(); });
    addEventListener("hashchange", route);
    current = SE.byId.debounce; draw(); pane(current); mark(); route();
    addEventListener("claude:export", e => e.detail.setRows("#l-list", SE.words.map(w => ({ Word: w.term, Topic: SE.topicBy[w.c].name, Definition: plain(w.def), "Say it like": plain(w.prompt) }))));
  };
  SE.ready = SE.load().then(mount);
  SE.ready.catch(e => { console.error(e); app.innerHTML = `<p class="wait">The words did not load. Check your connection and reload the page.</p>`; });
}
