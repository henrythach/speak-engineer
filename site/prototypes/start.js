/* The overview page and the bar that switches between prototypes. */
{
  const app = $("#app"), bar = $("#switch"); let cur = null;
  const overview = {
    key: "all", mount(el) {
      el.innerHTML = `<main><h1>Five ways into the word library</h1><p class="lede">Each one is a working prototype with all ${SE.words.length.toLocaleString("en")} words. Open one, browse, search and take its test. The bar at the bottom moves you between them.</p>
        <ol>${SE.protos.map((p, i) => `<li><a href="#${p.key}"><img src="shots/${p.key}.jpg" alt="" width="720" height="480"><div><h2>${i + 1}. ${p.name}</h2><p class="pitch">${p.pitch}</p><p>${p.how}</p><p><b>Self-test:</b> ${p.test}</p><p>${p.best}</p><p class="cost"><b>Trade-off:</b> ${p.cost}</p></div></a></li>`).join("")}</ol></main>`;
    }, open() { }
  };
  const route = () => {
    const { p, sub } = SE.route(), next = SE.protos.find(x => x.key === p) || overview;
    if (next !== cur) { cur?.unmount?.(); app.replaceChildren(); app.className = "p-" + next.key; cur = next; scrollTo(0, 0); next.mount(app); }
    next.open(SE.byId[sub] || !sub || /^(topic|quiz)-/.test(sub) && SE.topicBy[sub.replace(/^(topic|quiz)-/, "")] || sub === "quiz" || sub === "browse" ? sub : "");
    $$("a", bar).forEach(a => a.toggleAttribute("aria-current", a.dataset.k === next.key));
  };
  const get = f => fetch(f).then(r => { if (!r.ok) throw Error(f); return r.json(); });
  Promise.all([get("words.json"), get("topics.json")]).then(([w, t]) => {
    SE.words = w; SE.topics = t; w.forEach(x => SE.byId[x.id] = x); t.forEach(x => SE.topicBy[x.slug] = x); SE.buildIndex();
    bar.innerHTML = `<a href="#all" data-k="all" aria-label="All five">All</a>` + SE.protos.map((p, i) => `<a href="#${p.key}" data-k="${p.key}" aria-label="${i + 1}, ${p.name}"><i>${i + 1}</i><span>${p.name}</span></a>`).join("");
    addEventListener("hashchange", route); route();
  }).catch(() => { app.innerHTML = `<p class="wait">The words did not load. Check your connection and reload the page.</p>`; });
}
