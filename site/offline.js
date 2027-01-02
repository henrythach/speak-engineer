/* Offline is a choice: in a browser tab nothing is saved until somebody turns it on. This is the part without a button. The page with the button calls:
     await offline.isOn()       whether the library is saved here, or is going to be
     await offline.turnOn()     saves it, and is done when all of it is there. Fails when it could not be saved, and then it is off again
     await offline.turnOff()    deletes everything that was saved
     offline.can                false in a browser that can't do this: show no button
     offline.always             true in the installed app, which always saves it (app.js): show no button there either
   The choice is kept in this browser. Every visit to the library keeps the copy up to date, and brings it back when the browser threw it away. */
"use strict";
const offline = (() => {
  const root = new URL("./", document.currentScript.src), KEY = "se-offline", OURS = /^(speak-engineer|se)-([0-9a-f]{10}|app)$/;
  const can = "serviceWorker" in navigator && "caches" in window, always = !!navigator.standalone || matchMedia("(display-mode:standalone)").matches;
  const chosen = () => { try { return localStorage.getItem(KEY) === "on"; } catch { return false; } };
  const choose = on => { try { if (on) localStorage.setItem(KEY, "on"); else localStorage.removeItem(KEY); } catch { } };
  const start = () => navigator.serviceWorker.register(new URL("sw.js", root), { updateViaCache: "none" });
  const mine = async () => { const r = await navigator.serviceWorker.getRegistration(root); return r && r.scope === root.href ? r : null; };  // and not that of another site on this domain
  const ended = worker => new Promise(done => {
    const look = () => { if (worker.state === "activated" || worker.state === "redundant") done(worker.state); };
    worker.addEventListener("statechange", look); look();
  });
  const there = async () => (await caches.keys()).some(k => OURS.test(k) && !k.endsWith("-app"));
  /* Somebody who turns it off and on again without leaving the page gets the same service worker back, which has nothing left. So it is asked to save. */
  const ask = worker => new Promise(done => { const { port1, port2 } = new MessageChannel(); port1.onmessage = e => done(e.data); worker.postMessage("save", [port2]); });
  const save = async () => {
    const r = await start(), busy = r.installing || r.waiting; if (busy) await ended(busy);
    if (r.active && !await there()) await ask(r.active);
    if (!await there()) throw Error("The library could not be saved.");
  };
  const clear = async () => { for (const k of await caches.keys()) if (OURS.test(k)) await caches.delete(k); };

  const turnOff = async () => {
    choose(false); if (!can) return;
    const r = await mine(), busy = r && r.installing;
    if (r) await r.unregister();
    await clear();
    if (busy) { await ended(busy); if (!chosen()) await clear(); }  // it was still saving
  };
  const turnOn = async () => {
    choose(true);
    try {
      await save();
      if (!chosen()) await turnOff();  // turned off in the meantime
    } catch (e) { await turnOff(); throw e; }
  };
  return {
    can, always, turnOn, turnOff,
    isOn: async () => always || can && (chosen() || !!(await mine())?.active),
    keep: () => { if (can && !always && chosen()) save().then(() => { if (!chosen()) return turnOff(); }).catch(() => { }); },
  };
})();
