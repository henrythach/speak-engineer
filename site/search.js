/* Ranked keyword matching over every field of a word. */
"use strict";
const plain = s => { const t = document.createElement("template"); t.innerHTML = s; return t.content.textContent; };
const STOP = new Set("a an and are as at be but by can do does doing dont for from get gets had has have how i if im in into is isnt it its just like make makes me my not of on one or our out over same should so some something than that the their them then there these they thing things this to too up us use very want was way we what when where which while who why will with without word would you your every each all any still after before keep keeps".split(" "));
const SAME = { laggy: "slow", lag: "slow", sluggish: "slow", jumps: "shift", jump: "shift", jumping: "shift", jumpy: "shift", photo: "image", picture: "image", button: "tap", bug: "break", broken: "fail", crash: "fail", crashes: "fail", twice: "duplicate", pasted: "duplicate", copied: "duplicate", ai: "agent", invents: "made", pr: "review", colour: "color" };
const stem = t => { t = t.replace(/'s?$/, ""); for (const [re, to] of [[/ies$/, "y"], [/(ss|sh|ch|x)es$/, "$1"], [/([^s])s$/, "$1"], [/ing$/, ""], [/ed$/, ""], [/ly$/, ""]]) if (t.length > 4 && re.test(t)) { t = t.replace(re, to); break; } return t.replace(/(.)\1$/, "$1").replace(/e$/, ""); };
const tokens = s => (s.toLowerCase().replace(/[’]/g, "'").match(/[a-z0-9']+/g) || []).filter(t => !STOP.has(t.replace(/'/g, "")));
const terms = s => tokens(s).map(stem).filter(Boolean);
let idf;
const buildIndex = words => {
  const df = {};
  for (const w of words) {
    const v = w.v = {};
    for (const [k, n] of [["term", 5], ["def", 2.2], ["long", 2.2], ["scen", 1.6], ["prompt", 1], ["contrast", .3]])
      for (const t of new Set(terms(plain(w[k] || "")))) v[t] = (v[t] || 0) + n;
    for (const t in v) df[t] = (df[t] || 0) + 1;
  }
  idf = t => df[t] ? Math.log(1 + words.length / df[t]) : 0;
};
const search = (words, q, max = 80) => {
  q = q.trim().toLowerCase(); if (!q) return [];
  const qs = new Map(); tokens(q).forEach(t => { qs.set(stem(t), 1); if (SAME[t]) qs.set(stem(SAME[t]), .8); });
  const out = [];
  for (const w of words) {
    const n = w.term.toLowerCase(); let s = 0, hit = 0;
    for (const [t, k] of qs) if (w.v[t]) { s += w.v[t] * idf(t) * k; hit++; }
    s *= 1 + .35 * (hit - 1);
    if (n === q) s += 500; else if (n.startsWith(q)) s += 200; else if (q.length > 2 && n.includes(q)) s += 90;
    if (s > 0) out.push([s, w]);
  }
  out.sort((a, b) => b[0] - a[0]);
  const top = out[0]?.[0] || 0;
  return out.filter(x => x[0] > top * .18).slice(0, max).map(x => x[1]);
};
