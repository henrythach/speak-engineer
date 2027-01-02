/* The way out. It takes the place of sw.js when site/offline.yaml says "off": it deletes everything that was saved on this device, and then itself.
   Every browser that has a service worker of this site asks for sw.js again with each page it opens, past every cache and past the service worker itself, so one visit is enough,
   unless the service worker before it hangs: then the browser first gives up on that one, which takes some minutes.
   Never add anything that answers requests here: this has to work when everything else is broken. */
"use strict";
addEventListener("install", () => skipWaiting());
addEventListener("activate", e => e.waitUntil((async () => {
  for (const k of await caches.keys()) if (/^(speak-engineer|se)-([0-9a-f]{10}|app)$/.test(k)) await caches.delete(k);
  await registration.unregister();
})()));
