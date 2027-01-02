/* The way out. It takes the place of sw.js when site/offline.yaml says "off": it deletes everything that was saved on this device, and then itself.
   Every browser that has a service worker of this site asks for sw.js again with each page it opens, past every cache and past the service worker itself, so one visit is enough.
   Never add anything that answers requests here: this has to work when everything else is broken. */
"use strict";
addEventListener("install", () => skipWaiting());
addEventListener("activate", e => e.waitUntil((async () => {
  for (const k of await caches.keys()) if (k.startsWith("se-") || k === "speak-engineer-app") await caches.delete(k);
  await registration.unregister();
})()));
