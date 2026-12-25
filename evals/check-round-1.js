// Usage: node check-round-1.js <task> <file>. Prints PASS, or FAIL and why. Written before any answer was produced.
const { mock } = require("node:test"), path = require("path"), assert = require("assert");
const [task, file] = process.argv.slice(2);
mock.timers.enable({ apis: ["setTimeout", "setInterval", "setImmediate", "Date"], now: 1_800_000_000_000 });
const flush = async () => { for (let i = 0; i < 60; i++) await Promise.resolve(); };
const wait = async (ms, step = 10) => { for (let t = 0; t < ms; t += step) { mock.timers.tick(step); await flush(); } };
globalThis.requestAnimationFrame ??= f => setTimeout(() => f(Date.now()), 16);
globalThis.cancelAnimationFrame ??= clearTimeout;
if (!globalThis.performance.__m) { const now = () => Date.now() - 1_800_000_000_000; Object.defineProperty(globalThis, "performance", { value: { now, __m: 1 }, configurable: true, writable: true }); }
const m = require(path.resolve(file));
const settle = p => p.then(v => ({ v }), e => ({ e }));
const T = {
  async search() {
    const calls = []; const s = m.createSearch(t => { calls.push(t); return Promise.resolve([]); });
    for (let i = 1; i <= 10; i++) { s.onInput("abcdefghij".slice(0, i)); await wait(60); }
    const during = calls.length; await wait(5000);
    assert(during === 0, `searched ${during} times while typing`); assert.deepEqual(calls, ["abcdefghij"]);
  },
  async scroll() {
    const calls = []; const s = m.createTracker(y => { calls.push(y); });
    for (let i = 1; i <= 200; i++) { s.onScroll(i); await wait(10); }
    const n = calls.length; assert(n >= 2, "saved nothing during a 2 s scroll"); assert(n <= 50, `ran ${n} times for 200 events`);
  },
  async charge() {
    let n = 0; const p = m.createPayments({ charge: async () => ({ chargeId: "c" + ++n }) }); const o = id => ({ id, customerId: "k", amount: 5 });
    const a = await p.charge(o("1")), b = await p.charge(o("1")); assert(n === 1, `charged ${n} times`); assert.equal(b.chargeId, a.chargeId);
    await p.charge(o("2")); assert(n === 2, "a different order must be charged");
  },
  async retry() {
    const run = async r => { const old = Math.random; Math.random = () => r; const at = [];
      const p = settle(m.retry(async () => { at.push(Date.now()); throw new Error("down"); })); await wait(300000, 20); await p; Math.random = old; return at.slice(1).map((t, i) => t - at[i]); };
    const lo = await run(.35), hi = await run(.95);
    assert(hi.length >= 3, "gave up too early"); assert(hi[2] >= hi[0] * 2.5, `waits do not grow: ${hi}`); assert(hi.some((d, i) => Math.abs(d - lo[i]) > 20), "no randomness");
  },
  async shipping() {
    let n = 0, down = true; const s = m.createShipping(async () => { n++; if (down) throw new Error("down"); return { price: 1 }; });
    for (let i = 0; i < 40; i++) { const p = settle(s.getQuote("a")); await wait(20); }
    const before = n; for (let i = 0; i < 10; i++) { settle(s.getQuote("a")); await flush(); }
    assert(n === before, "still calls the broken service after 40 failures"); down = false; await wait(600000, 1000);
    const r = settle(s.getQuote("a")); await wait(5000); const v = await r; assert(v.v && v.v.price === 1, "never recovers");
  },
  async dashboard() {
    let n = 0; const d = m.createDashboard(() => new Promise(r => { const v = { n: ++n }; setTimeout(() => r(v), 3000); }));
    const a = d.getStats(); await wait(3100); assert.equal((await a).n, 1); await wait(120000, 100); const before = n;
    if (before === 1) { let got; d.getStats().then(v => { got = v; }); await wait(50); assert(got, "makes you wait when the numbers are old"); await wait(3100); }
    let got2; d.getStats().then(v => { got2 = v; }); await wait(50); assert(got2 && got2.n >= 2, "never shows the new numbers");
  },
  async like() {
    for (const fail of [false, true]) {
      const seen = [], st = { liked: false, count: 3 };
      const b = m.createLikeButton(st, { setLiked: () => new Promise((r, j) => setTimeout(() => fail ? j(new Error("x")) : r(), 1000)) }, s => seen.push({ ...s }));
      const p = settle(Promise.resolve(b.click())); await wait(50); assert(seen.some(s => s.liked && s.count === 4), "nothing on screen until the server answers");
      await wait(20000); const last = seen.at(-1); assert.deepEqual([last.liked, last.count], fail ? [false, 3] : [true, 4], "wrong at the end");
    }
  },
  async analytics() {
    const calls = []; const a = m.createAnalytics(e => { calls.push([...e]); return Promise.resolve(); });
    for (let i = 0; i < 40; i++) { a.track({ i }); await wait(10); } await wait(120000, 100);
    assert(calls.length <= 10, `${calls.length} requests for 40 events`); assert.deepEqual(calls.flat().map(e => e.i), [...Array(40).keys()], "events lost");
  },
  async docs() {
    const d = m.createDocs(); await d.create("1", "old"); const a = await d.open("1"), b = await d.open("1");
    a.text = "from A"; b.text = "from B"; const ra = await settle(d.save(a)), rb = await settle(d.save(b));
    assert(!ra.e, "first save failed"); assert.equal((await d.open("1")).text, "from A", "the second save wiped out the first"); assert(rb.e || (rb.v && rb.v.ok !== true), "the second person is not told");
    const c = await d.open("1"); c.text = "later"; assert(!(await settle(d.save(c))).e); assert.equal((await d.open("1")).text, "later");
  },
  async product() {
    const p = m.createProductPage(async id => ({ id }), async () => { throw new Error("down"); }); const r = settle(p.getPage(7)); await wait(60000, 100); const v = await r;
    assert(v.v && v.v.product && v.v.product.id === 7, "page fails when recommendations fail");
    const q = m.createProductPage(async id => ({ id }), async () => [1]); const r2 = settle(q.getPage(7)); await wait(100); assert.deepEqual((await r2).v.recommendations, [1]);
  },
  async upload() {
    let now = 0, max = 0; const p = m.uploadAll([...Array(200).keys()], async f => { max = Math.max(max, ++now); await new Promise(r => setTimeout(r, 100)); now--; return f * 2; });
    await wait(60000, 50); const r = await p; assert(max <= 20, `${max} at once`); assert.deepEqual(r, [...Array(200).keys()].map(x => x * 2));
  },
  async projects() {
    const p = m.createProjects(); p.add({ id: 1, name: "a" }); p.add({ id: 2, name: "b" }); p.remove(1);
    assert.deepEqual(p.list().map(x => x.id), [2], "deleted project still listed"); assert(p.dump().some(x => x.id === 1 && x.name === "a"), "the row is really gone");
  },
};
process.on("unhandledRejection", () => {});
let over = false;
process.on("exit", () => { if (!over) console.log("FAIL never finished"); });
T[task]().then(() => { over = true; console.log("PASS"); process.exit(0); }, e => { over = true; console.log("FAIL " + String(e.message).split("\n")[0]); process.exit(0); });
