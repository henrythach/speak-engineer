/* 2. Describe it: a reverse dictionary. You type what you mean, it answers with the word. Self-test: type the word yourself. */
{
  const TRY = ["the page jumps when an image loads", "two people save at the same time and one loses their work", "the agent made up a function that does not exist", "retry but wait longer each time", "arguing about tiny details in a meeting"];
  const MOMENTS = [["Prompting an agent", "steering-the-work"], ["Reviewing code", "version-control-review"], ["Something is down", "resilience-failure-handling"], ["It feels slow", "perceived-performance"], ["Planning the work", "product-requirements"], ["This code is a mess", "code-smells"], ["The screen looks off", "visual-design"], ["Working with data", "databases-queries"]];
  let root, dlg, found = [], topic = MOMENTS[0][1], quiz = null, last = "";
  const answer = q => {
    found = SE.search(q, 7); last = q;
    $$(".tries button", root).forEach(b => b.setAttribute("aria-pressed", b.textContent === q));
    const [w, ...more] = found, box = $("#d-out");
    if (!q) { box.innerHTML = `<p class="none">Type a sentence above, in your own words.</p>`; return; }
    if (!w) { box.innerHTML = `<p class="none">Nothing matches yet. Try describing what goes wrong, or what you want to happen.</p>`; return; }
    box.innerHTML = `<section class="best"><div><p class="lead">The word is probably</p><h2><a href="${SE.link(w.id)}">${esc(w.term)}</a></h2><p class="def">${w.def}</p><div class="say"><h3>Say it like</h3><p>${w.prompt}</p><button type="button" data-copy="${w.id}">Copy</button></div></div>${SE.art(w)}</section>
      ${more.length ? `<section class="more"><h3>Or did you mean</h3>${more.map(m => `<a href="${SE.link(m.id)}"><b>${esc(m.term)}</b><span>${SE.mark(m.long, q)}</span></a>`).join("")}</section>` : ""}`;
    SE.fill(box);
  };
  const moments = () => {
    $$(".moments button", root).forEach(b => b.setAttribute("aria-pressed", b.dataset.c === topic));
    $("#d-topic").value = topic;
    $("#d-swap").innerHTML = inTopic(topic).map(w => `<a href="${SE.link(w.id)}"><span>${w.long}</span><b>${esc(w.term)}</b></a>`).join("");
  };
  const norm = s => s.toLowerCase().replace(/\(.*?\)/g, "").replace(/[^a-z0-9]/g, "");
  const right = (g, w) => { g = norm(g); if (!g) return false; const all = [w.term, ...w.term.split(/\s*(?:\/|,|\(|\)| or )\s*/)].map(norm); return all.some(a => a === g || a + "s" === g || a === g + "s"); };
  const ask = () => {
    const w = quiz.list[quiz.i], box = $("#d-quiz");
    if (!w) {
      const missed = quiz.miss;
      box.innerHTML = `<h2>You named ${quiz.ok} of ${quiz.list.length}.</h2><p>${missed.length ? "Worth another look:" : "Nothing to review."}</p><p class="missed">${missed.map(wordLink).join("")}</p><button type="button" class="btn" data-again>Five more</button>`; return;
    }
    box.innerHTML = `<h2>Now you name it</h2><p class="n">${quiz.i + 1} of ${quiz.list.length}. Nothing is saved.</p><blockquote>${w.long}</blockquote>
      <form><label for="d-guess">What is the word for that?</label><div><input id="d-guess" autocomplete="off" autocapitalize="off" spellcheck="false"><button class="btn">Check</button></div></form><p class="hint" aria-live="polite"><button type="button" data-hint>Give me a hint</button><button type="button" data-skip>I don't know</button></p>`;
  };
  const start = () => { quiz = { list: shuffle(inTopic(topic)).slice(0, 5), i: 0, ok: 0, miss: [] }; ask(); };
  const reveal = ok => { const w = quiz.list[quiz.i]; ok ? quiz.ok++ : quiz.miss.push(w.id); $("form", $("#d-quiz")).remove(); $(".hint", root).innerHTML = `<span class="ans">${ok ? "Yes:" : "It is"} <b>${esc(w.term)}</b>. ${w.def}</span><button type="button" class="btn" data-next>${quiz.i + 1 < quiz.list.length ? "Next" : "See how you did"}</button>`; $("[data-next]", $("#d-quiz")).focus({ preventScroll: true }); };
  SE.protos.push({
    key: "describe", name: "Describe it", pitch: "Say what you mean, get the word.",
    how: "One big box. Type a clumsy sentence and it answers with the exact word and a line you can paste.", test: "It reads you the long way. You type the word.",
    best: "Best for people who don't know the word yet, which is why most would come.", cost: "It matches keywords, so odd phrasing can miss. Browsing comes second.",
    mount(el) {
      root = el; topic = MOMENTS[0][1];
      el.innerHTML = `<div class="ask"><header>${SE.logo()}<nav><a href="#describe--browse">Browse</a><a href="#describe--quiz">Test yourself</a><a href="${SE.DECK}">Anki deck</a></nav></header>
        <h1>Describe it. Get the word for it.</h1><label for="d-q" class="sr">Describe what you mean</label><textarea id="d-q" rows="2">${TRY[0]}</textarea>
        <div class="tries scroll" aria-label="Examples">${TRY.map(t => `<button type="button">${t}</button>`).join("")}</div></div>
        <main><div id="d-out" aria-live="polite"></div>
        <section class="swap" id="d-browse"><h2>What people say, and the word for it</h2><div class="moments scroll">${MOMENTS.map(([n, c]) => `<button type="button" data-c="${c}">${n}</button>`).join("")}</div>
        <label class="pick">Or pick any topic <select id="d-topic">${SE.topics.map(t => `<option value="${t.slug}">${esc(t.name)}</option>`).join("")}</select></label><div id="d-swap"></div></section></main>
        <section class="quiz"><div id="d-quiz"></div></section>${SE.foot()}`;
      dlg = SE.dialog(el, () => SE.go(""), w => found.includes(w) ? found : inTopic(w.c));
      let t; $("#d-q").addEventListener("input", e => { clearTimeout(t); t = setTimeout(() => answer(e.target.value.trim()), 180); });
      $("#d-q").addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); answer(e.target.value.trim()); e.target.blur(); } });
      $(".tries", el).addEventListener("click", e => { if (e.target.tagName === "BUTTON") { $("#d-q").value = e.target.textContent; answer(e.target.textContent); } });
      const pick = c => { topic = c; moments(); start(); };
      $(".moments", el).addEventListener("click", e => { if (e.target.dataset.c) pick(e.target.dataset.c); });
      $("#d-topic").addEventListener("change", e => pick(e.target.value));
      $("#d-quiz").addEventListener("submit", e => { e.preventDefault(); const g = $("#d-guess").value; if (right(g, quiz.list[quiz.i])) reveal(true); else if (g.trim()) { $("#d-guess").select(); $("form label", root).textContent = "Not that one. Try again, or take a hint."; } });
      $("#d-quiz").addEventListener("click", e => {
        const d = e.target.dataset, w = quiz.list[quiz.i];
        if ("hint" in d) e.target.outerHTML = `<span>${w.term.replace(/\s*\(.*/, "").split(" ").map(p => p[0] + " _".repeat(Math.min(p.length - 1, 14))).join("&nbsp;&nbsp; ")}</span>`;
        if ("skip" in d) reveal(false); if ("next" in d) { quiz.i++; ask(); $("#d-guess")?.focus({ preventScroll: true }); } if ("again" in d) start();
      });
      answer(TRY[0]); moments(); start();
    },
    open(sub) {
      if (SE.byId[sub]) return dlg.show(SE.byId[sub]);
      dlg.hide();
      if (sub.startsWith("topic-")) { topic = sub.slice(6); moments(); start(); }
      if (sub === "quiz") $(".quiz", root).scrollIntoView(); else if (sub) $("#d-browse").scrollIntoView();
    }
  });
}
