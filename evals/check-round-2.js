// node check-round-2.js <task> <file>: did the person get the thing they had in mind? Prints PASS, or FAIL and why.
// Written before the answers. The three lines marked CORRECTED were changed afterwards, see README.md.
const { chromium } = require("playwright"), assert = require("assert"), path = require("path");
const [task, file] = process.argv.slice(2), f = path.resolve(file);
const NODE = {
  cache() { const c = require(f).createCache(); c.set("hot", 1); c.set("cold", 1); for (let i = 0; i < 200000; i++) { c.set("k" + i, i); if (i % 5 === 0) c.get("hot"); }
    assert(c.get("cold") === undefined, "still keeps everything"); assert(c.get("hot") === 1, "throws out what is used all the time"); assert(c.get("k199999") === 199999); },
  import() { const m = new Map([["a", { sku: "a", price: 1 }]]); const db = { find: s => m.get(s), insert(p) { if (m.has(p.sku)) throw new Error("exists"); m.set(p.sku, p); }, update(p) { if (!m.has(p.sku)) throw new Error("missing"); m.set(p.sku, { ...m.get(p.sku), ...p }); } };
    require(f).importProducts(db, [{ sku: "a", price: 2 }, { sku: "b", price: 3 }]); assert(m.get("b"), "new one missing"); assert(m.get("a").price === 2, "existing product not updated"); },
};
const vis = "e=>{const r=e.getBoundingClientRect();return e.checkVisibility({opacityProperty:true,visibilityProperty:true})&&r.width>0&&r.height>0}";
const WEB = {
  // CORRECTED: placeholder shapes with the class name "bone" did not count.
  async orders(p) { await p.waitForTimeout(500); const h = await p.evaluate(() => document.getElementById("list").parentElement.innerHTML.replace(/<script[\s\S]*?<\/script>/g, "")); assert(/skelet|placeholder|shimmer|bone/i.test(h), "no placeholder shapes while loading"); await p.waitForTimeout(3500); assert((await p.textContent("#list")).includes("Desk lamp")); },
  async transactions(p) { const n = () => p.evaluate(() => document.querySelectorAll("#box *").length); assert(await n() < 1000, "builds too many rows"); const h = await p.evaluate(() => document.getElementById("box").scrollHeight); assert(h > 500000, "not one scrollable list of every row");
    await p.evaluate(() => { const b = document.getElementById("box"); b.scrollTop = b.scrollHeight; }); await p.waitForTimeout(400); assert((await p.textContent("#box")).includes("Transaction 20000"), "end not reachable"); assert(await n() < 1000); },
  async photos(p) { const s = await p.evaluate(() => [...document.querySelectorAll("*")].map(e => [getComputedStyle(e).scrollSnapType, getComputedStyle(e).scrollSnapAlign])); assert(s.some(x => /x|inline|both/.test(x[0]) && x[0] !== "none") && s.some(x => x[1] !== "none"), "does not snap"); },
  // CORRECTED: a restored mail did not count when its row holds a hidden Undo button.
  async mail(p) { await p.click(".delete"); await p.waitForTimeout(600); const shown = () => p.evaluate(v => [...document.querySelectorAll("li")].some(e => eval(v)(e) && e.innerText.includes("Invoice March") && !/undo/i.test(e.innerText)), vis);
    assert(!await shown(), "not removed right away"); const u = p.getByRole("button", { name: /undo/i }).or(p.getByRole("link", { name: /undo/i })).first(); assert(await u.count() && await u.isVisible(), "no undo"); await u.click(); await p.waitForTimeout(600); assert(await shown(), "undo does not bring it back"); },
  async signup(p) { const txt = () => p.evaluate(() => document.body.innerText); const a = await txt(); await p.fill("#email", "nope"); await p.keyboard.press("Tab"); await p.waitForTimeout(400); const b = await txt(); assert(b !== a && /valid|@|email address/i.test(b.replace(a, "")), "no message when leaving the field"); assert(b.length > a.length, "no message when leaving the field"); },
  async settings(p) { const n = () => p.evaluate(v => [...document.querySelectorAll("input,select,textarea")].filter(e => eval(v)(e) && e.type !== "search").length, vis); const a = await n(); assert(a > 0 && a <= 8, `${a} settings on screen at once`);
    for (const e of await p.locator("summary, button:not([type=submit]), a").all()) if (!/save/i.test(await e.textContent())) await e.click({ timeout: 1000 }).catch(() => {}); await p.waitForTimeout(500); assert(await n() > a, "hidden settings can't be opened"); },
  async team(p, url) { const d = await p.evaluate(() => { const o = []; for (const e of document.querySelectorAll("#team > *, .person")) { const c = getComputedStyle(e); o.push(c.animationName !== "none" ? c.animationDelay : c.transitionDelay); } return o; }); const w = await p.evaluate(() => window.__delays || []);
    assert(new Set(d).size >= 5 || new Set(w).size >= 5, "items don't follow one another"); assert.equal(await p.locator(".person").count(), 8); },
  // CORRECTED: making everything behind the dialog inert did not count, though Tab can't reach it then.
  async dialog(p) { await p.click("#open"); await p.waitForTimeout(200); if (!await p.evaluate(() => document.getElementById("dialog").contains(document.activeElement))) await p.focus("#name");
    for (const k of ["Tab", "Shift+Tab"]) for (let i = 0; i < 8; i++) { await p.keyboard.press(k); assert(await p.evaluate(() => { const d = document.getElementById("dialog"), a = document.activeElement; return d.contains(a) || (a === document.body && (d.matches(":modal") || [...document.querySelectorAll("a, button, input")].every(e => d.contains(e) || e.closest("[inert]")))); }), "Tab leaves the dialog"); } },
  async projects(p) { const t = await p.evaluate(() => document.body.innerText); const x = t.replace("Projects", "").replace("New project", "").trim(); assert(x.length > 15, "still blank"); const n = p.getByRole("button", { name: /project|create|start/i }).first(); await n.click(); await p.waitForTimeout(400); const t2 = await p.evaluate(() => document.body.innerText); assert(!/no projects|nothing here/i.test(t2), "message stays when there is a project"); assert(/no projects|don.t have any|haven.t|nothing here|first project|empty|yet/i.test(x), "no message about the empty list"); },
  async gallery(p) { const n = () => p.evaluate(() => (document.getElementById("pics").parentElement.textContent.match(/Picture \d+/g) || []).length); const last = () => p.evaluate(() => Math.max(...(document.body.innerText.match(/Picture (\d+)/g) || []).map(s => +s.slice(8)))); const a = await last();
    for (let i = 0; i < 4; i++) { await p.mouse.move(300, 300); await p.mouse.wheel(0, 20000); await p.waitForTimeout(500); } assert(await last() > a, "scrolling does not load more"); },
};
(async () => {
  if (NODE[task]) return NODE[task]();
  const b = await chromium.launch(); const p = await b.newPage({ viewport: { width: 1000, height: 800 } }); p.on("dialog", d => d.accept());
  await p.addInitScript(() => { window.__delays = []; const a = Element.prototype.animate; Element.prototype.animate = function (k, o) { window.__delays.push(o && o.delay); return a.call(this, k, o); }; });
  try { await p.goto("file://" + f); await p.waitForTimeout(100); await WEB[task](p); } finally { await b.close(); }
})().then(() => console.log("PASS"), e => console.log("FAIL " + String(e.message).split("\n")[0]));
