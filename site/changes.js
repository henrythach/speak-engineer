/* What's new. The page is complete without this: every word is a link to the library.
   Here a tap opens the word in place instead, new ones with their picture and redrawn ones with before and now.
   make_site.py names the file with the pictures of a version on its section (data-art). */
"use strict";
{
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = s => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  const root = new URL("./", document.currentScript.src).href, dlg = $("#one"), files = {};
  const load = f => files[f] ||= fetch(root + f).then(r => { if (!r.ok) throw Error(r.status); return r.json(); }).catch(e => { delete files[f]; throw e; });

  /* All, only the deck, or only the website. */
  const pick = $(".pick"); pick.hidden = false;
  pick.addEventListener("click", e => {
    const show = e.target.dataset.show; if (!show) return;
    $$("button", pick).forEach(b => b.setAttribute("aria-pressed", b === e.target));
    $$(".log>section").forEach(s => { s.hidden = show !== "all" && show !== (s.classList.contains("site") ? "site" : "deck"); });
  });

  const frame = svg => `<div class="pic frame">${svg}</div>`;
  let turn = 0;
  const open = async (section, id) => {
    const mine = ++turn;
    let words;
    try { words = await load(section.dataset.art); } catch { location.href = `${root}words/${id}/`; return; }  // the library may have it saved
    if (mine !== turn) return;
    const all = Object.keys(words), i = all.indexOf(id), w = words[id], near = k => all[(i + k + all.length) % all.length], v = $(".when b", section).textContent;
    dlg.innerHTML = `<div class="top"><span>${i + 1} of ${all.length}</span><button type="button" data-x aria-label="Close">×</button></div>
      <article class="one"><p class="tag">${w.before ? "Redrawn" : "New"} in ${v} · ${esc(w.topic)}</p><h2 tabindex="-1">${esc(w.term)}</h2><p class="def">${w.def}</p>${w.why ? `<p class="why">${w.why}</p>` : ""}
      ${w.before ? `<div class="ba"><figure><figcaption>Before</figcaption>${frame(w.before)}</figure><figure><figcaption>Now</figcaption>${frame(w.now)}</figure></div>` : frame(w.now)}
      ${w.here ? `<a href="${root}words/${id}/">Open in the library</a>` : ""}</article>
      <div class="step"><button type="button" data-to="${near(-1)}">← Previous</button><button type="button" data-to="${near(1)}">Next →</button></div>`;
    dlg.section = section;
    if (!dlg.open) dlg.showModal();
    dlg.scrollTop = 0;
  };
  document.addEventListener("click", e => {
    const a = e.target.closest("a[data-id]");
    if (!a || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;  // a new tab gets the library
    e.preventDefault(); open(a.closest("section"), a.dataset.id);
  });
  dlg.addEventListener("click", e => {
    const to = e.target.dataset.to;
    if (to) { const k = $$("[data-to]", dlg).indexOf(e.target); open(dlg.section, to).then(() => $$("[data-to]", dlg)[k]?.focus({ preventScroll: true })); }
    else if (e.target === dlg || e.target.closest("[data-x]")) dlg.close();
  });
  dlg.addEventListener("close", () => { turn++; dlg.replaceChildren(); });
}
