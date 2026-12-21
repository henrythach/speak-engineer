/* 4. Bookshelf: the library, literally. Each topic is a book you take off the shelf. Self-test: a ten-question quiz per book. */
{
  let root, quiz = null, homeY = 0, home = true;
  const hash = s => [...s].reduce((a, c) => (a * 31 + c.charCodeAt()) >>> 0, 7);
  const look = c => { const g = SE.GROUPS.findIndex(x => x[1].includes(c)); return [0, 1, 4, 3, 2, 6, 5][(SE.GROUPS[g][1].indexOf(c) + g * 3) % 7]; };
  const book = c => { const t = SE.topicBy[c], h = hash(c); return `<a class="spine k${look(c)}" href="#shelf--topic-${c}" style="--top:${18 + (h >>> 4) % 60}px;--w:${46 + (t.n - 26) * 1.6}px"><b>${esc(t.name)}</b><small>${t.n}</small></a>`; };
  const shelves = () => {
    $("#s-view").innerHTML = `<div class="hall"><h1>Take a word off the shelf.</h1><label class="find"><span class="sr">Search words</span><input id="s-q" type="search" placeholder="Search all ${SE.words.length.toLocaleString("en")} words" autocomplete="off"></label><div id="s-hits" aria-live="polite"></div></div>
      <div class="case">${SE.GROUPS.map(([g, cs]) => `<section><div class="books">${cs.map(book).join("")}</div><h2>${g}</h2></section>`).join("")}</div>`;
    $("#s-q").addEventListener("input", e => { $("#s-hits").innerHTML = SE.search(e.target.value, 6).map(w => `<a href="${SE.link(w.id)}"><i class="k${look(w.c)}"></i><b>${esc(w.term)}</b><span>${esc(SE.topicBy[w.c].name)}</span></a>`).join(""); });
  };
  const page = (c, w, body) => {
    const list = inTopic(c), i = w ? list.indexOf(w) : -1;
    const turn = (k, txt, cls) => { const x = i + k; return x < -1 || x >= list.length ? `<span class="${cls}"></span>` : `<a class="${cls}" href="${x === -1 ? "#shelf--topic-" + c : SE.link(list[x].id)}">${txt}</a>`; };
    $("#s-view").innerHTML = `<div class="open k${look(c)}"><div class="cover"><a class="back" href="#shelf">← Back to the shelf</a><b>${esc(SE.topicBy[c].name)}</b><a class="test" href="#shelf--quiz-${c}">Quiz this book</a></div>
      <div class="spread"><nav class="contents" aria-label="Contents"><h2>Contents</h2><ol>${list.map(x => `<li><a href="${SE.link(x.id)}" ${x === w ? "aria-current" : ""}>${esc(x.term)}</a></li>`).join("")}</ol></nav><div class="leaf">${body}${body ? `<div class="turn">${turn(-1, "← Previous page", "p")}<span>${i + 1} of ${list.length}</span>${turn(1, "Next page →", "n")}</div>` : ""}</div></div></div>`;
    SE.fill($("#s-view"));
  };
  const ask = () => {
    const { list, i, c } = quiz, w = list[i], leaf = $(".leaf", root);
    if (!w) {
      leaf.innerHTML = `<div class="score"><h1>${quiz.ok} of ${list.length}</h1><p>${quiz.miss.length ? "Pages to read again:" : "Every one. Try another book."}</p><p class="missed">${quiz.miss.map(wordLink).join("")}</p><button type="button" class="btn" data-again>Quiz me again</button><a class="btn quiet" href="#shelf">Pick another book</a></div>`; return;
    }
    leaf.innerHTML = `<div class="q"><p class="n">Question ${i + 1} of ${list.length}. Nothing is saved.</p>${SE.art(w)}<p class="scen">${w.scen}</p><h2>What is the word?</h2><div class="opts">${SE.options(w).map(o => `<button type="button" data-id="${o.id}">${esc(o.term)}</button>`).join("")}</div><p class="res" aria-live="polite"></p></div>`;
    SE.fill(leaf);
  };
  const begin = c => { quiz = { c, list: shuffle(inTopic(c)).slice(0, 10), i: 0, ok: 0, miss: [] }; page(c, null, ""); $(".open", root).classList.add("quizzing"); ask(); };
  SE.protos.push({
    key: "shelf", name: "Bookshelf", pitch: "A library you can walk into.",
    how: "Each topic is a book on a shelf. Open one and turn through it a page at a time.", test: "Ten multiple-choice questions on the book you have open.",
    best: "Best for people who want to work through a whole subject.", cost: "One extra step to reach any word. The theme carries the design, so you have to like it.",
    mount(el) {
      root = el; home = true; homeY = 0;
      el.innerHTML = `<header>${SE.logo()}<a class="deck" href="${SE.DECK}">Anki deck</a></header><main id="s-view"></main>${SE.foot()}`;
      shelves();
      $("#s-view").addEventListener("click", e => {
        if (e.target.closest("[data-again]")) return begin(quiz.c);
        if (e.target.closest("[data-nextq]")) { quiz.i++; ask(); return scrollTo(0, 0); }
        const b = e.target.closest(".opts [data-id]"); if (!b || b.closest(".done")) return;
        const w = quiz.list[quiz.i], ok = b.dataset.id === w.id; ok ? quiz.ok++ : quiz.miss.push(w.id);
        b.parentNode.classList.add("done"); $$("[data-id]", b.parentNode).forEach(x => { if (x.dataset.id === w.id) x.classList.add("yes"); else if (x === b) x.classList.add("no"); });
        $(".res", root).innerHTML = `<span><b>${ok ? "Right." : "It is " + esc(w.term) + "."}</b> ${w.def}</span><button type="button" class="btn" data-nextq>${quiz.i + 1 < quiz.list.length ? "Next question" : "See the score"}</button>`; $("[data-nextq]", root).focus();
      });
    },
    open(sub) {
      const w = SE.byId[sub]; if (home) homeY = scrollY;
      if (!sub) { if (!home) shelves(); home = true; return scrollTo(0, homeY); }
      home = false;
      if (w) page(w.c, w, SE.entry(w));
      else if (sub.startsWith("quiz-")) begin(sub.slice(5));
      else { const c = sub.slice(6); page(c, null, ""); $(".open", root).classList.add("toc"); const l = inTopic(c); $(".leaf", root).innerHTML = `<div class="title"><h1>${esc(SE.topicBy[c].name)}</h1><p>${l.length} words</p>${SE.art(l[0])}<a class="btn" href="${SE.link(l[0].id)}">Start reading</a><a class="btn quiet" href="#shelf--quiz-${c}">Quiz this book</a></div>`; SE.fill(root); }
      scrollTo(0, 0);
    }
  });
}
