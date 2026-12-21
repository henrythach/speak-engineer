/* Three ways into the library. The library itself (library.js) is always on the page:
   "one scroll" puts the why directly above it, the other two show it as the next page. */
SE.ready.then(() => {
  const OPTS = [["one-scroll", "One scroll"], ["front-door", "Front door"], ["living-wall", "Living wall"]];
  const land = $("#land"), root = document.documentElement;
  let opt = "one-scroll", drawn = "", landY = 0, onLand = true;
  try { const o = sessionStorage.getItem("se-opt"); if (OPTS.some(x => x[0] === o)) opt = o; } catch { }

  const W = id => SE.byId[id], count = s => (plain(s).match(/[\w'’-]+/g) || []).length;
  const link = (id, text) => `<a class="w" href="#${id}">${text || esc(W(id).term)}</a>`;
  const top = `<header class="lt"><a class="logo" href="#" data-home>Speak Engineer</a><nav><a href="#all" data-browse>Browse</a><a href="${SE.REPO}">GitHub</a></nav></header>`;
  const cta = `<p class="cta"><a class="btn" href="#all" data-browse>Browse the words</a><a class="btn quiet" href="${SE.DECK}">Get the Anki deck</a></p>`;
  const H1 = "You can only ask for what you can imagine.";
  const LEDE = "Speak Engineer teaches the software engineering words that turn a paragraph of explaining into one clear sentence.";

  /* The why, made visible: a paragraph on one side, the sentence that replaces it on the other. */
  const swap = ids => `<div class="swapper" data-ids="${ids}"><div class="chips scroll" role="group" aria-label="Pick a word">${ids.map(i => `<button type="button" data-swap="${i}">${esc(W(i).term.replace(/ \(.*/, ""))}</button>`).join("")}</div><div class="sw" aria-live="polite"></div></div>`;
  const setSwap = id => {
    const w = W(id), s = $(".swapper", land); if (!s) return;
    $$("[data-swap]", s).forEach(b => b.setAttribute("aria-pressed", b.dataset.swap === id));
    $(".sw", s).innerHTML = `<div class="before"><h3>Without the word, ${count(w.long)} words</h3><p>${w.long}</p></div><div class="after">${SE.art(w)}<h3>With it, ${count(w.prompt)} words</h3><p>${w.prompt}</p><a href="#${w.id}">See “${esc(w.term)}”</a></div>`;
    SE.fill(s);
  };

  const PAGES = {
    "one-scroll": () => `${top}<section class="hero"><div><h1>${H1}</h1><p class="lede">${LEDE}</p>${cta}</div>${swap(["debounce", "race-condition", "skeleton-screen", "minimal-diff"])}</section>
      <div class="lead-in"><h2>Here are ${SE.words.length.toLocaleString("en")} of them. Look around until something fits.</h2><a class="btn" href="#test">Test yourself</a></div>`,

    "front-door": () => `${top}<section class="hero"><h1>${H1}</h1><p class="lede">${LEDE}</p>${cta}</section>
      <section class="talk"><div class="in"><h2>Your coding agent does what you say, not what you meant.</h2>
        <div class="pair"><figure><figcaption>Without the words</figcaption><blockquote>The search box feels laggy and it's hammering the server. Can you make it better?</blockquote><p>The agent has to guess what “better” means.</p></figure>
        <figure class="good"><figcaption>With the words</figcaption><blockquote>${link("debounce", "Debounce")} the search input by 300 ms and ${link("cancellation", "cancel")} any request still in flight. Show a ${link("skeleton-screen", "skeleton screen")} while results load. Keep it a ${link("minimal-diff", "minimal diff")}.</blockquote><p>Nothing left to guess. Tap an underlined word to see it.</p></figure></div></div></section>
      <section class="in"><h2>One word replaces a paragraph.</h2>${swap(["debounce", "layout-shift", "race-condition", "skeleton-screen", "blast-radius"])}</section>
      <section class="in team"><div><h2>It works on people too.</h2><p>When everyone means the same thing by the same word, reviews get shorter and incidents get calmer. You also find out what that one-line review comment meant.</p></div>
        <blockquote>This is a ${link("check-then-act", "check-then-act")} race. Two signups can both pass the check before either one saves. Add a ${link("unique-constraint", "unique constraint")} instead.<cite>A review comment, using two words from the library</cite></blockquote></section>
      <section class="peek"><div class="in"><h2>You can't look up a word you've never heard. So look around.</h2></div>
        <div class="strip scroll">${SE.GROUPS.flatMap(g => g[1].slice(0, 2)).map(c => inTopic(c)[1]).map(w => `<a href="#${w.id}">${SE.art(w)}<b>${esc(w.term)}</b></a>`).join("")}</div></section>
      <section class="in ways"><div><h2>Browse the library</h2><p>All ${SE.words.length.toLocaleString("en")} words on one page, each with a moving picture. Scan, search, or test yourself with ten cards.</p><a class="btn" href="#all" data-browse>Browse the words</a></div>
        <div><h2>Study with Anki</h2><p>The same words as a free flashcard deck. Anki brings each one back just before you'd forget it.</p><a class="btn quiet" href="${SE.DECK}">Get the Anki deck</a></div></section>${SE.foot()}`,

    "living-wall": () => {
      const pick = SE.topics.map(t => inTopic(t.slug).find(w => { const [a, b] = w.ar.split("/"); return b / a > .4 && b / a < .56; })).filter(Boolean);
      const row = (ws, k) => `<div class="drift d${k}"><div>${[0, 1].map(n => ws.map(w => `<a href="#${w.id}" ${n ? `tabindex="-1" aria-hidden="true"` : ""}>${SE.art(w)}<b>${esc(w.term)}</b></a>`).join("")).join("")}</div></div>`;
      const beats = ["race-condition", "layout-shift", "blast-radius", "bikeshedding"];
      return `<section class="stage">${top.replace("</nav>", `<button type="button" class="still" aria-pressed="false">Pause</button></nav>`)}${row(pick.slice(0, 8), 1)}<div class="say-it"><h1>${H1}</h1><p class="lede">${LEDE}</p>${cta}</div>${row(pick.slice(8, 16), 2)}</section>
      <section class="beats in"><h2>You already know the feeling. This is its name.</h2>${beats.map(i => `<a href="#${i}"><p>${W(i).long}</p><div>${SE.art(W(i))}<b>${esc(W(i).term)}</b></div></a>`).join("")}</section>
      <section class="last"><h2>${(SE.words.length - beats.length).toLocaleString("en")} more, all on one page.</h2>${cta}</section>${SE.foot()}`;
    }
  };

  const draw = () => {
    if (drawn === opt) return; drawn = opt; root.dataset.opt = opt; land.className = "land o-" + opt; land.innerHTML = PAGES[opt]();
    const s = $(".swapper", land); if (s) setSwap(s.dataset.ids.split(",")[0]);
    SE.fill(land); $("#l-home").href = "#" + opt; try { sessionStorage.setItem("se-opt", opt); } catch { }
  };
  const route = () => {
    const h = location.hash.slice(1), was = onLand, before = drawn, hit = OPTS.some(o => o[0] === h);
    if (hit) opt = h; onLand = hit || !h; draw();
    root.toggleAttribute("data-land", onLand);
    if (hit && before !== opt) scrollTo(0, 0);
    else if (opt !== "one-scroll" && was !== onLand) { scrollTo(0, onLand ? landY : 0); if (!onLand) dispatchEvent(new HashChangeEvent("hashchange")); }
    else if (hit && opt === "one-scroll") scrollTo(0, 0);
    $$("a", $("#switch")).forEach(a => a.toggleAttribute("aria-current", a.dataset.k === opt));
  };
  land.addEventListener("click", e => {
    const b = e.target.closest("[data-swap]"); if (b) return setSwap(b.dataset.swap);
    if (e.target.closest("[data-home]")) { e.preventDefault(); return scrollTo({ top: 0, behavior: calm() ? "auto" : "smooth" }); }
    if (e.target.closest("[data-browse]") && opt === "one-scroll") { e.preventDefault(); return $(".lead-in", land).scrollIntoView({ behavior: calm() ? "auto" : "smooth" }); }
    const p = e.target.closest(".still"); if (p) { const on = $(".stage", land).classList.toggle("paused"); p.setAttribute("aria-pressed", on); p.textContent = on ? "Play" : "Pause"; }
    if (e.target.closest("a[href^='#']")) landY = scrollY;
  });
  $("#switch").innerHTML = OPTS.map(([k, n], i) => `<a href="#${k}" data-k="${k}">${i + 1}. ${n}</a>`).join("");
  addEventListener("hashchange", route); route();
});
