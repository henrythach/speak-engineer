(function () {
  "use strict";
  var $ = function (id) { return document.getElementById(id); };
  var featured = JSON.parse($("featured").textContent);
  var cats = JSON.parse($("cats-data").textContent);
  var byId = {};
  featured.forEach(function (w) { byId[w.id] = w; });
  var reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Same word count the deck's "words with it / without it" panel uses.
  function count(s) { return (String(s).replace(/<[^>]*>/g, " ").replace(/&[a-z]+;/g, " ").match(/[A-Za-z0-9'’-]+/g) || []).length; }
  function esc(s) { return String(s).replace(/[&<>"']/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]; }); }
  function plural(n, one, many) { return n + " " + (n === 1 ? one : many); }
  // Prose fields are checked by the deck build to contain only <b>/<i> and entities, so they're inserted as HTML.
  function tag(w) { return '<div class="tag"><span>' + esc(w.cat) + "</span><b>" + esc(w.level) + "</b></div>"; }

  function cardNameIt(w) {
    return tag(w) + '<div class="art-wrap">' + w.svg + '</div><div class="scen">' + w.scen + '</div><div class="ask">What\'s the word?</div>';
  }
  function cardFull(w, withRel) {
    var a = count(w.term), b = count(w.long);
    var h = tag(w) + '<div class="term" id="m-term">' + esc(w.term) + '</div><div class="def">' + w.def + "</div>" +
      '<div class="art-wrap">' + w.svg + "</div>" +
      '<div class="stats"><div class="s1"><b>' + a + "</b><span>" + (a === 1 ? "word" : "words") + ' with it</span></div><div class="s2"><b>' + b + "</b><span>words without it</span></div></div>" +
      '<div class="say"><i>SAY IT LIKE</i>' + w.prompt + "</div>" +
      '<div class="long"><i>THE LONG WAY</i>' + w.long + "</div>";
    if (w.contrast) h += '<div class="contrast">' + w.contrast + "</div>";
    if (withRel && w.rel && w.rel.length) {
      h += '<div class="rel">Combos: ' + w.rel.map(function (r) { return '<button type="button" data-word="' + esc(r[0]) + '">' + esc(r[1]) + "</button>"; }).join(" · ") + "</div>";
    }
    return h;
  }
  function cardHero(w) {
    return tag(w) + '<div class="art-wrap">' + w.svg + '</div><div class="term">' + esc(w.term) + '</div><div class="def">' + w.def + '</div><div class="say"><i>SAY IT LIKE</i>' + w.prompt + "</div>";
  }
  function cardApart(w) {
    return tag(w) + '<div class="term">' + esc(w.term) + '</div><div class="def">' + w.def + '</div><div class="art-wrap">' + w.svg + '</div><div class="contrast">' + w.contrast + "</div>";
  }

  // Theme toggle: follows the system until you pick, then remembers.
  document.querySelector(".theme").addEventListener("click", function () {
    var root = document.documentElement;
    var dark = root.dataset.theme ? root.dataset.theme === "dark" : window.matchMedia("(prefers-color-scheme: dark)").matches;
    root.dataset.theme = dark ? "light" : "dark";
    try { localStorage.setItem("se-theme", root.dataset.theme); } catch (e) {}
  });

  // Hero: a real card that cycles through a few words.
  var heroIds = ["debounce", "optimistic-ui", "skeleton-screen", "circuit-breaker", "idempotency-key", "n-plus-one-query", "exponential-backoff", "feature-flag"];
  var heroI = 0, heroTimer = null;
  var heroCards = heroIds.map(function (id) {
    var c = document.createElement("div");
    c.className = "se-card"; c.innerHTML = cardHero(byId[id]);
    $("hero-card").appendChild(c);
    return c;
  });
  function showHero(i) {
    heroI = i;
    heroCards.forEach(function (c, k) {
      var on = k === i;
      c.classList.toggle("on", on);
      c.setAttribute("aria-hidden", on ? "false" : "true");
      if (on) { c.classList.remove("fade-in"); void c.offsetWidth; c.classList.add("fade-in"); }
    });
    Array.prototype.forEach.call($("hero-dots").children, function (d, k) { d.setAttribute("aria-selected", k === i ? "true" : "false"); });
  }
  heroIds.forEach(function (id, k) {
    var b = document.createElement("button");
    b.type = "button"; b.setAttribute("role", "tab"); b.setAttribute("aria-label", byId[id].term);
    b.addEventListener("click", function () { showHero(k); restartHero(); });
    $("hero-dots").appendChild(b);
  });
  function restartHero() {
    clearInterval(heroTimer);
    if (!reduced) heroTimer = setInterval(function () { showHero((heroI + 1) % heroIds.length); }, 7000);
  }
  showHero(0); restartHero();
  $("hero-card").addEventListener("mouseenter", function () { clearInterval(heroTimer); });
  $("hero-card").addEventListener("mouseleave", restartHero);

  // One word vs a paragraph
  var sqIds = ["debounce", "race-condition", "cache-invalidation", "minimal-diff", "idempotency-key", "stop-condition"];
  function showSq(id) {
    var w = byId[id];
    $("sq-long").innerHTML = w.long;
    $("sq-say").innerHTML = w.prompt;
    $("sq-nl").textContent = plural(count(w.long), "word", "words");
    $("sq-ns").textContent = plural(count(w.prompt), "word", "words");
    $("sq").classList.remove("fade-in"); void $("sq").offsetWidth; $("sq").classList.add("fade-in");
    Array.prototype.forEach.call($("sq-chips").children, function (b) { b.setAttribute("aria-selected", b.dataset.id === id ? "true" : "false"); });
  }
  sqIds.forEach(function (id) {
    var b = document.createElement("button");
    b.type = "button"; b.setAttribute("role", "tab"); b.dataset.id = id; b.textContent = byId[id].term;
    b.addEventListener("click", function () { showSq(id); });
    $("sq-chips").appendChild(b);
  });
  showSq(sqIds[0]);

  // Tell them apart
  ["debounce", "authentication-vs-authorization", "deploy-vs-release"].forEach(function (id) {
    var d = document.createElement("div");
    d.className = "se-card"; d.innerHTML = cardApart(byId[id]);
    $("apart").appendChild(d);
  });

  // How it works: the three card types, all for one word.
  var hw = byId["throttle"];
  $("how-1").innerHTML = cardNameIt(hw);
  $("how-2").innerHTML = tag(hw) + '<div class="term">' + esc(hw.term) + '</div><div class="def">' + hw.def + '</div>' +
    '<div class="stats"><div class="s1"><b>' + count(hw.term) + '</b><span>word with it</span></div><div class="s2"><b>' + count(hw.long) + '</b><span>words without it</span></div></div>' +
    '<div class="say"><i>SAY IT LIKE</i>' + hw.prompt + '</div><div class="long"><i>THE LONG WAY</i>' + hw.long + "</div>";
  $("how-3").innerHTML = tag(hw) + '<div class="term">' + esc(hw.term) + '</div><div class="def">' + hw.def + '</div><div class="contrast">' + hw.contrast + "</div>";

  // All words load on demand (about 3 MB of illustrations, much smaller once compressed).
  var all = null, loading = null;
  function loadAll() {
    if (!loading) {
      loading = fetch("words.json").then(function (r) { return r.json(); }).then(function (ws) {
        all = ws; ws.forEach(function (w) { byId[w.id] = w; }); return ws;
      });
    }
    return loading;
  }

  // Modal card
  var lastFocus = null;
  function openWord(id) {
    var go = function () {
      var w = byId[id]; if (!w) return;
      $("m-card").innerHTML = cardFull(w, true);
      if ($("modal").hidden) { lastFocus = document.activeElement; }
      $("modal").hidden = false;
      document.body.style.overflow = "hidden";
      $("modal").querySelector(".modal-x").focus();
      $("modal").querySelector(".modal-box").scrollTop = 0;
    };
    if (byId[id]) go(); else loadAll().then(go);
  }
  function closeModal() {
    $("modal").hidden = true; document.body.style.overflow = "";
    $("m-card").innerHTML = "";
    if (lastFocus) lastFocus.focus();
  }
  document.addEventListener("click", function (e) {
    var a = e.target.closest("a.w, [data-word]");
    if (a) { e.preventDefault(); openWord(a.dataset.id || a.dataset.word); return; }
    if (e.target.closest("[data-close]")) closeModal();
  });
  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && !$("modal").hidden) closeModal();
    if (e.key === "Tab" && !$("modal").hidden) {
      var f = $("modal").querySelectorAll("button"); if (!f.length) return;
      var first = f[0], last = f[f.length - 1];
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
    }
  });
  Array.prototype.forEach.call(document.querySelectorAll("a.w"), function (a) { a.setAttribute("href", "#" + a.dataset.id); a.setAttribute("role", "button"); });

  // Browse
  var curCat = cats[0].slug;
  cats.forEach(function (c) {
    var b = document.createElement("button");
    b.type = "button"; b.setAttribute("role", "tab"); b.dataset.c = c.slug;
    b.innerHTML = esc(c.name) + "<small>" + c.n + "</small>";
    b.addEventListener("click", function () { curCat = c.slug; $("q").value = ""; renderGrid(); });
    $("cats").appendChild(b);
  });
  function renderGrid() {
    if (!all) return;
    var q = $("q").value.trim().toLowerCase();
    var list = q ? all.filter(function (w) { return (w.term + " " + w.def.replace(/<[^>]*>/g, "")).toLowerCase().indexOf(q) >= 0; }).slice(0, 60)
                 : all.filter(function (w) { return w.c === curCat; });
    Array.prototype.forEach.call($("cats").children, function (b) { b.setAttribute("aria-selected", !q && b.dataset.c === curCat ? "true" : "false"); });
    $("count").textContent = q ? (list.length === 60 ? "First 60 matches" : plural(list.length, "match", "matches")) : plural(list.length, "word", "words");
    if (!list.length) { $("grid").innerHTML = '<p class="empty">No words match that yet.</p>'; return; }
    $("grid").innerHTML = list.map(function (w) {
      return '<button type="button" class="tile" data-word="' + esc(w.id) + '"><span class="art-wrap">' + w.svg + '</span><span class="t">' + esc(w.term) + '</span><span class="d">' + w.def + "</span></button>";
    }).join("");
  }
  var qt; $("q").addEventListener("input", function () { clearTimeout(qt); qt = setTimeout(renderGrid, 150); });
  $("q").addEventListener("focus", function () { loadAll().then(renderGrid); });
  if ("IntersectionObserver" in window) {
    var io = new IntersectionObserver(function (es) { if (es[0].isIntersecting) { io.disconnect(); loadAll().then(renderGrid); } }, { rootMargin: "600px" });
    io.observe($("browse"));
  } else { loadAll().then(renderGrid); }
})();
