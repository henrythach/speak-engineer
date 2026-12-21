/* 5. One at a time: a hand of ten cards you swipe through. Browsing and testing are the same thing. */
{
  let root, topic = "", hand = [], known = {}, guess = true, at = 0;
  const deal = first => {
    const pool = (topic ? inTopic(topic) : SE.words).filter(w => !w.leak);
    hand = shuffle(pool).filter(w => w !== first).slice(0, first ? 9 : 10); if (first) hand.unshift(first);
    known = {}; at = 0; draw();
  };
  const face = (w, i) => `<section class="card" data-i="${i}" aria-label="Card ${i + 1} of ${hand.length}"><div class="top">${SE.art(w)}</div><div class="low">
    <div class="front"><p class="scen">${w.ask || w.scen}</p><h2>What's the word?</h2><button type="button" class="btn" data-flip>Show me</button></div>
    <div class="rear"><h2 tabindex="-1">${esc(w.term)}</h2><p class="def">${w.def}</p><div class="say"><h3>Say it like</h3><p>${w.prompt}</p><button type="button" data-copy="${w.id}">Copy</button></div>${w.contrast ? `<p class="apart">${w.contrast}</p>` : ""}
      <div class="rate"><button type="button" class="btn quiet" data-k="0">New to me</button><button type="button" class="btn" data-k="1">Knew it</button></div></div></div></section>`;
  const recap = () => {
    const seen = hand.filter(w => w.id in known), fresh = seen.filter(w => !known[w.id]);
    return `<h2>${seen.length ? `You knew ${seen.length - fresh.length} of ${seen.length}.` : "That's ten words."}</h2><p>${seen.length ? fresh.length ? "New to you:" : "Nothing new this time." : "In this hand:"}</p><ul>${(seen.length ? fresh : hand).map(w => `<li><b>${esc(w.term)}</b> <span>${w.def}</span></li>`).join("")}</ul><button type="button" class="btn" data-deal>Deal ten more</button><p class="keep">Nothing is saved here. To keep words long term, <a href="${SE.DECK}">use the Anki deck</a>.</p>`;
  };
  const draw = () => {
    $("#c-row").innerHTML = hand.map(face).join("") + `<section class="card end" data-i="${hand.length}" aria-label="Recap"></section>`;
    $("#c-pips").innerHTML = hand.map(() => "<i></i>").join(""); $("#c-row").classList.toggle("guess", guess);
    $("#c-row").scrollLeft = 0; near(); pips();
  };
  const near = () => $$(".card", root).slice(Math.max(0, at - 1), at + 3).forEach(c => SE.fill(c));
  const pips = () => { $$("#c-pips i").forEach((p, i) => p.className = (i === at ? "on " : "") + (hand[i].id in known ? known[hand[i].id] ? "k" : "f" : "")); $("#c-prev").disabled = at === 0; $("#c-next").disabled = at === hand.length; $("#c-at").textContent = at < hand.length ? `${at + 1} of ${hand.length}` : "Recap"; if (at === hand.length) $(".end", root).innerHTML = recap(); };
  const to = i => { const c = $$(".card", root)[Math.max(0, Math.min(hand.length, i))], r = $("#c-row"); r.scrollTo({ left: c.offsetLeft - (r.clientWidth - c.offsetWidth) / 2, behavior: calm() ? "auto" : "smooth" }); };
  const flip = c => { c.classList.add("flipped"); $(".rear h2", c)?.focus({ preventScroll: true }); };
  const key = e => { if (/INPUT|SELECT|TEXTAREA/.test(e.target.tagName)) return; if (e.key === "ArrowRight") { e.preventDefault(); to(at + 1); } if (e.key === "ArrowLeft") { e.preventDefault(); to(at - 1); } };
  /* opt.close: shown as the self-test inside another design, starting on opt.topic. */
  SE.protos.push(SE.cards = {
    key: "cards", name: "One at a time", pitch: "Ten words, two minutes.",
    how: "No list at all. Swipe through a hand of ten, by topic or a mix of everything.", test: "Browsing is the test: guess, reveal, say if you knew it, and see a recap.",
    best: "Best on a phone, and for people with a spare minute and no question in mind.", cost: "Weak as a library. You can't look something up without search.",
    mount(el, opt = {}) {
      root = el; topic = opt.topic || ""; guess = true;
      el.innerHTML = `<header>${SE.logo()}<label class="pick"><span class="sr">Topic</span><select id="c-topic"><option value="">A mix of everything</option>${SE.GROUPS.map(([g, cs]) => `<optgroup label="${g}">${cs.map(c => `<option value="${c}">${esc(SE.topicBy[c].name)}</option>`).join("")}</optgroup>`).join("")}</select></label>${opt.close ? `<a class="shut" href="${opt.close}" aria-label="Close the test">×</a>` : ""}</header>
        <main><h1 class="sr">Ten words at a time</h1><div class="meta"><div id="c-pips" aria-hidden="true"></div><label class="mode"><input type="checkbox" id="c-guess" checked> Guess first</label></div><div id="c-row"></div>
        <div class="nav"><button type="button" id="c-prev" aria-label="Previous card">←</button><span id="c-at" aria-live="polite"></span><button type="button" id="c-next" aria-label="Next card">→</button></div></main>${opt.close ? "" : SE.foot()}`;
      const r = $("#c-row"); let t;
      r.addEventListener("scroll", () => { clearTimeout(t); t = setTimeout(() => { const mid = r.scrollLeft + r.clientWidth / 2, cs = $$(".card", r); let b = 0, d = 1e9; cs.forEach((c, i) => { const x = Math.abs(c.offsetLeft + c.offsetWidth / 2 - mid); if (x < d) { d = x; b = i; } }); if (b !== at) { at = b; near(); pips(); } }, 60); }, { passive: true });
      r.addEventListener("click", e => {
        const c = e.target.closest(".card"), d = e.target.dataset; if (!c) return;
        if ("flip" in d) flip(c); else if ("deal" in d) deal(); else if ("k" in d) { known[hand[+c.dataset.i].id] = +d.k; pips(); to(+c.dataset.i + 1); } else if (+c.dataset.i !== at) to(+c.dataset.i);
      });
      $("#c-prev").addEventListener("click", () => to(at - 1)); $("#c-next").addEventListener("click", () => to(at + 1));
      $("#c-topic").addEventListener("change", e => { topic = e.target.value; deal(); });
      $("#c-guess").addEventListener("change", e => { guess = e.target.checked; r.classList.toggle("guess", guess); });
      $("#c-topic").value = topic; addEventListener("keydown", key); deal(opt.close ? null : SE.byId.debounce);
    },
    unmount() { removeEventListener("keydown", key); },
    open(sub) { if (SE.byId[sub]) { topic = SE.byId[sub].c; $("#c-topic").value = topic; deal(SE.byId[sub]); } }
  });
}
