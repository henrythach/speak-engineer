/* The word library. Every word is drawn once; Words / Both / Pictures only changes how much of each you see.
   Links: words/#<word id> opens a word, words/#topic-<slug> goes to a topic.
   words.json holds the text, art/<topic>.json the illustrations, loaded only for topics on screen. */
"use strict";
{
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const body = document.body, wide = matchMedia("(min-width:1240px)"), narrow = matchMedia("(max-width:860px)"), title = document.title;
  const list = $("#l-list"), side = $("#l-side"), tools = $("#l-tools"), pane = $("#l-pane"), dlg = $("#l-word"), box = $("#l-q");
  let words = [], topics = [], byId = {}, topicBy = {};
  let view = "both", sort = "topic", q = "", shown = [], current = null, before = 0, items = [];
  try { const v = localStorage.getItem("se-view"); if (/^(words|both|pictures)$/.test(v)) view = v; } catch { }

  /* ---------- illustrations ---------- */
  const cache = {};
  const loadArt = c => cache[c] ||= fetch(`../art/${c}.json`).then(r => { if (!r.ok) throw Error(r.status); return r.json(); }).catch(e => { delete cache[c]; throw e; });
  const art = w => `<div class="pic" data-art="${w.id}" style="aspect-ratio:${w.ar}"></div>`;
  const fill = root => $$("[data-art]", root).forEach(el => {
    if (el.firstChild) return;
    const id = el.dataset.art;
    loadArt(byId[id].c).then(m => { if (!el.firstChild) el.innerHTML = m[id]; }).catch(() => { if (!el.firstChild) el.textContent = "The picture did not load."; });
  });
  /* Only pictures near the screen exist, so a phone never animates a thousand at once. */
  const io = new IntersectionObserver(es => es.forEach(e => {
    e.target.near = e.isIntersecting;
    if (e.isIntersecting && view !== "words") fill(e.target); else $(".pic", e.target).replaceChildren();
  }), { rootMargin: "400px" });

  /* ---------- the list ---------- */
  const inTopic = c => words.filter(w => w.c === c);
  const letter = w => /[a-z]/i.test(w.term[0]) ? w.term[0].toUpperCase() : "#";
  const item = w => `<a class="it" href="#${w.id}" data-id="${w.id}">${art(w)}<b>${esc(w.term)}</b><span>${w.def}</span></a>`;
  const sections = () => {
    if (q) { const found = search(words, q); return [{ key: "found", name: found.length ? `${found.length === 80 ? "Top 80" : found.length} for “${q}”` : `Nothing for “${q}” yet`, list: found }]; }
    if (sort === "topic") return topics.map(t => ({ key: t.slug, name: t.name, list: inTopic(t.slug) }));
    const by = {};
    [...words].sort((a, b) => a.term.localeCompare(b.term, "en", { sensitivity: "base" })).forEach(w => (by[letter(w)] ||= []).push(w));
    return Object.keys(by).map(k => ({ key: k, name: k, list: by[k] }));
  };
  const draw = () => {
    const ss = sections(); shown = ss.flatMap(s => s.list); io.disconnect();
    list.innerHTML = ss.map(s => `<section data-k="${esc(s.key)}"><div class="hd"><h2>${esc(s.name)}</h2>${q ? "" : `<span>${s.list.length}</span>`}</div><div class="items">${s.list.map(item).join("")}</div></section>`).join("")
      + (shown.length ? "" : `<p class="none">Try one plain word, such as “slow”, “retry” or “review”.</p>`);
    body.classList.toggle("searching", !!q);
    items = $$(".it", list); items.forEach(i => io.observe(i));
    index(); mark(); spy();
  };
  const index = () => {
    const keys = sort === "az" && [...new Set(words.map(letter))].sort((a, b) => a.localeCompare(b));
    $("#l-index").className = keys ? "abc" : "";
    $("#l-index").innerHTML = keys ? keys.map(k => `<button type="button" data-k="${k}">${k}</button>`).join("")
      : topics.map(t => `<button type="button" data-k="${t.slug}">${esc(t.name)}</button>`).join("");
    $("#l-jump").innerHTML = keys ? keys.map(k => `<option>${k}</option>`).join("")
      : topics.map(t => `<option value="${t.slug}">${esc(t.name)}</option>`).join("");
    $$("[data-sort]").forEach(b => b.setAttribute("aria-pressed", b.dataset.sort === sort));
  };
  /* Where the list becomes visible: below the toolbar and, on narrow screens, the heading that sticks under it. */
  const under = () => tools.getBoundingClientRect().bottom + (narrow.matches ? $(".hd", list)?.offsetHeight || 0 : 0);
  /* Marks the section you are in, in the side index and the phone menu. */
  const spy = () => {
    const at = q ? null : $$("section", list).filter(s => s.getBoundingClientRect().top < tools.getBoundingClientRect().bottom + (narrow.matches ? 24 : 60)).pop() || $("section", list);
    if (at) $("#l-jump").value = at.dataset.k;
    $$("#l-index button").forEach(b => {
      const on = !!at && b.dataset.k === at.dataset.k; if (on === b.hasAttribute("aria-current")) return;
      b.toggleAttribute("aria-current", on); if (!on) return;
      const r = b.getBoundingClientRect(), n = side.getBoundingClientRect();
      if (r.top < n.top + 60 || r.bottom > n.bottom - 20) side.scrollTop += r.top - n.top - n.height / 2;
    });
  };
  const clear = () => { if (!q) return; q = ""; box.value = ""; draw(); };
  const jump = k => { clear(); const s = $$("section", list).find(s => s.dataset.k === k); if (s) scrollBy(0, s.getBoundingClientRect().top - tools.offsetHeight + (narrow.matches && s.previousElementSibling ? 20 : 0)); spy(); };
  /* Changing the view keeps the word you were looking at in place. */
  const setView = v => {
    const a = tools.getBoundingClientRect().top <= 0 && items.find(i => i.getBoundingClientRect().bottom > under() + 10), y = a && a.getBoundingClientRect().top;
    view = body.dataset.view = v; try { localStorage.setItem("se-view", v); } catch { }
    $$("[data-view-to]").forEach(b => b.setAttribute("aria-pressed", b.dataset.viewTo === v));
    if (a) scrollBy(0, a.getBoundingClientRect().top - y);
    items.forEach(i => { io.unobserve(i); io.observe(i); }); spy();
  };

  /* ---------- one word: beside the list when there is room, over it when there isn't ---------- */
  const entry = w => `<article class="entry">
    <p class="in-topic"><a href="#topic-${w.c}">${esc(topicBy[w.c].name)}</a></p>
    <h2 class="term">${esc(w.term)}</h2><p class="def">${w.def}</p>${art(w)}<p class="scen">${w.scen}</p>
    <div class="say"><h3>Say it like</h3><p>${w.prompt}</p><button type="button" data-copy="${w.id}">Copy</button></div>
    <div><h3>The long way, without the word</h3><p>${w.long}</p></div>
    ${w.contrast ? `<div><h3>Easy to mix up</h3><p>${w.contrast}</p></div>` : ""}
    ${w.rel.length ? `<div class="rel"><h3>Goes with</h3><p>${w.rel.map(i => `<a href="#${i}">${esc(byId[i].term)}</a>`).join("")}</p></div>` : ""}</article>`;
  const mark = () => items.forEach(i => i.toggleAttribute("aria-current", wide.matches && i.dataset.id === current?.id));
  const show = w => { if (!wide.matches || pane.dataset.id === w.id) return; pane.dataset.id = w.id; pane.innerHTML = entry(w); fill(pane); pane.scrollTop = 0; };
  const open = w => {
    const l = shown.includes(w) ? shown : inTopic(w.c), i = l.indexOf(w), at = k => l[(i + k + l.length) % l.length].id;
    dlg.innerHTML = `<div class="sheet"><div class="bar"><a data-prev href="#${at(-1)}" aria-label="Previous word">←</a><a data-next href="#${at(1)}" aria-label="Next word">→</a><span>${i + 1} of ${l.length}</span><button type="button" data-x aria-label="Close">×</button></div>${entry(w)}</div>`;
    fill(dlg); if (!dlg.open) dlg.showModal(); dlg.scrollTop = 0; $("[data-next]", dlg).focus({ preventScroll: true });
  };
  const close = () => { if (dlg.open) dlg.close(); dlg.replaceChildren(); };
  const leave = () => { history.pushState(null, "", location.pathname + location.search); route(); };
  const route = () => {
    let h = ""; try { h = decodeURIComponent(location.hash.slice(1)); } catch { }
    const w = byId[h]; document.title = w ? `${w.term} · Speak Engineer` : title;
    if (!w) { close(); if (h.startsWith("topic-") && topicBy[h.slice(6)]) { if (sort !== "topic") { sort = "topic"; q = box.value = ""; draw(); } jump(h.slice(6)); } return; }
    current = w; mark();
    if (!wide.matches) return open(w);
    close(); show(w);
    const r = items.find(i => i.dataset.id === w.id)?.getBoundingClientRect();
    if (r && (r.bottom < under() || r.top > innerHeight)) scrollBy(0, r.top - under() - 60);
  };

  /* ---------- controls ---------- */
  const listen = () => {
    document.addEventListener("click", async e => {
      const b = e.target.closest("button"); if (!b) return;
      if (b.dataset.viewTo) setView(b.dataset.viewTo);
      if (b.dataset.sort && b.dataset.sort !== sort) { sort = b.dataset.sort; q = box.value = ""; draw(); jump($("section", list).dataset.k); }
      if (b.dataset.k) jump(b.dataset.k);
      if (b.dataset.copy) {
        const t = plain(byId[b.dataset.copy].prompt).replace(/^["“]|["”]$/g, "");
        try { await navigator.clipboard.writeText(t); b.textContent = "Copied"; } catch { b.textContent = "Select the text to copy it"; }
        setTimeout(() => { b.textContent = "Copy"; }, 1600);
      }
    });
    $("#l-jump").addEventListener("change", e => jump(e.target.value));
    let t; box.addEventListener("input", () => { clearTimeout(t); t = setTimeout(() => {
      const had = q; q = box.value.trim(); if (q === had) return;
      if (!had) before = scrollY;
      draw(); scrollTo(0, q ? Math.min(scrollY, list.getBoundingClientRect().top + scrollY - tools.offsetHeight - 8) : before);
    }, 160); });
    /* With only words on screen, pointing at one plays its picture beside the list. */
    let h; list.addEventListener("pointerover", e => { clearTimeout(h); const i = e.pointerType === "mouse" && view === "words" && e.target.closest(".it"); if (i) h = setTimeout(() => show(byId[i.dataset.id]), 90); });
    list.addEventListener("pointerleave", () => { clearTimeout(h); if (view === "words") show(current); });
    dlg.addEventListener("cancel", e => { e.preventDefault(); leave(); });
    dlg.addEventListener("click", e => { if (e.target === dlg || e.target.closest("[data-x]")) leave(); });
    dlg.addEventListener("keydown", e => { const a = e.key === "ArrowLeft" ? "[data-prev]" : e.key === "ArrowRight" ? "[data-next]" : ""; if (a) $(a, dlg).click(); });
    addEventListener("keydown", e => { if (e.key === "/" && !dlg.open && !/INPUT|SELECT|TEXTAREA/.test(e.target.tagName)) { e.preventDefault(); box.focus(); } });
    let f; addEventListener("scroll", () => { f ||= requestAnimationFrame(() => { f = 0; spy(); }); }, { passive: true });
    wide.addEventListener("change", () => { close(); show(current); mark(); });
    addEventListener("hashchange", route); addEventListener("popstate", () => { if (!location.hash) route(); });
  };

  fetch("../words.json").then(r => { if (!r.ok) throw Error(r.status); return r.json(); }).then(d => {
    ({ words, topics } = d);
    words.forEach(w => { byId[w.id] = w; }); topics.forEach(t => { topicBy[t.slug] = t; });
    buildIndex(words); current = inTopic(topics[0].slug)[0];
    setView(view); draw(); show(current); listen(); route();
  }).catch(e => { console.error(e); list.innerHTML = `<p class="none">The words did not load. Check your connection and reload the page.</p>`; });
}
