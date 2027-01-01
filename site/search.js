/* Ranked keyword matching over every field of a word. */
"use strict";
/* The deck's fields only hold <b>, <i> and these three escapes (the build refuses other tags). */
const plain = s => s.replace(/<[^>]*>/g, "").replace(/&(lt|gt|amp);/g, (_, n) => ({ lt: "<", gt: ">", amp: "&" }[n]));
/* Runs f when the browser has nothing better to do. Safari has no requestIdleCallback. */
const idle = f => window.requestIdleCallback ? requestIdleCallback(f, { timeout: 300 }) : setTimeout(f, 16);
const STOP = new Set("a an and are as at be but by can do does doing dont for from get gets had has have how i if im in into is isnt it its just like make makes me my not of on one or our out over same should so some something than that the their them then there these they thing things this to too up us use very want was way we what when where which while who why will with without word would you your every each all any still after before keep keeps".split(" "));
const SAME = { __proto__: null, laggy: "slow", lag: "slow", sluggish: "slow", jumps: "shift", jump: "shift", jumping: "shift", jumpy: "shift", photo: "image", picture: "image", button: "tap", bug: "break", broken: "fail", crash: "fail", crashes: "fail", twice: "duplicate", pasted: "duplicate", copied: "duplicate", ai: "agent", invents: "made", pr: "review", colour: "color", grey: "gray" };
const stem = t => { t = t.replace(/'s?$/, ""); for (const [re, to] of [[/ies$/, "y"], [/(ss|sh|ch|x)es$/, "$1"], [/([^s])s$/, "$1"], [/ing$/, ""], [/ed$/, ""], [/ly$/, ""]]) if (t.length > 4 && re.test(t)) { t = t.replace(re, to); break; } return t.replace(/(.)\1$/, "$1").replace(/e$/, ""); };
const tokens = s => (s.toLowerCase().replace(/[’]/g, "'").match(/[a-z0-9']+/g) || []).filter(t => !STOP.has(t.replace(/'/g, "")));
const terms = s => tokens(s).map(stem).filter(Boolean);
/* The index grows a few milliseconds at a time while the page is idle. A search that comes first finishes it. */
const df = Object.create(null);  // no inherited names, or the word "constructor" would be found in here
let todo = null;
const indexUntil = end => {
  while (todo.length && performance.now() < end) {
    const w = todo.pop(), v = w.v = Object.create(null);
    for (const [k, n] of [["term", 5], ["aka", 1], ["def", 2.2], ["long", 2.2], ["scen", 1.6], ["prompt", 1], ["contrast", .3]])
      for (const t of new Set(terms(plain([].concat(w[k] || "").join(" "))))) v[t] = (v[t] || 0) + n;
    for (const t in v) df[t] = (df[t] || 0) + 1;
  }
};
const buildIndex = (words, done) => { todo ||= [...words]; indexUntil(performance.now() + 6); if (todo.length) idle(() => buildIndex(words, done)); else done(); };
/* ---------- search phrases: ways to say a word when you can't think of its name (site/phrases) ----------
   They arrive after the page is ready, so search has to work without them too. heard lists, for each word stem, the phrases it is in,
   and the words that have it anywhere: in a phrase, or among the loose words after the |. */
let heard = null, whole = new Map();
/* A phrase typed in full. Its small words count here: without them, "AI makes things up" would only be "AI". */
const flat = s => (s.toLowerCase().replace(/[’']/g, "").match(/[a-z0-9]+/g) || []).join(" ");
const BEST = 1.5, LOOSE = 2, MORE = 1.2;  // how much a phrase, a loose word, and each further typed word that fits count, tuned with searches by someone who had not seen the phrases
const hear = (words, phrases, done, now) => {  // now: someone is waiting for the results, so in one go
  const map = new Map(), full = new Map(), left = words.filter(w => phrases[w.id]);
  const some = () => {
    const end = now ? Infinity : performance.now() + 6;
    while (left.length && performance.now() < end) {
      const w = left.pop(), add = (ts, p) => { for (const t of ts) if (map.has(t)) map.get(t).push(p); else map.set(t, [p]); };
      w.say = phrases[w.id]; add(new Set(terms(w.say)), { w, n: 0 });
      for (const text of w.say.split("|")[0].split(";")) { const ts = new Set(terms(text)); add(ts, { w, n: ts.size }); const f = flat(text); if (f) full.set(f, [...full.get(f) || [], w]); }
    }
    if (left.length) idle(some); else { heard = map; whole = full; known = null; done(); }
  };
  some();
};
/* How well each word fits what people call it: its best phrase, and its loose words, because people type two or three words that only
   roughly fit. hits are the typed words found this way. */
const fit = (words, qs) => {
  const got = new Map(), said = new Map(); if (!heard) return said;
  for (const [t, k] of qs) {
    const ps = heard.get(t); if (!ps) continue;
    const rare = Math.log(1 + words.length / (ps.filter(p => !p.n).length + (df[t] || 0))) * k;
    for (const p of ps) { const g = got.get(p) || { s: 0, hits: [] }; g.s += rare; g.hits.push(t); got.set(p, g); }
  }
  for (const [p, g] of got) {
    const w = said.get(p.w) || { best: 0, loose: 0, hits: [] }; said.set(p.w, w);
    if (p.n) w.best = Math.max(w.best, g.s * (.4 + .6 * g.hits.length / p.n)); else { w.loose = g.s; w.hits = g.hits; }
  }
  return said;
};
const search = (words, q, max = 80) => {
  q = q.trim().toLowerCase(); if (!q) return [];
  todo ||= [...words]; indexUntil(Infinity);
  const idf = t => df[t] ? Math.log(1 + words.length / df[t]) : 0;
  const qs = new Map(); tokens(q).forEach(t => { qs.set(stem(t), 1); if (SAME[t]) qs.set(stem(SAME[t]), .8); });
  const said = fit(words, qs), typed = heard && whole.get(flat(q)), out = [];
  const real = /^\S+$/.test(q) && tokens(q).some(t => df[stem(t)] || heard?.has(stem(t)));  // one word that the library uses, so it can be finished, not only the start of a title
  let top = 0;
  for (const w of words) {
    const n = w.term.toLowerCase(); const p = said.get(w); let s = 0, hit = p ? p.hits.length : 0, named = 1;
    for (const [t, k] of qs) if (w.v[t]) { s += w.v[t] * idf(t) * k; if (!p?.hits.includes(t)) hit++; }
    if (p) s += BEST * p.best + LOOSE * p.loose;
    if (hit) s *= 1 + MORE * (hit - 1);
    const text = s;
    if (n === q) s += 500; else if (n.startsWith(q)) s += 200; else if (q.length > 2 && n.includes(q)) s += 90; else named = 0;
    if (n.includes(`(${q})`)) { named = 1; s += 400; }  // the short name in its title, such as SPA, before a word that only starts with those letters
    if (w.aka?.some(a => a.toLowerCase() === q)) { s += 400; named = 1; }  // another name for it, typed in full
    const full = typed?.includes(w) ? 1 : 0;
    if (s > 0 || full) out.push([s, w, named, full]);
    /* A title that only has it inside a longer word doesn't hide the words that really use it: "quic" is in "quick win", and HTTP/3 runs over QUIC. */
    const inside = real && named && s < text + 400 && !` ${flat(n)} `.includes(` ${flat(q)} `);
    top = Math.max(top, inside ? text : s);
  }
  out.sort((a, b) => b[2] - a[2] || b[3] - a[3] || b[0] - a[0]);  // a name that holds what you typed always comes first, then a phrase typed in full
  return out.filter(x => x[3] || x[0] > top * .18).slice(0, max).map(x => x[1]);
};

/* ---------- misspellings ---------- */
/* How many slips (a letter missing, extra, wrong, or two swapped) turn a into b. Anything over max comes back as 9. */
const slips = (a, b, max) => {
  if (Math.abs(a.length - b.length) > max) return 9;
  let older, old = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const row = [i]; let least = i;
    for (let j = 1; j <= b.length; j++) {
      row[j] = Math.min(old[j] + 1, row[j - 1] + 1, old[j - 1] + (a[i - 1] !== b[j - 1]));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) row[j] = Math.min(row[j], older[j - 2] + 1);
      least = Math.min(least, row[j]);
    }
    if (least > max) return 9;
    older = old; old = row;
  }
  return old[b.length] > max ? 9 : old[b.length];
};
const allowed = t => t.length < 4 ? 0 : t.length < 8 ? 1 : 2;
const bare = s => s.toLowerCase().replace(/\(.*?\)/g, "").replace(/[^a-z0-9]/g, "");
/* Every word the library uses, with 0 for a word in a title and .3 for one that is only in the text. */
let known = null;
const learn = words => {
  known = new Map();
  for (const w of words) for (const [k, n] of [["term", 0], ["aka", 0], ["def", .3], ["long", .3], ["scen", .3], ["say", .3]])
    for (const t of plain([].concat(w[k] || "").join(" ")).toLowerCase().match(/[a-z]{3,}/g) || []) known.set(t, Math.min(n, known.get(t) ?? 1));
};
/* What you probably meant, or "" when what you typed can be found as it is. A word the library knows is never "corrected". */
const guess = (words, q) => {
  q = q.trim().toLowerCase(); const b = bare(q); if (b.length < 4) return "";
  if (words.some(w => w.term.toLowerCase().includes(q))) return "";
  todo ||= [...words]; indexUntil(Infinity); if (!known) learn(words);
  const strange = t => t.length > 3 && /^[a-z]+$/.test(t) && !df[stem(t)] && !heard?.has(stem(t)), ts = tokens(q);
  /* The title written with other spaces: "back pressure", "rubberduck". */
  const glued = words.find(w => bare(w.term) === b) || ts.length === 1 && strange(ts[0]) && words.find(w => bare(w.term).startsWith(b));
  if (glued) return glued.term;
  if (!ts.some(strange)) return "";
  /* The whole title with a slip or two. */
  let best = 9, title = "";
  for (const w of words) { const t = bare(w.term), d = slips(b, t, allowed(b)) + (t[0] === b[0] ? 0 : .5) + w.term.length / 1e3; if (d < best) { best = d; title = w.term; } }
  if (best < 9) return title;
  /* Otherwise word by word. The last one may be half typed. */
  let changed = false;
  const fixed = q.replace(/[a-z]+/g, (t, at) => {
    if (!strange(t)) return t;
    const max = allowed(t), last = at + t.length === q.length; let low = 9, to = t;
    for (const [k, n] of known) {
      const p = n + (k[0] === t[0] ? 0 : .5);
      let d = slips(t, k, max) + p + Math.abs(k.length - t.length) * .35;
      if (last && k.length > t.length) d = Math.min(d, k.startsWith(t) ? p + .3 : t.length > 4 ? slips(t, k.slice(0, t.length), 1) + p + .4 : 9);
      if (d < low) { low = d; to = k; }
    }
    if (low < 9 && to !== t) changed = true;
    return low < 9 ? to : t;
  });
  return changed ? fixed : "";
};
