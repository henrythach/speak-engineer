/* Ranked keyword matching over every field of a word. */
"use strict";
/* The deck's fields only hold <b>, <i> and these three escapes (build.py refuses other tags). */
const plain = s => s.replace(/<[^>]*>/g, "").replace(/&(lt|gt|amp);/g, (_, n) => ({ lt: "<", gt: ">", amp: "&" }[n]));
/* Runs f when the browser has nothing better to do. Safari has no requestIdleCallback. */
const idle = f => window.requestIdleCallback ? requestIdleCallback(f, { timeout: 300 }) : setTimeout(f, 16);
const STOP = new Set("a an and are as at be but by can do does doing dont for from get gets had has have how i if im in into is isnt it its just like make makes me my not of on one or our out over same should so some something than that the their them then there these they thing things this to too up us use very want was way we what when where which while who why will with without word would you your every each all any still after before keep keeps".split(" "));
const SAME = { laggy: "slow", lag: "slow", sluggish: "slow", jumps: "shift", jump: "shift", jumping: "shift", jumpy: "shift", photo: "image", picture: "image", button: "tap", bug: "break", broken: "fail", crash: "fail", crashes: "fail", twice: "duplicate", pasted: "duplicate", copied: "duplicate", ai: "agent", invents: "made", pr: "review", colour: "color", grey: "gray" };
const stem = t => { t = t.replace(/'s?$/, ""); for (const [re, to] of [[/ies$/, "y"], [/(ss|sh|ch|x)es$/, "$1"], [/([^s])s$/, "$1"], [/ing$/, ""], [/ed$/, ""], [/ly$/, ""]]) if (t.length > 4 && re.test(t)) { t = t.replace(re, to); break; } return t.replace(/(.)\1$/, "$1").replace(/e$/, ""); };
const tokens = s => (s.toLowerCase().replace(/[’]/g, "'").match(/[a-z0-9']+/g) || []).filter(t => !STOP.has(t.replace(/'/g, "")));
const terms = s => tokens(s).map(stem).filter(Boolean);
/* The index grows a few milliseconds at a time while the page is idle. A search that comes first finishes it. */
const df = {};
let todo = null;
const indexUntil = end => {
  while (todo.length && performance.now() < end) {
    const w = todo.pop(), v = w.v = {};
    for (const [k, n] of [["term", 5], ["aka", 4], ["def", 2.2], ["long", 2.2], ["scen", 1.6], ["prompt", 1], ["contrast", .3]])
      for (const t of new Set(terms(plain([].concat(w[k] || "").join(" "))))) v[t] = (v[t] || 0) + n;
    for (const t in v) df[t] = (df[t] || 0) + 1;
  }
};
const buildIndex = (words, done) => { todo ||= [...words]; indexUntil(performance.now() + 6); if (todo.length) idle(() => buildIndex(words, done)); else done(); };
const search = (words, q, max = 80) => {
  q = q.trim().toLowerCase(); if (!q) return [];
  todo ||= [...words]; indexUntil(Infinity);
  const idf = t => df[t] ? Math.log(1 + words.length / df[t]) : 0;
  const qs = new Map(); tokens(q).forEach(t => { qs.set(stem(t), 1); if (SAME[t]) qs.set(stem(SAME[t]), .8); });
  const out = [];
  for (const w of words) {
    const n = w.term.toLowerCase(); let s = 0, hit = 0;
    for (const [t, k] of qs) if (w.v[t]) { s += w.v[t] * idf(t) * k; hit++; }
    s *= 1 + .35 * (hit - 1);
    if (n === q) s += 500; else if (n.startsWith(q)) s += 200; else if (q.length > 2 && n.includes(q)) s += 90;
    if (w.aka?.some(a => a.toLowerCase() === q)) s += 400;  // another name for it, typed in full
    if (s > 0) out.push([s, w]);
  }
  out.sort((a, b) => b[0] - a[0]);
  const top = out[0]?.[0] || 0;
  return out.filter(x => x[0] > top * .18).slice(0, max).map(x => x[1]);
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
  for (const w of words) for (const [k, n] of [["term", 0], ["def", .3], ["long", .3], ["scen", .3]])
    for (const t of plain(w[k] || "").toLowerCase().match(/[a-z]{3,}/g) || []) known.set(t, Math.min(n, known.get(t) ?? 1));
};
/* What you probably meant, or "" when what you typed can be found as it is. A word the library knows is never "corrected". */
const guess = (words, q) => {
  q = q.trim().toLowerCase(); const b = bare(q); if (b.length < 4) return "";
  if (words.some(w => w.term.toLowerCase().includes(q))) return "";
  todo ||= [...words]; indexUntil(Infinity); if (!known) learn(words);
  const strange = t => t.length > 3 && /^[a-z]+$/.test(t) && !df[stem(t)], ts = tokens(q);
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
