/* The word library. Every word is drawn once; Words / Both / Pictures only changes how much of each you see.
   Links: words/<word id>/ opens a word, words/#topic-<slug> goes to a topic. Older links, words/#<word id>, still work.
   Every word has a page of its own (word_page in src/site.rs), so a shared link has a preview and search engines can list it.
   It is this same library with the word already open. From there on the address changes without loading another page.
   words.json holds the text, art/<topic>.json the illustrations, loaded only for topics on screen.
   The first screen is already there when this runs, and stays as it is: the page holds one topic, the side panels and the open word, and first.js,
   inside the page, set them the way the address and your choices ask. So what is drawn here again has to come out the same.
   The build adds a fingerprint to both names; words.json says what each topic's file is called. */
"use strict";
{
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const body = document.body, wide = matchMedia("(min-width:1240px)"), narrow = matchMedia("(max-width:860px)"), title = document.body.dataset.title, calm = matchMedia("(prefers-reduced-motion: reduce)");
  const list = $("#l-list"), side = $("#l-index"), tools = $("#l-tools"), pane = $("#l-pane"), dlg = $("#l-word"), box = $("#l-q");
  /* The address changes while you go through words, so nothing here may depend on it: links that came with the page are made absolute. */
  const ROOT = new URL("./", document.currentScript.src).href, BASE = ROOT + "words/", canon = $("link[rel=canonical]");
  $$("a[href], link[rel~=icon], link[rel=manifest], link[rel=apple-touch-icon]").forEach(e => { e.href = e.href; }); $$("img[src]").forEach(e => { e.src = e.src; });
  const url = id => `${BASE}${id}/`;
  let words = [], topics = [], byId = {}, topicBy = {};
  const { PANELS, want, now, within, fit, under, room, toCard, toMark } = first;
  let view = body.dataset.view, sort = "topic", q = "", meant = "", shown = [], current = null, before = 0, items = [];

  /* ---------- illustrations ---------- */
  const cache = {}, got = {};
  /* Every picture has its movement in a <style>. When one of those comes or goes, Safari works out the look of the whole page again, a third of a second
     for each row you scroll past. So the styles of a topic go into the page together, once, and its pictures come without. */
  const styled = m => {
    const css = [], still = "@media (prefers-reduced-motion: reduce)";
    for (const id in m) m[id] = m[id].replace(/<style>([^]*?)<\/style>/, (_, s) => { css.push(s.split(still)[0]); return ""; });
    const own = document.createElement("style"); own.textContent = `${css.join("")}${still}{*{animation:none!important}}`; document.head.append(own);
    return m;
  };
  const loadArt = c => cache[c] ||= fetch(ROOT + topicBy[c].art).then(r => { if (!r.ok) throw Error(r.status); return r.json(); }).then(m => got[c] = styled(m)).catch(e => { delete cache[c]; throw e; });
  const art = w => `<div class="pic" data-art="${w.id}" style="aspect-ratio:${w.ar}"></div>`;
  /* The pictures that came with the page. */
  const given = {}; $$(".pic[data-art]").forEach(e => { if (e.firstElementChild) given[e.dataset.art] = e.innerHTML; }); styled(given);
  const boxOf = e => e.getBoundingClientRect();
  const inSight = els => els.filter(e => { const r = e.getBoundingClientRect(); return r.bottom > 0 && r.top < innerHeight; });
  /* On the page of a word, the pictures of its topic are on their way already (src/site.rs). Those beside the word need not wait for all the words. */
  const ahead = first.own && !first.phone && $("link[rel=preload][as=fetch]");
  if (ahead) fetch(ahead.href).then(r => r.json()).then(m => {
    if (words.length) return;
    Object.assign(given, styled(m)); if (view === "words") return;
    inSight($$("#l-list .pic")).forEach(e => { e.classList.add("came"); e.innerHTML = m[e.dataset.art]; });
  }).catch(() => { });
  const fill = root => $$("[data-art]", root).forEach(el => {
    if (el.firstChild) return;
    const id = el.dataset.art;
    const svg = given[id] || got[byId[id].c]?.[id]; if (svg) { el.innerHTML = svg; return; }
    loadArt(byId[id].c).then(m => { if (!el.firstChild) { el.classList.add("came"); el.innerHTML = m[id]; } }).catch(() => { if (!el.firstChild) el.textContent = "The picture did not load. Try reloading the page."; });
  });
  /* Only pictures near the screen exist, so a phone never animates a thousand at once. While the list scrolls, they come a few per frame,
     the ones on screen first: a whole screen of new pictures in one frame is a stutter, and those you fly past are never drawn. */
  const due = new Set(); let pumping = 0, moved = -1e3, wasAt = scrollY;  // moved: when the list last scrolled
  const moving = () => { if (scrollY !== wasAt) { wasAt = scrollY; moved = performance.now(); } return performance.now() - moved < 120; };  // on a slow computer the last scroll event can be long ago
  const pump = () => {
    pumping = 0;
    const all = [...due], now = moving() && all.length > 4 ? [...new Set([...inSight(all), ...all])].slice(0, 4) : all;
    now.forEach(i => {
      due.delete(i); const c = byId[i.dataset.id].c, ready = () => given[i.dataset.id] || got[c]; if (ready()) return fill(i);
      /* When the pictures of a topic arrive, those waiting for them take their turn too. */
      const again = () => { if (!i.near) return; if (!ready()) return fill(i); $(".pic", i).classList.add("came"); due.add(i); if (!pumping) pumping = requestAnimationFrame(pump); };
      loadArt(c).then(again, again);
    }); if (due.size) pumping = requestAnimationFrame(pump);
  };
  const empty = i => { i.near = false; due.delete(i); const p = $(".pic", i); if (p.firstChild) p.replaceChildren(); };
  const io = new IntersectionObserver(es => {
    es.forEach(({ target: i, isIntersecting: y }) => { i.near = y && view !== "words"; if (i.near) due.add(i); else empty(i); });
    if (due.size && !pumping) if (moving()) pumping = requestAnimationFrame(pump); else pump();  // one round per frame
  }, { rootMargin: "400px" });

  /* ---------- only the topics around the screen are worked out ----------
     With every word on one page, each change made the browser work out the place of all of them again: every step of dragging a panel, every view, and,
     for moving pictures, every frame. So a topic far from the screen sleeps (.off in library.css): the browser skips what is in it and only keeps its height free.
     Searching in the page with the browser, and a screen reader, still find everything.
     The height it keeps is the one it had, or, for a topic that was never on screen at this width, a guess (rough). settle() replaces the guesses by real
     heights while the browser is idle. Whenever a height above the screen changes, steady() keeps what you look at exactly where it is. */
  /* Ask for the place of the section, not of the .items in it: for anything that sleeps, Safari first works out what it skipped. */
  const AROUND = 1200, heights = {};  // AROUND: how far from the screen a topic wakes up. heights: the real ones, for when you come back to a view
  let groups = [], per = 60, pad = 0, run = 0;  // groups: the .items of every topic. per: height per word, for a guess
  const asleep = g => g.classList.contains("off");
  /* A browser shows a sleeping topic by itself a little before it is on screen. With a guess for a height that would make the list jump, so until it is real, only wake() shows it. */
  const rough = (g, y) => { g.rough = y; g.classList.toggle("rough", y); };
  const stamp = () => `${view} ${sort} ${list.clientWidth} ${devicePixelRatio}`;
  const learn = () => { const g = groups.find(g => !asleep(g) && g.childElementCount > 3) || groups.find(g => !asleep(g)); if (g) per = boxOf(g).height / g.childElementCount; };
  const edges = {};  // the padding of a topic, asked once: asking between two changes makes the browser work everything out in between
  const edge = (g, now) => { if (now in edges) return edges[now]; const c = getComputedStyle(g); return edges[now] = parseFloat(c.paddingTop) + parseFloat(c.paddingBottom); };
  const keep = (g, h, now = stamp()) => {
    const px = Math.max(0, h - edge(g, now)); g.stamp = now; rough(g, false);
    g.style.containIntrinsicBlockSize = `${px}px`; g.classList.add("off");
  };
  const wake = g => { if (!asleep(g)) return; g.classList.remove("off"); rough(g, false); [...g.children].forEach(i => io.observe(i)); };
  const sleep = (g, h, now) => { if (asleep(g)) return; keep(g, h, now); [...g.children].forEach(i => { io.unobserve(i); empty(i); }); };
  /* Gives every sleeping topic that has no height for this view and width one. */
  const regroup = () => {
    const now = stamp(), old = groups.filter(g => asleep(g) && g.stamp !== now); if (!old.length) return;
    learn(); old.forEach(g => { const h = !q && heights[`${now} ${g.parentNode.dataset.k}`]; keep(g, h || per * g.childElementCount, now); rough(g, !h); });
  };
  const real = (g, h, now) => { keep(g, h, now); if (!q) heights[`${now} ${g.parentNode.dataset.k}`] = h; };
  /* All real heights in one go. */
  const exact = () => {
    const now = stamp(), some = groups.filter(g => g.rough); some.forEach(g => g.classList.remove("off"));
    const hs = some.map(g => boxOf(g).height); some.forEach((g, i) => real(g, hs[i], now));
  };
  /* The first card in sight, without asking for the place of every card before it. */
  const firstCard = ok => { const top = under(); for (const g of groups) if (boxOf(g.parentNode).bottom > top) for (const i of g.children) if (ok(boxOf(i))) return i; };
  /* Does something that can change heights above the screen, and nothing on the screen moves. A page scrolls by whole pixels; the padding takes the rest. */
  const steady = change => {
    const top = under(), a = scrollY > 0 && firstCard(r => r.bottom > top), y = a && boxOf(a).top; change(); if (!a) return;
    const d = boxOf(a).top - y; if (Math.abs(d) < .01) return;
    const up = pad - d, by = Math.floor(up); pad = up - by; list.style.paddingTop = pad ? `${pad}px` : ""; scrollBy(0, -by);
  };
  const so = new IntersectionObserver(es => {
    const now = stamp(), change = () => es.forEach(({ target: g, isIntersecting: y, boundingClientRect: r }) => { if (!g.isConnected) return; if (y) wake(g); else sleep(g, r.height, now); });
    if (es.some(e => e.isIntersecting && e.target.rough)) steady(change); else change();
  }, { rootMargin: `${AROUND}px 0px` });
  /* Wakes what is on screen right now, after a jump or a new view. hold() puts the page back in place when that changed a height. */
  const around = hold => {
    for (let n = 0; n < 5; n++) {
      const some = groups.filter(g => { if (!asleep(g)) return false; const r = boxOf(g.parentNode); return r.bottom > -100 && r.top < innerHeight + 100; });
      if (!some.length) return;
      some.forEach(wake); hold?.();
    }
  };
  const settle = () => {
    const me = ++run, found = new Map(); let some = 4;  // how many at a time: as many as fit in about 5 ms, because each round makes the browser lay out the list once
    const next = () => {
      if (me !== run) return;
      const start = performance.now(), left = groups.filter(g => g.rough && !found.has(g));
      if (left.length) list.style.minHeight = `${boxOf(list).height}px`;  // so that the page never gets shorter in between, which would scroll it
      const gs = left.splice(0, some); gs.forEach(g => g.classList.remove("off")); gs.forEach(g => found.set(g, boxOf(g).height)); gs.forEach(g => g.classList.add("off"));
      some = performance.now() - start < 5 ? some * 2 : Math.max(2, some >> 1);
      list.style.minHeight = ""; if (left.length) return idle(next);
      if (found.size) steady(() => { const now = stamp(); found.forEach((h, g) => { if (g.rough) real(g, h, now); }); });
    };
    idle(next);
  };

  /* ---------- the list ---------- */
  const perTopic = {}, inTopic = c => perTopic[c] ||= words.filter(w => w.c === c);
  const same = s => s.toLowerCase().replace(/[\s-]+/g, " ");
  const letter = w => /[a-z]/i.test(w.term[0]) ? w.term[0].toUpperCase() : "#";
  const item = w => `<a class="it" href="${url(w.id)}" data-id="${w.id}">${art(w)}<b>${esc(w.term)}</b><span>${w.def}</span></a>`;
  const sections = () => {
    meant = q && guess(words, q);
    if (meant) return [{ key: "found", name: `Matches for “${meant}”`, note: `You typed “${q}”`, list: search(words, meant) }];
    if (q) { const found = search(words, q); return [{ key: "found", name: found.length ? `${found.length === 80 ? "Top 80" : found.length} for “${q}”` : `Nothing for “${q}” yet`, list: found }]; }
    if (sort === "topic") return topics.map(t => ({ key: t.slug, name: t.name, list: inTopic(t.slug) }));
    const by = {}, order = new Intl.Collator("en", { sensitivity: "base" });
    [...words].sort((a, b) => order.compare(a.term, b.term)).forEach(w => (by[letter(w)] ||= []).push(w));
    return Object.keys(by).map(k => ({ key: k, name: k, list: by[k] }));
  };
  /* src/site.rs (first_topic) writes the same HTML for the topic in the page. Change both together. */
  const section = s => `<section data-k="${esc(s.key)}"><div class="hd"><h2>${esc(s.name)}</h2>${s.note ? `<span>${esc(s.note)}</span>` : q ? "" : `<span>${s.list.length}</span>`}</div><div class="items">${s.list.map(item).join("")}</div></section>`;
  /* shown: these topics are on screen already. Others start asleep. */
  const watch = (root, awake) => {
    const gs = $$(".items", root); learn(); groups.push(...gs); items.push(...gs.flatMap(g => [...g.children]));
    gs.forEach(g => { if (awake) [...g.children].forEach(i => io.observe(i)); else { g.classList.add("off"); g.stamp = ""; } }); regroup(); gs.forEach(g => so.observe(g));
  };
  /* The whole list, once drawn, is kept for when a search is over or the other order is chosen again. */
  const whole = {};
  const store = () => { if (!q) whole[sort] ||= { nodes: [...list.children], shown, groups, items }; };
  const draw = () => {
    learn(); later = []; list.removeAttribute("aria-busy"); io.disconnect(); so.disconnect(); due.clear(); run++; arrived(); groups = []; items = [];
    body.classList.toggle("searching", !!q);
    const had = !q && whole[sort];
    if (had) {
      ({ shown, groups, items } = had); list.replaceChildren(...had.nodes); regroup();
      groups.forEach(g => { so.observe(g); if (!asleep(g)) [...g.children].forEach(i => io.observe(i)); });
    } else {
      const ss = sections(); shown = ss.flatMap(s => s.list);
      list.innerHTML = ss.map(section).join("") + (shown.length ? "" : `<p class="none">Try one plain word, such as “slow”, “retry”, or “review”.</p>`);
      watch(list); store();
    }
    around(); index(); mark(); spy(); settle();
  };
  /* A thousand words drawn in one go freeze a phone for a moment. So the page arrives with the first topic already in it,
     and the others follow two at a time whenever the browser has nothing better to do. Beside an open word the topic in the page is one from
     the middle. Then the whole list takes its place at once, with the word's card where it was, so nothing on screen moves.
     Pictures hold still until all that is over (.settling in library.css): measured in Chrome, animations that start
     while the page is still growing often use about a tenth of the main thread for as long as they play, and next to nothing when
     they start 300 ms after it is done. */
  let later = [];
  const add = (ss, awake) => ss.forEach(s => { list.insertAdjacentHTML("beforeend", section(s)); watch(list.lastElementChild, awake); });
  /* Draws what is still missing right now, for anything that needs the whole list. */
  const finish = () => { if (!list.hasAttribute("aria-busy")) return; add(later.splice(0)); list.removeAttribute("aria-busy"); store(); settle(); };
  /* What the address asked for is here: the gray bars of first.js go. */
  const arrived = () => body.classList.remove("waiting", "unknown");
  const start = done => {
    if (q) { draw(); return idle(done); }
    const beside = first.own && target() === first.own && !first.phone, card = () => $(`[data-id="${first.own}"]`, list), y = beside && boxOf(card()).top;
    later = sections(); shown = later.flatMap(s => s.list);
    if (beside) {
      per = boxOf($(".items", list)).height / $(".items", list).childElementCount;
      list.innerHTML = later.splice(0).map(section).join(""); watch(list); finish();
      exact(); wake(card().parentNode); around();  // nothing above the card may change its height later: the page has only just appeared
      const off = card().getBoundingClientRect().top - y, to = scrollY + Math.ceil(off), css = getComputedStyle(list), short = to + innerHeight - document.documentElement.scrollHeight;
      pad = Math.ceil(off) - off; list.style.paddingTop = pad + "px";  // a page scrolls by whole pixels, and letters show the rest
      if (short > -2) list.style.paddingBottom = parseFloat(css.paddingBottom) + short + 2 + "px";  // at the very end of the page, which browsers round in different ways, there can be a pixel too little to scroll
      scrollTo(0, to);  // last: when something above changes its height after it, Safari scrolls along by a whole pixel
      if (view !== "words") inSight(items.filter(i => !asleep(i.parentNode))).forEach(i => fill(i));
    } else {
      const one = later.shift(); if ($("section", list)?.dataset.k === one.key && !body.classList.contains("waiting")) watch(list, true); else { list.replaceChildren(); add([one], true); }
    }
    arrived(); index(); mark(); spy();
    const next = () => { add(later.splice(0, 2)); mark(); if (later.length) idle(next); else { finish(); done(); } };
    idle(next);
  };
  /* The number beside a topic is all its words, also during a search: pressing a topic leaves the search and shows them all. */
  const index = () => {
    const keys = sort === "az" && [...new Set(words.map(letter))].sort((a, b) => a.localeCompare(b));
    land(); $("#l-index").className = keys ? "abc" : "";
    $("#l-index").innerHTML = keys ? keys.map(k => `<button type="button" data-k="${k}">${k}</button>`).join("")
      : topics.map(t => `<button type="button" data-k="${t.slug}"><span>${esc(t.name)}</span> <small>${inTopic(t.slug).length}<span class="sr"> words</span></small></button>`).join("");
    $("#l-jump").innerHTML = keys ? keys.map(k => `<option>${k}</option>`).join("")
      : topics.map(t => `<option value="${t.slug}">${esc(t.name)} (${inTopic(t.slug).length})</option>`).join("");
    $$("[data-sort]").forEach(b => b.setAttribute("aria-pressed", b.dataset.sort === sort)); pill();
  };
  /* The section you are in, or will be in when the page has scrolled d further. */
  const here = (d = 0) => { const low = boxOf(tools).bottom + (narrow.matches ? 24 : 60) + d; return $$("#l-list > section").filter(s => boxOf(s).top < low).pop() || $("section", list); };
  /* Marks the section you are in, in the side index and the phone menu. With T, the mark travels there in that many milliseconds. */
  const spy = (to, T) => {
    if (gliding && !to) return;
    const at = to || (q ? null : here()), was = $("#l-index > [aria-current]");
    if (at && !to && was?.dataset.k === at.dataset.k && $("#l-jump").value === at.dataset.k) return;  // nothing new: this runs on every frame of a scroll
    if (at) $("#l-jump").value = at.dataset.k;
    $$("#l-index > button").forEach(b => {
      const on = !!at && b.dataset.k === at.dataset.k; if (on === b.hasAttribute("aria-current")) return;
      b.toggleAttribute("aria-current", on); if (!on) return;
      const by = toMark(b);
      if (was && (T || trip)) travel(was, b, by, T); else side.scrollTop += by;
    });
  };
  /* The mark on its way to another topic. A second copy of the index, all of it marked, lies over the real one and shows only through a window
     the size of one button. The window moves, so every name it passes stays readable. The index scrolls along at the same pace, which keeps the mark in sight.
     A new destination on the way takes over from wherever the mark is; without a time of its own it uses what was left. */
  let trip = null;
  const land = () => { if (!trip) return; cancelAnimationFrame(trip.frame); trip.lit.remove(); side.classList.remove("moving"); trip = null; };
  const travel = (a, b, by, T) => {
    const edges = e => [e.offsetTop, e.offsetLeft + e.offsetWidth, e.offsetTop + e.offsetHeight, e.offsetLeft], start = performance.now();
    if (!trip) {
      const lit = document.createElement("div"); lit.className = `lit ${side.className}`; lit.inert = true; lit.innerHTML = side.innerHTML;
      $$("button", lit).forEach(x => x.setAttribute("aria-current", ""));
      side.append(lit); side.classList.add("moving"); trip = { lit, at: edges(a) };
    }
    cancelAnimationFrame(trip.frame);
    const end = trip.end = T ? start + T : Math.max(trip.end, start + 120), from = trip.at, to = edges(b), top = side.scrollTop;
    const goal = Math.max(0, Math.min(top + by, side.scrollHeight - side.clientHeight)), W = trip.lit.offsetWidth, H = trip.lit.offsetHeight;
    const step = () => {
      const t = Math.min(1, (performance.now() - start) / (end - start)), k = t < .5 ? 4 * t ** 3 : 1 - 4 * (1 - t) ** 3;
      side.scrollTop = top + (goal - top) * k; if (t === 1) return land();
      const [y, r, u, x] = trip.at = from.map((v, i) => v + (to[i] - v) * k);
      trip.lit.style.clipPath = `inset(${y}px ${W - r}px ${H - u}px ${x}px round 7px)`;
      trip.frame = requestAnimationFrame(step);
    };
    step();
  };
  const clear = () => { if (!q) return; q = ""; box.value = ""; unask(); draw(); };
  /* A quick slide that takes the same short time however far away the target is: it skips to within a screen of it first.
     gap() is how far there is left to scroll. It is asked again on every frame, in case the page changes height on the way.
     along: the mark in the side index travels to its new topic in the same time. */
  let gliding = 0;
  const halt = () => { if (gliding) { cancelAnimationFrame(gliding); gliding = 0; spy(); } };
  const slideTo = (gap, T = 240, along) => {
    cancelAnimationFrame(gliding); gliding = 0;
    if (calm.matches) return scrollBy(0, gap());
    const d = gap(), from = Math.sign(d) * Math.min(Math.abs(d), innerHeight * .7), start = performance.now();
    scrollBy(0, d - from);
    const step = () => {
      const t = Math.min(1, (performance.now() - start) / T);  // counted from the click, so a slow computer lands at once instead of late
      scrollBy(0, gap() - from * (1 - t) ** 3);
      if (t < 1) gliding = requestAnimationFrame(step); else { gliding = 0; spy(); }
    };
    gliding = requestAnimationFrame(step);
    if (along && !q) spy(here(gap()), T);
  };
  const jump = (k, slide) => {
    clear(); halt(); finish(); const s = $$("section", list).find(s => s.dataset.k === k); if (!s) return;
    const gap = () => room(s.getBoundingClientRect().top - tools.offsetHeight + (narrow.matches && s.previousElementSibling ? 20 : 0));
    if (slide) slideTo(gap); else scrollBy(0, gap());
    spy(gliding ? s : undefined);
  };
  /* Remembers the word you are looking at and its place on screen. What it returns says how far to scroll to get it back there, even in another view. */
  const place = () => {
    if (!scrollY) return () => -scrollY;
    const a = firstCard((top => r => r.bottom > top)(under() + 10)), id = a?.dataset.id, y = a && boxOf(a).top;
    return () => { const i = a?.isConnected ? a : items.find(i => i.dataset.id === id); if (!i) return 0; wake(i.parentNode); return room(boxOf(i).top - y); };
  };
  /* Changing the view, or the width of a panel, keeps that word in place: call anchor() before, and what it returns after. */
  const anchor = () => { const gap = place(); return () => scrollBy(0, gap()); };
  const setView = v => {
    stopRising(); const hold = anchor();  // measured while every word stands still
    view = body.dataset.view = v; try { localStorage.setItem("se-view", v); } catch { }
    $$("[data-view-to]").forEach(b => b.setAttribute("aria-pressed", b.dataset.viewTo === v)); pill();
    regroup(); hold(); around(hold);
    groups.forEach(g => { if (!asleep(g)) [...g.children].forEach(i => { io.unobserve(i); io.observe(i); }); so.unobserve(g); so.observe(g); }); spy(); settle();
  };

  /* ---------- the toggles move ---------- */
  /* One dark pill per toggle. It lives in the pressed button and slides there from where it was in the last one. */
  const pill = () => $$(".seg").forEach(g => {
    const b = $("[aria-pressed=true]", g), was = $("i", g), i = was || document.createElement("i"); if (!b || i.parentNode === b) return;
    const from = was?.getBoundingClientRect(); i.getAnimations().forEach(a => a.cancel()); b.prepend(i); if (!from || calm.matches) return;
    const to = i.getBoundingClientRect();
    i.animate([{ inset: `0px ${to.right - from.right}px 0px ${from.left - to.left}px` }, { inset: "0px" }], { duration: 220, easing: "cubic-bezier(.3,.7,.2,1)" });
  });
  /* After a toggle, the words on screen rise in one after another, from the top left. In the Words view they only fade in, and their columns
     rise as one block: Safari counts a word that moves as taller, and would divide the columns again when it stops. */
  let rising = [];
  const stopRising = () => { rising.forEach(a => a.cancel()); rising = []; };
  const ripple = () => {
    stopRising(); if (calm.matches) return;
    const top = tools.getBoundingClientRect().bottom, left = list.offsetLeft, easing = "cubic-bezier(.2,.8,.3,1)", flows = view === "words";
    around(); const onScreen = els => els.map(e => [e, e.getBoundingClientRect()]).filter(([, r]) => r.bottom > top && r.top < innerHeight);
    const seen = onScreen(items.filter(i => !asleep(i.parentNode))), blocks = flows ? onScreen($$(".items", list)) : [];
    const [from, to] = flows ? [{}, {}] : [{ transform: "translateY(12px) scale(.96)" }, { transform: "none" }];
    rising = seen.map(([i, r]) => i.animate([{ opacity: 0, ...from }, { opacity: 1, ...to }],
      { duration: 260, delay: Math.max(0, Math.min(200, (r.left - left) * .06 + (r.top - top) * .16)), easing, fill: "backwards" }));
    blocks.forEach(([b]) => rising.push(b.animate([{ transform: "translateY(12px)" }, { transform: "none" }], { duration: 360, easing })));
  };

  /* ---------- one word: beside the list when there is room, over it when there isn't ---------- */
  /* src/site.rs (entry, word_page) writes the same HTML for the page of one word. Change both together. */
  const ICONS = __ICONS__, sec = label => `<h3 class="sec">${ICONS[label]}${label}</h3>`;  // site.rs fills in SECTIONS of src/words.rs
  const story = ([name, text, source, link]) => `<div class="story">${sec(name)}<p>${text}</p><p class="src">Source: <a href="${link}">${source}</a></p></div>`;
  const entry = w => `<article class="entry">
    <p class="in-topic"><a href="${BASE}#topic-${w.c}">${esc(topicBy[w.c].name)}</a></p>
    <h2 class="term">${esc(w.term)}</h2><p class="def">${w.def}</p>${w.aka ? `<p class="aka">Also called: ${w.aka.join(", ")}</p>` : ""}${art(w)}<p class="scen">${w.scen}</p>
    <div class="say">${sec("Say it like")}<p>${w.prompt}</p><button type="button" data-copy="${w.id}">Copy</button></div>${w.details ? `<div>${sec("Details to give")}<ul>${w.details.map(d => `<li>${d}</li>`).join("")}</ul></div>` : ""}${w.catch ? `<div>${sec("The catch")}<p>${w.catch}</p></div>` : ""}
    <div>${sec("The long way, without the word")}<p>${w.long}</p></div>${w.choose ? `<div>${sec("When to use which")}<p>${w.choose}</p></div>` : ""}
    ${w.rel.length ? `<div class="rel">${w.rel.map(([name, ids]) => `<h3>${name}</h3><p>${ids.map(i => `<a href="${url(i)}">${esc(byId[i].term)}</a>`).join("")}</p>`).join("")}</div>` : ""}${w.story ? story(w.story) : ""}</article>`;
  const mark = () => {
    const i = wide.matches && current && items.find(i => i.dataset.id === current.id);
    $$(".it[aria-current]", list).forEach(e => { if (e !== i) e.removeAttribute("aria-current"); }); if (i) i.setAttribute("aria-current", "");
  };
  const show = w => { if (!wide.matches || pane.dataset.id === w.id) return; pane.dataset.id = w.id; pane.innerHTML = entry(w); fill(pane); pane.scrollTop = 0; };
  /* near holds the words either side of the open one: near[-1] is the previous, near[1] the next. */
  let near = {};
  /* R is set while the open word is a random one: the random words so far and where you are among them.
     With home, the first is the word you pressed Surprise me on: Previous leads back to it, and there you are in its topic again. */
  let R = null, bag = [], up = 5;  // up: the side the die shows
  const PIPS = { 1: [4], 2: [2, 6], 3: [2, 4, 6], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
  const pips = n => PIPS[n].map(p => `<circle cx="${7 + p % 3 * 5}" cy="${7 + Math.floor(p / 3) * 5}" r="1.7"/>`).join("");
  const side6 = n => `<rect x="2.5" y="2.5" width="19" height="19" rx="5"/>${pips(n)}`, die = n => `<svg class="die" viewBox="0 0 24 24" aria-hidden="true">${side6(n)}</svg>`;
  const open = (w, ready) => {  // ready: the page came with this word open
    const l = shown.includes(w) ? shown : inTopic(w.c), i = l.indexOf(w), at = k => l[(i + k + l.length) % l.length];
    const kept = dlg.contains(document.activeElement) && document.activeElement.dataset.turn;
    const link = (k, name, arrow) => `<a data-turn="${k}" href="${url(near[k].id)}" aria-label="${name} word: ${esc(near[k].term)}"><i aria-hidden="true">${arrow}</i><span><small>${name}</small><b>${esc(near[k].term)}</b></span></a>`;
    near = R ? R.near() : l.length > 1 ? { "-1": at(-1), 1: at(1) } : {};
    if (!ready) dlg.innerHTML = `<div class="sheet"><div class="bar"><span>${R ? "Random word" : `${i + 1} of ${l.length}`}</span><button type="button" data-x aria-label="Close">×</button></div><div class="track">${entry(w)}</div>`
      + (R ? `<nav class="turn again${near[-1] ? "" : " only"}" aria-label="Previous and next word">${near[-1] ? link(-1, "Previous", "←") : ""}<button type="button" data-lucky>${die(up)}<span>Another word</span></button></nav>` : near[1] ? `<nav class="turn" aria-label="Previous and next word">${link(-1, "Previous", "←")}<button type="button" data-lucky aria-label="Surprise me">${die(up)}</button>${link(1, "Next", "→")}</nav>` : "") + "</div>";
    still(); fill(dlg); if (!dlg.matches(":modal")) { dlg.close(); box.blur(); dlg.showModal(); } dlg.scrollTop = 0; body.classList.add("covered");
    Object.values(near).forEach(n => loadArt(n.c).catch(() => { }));
    const h = $(".term", dlg); h.tabIndex = -1; (kept && $(`[data-turn="${kept}"]`, dlg) || h).focus({ preventScroll: true });
  };
  /* Going through words replaces the address, so Back returns to the list and not through every word. */
  const turn = (k, slid) => { if (!near[k]) return; if (R) { R.i += k; if (R.home && !R.i) R = null; } history.replaceState(history.state, "", url(near[k].id)); route(slid); };
  const still = () => { dlg.classList.remove("out", "pulled"); dlg.style.transform = ""; dlg.style.removeProperty("--shade"); };
  /* A dialog that closes gives the focus back to what had it before. That must never be the search box, where it brings up the keyboard of a phone,
     so open() leaves the box first (an iPhone does not when you tap a link). With nothing to go back to, the focus goes to the card of the word you saw,
     with a ring around it only if you closed the word with a key. */
  let byKey = false;
  const backToCard = () => {
    const i = items.find(i => i.dataset.id === current?.id); if (!i) return;
    if (!byKey) { i.classList.add("quiet"); i.addEventListener("blur", () => i.classList.remove("quiet"), { once: true }); }
    i.focus({ preventScroll: true });
  };
  const close = () => {
    const was = dlg.open; still(); body.classList.remove("covered"); if (was) dlg.close(); dlg.replaceChildren();
    if (was && (document.activeElement === body || document.activeElement === dlg)) backToCard();  // asked last: an older Chrome leaves the focus inside the closed word until that is gone
  };
  /* history.state.n says how many steps back the list is from an open word. It is missing when a word was opened by its own link: then there is no list to go back to. */
  const step = () => { restoring(); const n = byId[target()] ? history.state?.n : 0; return n === undefined ? {} : { n: n + 1 }; };
  /* ---------- the search in the address: words/?q=slow ---------- */
  const asked = () => byId[target()] ? "" : (new URLSearchParams(location.search).get("q") || "").trim();
  const unask = () => { if (location.search) { history.replaceState(null, "", BASE); routed = location.href; canon.href = canon.dataset.root; } };
  /* A whole search is one step, marked live: what you type next takes its place, so Back returns to the list and not through every letter.
     The step is made before the results are drawn, because the browser remembers how far the list was scrolled at that moment. */
  const ask = to => history[history.state?.live ? "replaceState" : "pushState"](history.state?.live ? history.state : { ...step(), live: true }, "", to);
  /* Shows what is in the search box, or the whole list where it was before the search. */
  const look = () => {
    const had = q; q = box.value.trim(); if (q === had) return false;
    if (!had) before = scrollY;
    draw();
    /* Rounded up: any less and the toolbar comes unstuck from the top, which shows as a jump. */
    scrollTo(0, q ? Math.min(scrollY, Math.ceil(list.getBoundingClientRect().top + scrollY - tools.offsetHeight)) : before); around();
    return true;
  };
  /* A word fades, or slides on down after a pull, before the list is back (.out in library.css). The Back button skips this: phones slide the page themselves. */
  const leave = () => {
    if (dlg.classList.contains("out")) return;
    if (later.length) reveal(current);  // closed before the list was complete
    if (calm.matches) return left();
    dlg.classList.add("out");
  };
  /* Closing a word goes back to the list instead of adding a step, so that Back doesn't open the word again. */
  let going = false;
  const left = () => {
    if (going || !dlg.classList.contains("out") && !calm.matches) return;  // Safari also reports the end of the shade's fade, even when the list is already back
    const n = history.state?.n; if (n) { going = true; return history.go(-n); }
    history.replaceState(null, "", BASE); route();
  };
  /* The parts of a word slide up and fade in one after another. */
  const rise = root => { if (!calm.matches) $$(".entry > *", root).forEach((el, i) => el.animate([{ opacity: 0, transform: "translateY(14px)" }, { opacity: 1, transform: "none" }], { duration: 300, delay: i * 35, easing: "ease-out", fill: "backwards" })); };
  /* The open word's card is always in sight. If it isn't, the list slides to it from the side it was on, so you see whether you went up or down.
     Where the word lies over the list, the list goes there at once, underneath. So it is in its place, pictures and all, before the word closes. */
  const reveal = (w, slide) => {
    const find = () => items.find(i => i.dataset.id === w.id); if (!find()) finish();
    const i = find(); if (!i) return;  // a search that doesn't have this word
    if (asleep(i.parentNode)) steady(() => wake(i.parentNode));
    const gap = toCard(i); if (!gap) return;
    if (slide) slideTo(gap, 400, true); else scrollBy(0, gap());
  };
  /* last: the word or topic in the address before this one, null while the page opens. home: the way back to where the list was before a word was opened. */
  let last = null, home = null;
  /* The word or topic in the address. */
  const target = () => {
    let h = ""; try { h = decodeURIComponent(location.hash.slice(1)); } catch { }
    const path = location.origin + location.pathname;
    return h || (path.startsWith(BASE) ? path.slice(BASE.length).replace(/(^|\/)(index\.html)?$/, "") : "");
  };
  /* routed: the address the page shows now. slid: a swipe already brought the word in. popped: the browser's Back or Forward brought us here. */
  let routed = "";
  const route = (slid, popped) => {
    const h = target(), opening = last === null, from = last, w = byId[h]; last = h; going = false;
    if (w && from !== null && !byId[from]) home = q ? null : place();
    const back = popped && !w && byId[from];
    if (popped && !w && asked() !== q) { box.value = asked(); look(); } if (R && R.trail[R.i]?.id !== h) R = null;
    if (w && location.hash) history.replaceState(history.state, "", url(w.id));  // an older link
    routed = location.href;
    document.title = w ? `${w.term} · Speak Engineer` : title;
    canon.href = canon.dataset.root + (w ? `${w.id}/` : location.search);  // what an iPhone's Share button sends
    if (!w) { close(); if (!back && h.startsWith("topic-") && topicBy[h.slice(6)]) { if (sort !== "topic") { sort = "topic"; clear(); draw(); } jump(h.slice(6), wide.matches && !opening); } else if ((back || !h) && from && home && !q && wide.matches) slideTo(home, 400, true); return; }
    current = w; mark();
    if (!wide.matches) {
      const ready = opening && w.id === first.own && !!$(".entry", dlg); open(w, ready); if (slid !== true && !ready) rise(dlg);
      if (!opening && (R || popped || byId[from])) reveal(w);  // not for a card you tapped: the list stays exactly where it was
      return;
    }
    const fresh = pane.dataset.id !== w.id; close(); show(w); if (fresh && !opening) rise(pane);
    if (R) clear();  // a random word comes from the whole list, so a search would hide its card
    reveal(w, !opening);
  };

  /* ---------- Surprise me: a random word, from a button that is fun to press ---------- */
  const fx = $("#fx");
  /* A shuffled pile, so no word repeats until every one has come up. */
  const pick = not => {
    if (!bag.length) { bag = [...words]; for (let i = bag.length; i > 1;) { const j = Math.floor(Math.random() * i--); [bag[i], bag[j]] = [bag[j], bag[i]]; } }
    const w = bag.pop(); return w === not ? pick() : w;
  };
  const openRandom = () => {
    const from = !R && dlg.open && current, w = R?.trail[R.i + 1] || pick(from), trail = R ? [...R.trail.slice(0, R.i + 1), w] : from ? [from, w] : [w];
    R = { trail, home: R ? R.home : !!from, i: trail.length - 1, near() { const n = { 1: this.trail[this.i + 1] ||= pick() }; if (this.i) n[-1] = this.trail[this.i - 1]; return n; } };
    if (dlg.open) history.replaceState(history.state, "", url(w.id)); else history.pushState(step(), "", url(w.id));
    route();
  };
  /* The button for the next press: under the word when it covers the list, in the toolbar when it doesn't. */
  const luckyButton = () => dlg.open && $("[data-lucky]", dlg) || $("[data-lucky]", tools);
  const middle = el => { const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
  const SIDES = { 1: "", 6: "rotateY(180deg)", 3: "rotateY(90deg)", 4: "rotateY(-90deg)", 2: "rotateX(90deg)", 5: "rotateX(-90deg)" };
  const FRONT = { 1: [0, 0], 6: [0, 180], 3: [0, -90], 4: [0, 90], 2: [-90, 0], 5: [90, 0] };  // the turn that brings each side to the front
  /* On a desktop it stays quiet: one soft press, and the die makes a quarter turn to its new number. */
  const press = b => {
    b.animate([{ transform: "scale(.97,.94)" }, { transform: "none" }], { duration: 260, easing: "ease-out" });
    $(".die", b).animate([{ transform: "rotate(-90deg)" }, { transform: "none" }], { duration: 260, easing: "ease-out" });
  };
  /* On a phone the button is at the bottom, so there is room to toss the die in the air. */
  const toss = (from, was, b) => {
    const d = $(".die", b), to = middle(d), now = up, T = 680, el = document.createElement("div");
    el.innerHTML = `<div><div class="cube">${Object.entries(SIDES).map(([n, t]) => `<i style="transform:${t} translateZ(13px)"><svg viewBox="0 0 24 24">${pips(n)}</svg></i>`).join("")}</div></div>`;
    /* Opened again each time, so it lies above a word that has just opened. */
    if (fx.matches(":popover-open")) fx.hidePopover(); fx.showPopover(); fx.append(el);
    const at = p => `translate(${p.x - 13}px,${p.y - 13}px)`, turned = ([x, y], tx = 0, ty = 0) => `perspective(300px) rotateX(${x + tx}deg) rotateY(${y + ty}deg)`;
    d.style.visibility = "hidden"; b.flying = (b.flying || 0) + 1;
    el.firstChild.animate([{ transform: "none", easing: "cubic-bezier(.2,.7,.5,1)" }, { transform: `translateY(${-Math.min(190, from.y - 40)}px) scale(2.3)`, easing: "cubic-bezier(.5,0,.8,.4)" }, { transform: "none" }], { duration: T, fill: "forwards" });
    $(".cube", el).animate([{ transform: turned(FRONT[was]) }, { transform: turned(FRONT[now], 720, Math.random() < .5 ? -360 : 360) }], { duration: T, easing: "cubic-bezier(.25,.5,.6,1)", fill: "forwards" });
    el.animate([{ transform: at(from) }, { transform: at(to) }], { duration: T, fill: "forwards" }).onfinish = () => {
      el.remove(); if (!fx.firstChild) fx.hidePopover();
      if (--b.flying) return;  // pressed again meanwhile: the last die lands
      d.style.visibility = "";
      const x = Math.min(.1, 13 / b.offsetWidth);  // wide buttons move less sideways, so they stay on screen
      b.animate([[1 + x, .87], [1 - x * .75, 1.09], [1 + x * .5, .95], [1 - x * .25, 1.03], [1, 1]].map(([a, c]) => ({ transform: `scale(${a},${c})` })), { duration: 460, easing: "ease-in-out" });
    };
  };
  const lucky = () => {
    const from = middle($(".die", luckyButton())), was = up;
    do up = 1 + Math.floor(Math.random() * 6); while (up === was);
    openRandom(); $$(".die").forEach(d => { d.innerHTML = side6(up); });
    if (calm.matches) return;
    if (narrow.matches && fx.showPopover) toss(from, was, luckyButton()); else press(luckyButton());
  };

  /* ---------- swiping: left for the next word, right for the previous one ----------
     touch-action: pan-y (library.css) leaves scrolling up and down to the browser, which then cancels our pointer. */
  const swiping = () => {
    /* Pulling down from the top of a word closes it, on phones. Touch events, because only they can stop the browser's own bounce,
       and only from the first move on: a scroll that has begun is left alone. */
    const phone = matchMedia("(max-width:640px)"), FAR = 130;  // FAR: how far the finger goes before letting go closes the word
    let p = null;
    const letGo = (e, cancelled) => {
      if (!p) return;
      const { on, dy, seen } = p; p = null; if (!on) return;
      const speed = dy > 30 && seen.length > 1 ? (seen.at(-1).y - seen[0].y) / Math.max(1, e.timeStamp - seen[0].t) : 0;  // counted to now, so a pause before letting go is slow
      if (!cancelled && speed > -.2 && (dy > FAR || speed > .4)) return leave();
      const from = dlg.style.transform; still();
      if (!calm.matches) dlg.animate([{ transform: from }, { transform: "none" }], { duration: 300, easing: "cubic-bezier(.2,.8,.3,1)" });
    };
    dlg.addEventListener("touchstart", e => {
      if (e.touches.length > 1) return letGo(e, true);
      p = phone.matches && dlg.scrollTop <= 0 && !dlg.matches(".out, .zoomed") && !String(getSelection()) ? { x: e.touches[0].clientX, y: e.touches[0].clientY, dy: 0, on: false, seen: [] } : null;
    }, { passive: true });
    dlg.addEventListener("touchmove", e => {
      if (s?.on && e.cancelable) e.preventDefault();
      if (!p || s?.on) return;
      const { clientX: x, clientY: y } = e.touches[0], dy = y - p.y;
      if (!p.on) {
        if (!e.cancelable || dy < 0 || Math.abs(x - p.x) > Math.max(dy, 4)) { p = null; return; }
        if (dy <= 0) return;
        e.preventDefault(); if (dy < 6) return;
        p.on = true; p.y = y; s = null; dlg.classList.add("pulled"); return;
      }
      e.preventDefault();
      p.dy = Math.max(0, dy); p.seen = [...p.seen.filter(o => e.timeStamp - o.t < 100), { y, t: e.timeStamp }];
      const H = innerHeight, moved = H * .75 * p.dy / (H + .75 * p.dy);  // the further you pull, the more it holds back
      dlg.style.transform = `translateY(${moved}px)`; dlg.style.setProperty("--shade", 1 - moved / H * 1.5);
    }, { passive: false });
    dlg.addEventListener("touchend", e => letGo(e)); dlg.addEventListener("touchcancel", e => letGo(e, true));

    const EDGE = 28, SLOP = 10;  // EDGE: Safari's own back and forward swipes start here
    let s = null;
    const beside = (el, side, top) => { const d = document.createElement("div"); d.className = "beside"; d.inert = true; d.style.cssText = `--side:${side};top:${top}px`; d.append(el); $(".track", dlg).append(d); };
    const tidy = () => $$(".beside", dlg).forEach(d => d.remove());
    const glide = from => {
      const t = $(".track", dlg); t.style.transform = "";
      if (calm.matches) return tidy();
      t.animate([{ transform: `translateX(${from}px)` }, { transform: "none" }], { duration: 240, easing: "cubic-bezier(.2,.8,.3,1)" }).onfinish = tidy;
    };
    const end = (e, cancelled) => {
      if (!s || e.pointerId !== s.id) return;
      const { on, dx, seen } = s; s = null; if (!on) return;
      const k = dx < 0 ? 1 : -1, w = $(".sheet", dlg).offsetWidth, speed = (e.clientX - seen[0].x) / Math.max(1, e.timeStamp - seen[0].t);
      const far = Math.abs(dx) > w * .3, flick = Math.abs(dx) > 24 && -k * speed > .35, back = k * speed > .35;
      if (cancelled || back || !near[k] || !(far || flick)) return glide(dx);
      const old = $(".track > .entry", dlg), top = -dlg.scrollTop;
      turn(k, true); beside(old, -k, top); glide(dx + k * w);
    };
    dlg.addEventListener("pointerdown", e => {
      if (!e.isPrimary) return end({ pointerId: s?.id, clientX: 0, timeStamp: 0 }, true);  // a second finger means a pinch
      s = null;
      if (e.pointerType === "mouse" || !near[1] || !e.target.closest(".track") || dlg.classList.contains("zoomed") || String(getSelection())) return;
      if (e.clientX < EDGE || e.clientX > innerWidth - EDGE) return;
      s = { id: e.pointerId, x: e.clientX, y: e.clientY, dx: 0, on: false, seen: [] };
    });
    dlg.addEventListener("pointermove", e => {
      if (!s || e.pointerId !== s.id) return;
      const dx = e.clientX - s.x, dy = e.clientY - s.y;
      if (!s.on) {
        if (Math.hypot(dx, dy) < SLOP) return;
        if (Math.abs(dx) < Math.abs(dy) * 1.2) { s = null; return; }
        s.on = true; s.x = e.clientX;
        const t = $(".track", dlg); t.getAnimations().forEach(a => a.cancel()); tidy(); t.setPointerCapture(e.pointerId);
        [-1, 1].forEach(k => { if (!near[k]) return; const d = document.createElement("div"); d.innerHTML = entry(near[k]); beside(d.firstChild, k, dlg.scrollTop); }); fill(t);
      }
      s.dx = e.clientX - s.x; s.seen = [...s.seen.filter(p => e.timeStamp - p.t < 100), { x: e.clientX, t: e.timeStamp }];
      $(".track", dlg).style.transform = `translateX(${s.dx}px)`;
    });
    dlg.addEventListener("pointerup", e => end(e)); dlg.addEventListener("pointercancel", e => end(e, true));
    /* Zoomed in, a sideways drag moves around the page. */
    window.visualViewport?.addEventListener("resize", () => dlg.classList.toggle("zoomed", visualViewport.scale > 1.05));
  };

  /* ---------- side panels you can drag wider or narrower (first.js sets their widths) ---------- */
  const resizing = () => {
    const save = () => { try { localStorage.setItem("se-panels", JSON.stringify(want)); } catch { } };
    $$(".grip").forEach(g => {
      const k = g.dataset.panel, { min, max, start, dir } = PANELS[k]; let s = null, f = 0;
      const step = () => { f = 0; if (!s || (s.x === s.from && !s.moved)) return; s.moved = true; want[k] = within(k, s.width + dir * (s.x - s.from)); fit(); s.hold(); around(s.hold); };
      const stop = () => { if (!s) return; cancelAnimationFrame(f); step(); if (s.moved) save(); s = null; g.classList.remove("on"); body.classList.remove("resizing"); spy(); again(); };
      const set = w => { const hold = anchor(); want[k] = within(k, w); fit(); hold(); around(hold); save(); spy(); again(); };
      g.addEventListener("pointerdown", e => {
        if (e.button || !e.isPrimary) return;
        g.setPointerCapture(e.pointerId); s = { from: e.clientX, x: e.clientX, width: now[k], hold: anchor() };
        g.classList.add("on"); body.classList.add("resizing");
      });
      g.addEventListener("pointermove", e => { if (s) { s.x = e.clientX; f ||= requestAnimationFrame(step); } });
      g.addEventListener("lostpointercapture", stop);
      g.addEventListener("dblclick", () => set(start));
      g.addEventListener("keydown", e => {
        const w = { ArrowLeft: now[k] - dir * 20, ArrowRight: now[k] + dir * 20, Home: min, End: max }[e.key];
        if (w == null || e.metaKey || e.ctrlKey || e.altKey) return;
        e.preventDefault(); set(w);
      });
    });
    /* After the last step the topics that sleep get their height for the new width. */
    let t; const again = () => { clearTimeout(t); t = setTimeout(() => { if (groups.every(g => !asleep(g) || g.stamp === stamp())) return; steady(regroup); settle(); }, 200); };
    addEventListener("resize", () => { fit(); again(); });
  };

  /* This page and not the browser decides where the list is after Back and Forward: it slides to the word, or is already there underneath it (reveal).
     The browser gets the job back when you leave the page, so a reload still opens where you were. A phone can throw away a hidden page
     without another word, so hidden counts as left. */
  const restoring = () => { history.scrollRestoration = document.hidden ? "auto" : "manual"; };

  /* ---------- search phrases ----------
     Only search needs them, so they load last, or at once when you go to the search box or open the link of a search. Results already on screen are looked up again,
     unless you have moved on to them. */
  let phrases = null;
  const loadPhrases = () => phrases ||= fetch(ROOT + "phrases.json").then(r => { if (!r.ok) throw Error(r.status); return r.json(); }).then(p => new Promise(done => hear(words, p, done, body.classList.contains("waiting")))).then(() => {
    if (q && !dlg.open && !list.contains(document.activeElement) && !body.classList.contains("waiting")) {
      const was = shown; if (search(words, guess(words, q) || q).map(w => w.id).join() === was.map(w => w.id).join()) return;
      draw(); if (!target() && current === was[0] && shown[0]) { show(current = shown[0]); mark(); }  // the panel beside the list keeps showing the top result
    }
  }).catch(() => { phrases = null; });  // without them, search works as it did before

  /* ---------- controls ---------- */
  const go = to => { if (to !== location.href) history.pushState(to.startsWith(BASE + "#") || to === BASE ? null : step(), "", to); route(); };
  /* ---------- two modes on a desktop, as in Vim ----------
     Search mode: the cursor is in the search box, and you type. Card mode: a card has the focus, and the arrow keys move from card to
     card and open each one beside the list. Down or Enter goes from the search box to the cards; Up from the first row, / or Esc goes back.
     Esc takes one step at a time: from a card to the search, then it clears the search, then it leaves the box, for the open card if that is in sight.
     H, J, K and L work like the arrows, but only while a card has the focus, so they never get in the way elsewhere (WCAG 2.1.4).
     Tab is left alone, so every button and link can still be reached. R is still Surprise me. */
  const cards = i => {
    halt();
    /* The whole card in sight, and the heading above it when it is in the first row. */
    const r = i.getBoundingClientRect(), s = i.closest("section").getBoundingClientRect().top, top = r.top - s < 90 ? s : r.top - 12, low = innerHeight - 12;
    if (top < under()) scrollBy(0, top - under()); else if (r.bottom > low) scrollBy(0, r.bottom - low);
    i.focus({ preventScroll: true });
  };
  /* Going through cards is one step, so Back returns to where you were before the first one. A key held down opens only the card it stops on. */
  let resting;
  const pickCard = (i, held) => {
    keyed = true; cards(i); clearTimeout(resting);
    const show = () => { const to = url(i.dataset.id); if (to === location.href) return; if (byId[target()]) { history.replaceState(history.state, "", to); route(); } else go(to); };
    if (held) resting = setTimeout(show, 120); else show();
  };
  let keyed = false;  // the list scrolls under a mouse that lies still: that is not pointing
  let aim = null;  // the column you started in, kept while you go up and down past shorter rows
  const beside = (i, key) => {
    const at = items.indexOf(i), r = boxOf(i), flows = view === "words", g = groups.indexOf(i.parentNode);
    if (key === "ArrowLeft" || key === "ArrowRight") {
      aim = null; const d = key === "ArrowLeft" ? -1 : 1;
      if (!flows) return items[at + d];
      /* The words view runs down one column and on in the next. */
      const to = $$(".it", i.closest("section")).map(e => [e, boxOf(e)]).filter(([, b]) => (b.left - r.left) * d > 9);
      const x = Math.min(...to.map(([, b]) => Math.abs(b.left - r.left)));
      return to.filter(([, b]) => Math.abs(b.left - r.left) < x + 9).sort((a, b) => Math.abs(a[1].top - r.top) - Math.abs(b[1].top - r.top))[0]?.[0];
    }
    const down = key === "ArrowDown", far = b => down ? b.top - r.bottom : r.top - b.bottom; aim ??= r.left;
    let to = groups.slice(Math.max(0, g - 1), g + 2).flatMap(g => [...g.children]).map(e => [e, boxOf(e)]).filter(([, b]) => far(b) > -2);
    if (flows) { const same = to.filter(([e, b]) => Math.abs(b.left - r.left) < 9 && e.parentNode === i.parentNode); if (same.length) to = same; }
    const first = Math.min(...to.map(([, b]) => far(b)));
    return to.filter(([, b]) => far(b) < first + 12).sort((a, b) => Math.abs(a[1].left - aim) - Math.abs(b[1].left - aim))[0]?.[0];
  };
  const toSearch = () => { aim = null; box.focus({ preventScroll: true }); box.setSelectionRange(box.value.length, box.value.length); };
  const VIM = { h: "ArrowLeft", j: "ArrowDown", k: "ArrowUp", l: "ArrowRight" };
  const cardKeys = () => {
    list.addEventListener("keydown", e => {
      const i = e.target.closest(".it"); if (!i || !wide.matches || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if (e.key === "Escape") { e.preventDefault(); return q ? toSearch() : i.blur(); }
      const key = VIM[e.key.toLowerCase()] || e.key; if (!/^Arrow/.test(key)) return;
      e.preventDefault(); finish();
      const to = beside(i, key); if (to) pickCard(to, e.repeat); else if (key === "ArrowUp" && !e.repeat) toSearch();
    });
    list.addEventListener("focusin", e => { if (!keyed) aim = null; });
    addEventListener("pointermove", e => { if (e.movementX || e.movementY) keyed = false; }, { passive: true });
    addEventListener("pointerdown", () => { keyed = false; aim = null; }, { passive: true });
  };

  const listen = () => {
    cardKeys(); box.addEventListener("focus", loadPhrases);
    /* Android's Back puts the keyboard away but leaves the cursor in the box. Then the cursor goes too, and the bar at the bottom comes back (library.css). */
    let keyboard = false; window.visualViewport?.addEventListener("resize", () => {
      const had = keyboard; keyboard = innerHeight - visualViewport.height * visualViewport.scale > 150;
      if (had && !keyboard && matchMedia("(pointer:coarse)").matches) box.blur();
    });
    /* Links to words and topics stay on this page. With a key held down they open a new tab, as anywhere. */
    document.addEventListener("click", e => {
      const a = e.target.closest("a[href]"); if (!a || e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      if (a.href.startsWith(BASE)) { e.preventDefault(); go(a.href); if (wide.matches && a.matches(".it")) a.focus({ preventScroll: true }); }  // Safari does not focus a link you click
    });
    document.addEventListener("click", async e => {
      const b = e.target.closest("button"); if (!b) return;
      if (b.dataset.viewTo && b.dataset.viewTo !== view) { setView(b.dataset.viewTo); ripple(); }
      if (b.dataset.sort && b.dataset.sort !== sort) { sort = b.dataset.sort; q = box.value = ""; unask(); draw(); jump($("section", list).dataset.k); ripple(); }
      if (b.dataset.k) jump(b.dataset.k, true);
      if (b.id === "l-top") { slideTo(() => -scrollY); const h = $("h1"); h.tabIndex = -1; h.focus({ preventScroll: true }); }
      if ("lucky" in b.dataset) lucky();
      if (b.dataset.copy) {
        const t = plain(byId[b.dataset.copy].prompt).replace(/^["“]|["”]$/g, "");
        try { await navigator.clipboard.writeText(t); b.textContent = "Copied"; } catch { b.textContent = "Select the text to copy it"; }
        setTimeout(() => { b.textContent = "Copy"; }, 1600);
      }
    });
    $("#l-jump").addEventListener("change", e => jump(e.target.value));
    let t; const find = () => {
      clearTimeout(t); halt();
      const text = box.value.trim(); if (text && text !== q) ask(`${BASE}?${new URLSearchParams({ q: text })}`);
      if (!look()) return;
      if (!q) { if (history.state?.live) history.back(); else unask(); return; }
      /* Beside the list, the only result, or the word you typed in full, opens by itself. Over the list it would get in the way of typing. */
      const w = wide.matches && (shown.find(w => same(w.term) === same(meant || q)) || shown.length === 1 && shown[0]);
      if (w) ask(url(w.id));
      route();
    };
    box.addEventListener("input", () => { clearTimeout(t); t = setTimeout(find, 160); });
    /* The X in the box: everything goes, the list is back where it was, and the cursor stays for the next word. */
    $(".wipe").addEventListener("click", () => { box.value = ""; box.focus({ preventScroll: true }); find(); });
    /* Enter, or Go on a phone's keyboard, opens the top result. Leaving the box puts that keyboard away, and keeps it away when the word is closed. */
    box.addEventListener("keydown", e => {
      if (e.isComposing) return;
      if (e.key === "Escape") {
        e.preventDefault(); if (box.value) return $(".wipe").click();
        const i = wide.matches && items.find(i => i.dataset.id === current?.id), r = i && i.getBoundingClientRect();
        box.blur(); if (r && r.top >= under() && r.bottom <= innerHeight) i.focus({ preventScroll: true });
        return;
      }
      if (e.key === "ArrowDown" && wide.matches && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        e.preventDefault(); find(); finish();
        const open = !q && items.find(i => i.dataset.id === current?.id), r = open && open.getBoundingClientRect();
        const to = r && r.top >= under() && r.bottom <= innerHeight ? open : q ? items[0] : firstCard(r => r.top >= under());
        if (to) pickCard(to); return;
      }
      if (e.key !== "Enter") return;
      find(); if (!q) return;
      if (wide.matches) { if (items[0]) { go(url(items[0].dataset.id)); cards(items[0]); } return; }
      if (matchMedia("(pointer:coarse)").matches) box.blur();
      if (shown[0]) go(url(shown[0].id));
    });
    ["pointerdown", "keydown"].forEach(n => addEventListener(n, e => { byKey = n === "keydown" && e.target !== box; }, { passive: true, capture: true }));  // typing a search is not closing with a key
    ["wheel", "touchstart", "pointerdown", "keydown"].forEach(n => addEventListener(n, halt, { passive: true, capture: true }));
    ["wheel", "touchstart", "pointerdown"].forEach(n => side.addEventListener(n, land, { passive: true }));  // touch the index and the mark is there at once
    /* With only words on screen, resting on one plays its picture beside the list. Passing over words on the way to another shows none of them, and a press or a key calls off the wait. */
    let h; const calledOff = () => { clearTimeout(h); h = 0; };
    list.addEventListener("pointerover", e => { calledOff(); const i = !keyed && e.pointerType === "mouse" && view === "words" && e.target.closest(".it"); 
      /* After a busy moment the time can be up before the browser has said that the pointer moved on. So it gets one more frame to say so. */
      if (i) h = setTimeout(() => { const mine = h; requestAnimationFrame(() => { if (h === mine) h = setTimeout(() => show(byId[i.dataset.id])); }); }, 300); });
    ["pointerdown", "keydown"].forEach(n => addEventListener(n, calledOff, { passive: true, capture: true }));
    list.addEventListener("pointerleave", () => { calledOff(); if (view === "words") show(current); });
    dlg.addEventListener("animationend", e => { if (e.target === dlg && !e.pseudoElement) left(); });
    dlg.addEventListener("cancel", e => { e.preventDefault(); leave(); });
    dlg.addEventListener("click", e => {
      if (e.target.closest("[data-x]")) return leave();
      const a = e.target.closest("[data-turn]"); if (a && !e.metaKey && !e.ctrlKey && !e.shiftKey) { e.preventDefault(); turn(+a.dataset.turn); }
    });
    closeBeside(dlg, leave);
    dlg.addEventListener("keydown", e => { const k = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (k) turn(k); });
    swiping(); resizing();
    addEventListener("keydown", e => { if (e.key === "/" && !dlg.open && !/INPUT|SELECT|TEXTAREA/.test(e.target.tagName)) { e.preventDefault(); box.focus(); } });
    addEventListener("keydown", e => { if (e.key.toLowerCase() === "r" && !$("#l-about").open && !e.repeat && !e.metaKey && !e.ctrlKey && !e.altKey && !/INPUT|SELECT|TEXTAREA/.test(e.target.tagName)) { e.preventDefault(); keyed = true; lucky(); if (wide.matches) items.find(i => i.dataset.id === current.id)?.focus({ preventScroll: true }); } });
    let f; addEventListener("scroll", () => { moved = performance.now(); f ||= requestAnimationFrame(() => { f = 0; spy(); body.classList.toggle("far", scrollY > innerHeight * 2); }); }, { passive: true });
    wide.addEventListener("change", () => { close(); show(current); mark(); });
    addEventListener("pagehide", () => { history.scrollRestoration = "auto"; }); addEventListener("pageshow", e => { if (e.persisted) restoring(); }); document.addEventListener("visibilitychange", restoring);
    ["popstate", "hashchange"].forEach(n => addEventListener(n, () => { if (location.href !== routed) route(false, n === "popstate"); }));  // typing an address with # sends both
  };

  /* The switch in About that saves the library on this device. offline.js does the work, and when that did not arrive there is no switch. */
  const offlineSwitch = () => {
    const b = $("#l-offline"), at = b?.parentNode; if (!b) return;
    if (typeof offline === "undefined") { at.hidden = true; return; }
    if (!offline.can || offline.always) return;
    let run = 0, busy = false, gone = false, again;  // only the last press counts
    const say = (now, on) => { at.dataset.now = now; b.checked = on; };
    /* What is true now? Another tab, the installed app, or the browser can change it. */
    const look = async opened => {
      const me = run; if (busy) return;
      const saved = await offline.isSaved().catch(() => false), on = offline.isOn(), was = at.dataset.now; if (busy || me !== run) return;
      if (on) say(saved ? "on" : !offline.looked || offline.saving ? "busy" : "wait", true);
      else if (saved && !gone) say(offline.looked ? "kept" : was === "kept" ? was : "off", false);
      else say(was === "failed" && !opened ? was : "off", false);
      clearTimeout(again); if (on !== saved && $("#l-about").open) again = setTimeout(look, 1000);  // it can still change
    };
    const press = () => {
      const me = ++run, on = b.checked, done = (now, on) => { if (me === run) { busy = false; say(now, on); } };
      busy = true; gone = !on; say(on ? "busy" : "off", on);
      if (on) offline.turnOn().then(all => done(all ? "on" : "off", all), () => done("failed", false));
      else offline.turnOff().then(all => { if (me === run) gone = all; done(all ? "off" : "kept", false); }, () => done("off", false));
    };
    b.addEventListener("change", press);
    $$(".info, .who").forEach(o => o.addEventListener("click", () => look(true)));
    ["storage", "focus", "pageshow"].forEach(n => addEventListener(n, () => look()));
    if (b.checked !== (at.dataset.now === "on")) press(); else look();  // you were faster
  };
  offlineSwitch();

  /* The words can be here before the fonts. Then the page is not on screen yet (hold in partials.html), and sizes are not final. So first let the page appear. */
  const seen = () => new Promise(done => {
    const root = document.documentElement, held = () => root.classList.contains("hold"); if (!held()) return done();
    new MutationObserver((_, o) => { if (!held()) { o.disconnect(); setTimeout(done, 20); } }).observe(root, { attributeFilter: ["class"] });
  });
  /* The results of a search in the address show once, so they wait for the phrases too. */
  const early = asked() && fetch(ROOT + "phrases.json").catch(() => { });
  fetch(ROOT + "words.json").then(r => { if (!r.ok) throw Error(r.status); return r.json(); }).then(async d => {
    ({ words, topics } = d);
    words.forEach(w => { byId[w.id] = w; }); topics.forEach(t => { topicBy[t.slug] = t; });
    if (early) { await early; await loadPhrases(); }
    await seen();
    first.place(); const typed = box.value.trim(); q = box.value = asked(); if (!q) unask();
    start(() => buildIndex(words, () => setTimeout(() => { body.classList.remove("settling"); restoring(); if (dlg.open) reveal(current); loadPhrases().then(() => typeof offline === "undefined" || idle(offline.keep));  /* last of all, and only for somebody who turned it on (offline.js) */ }, 300))); current = byId[target()] || q && shown[0] || inTopic(topics[0].slug)[0]; show(current); mark(); listen(); route();
    if (typed !== q) { box.value = typed; box.dispatchEvent(new Event("input")); }  // you were faster
    first.ready();
  }).catch(e => { console.error(e); arrived(); body.classList.remove("settling"); list.removeAttribute("aria-busy"); list.innerHTML = `<p class="none">The words did not load. Check your connection and reload the page.</p>`; });
}
