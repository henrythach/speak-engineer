// Searches for the phrases and names of many words, before and after the phrases are there, and returns five lists of what goes wrong.
async () => {
  const [words, said] = await Promise.all([fetch(performance.getEntriesByType('resource').find(e => e.name.includes('/words.')).name).then(r => r.json()).then(d => d.words), fetch(performance.getEntriesByType('resource').find(e => e.name.includes('/phrases.')).name).then(r => r.json())]);
  const names = words.filter((w, i) => i % 12 === 0).map(w => w.term), first = () => names.map(n => search(words, n)[0].term);
  for (const t in df) delete df[t]; todo = [...words]; heard = null; const before = first(); await new Promise(done => hear(words, said, done)); const after = first();
  const told = words.filter((w, i) => i % 12 === 0).map(w => [said[w.id].split(/[;|]/)[0].trim(), w.id]);
  return [names.filter((n, i) => before[i] !== after[i]), told.filter(([p, id]) => !search(words, p).slice(0, 5).some(w => w.id === id)).map(([p]) => p),
    words.flatMap(w => w.aka || []).filter(a => { const w = search(words, a)[0]; return ![w.term, ...w.aka || []].some(n => n.toLowerCase() === a.toLowerCase()); }),
    words.flatMap(w => [...w.term.matchAll(/\(([A-Z][A-Za-z]*[A-Z][A-Za-z]*)\)/g)].map(m => m[1])).filter(a => !search(words, a)[0].term.includes(`(${a})`)),
    [...new Set(words.flatMap(w => w.def.match(/\b[A-Z]{3,}\b/g) || []))].filter(a => { const has = k => words.filter(w => new RegExp(`\\b${a}\\b`, "i").test(w[k])).map(w => w.id), uses = has("def");
      return !STOP.has(a.toLowerCase()) && !has("term").length && !search(words, a).some(w => uses.includes(w.id)); })];
}
