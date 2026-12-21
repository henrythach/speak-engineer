/* 3. Picture wall: browse by eye. Every illustration moving, one long wall. Self-test: pick the right picture. */
{
  let root, dlg, io, quiz = null, results = null;
  const order = () => SE.GROUPS.flatMap(g => g[1]);
  const tile = w => `<a class="tile" href="${SE.link(w.id)}">${SE.art(w)}<b>${esc(w.term)}</b></a>`;
  const wall = () => {
    results = null; io?.disconnect();
    $("#w-wall").innerHTML = order().map(c => `<section id="w-${c}" data-c="${c}"><h2>${esc(SE.topicBy[c].name)}</h2><div class="tiles">${inTopic(c).map(tile).join("")}</div></section>`).join("");
    /* Only pictures near the screen exist, so a phone never animates a thousand at once. */
    io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) SE.fill(e.target); else $$("[data-art]", e.target).forEach(a => a.replaceChildren()); }), { rootMargin: "500px" });
    $$(".tile", $("#w-wall")).forEach(s => io.observe(s));
  };
  const now = () => { if (results) return; const s = $$("#w-wall section").filter(s => s.getBoundingClientRect().top < 200).pop(); $$(".w-topics a", root).forEach(a => { const on = s ? a.dataset.c === s.dataset.c : a.dataset.c === order()[0]; if (on !== a.hasAttribute("aria-current")) { a.toggleAttribute("aria-current", on); if (on) a.parentNode.scrollTo({ left: a.offsetLeft - 80, behavior: "auto" }); } }); };
  const next = () => {
    const w = shuffle(SE.words)[0]; quiz.w = w; quiz.done = false; const o = SE.options(w);
    $("#w-quiz").innerHTML = `<div class="bar"><span>${quiz.n ? `${quiz.ok} of ${quiz.n} right` : "Nothing is saved"}</span><button type="button" data-x aria-label="Close">×</button></div><h2>Which one shows <em>${esc(w.term)}</em>?</h2><div class="four">${o.map(x => `<button type="button" data-id="${x.id}" aria-label="Picture">${SE.art(x)}<span></span></button>`).join("")}</div><p class="res" aria-live="polite"></p>`;
    SE.fill($("#w-quiz"));
  };
  const scroll = () => requestAnimationFrame(now);
  SE.protos.push({
    key: "wall", name: "Picture wall", pitch: "Browse by eye.",
    how: "All the illustrations on one moving wall. Words sit small underneath, and a tap opens the full entry.", test: "See a word, tap the picture that shows it.",
    best: "Best for discovery, and for showing off what makes this library different.", cost: "Slow for looking something up. It leans hard on every picture being good.",
    mount(el) {
      root = el;
      el.innerHTML = `<header>${SE.logo()}<label class="find"><span class="sr">Search words</span><input id="w-q" type="search" placeholder="Search" autocomplete="off"></label><button type="button" class="btn" id="w-test">Test yourself</button></header>
        <div class="intro"><h1>${SE.words.length.toLocaleString("en")} engineering ideas, drawn.</h1><p>Find one that looks like your problem. Tap it for the word.</p></div>
        <nav class="w-topics scroll" aria-label="Topics">${order().map(c => `<a href="#wall--topic-${c}" data-c="${c}">${esc(SE.topicBy[c].name)}</a>`).join("")}</nav>
        <main id="w-wall"></main>${SE.foot()}<dialog id="w-quiz" class="over" aria-label="Picture quiz"></dialog>`;
      dlg = SE.dialog(el, () => SE.go(""), w => results?.includes(w) ? results : inTopic(w.c));
      wall(); now(); addEventListener("scroll", scroll, { passive: true });
      let t; $("#w-q").addEventListener("input", e => { clearTimeout(t); t = setTimeout(() => {
        const q = e.target.value.trim(); if (!q) return wall();
        io.disconnect(); results = SE.search(q, 40); $("#w-wall").innerHTML = `<section><h2>${results.length ? "Pictures for “" + esc(q) + "”" : "No picture matches that yet"}</h2><div class="tiles">${results.map(tile).join("")}</div></section>`; SE.fill($("#w-wall"));
        if (scrollY > $(".w-topics", el).offsetTop) scrollTo(0, 0);
      }, 200); });
      const d = $("#w-quiz");
      $("#w-test").addEventListener("click", () => { quiz = { ok: 0, n: 0 }; next(); d.showModal(); });
      d.addEventListener("click", e => {
        if (e.target === d || e.target.closest("[data-x]")) return d.close();
        if (e.target.closest("[data-next]")) return next();
        const b = e.target.closest("[data-id]"); if (!b || quiz.done) return;
        quiz.done = true; quiz.n++; const ok = b.dataset.id === quiz.w.id; if (ok) quiz.ok++;
        $$("[data-id]", d).forEach(x => { x.classList.add(x.dataset.id === quiz.w.id ? "yes" : x === b ? "no" : "dim"); $("span", x).textContent = SE.byId[x.dataset.id].term; });
        $(".res", d).innerHTML = `<span><b>${ok ? "That's it." : "Not quite."}</b> ${quiz.w.def}</span><button type="button" class="btn" data-next>Next</button>`; $("[data-next]", d).focus(); 
      });
      d.addEventListener("close", () => d.replaceChildren());
    },
    unmount() { io?.disconnect(); removeEventListener("scroll", scroll); },
    open(sub) {
      if (SE.byId[sub]) return dlg.show(SE.byId[sub]);
      dlg.hide();
      if (sub.startsWith("topic-")) { if (results) { $("#w-q").value = ""; wall(); } $("#w-" + sub.slice(6))?.scrollIntoView(); }
    }
  });
}
