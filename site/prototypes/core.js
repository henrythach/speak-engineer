/* Shared by all five prototypes: word data, search, illustrations, routing and the full word entry.
   Routes live in the hash: #<prototype>, #<prototype>--<word id>, #<prototype>--topic-<slug>, #<prototype>--quiz... */
"use strict";
const SE = { protos: [], words: [], topics: [], byId: {}, topicBy: {} };

SE.GROUPS = [
  ["Look and feel", ["interaction-game-feel", "perceived-performance", "ux-information-design", "visual-design", "motion-animation", "accessibility", "text-copy"]],
  ["Writing code", ["frontend-architecture", "code-shape-api-design", "design-patterns", "architecture-styles", "refactoring-moves", "code-smells", "logic-precise-language", "algorithms-data-structures"]],
  ["Data and networks", ["data-state", "databases-queries", "apis-networking", "distributed-systems", "correctness-concurrency"]],
  ["Keeping it running", ["resilience-failure-handling", "observability", "performance-engineering", "build-deploy-ops", "security", "privacy-compliance"]],
  ["Working together", ["testing-verification", "version-control-review", "product-requirements", "steering-the-work", "agent-collaboration"]],
];
SE.DECK = "https://henrythach.com/speak-engineer/#get";
SE.REPO = "https://github.com/henrythach/speak-engineer";

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = s => String(s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const plain = s => { const t = document.createElement("template"); t.innerHTML = s; return t.content.textContent; };
const shuffle = a => { a = [...a]; for (let i = a.length - 1; i > 0; i--) { const j = Math.random() * (i + 1) | 0;[a[i], a[j]] = [a[j], a[i]]; } return a; };
const inTopic = c => SE.words.filter(w => w.c === c);
const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/* ---------- routing ---------- */
SE.route = () => { const [p, ...r] = location.hash.slice(1).split("--"); return { p, sub: r.join("--") }; };
SE.link = sub => "#" + SE.route().p + (sub ? "--" + sub : "");
SE.go = sub => { location.hash = SE.link(sub); };

SE.load = () => {
  const get = f => fetch(f).then(r => { if (!r.ok) throw Error(f); return r.json(); });
  return Promise.all([get("words.json"), get("topics.json")]).then(([w, t]) => {
    SE.words = w; SE.topics = t; w.forEach(x => SE.byId[x.id] = x); t.forEach(x => SE.topicBy[x.slug] = x); SE.buildIndex();
  });
};

/* ---------- illustrations, loaded one topic at a time ---------- */
const artCache = {};
SE.loadArt = c => artCache[c] ||= fetch(`art/${c}.json`).then(r => { if (!r.ok) throw Error(r.status); return r.json(); })
  .then(a => Object.fromEntries(a.map(x => [x.id, x.svg]))).catch(e => { delete artCache[c]; throw e; });
SE.art = w => `<div class="pic" data-art="${w.id}" style="aspect-ratio:${w.ar}"></div>`;
SE.fill = root => $$("[data-art]", root).forEach(el => {
  if (el.firstChild) return;
  const id = el.dataset.art;
  SE.loadArt(SE.byId[id].c).then(m => { if (!el.firstChild && el.dataset.art === id) el.innerHTML = m[id]; })
    .catch(() => { el.textContent = "The illustration did not load."; });
});

/* ---------- search: ranked keyword matching over every field ---------- */
const STOP = new Set("a an and are as at be but by can do does doing dont for from get gets had has have how i if im in into is isnt it its just like make makes me my not of on one or our out over same should so some something than that the their them then there these they thing things this to too up us use very want was way we what when where which while who why will with without word would you your every each all any still after before keep keeps".split(" "));
const SAME = { laggy: "slow", lag: "slow", sluggish: "slow", jumps: "shift", jump: "shift", jumping: "shift", jumpy: "shift", photo: "image", picture: "image", button: "tap", bug: "break", broken: "fail", crash: "fail", crashes: "fail", twice: "duplicate", pasted: "duplicate", copied: "duplicate", ai: "agent", invents: "made", pr: "review", colour: "color" };
const stem = t => { t = t.replace(/'s?$/, ""); for (const [re, to] of [[/ies$/, "y"], [/(ss|sh|ch|x)es$/, "$1"], [/([^s])s$/, "$1"], [/ing$/, ""], [/ed$/, ""], [/ly$/, ""]]) if (t.length > 4 && re.test(t)) { t = t.replace(re, to); break; } return t.replace(/(.)\1$/, "$1").replace(/e$/, ""); };
const tokens = s => (s.toLowerCase().replace(/[’]/g, "'").match(/[a-z0-9']+/g) || []).filter(t => !STOP.has(t.replace(/'/g, "")));
const terms = s => tokens(s).map(stem).filter(Boolean);
SE.buildIndex = () => {
  const df = {};
  for (const w of SE.words) {
    const v = w.v = {};
    for (const [k, n] of [["term", 5], ["def", 2.2], ["long", 2.2], ["scen", 1.6], ["prompt", 1], ["contrast", .3]])
      for (const t of new Set(terms(plain(w[k] || "")))) v[t] = (v[t] || 0) + n;
    for (const t in v) df[t] = (df[t] || 0) + 1;
  }
  SE.idf = t => df[t] ? Math.log(1 + SE.words.length / df[t]) : 0;
};
SE.search = (q, max = 60) => {
  q = q.trim().toLowerCase(); if (!q) return [];
  const qs = new Map(); tokens(q).forEach(t => { qs.set(stem(t), 1); if (SAME[t]) qs.set(stem(SAME[t]), .8); });
  const out = [];
  for (const w of SE.words) {
    const n = w.term.toLowerCase(); let s = 0, hit = 0;
    for (const [t, k] of qs) if (w.v[t]) { s += w.v[t] * SE.idf(t) * k; hit++; }
    s *= 1 + .35 * (hit - 1);
    if (n === q) s += 500; else if (n.startsWith(q)) s += 200; else if (q.length > 2 && n.includes(q)) s += 90;
    if (s > 0) out.push([s, w]);
  }
  out.sort((a, b) => b[0] - a[0]);
  const top = out[0]?.[0] || 0;
  return out.filter(x => x[0] > top * .18).slice(0, max).map(x => x[1]);
};
/* Marks the words in a line that matched what the visitor typed. */
SE.mark = (html, q) => {
  const set = new Set(); tokens(q).forEach(t => { set.add(stem(t)); if (SAME[t]) set.add(stem(SAME[t])); });
  return esc(plain(html)).replace(/[A-Za-z][A-Za-z']*/g, (t, i, s) => s[i - 1] === "&" ? t : !STOP.has(t.toLowerCase()) && set.has(stem(t.toLowerCase())) ? `<mark>${t}</mark>` : t);
};

/* ---------- pieces ---------- */
const wordLink = id => `<a href="${SE.link(id)}">${esc(SE.byId[id].term)}</a>`;
SE.entry = (w, h = "h1") => `<article class="entry">
  <p class="in"><a href="${SE.link("topic-" + w.c)}">${esc(SE.topicBy[w.c].name)}</a></p>
  <${h} class="term">${esc(w.term)}</${h}>
  <p class="def">${w.def}</p>
  ${SE.art(w)}
  <p class="scen">${w.scen}</p>
  <div class="say"><h3>Say it like</h3><p>${w.prompt}</p><button type="button" data-copy="${w.id}">Copy</button></div>
  <div class="long"><h3>The long way, without the word</h3><p>${w.long}</p></div>
  ${w.contrast ? `<div class="apart"><h3>Easy to mix up</h3><p>${w.contrast}</p></div>` : ""}
  ${w.rel.length ? `<div class="rel"><h3>Goes with</h3><p>${w.rel.map(wordLink).join("")}</p></div>` : ""}
</article>`;
SE.logo = () => `<a class="logo" href="${SE.link()}">Speak Engineer</a>`;
SE.foot = () => `<footer class="foot"><div><p><b>Want these to stick?</b> The same words come as a free Anki deck for daily study.</p><a class="btn" href="${SE.DECK}">Get the Anki deck</a></div>
  <p>Made by <a href="https://github.com/henrythach">Henry Thach</a>. <a href="${SE.REPO}">Source on GitHub</a> <a href="${SE.REPO}/issues">Suggest a word</a></p></footer>`;

/* A word shown over the page, closing back to where you were. */
SE.dialog = (host, onClose, list) => {
  const d = document.createElement("dialog"); d.className = "over"; d.setAttribute("aria-label", "Word"); host.append(d);
  let closing = false;
  d.addEventListener("cancel", e => { e.preventDefault(); onClose(); });
  d.addEventListener("click", e => { if (e.target === d || e.target.closest("[data-x]")) onClose(); });
  d.addEventListener("keydown", e => { const a = e.key === "ArrowLeft" ? $("[data-prev]", d) : e.key === "ArrowRight" ? $("[data-next]", d) : null; if (a) a.click(); });
  return {
    show(w) {
      const l = list(w), i = l.indexOf(w), at = k => l[(i + k + l.length) % l.length];
      d.innerHTML = `<div class="sheet"><div class="bar"><a data-prev href="${SE.link(at(-1).id)}" aria-label="Previous word">←</a><a data-next href="${SE.link(at(1).id)}" aria-label="Next word">→</a><span>${i + 1} of ${l.length}</span><button type="button" data-x aria-label="Close">×</button></div>${SE.entry(w, "h2")}</div>`;
      SE.fill(d); if (!d.open) d.showModal(); d.scrollTop = 0; $(".sheet", d).scrollTop = 0; $("[data-next]", d).focus({ preventScroll: true });
    },
    hide() { if (d.open) d.close(); d.innerHTML = ""; }
  };
};
/* Wrong answers that are plausible: same topic, related words first. */
SE.options = (w, n = 4) => {
  const near = w.rel.map(i => SE.byId[i]).filter(x => x.c === w.c);
  const rest = shuffle(inTopic(w.c)).filter(x => x !== w && !near.includes(x));
  return shuffle([w, ...[...shuffle(near).slice(0, 1), ...rest].slice(0, n - 1)]);
};

document.addEventListener("click", async e => {
  const b = e.target.closest("[data-copy]"); if (!b) return;
  const t = plain(SE.byId[b.dataset.copy].prompt).replace(/^["“]|["”]$/g, "");
  try { await navigator.clipboard.writeText(t); b.textContent = "Copied"; } catch { b.textContent = "Select the text to copy it"; }
  setTimeout(() => { b.textContent = "Copy"; }, 1600);
});
