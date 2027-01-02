/* Offline is a choice: in a browser tab nothing is saved until somebody turns it on. This is the part without a button. The page with the button calls:
     offline.isOn()             whether somebody chose it in this browser. True in the installed app
     await offline.isSaved()    whether a whole copy is there. False while it is still saving, and when the browser threw the copy away
     await offline.turnOn()     saves the library. True when all of it is there, false when it was turned off in the meantime. Fails when it could not be saved,
                                and then it is off again. Takes as long as the download, at most 3 minutes
     await offline.turnOff()    deletes what was saved, after 3 seconds in the background. False when the copy stays, because Speak Engineer is also installed here
     offline.can                false when it can't be done, in this browser or because it is off for everybody (offline.yaml): show no button
     offline.size               how much is downloaded, such as "1.6 MB"
     offline.looked             true once this visit has brought the copy up to date, or begun to
     offline.saving             true while it does that
     offline.limit              how long turnOn() may take, in milliseconds. The checks don't wait for 3 minutes
     offline.always             true in the installed app, which always saves the library (app.js): show no button there either
   The choice is kept in this browser. Every visit to the library brings the copy up to date, or deletes what was left of it. */
"use strict";
const offline = (() => {
  const root = new URL("./", document.currentScript.src), KEY = "se-offline", OURS = /^(speak-engineer|se)-[0-9a-f]{10}$/, APP = "speak-engineer-app", SEEN = new URL("opened", root);
  const can = __OFFLINE__ && "serviceWorker" in navigator && "caches" in window, always = !!navigator.standalone || matchMedia("(display-mode:standalone)").matches;
  const choice = () => { try { return localStorage.getItem(KEY); } catch { return null; } };
  const chosen = () => choice() === "on";
  const choose = how => { try { localStorage.setItem(KEY, how); } catch { } return choice() === how; };
  const after = ms => new Promise(done => setTimeout(done, ms));
  const mine = async () => { const r = await navigator.serviceWorker.getRegistration(root); return r && r.scope === root.href ? r : null; };  // and not that of another site on this domain
  const there = async () => (await caches.keys()).some(k => OURS.test(k));
  /* When another tab turned it on, Safari tells this one only that the service worker is in charge, and not that it is there. */
  const works = async () => !!(await mine())?.active || navigator.serviceWorker.controller?.scriptURL === new URL("sw.js", root).href;
  const isSaved = async () => can && await works() && await there();
  /* The installed app says here when it was last used (app.js too), because nothing tells us when somebody removes it. After 60 days without it, its copy may go. */
  const opened = async () => (await caches.open(APP)).put(SEEN, new Response(Date.now()));
  const installed = async () => Date.now() - await (await caches.match(SEEN, { cacheName: APP }))?.text() < 60 * 864e5;
  const ended = worker => new Promise(done => {
    const look = () => { if (worker.state === "activated" || worker.state === "redundant") done(); };
    worker.addEventListener("statechange", look); look();
  });
  /* Somebody who turns it off and on again without leaving the page gets the same service worker back, which has nothing left. So it is asked to save. */
  const ask = worker => new Promise(done => { const { port1, port2 } = new MessageChannel(); port1.onmessage = done; worker.postMessage("save", [port2]); });

  const save = async () => {
    const r = await navigator.serviceWorker.register(new URL("sw.js", root), { updateViaCache: "none" }), busy = r.installing || r.waiting;
    if (busy) await ended(busy);
    if (r.active && !await there()) await Promise.race([ask(r.active), after(60e3)]);
    if (!await isSaved()) throw Error("The library could not be saved.");
  };
  const remove = async () => {
    if (chosen()) return true;  // turned on again in the meantime
    if (await installed()) return false;  // in Chrome, the installed app and the tabs share one copy
    await caches.delete(APP);
    const clear = async () => { for (const k of await caches.keys()) if (OURS.test(k)) await caches.delete(k); };
    const r = await mine(), busy = r?.installing;
    if (r) await r.unregister();
    await clear();
    if (busy) { await ended(busy); await clear(); }  // it was still saving
    return true;
  };
  /* One after the other, in all tabs together: on and off at the same time would undo each other. A tab where it hangs does not hold up the others for longer than the limit. */
  let line = Promise.resolve();
  const limited = job => Promise.race([job(), after(it.limit).then(() => { throw Error("The connection is too slow to save the library."); })]);
  const alone = job => navigator.locks ? navigator.locks.request(KEY, () => limited(job)) : limited(job);
  const next = job => { const done = line.then(() => alone(job)); line = done.catch(() => { }); return done; };

  const turnOn = async () => {
    const first = choice() === null;
    if (!can || !choose("on")) throw Error("This browser does not save anything.");
    try {
      await next(async () => {
        if (first && await mine() && !await caches.has(APP)) await opened();  // nobody chose it, and it is there: it belongs to an app from before January 2027
        if (chosen()) await save();
      });
    } catch (e) {
      await after(100);  // somebody who leaves the page while it saves ends up here too, and then nothing may be turned off: the next page goes on with it
      if (chosen()) await turnOff();
      throw e;
    }
    return chosen();
  };
  const turnOff = async () => { choose("off"); return can ? Promise.race([next(remove), after(3000).then(() => true)]) : true; };
  const keep = async () => {
    it.looked = true; if (!can || always || !choice()) return;
    it.saving = chosen(); await next(chosen() ? save : remove).catch(() => { }); it.saving = false;
  };
  addEventListener("online", () => { if (it.looked && !it.saving) keep(); });  // what could not be saved without a connection
  const it = { limit: 180e3, can, always, size: "__SIZE__", turnOn, turnOff, keep, isSaved, isOn: () => can && (always || chosen()) };
  return it;
})();
