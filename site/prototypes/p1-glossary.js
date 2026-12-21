/* 1. Glossary: a reference you look things up in. Topics, list and entry side by side. Self-test: cover the words. */
{
  let root, covered = false, topic = "", q = "", listY = 0, inEntry = false;
  const wide = () => matchMedia("(min-width:1080px)").matches;
  const rows = () => {
    const list = q ? SE.search(q) : topic ? inTopic(topic) : [...SE.words].sort((a, b) => a.term.localeCompare(b.term, "en", { sensitivity: "base" }));
    let last = "";
    $("#g-title").textContent = q ? "Search results" : topic ? SE.topicBy[topic].name : "All words, A to Z";
    $("#g-n").textContent = list.length === 1 ? "1 word" : list.length.toLocaleString("en") + " words";
    $("#g-letters").hidden = !!(q || topic);
    $("#g-list").innerHTML = list.map(w => {
      const L = /[a-z]/i.test(w.term[0]) ? w.term[0].toUpperCase() : "#", head = !q && !topic && L !== last ? `<h2 id="g-${L === "#" ? "num" : L}">${last = L}</h2>` : "";
      return `${head}<a class="row" href="${SE.link(w.id)}" data-id="${w.id}"><b>${esc(w.term)}</b><span>${w.def}</span></a>`;
    }).join("") || `<p class="none">No word matches that. Try a plainer description, such as “slow” or “retry”.</p>`;
    mark();
  };
  const mark = () => { const id = SE.route().sub; $$(".row", root).forEach(r => r.toggleAttribute("aria-current", r.dataset.id === id)); $$(".g-side a", root).forEach(a => a.toggleAttribute("aria-current", !q && a.dataset.c === topic)); $("#g-topic").value = topic; };
  const show = w => { $("#g-entry").innerHTML = `<a class="back" href="${SE.link(topic && "topic-" + topic)}">← Back to the list</a>` + SE.entry(w); SE.fill($("#g-entry")); $("#g-entry").scrollTop = 0; };
  SE.protos.push({
    key: "glossary", name: "Glossary", pitch: "Look a word up fast.",
    how: "Topics, a dense list and the full entry sit side by side, like good documentation.", test: "Cover the words and recall them from the definitions.",
    best: "Best for people who already know roughly what they need.", cost: "Plain at first sight. The pictures wait behind a click.",
    mount(el) {
      root = el; covered = false; topic = ""; q = ""; inEntry = false;
      el.innerHTML = `<header>${SE.logo()}<label class="find"><span class="sr">Search words</span><input id="g-q" type="search" placeholder="Search ${SE.words.length.toLocaleString("en")} words" autocomplete="off"></label><a class="deck" href="${SE.DECK}">Anki deck</a></header>
      <div class="cols"><nav class="g-side" aria-label="Topics"><a href="#glossary" data-c="">All words, A to Z</a>${SE.GROUPS.map(([g, cs]) => `<h2>${g}</h2>` + cs.map(c => `<a href="#glossary--topic-${c}" data-c="${c}">${esc(SE.topicBy[c].name)}</a>`).join("")).join("")}</nav>
      <main><div class="g-head"><label class="pick"><span class="sr">Topic</span><select id="g-topic"><option value="">All words, A to Z</option>${SE.GROUPS.map(([g, cs]) => `<optgroup label="${g}">${cs.map(c => `<option value="${c}">${esc(SE.topicBy[c].name)}</option>`).join("")}</optgroup>`).join("")}</select></label>
        <div><h1 id="g-title"></h1><p id="g-n" aria-live="polite"></p></div><button type="button" class="cover" id="g-cover" aria-pressed="false">Cover the words</button></div>
        <p class="tip" id="g-tip" hidden>Read the definition, say the word, then tap the bar to check.</p>
        <div class="letters scroll" id="g-letters">${[..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].filter(l => SE.words.some(w => w.term[0].toUpperCase() === l)).map(l => `<button type="button" data-l="${l}">${l}</button>`).join("")}</div>
        <div id="g-list"></div>${SE.foot()}</main>
      <aside id="g-entry" aria-label="Word"></aside></div>`;
      $("#g-q").addEventListener("input", e => { q = e.target.value.trim(); if (inEntry && !wide()) SE.go(topic && "topic-" + topic); rows(); });
      $("#g-topic").addEventListener("change", e => SE.go(e.target.value && "topic-" + e.target.value));
      $("#g-letters").addEventListener("click", e => { const l = e.target.dataset.l; if (l) $("#g-" + l).scrollIntoView({ behavior: calm() ? "auto" : "smooth" }); });
      $("#g-cover").addEventListener("click", e => { covered = !covered; e.target.setAttribute("aria-pressed", covered); e.target.textContent = covered ? "Show the words" : "Cover the words"; el.classList.toggle("covered", covered); $("#g-tip").hidden = !covered; $$(".row.seen", el).forEach(r => r.classList.remove("seen")); });
      $("#g-list").addEventListener("click", e => { const r = e.target.closest(".row"); if (r && covered && !r.classList.contains("seen")) { e.preventDefault(); r.classList.add("seen"); } });
      el.classList.remove("covered"); rows();
    },
    open(sub) {
      const w = SE.byId[sub];
      if (w) { if (!inEntry) listY = scrollY; inEntry = true; root.classList.add("reading"); show(w); mark(); if (!wide()) scrollTo(0, 0); return; }
      const t = sub.startsWith("topic-") ? sub.slice(6) : "", same = t === topic && !q, was = inEntry;
      inEntry = false; root.classList.remove("reading");
      if (!same) { topic = t; if (t) { q = ""; $("#g-q").value = ""; } rows(); }
      if (wide()) { if (!same || !$("#g-entry").innerHTML) show(topic ? inTopic(topic)[0] : SE.byId.debounce); } 
      mark(); scrollTo(0, same && was ? listY : 0);
    }
  });
}
