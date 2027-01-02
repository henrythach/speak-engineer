/* Lets the site open without a connection, in a browser tab and as an installed app. library.js starts it for everybody who opens the library, and app.js for the installed app.
   It can't bring back an old page: pages always come from the internet, and the saved copy is used only when that fails.
   The other files carry a fingerprint of their content in their name, so a saved one is never out of date.
   src/site.rs fills in the names. Every build is saved whole, next to the one in use, and takes over once it is complete.
   Never just delete or rename this file: everybody would keep the last one. To stop, turn it off in site/offline.yaml, which publishes sw-off.js in its place.
   When something here goes wrong, the answer has to be what the browser would do without it: ask the internet. */
"use strict";
const CACHE = "se-__BUILD__", PAGES = __PAGES__, FILES = __FILES__;
const APP = "speak-engineer-app";  // app.js makes this empty cache, so that we know that the site is installed here
const root = registration.scope, saved = new Set(FILES);

addEventListener("install", e => e.waitUntil((async () => {
  const cache = await caches.open(CACHE), missing = [];
  await Promise.all(FILES.map(async f => { const had = await caches.match(root + f); if (had) await cache.put(root + f, had); else missing.push(root + f); }));
  await cache.addAll(missing);
  await skipWaiting();
})()));

addEventListener("activate", e => e.waitUntil((async () => {
  for (const k of await caches.keys()) if (k.startsWith("se-") && k !== CACHE) await caches.delete(k);
  await clients.claim();
})()));

/* A tab asks as it would without us: a page from a few minutes ago opens at once. An installed app has no reload button, so there "no-cache" asks the server every time. */
const open = async request => fetch(await caches.has(APP).catch(() => false) ? new Request(request, { cache: "no-cache" }) : request);
const kept = url => caches.match(url).catch(() => { });

addEventListener("fetch", e => {
  const { request } = e, url = request.url.split(/[?#]/)[0];
  if (request.method !== "GET" || !url.startsWith(root)) return;
  const path = url.slice(root.length);
  const word = /^words\/([\w-]+)\/$/.exec(path);
  /* The page of one word is not saved. Without a connection the saved library opens that word. */
  if (request.mode === "navigate" && word) e.respondWith(open(request).catch(() => Response.redirect(`${root}words/#${word[1]}`)));
  else if (request.mode === "navigate" && path in PAGES) e.respondWith(open(request).catch(async err => { const page = await kept(root + PAGES[path]); if (page) return page; throw err; }));
  else if (saved.has(path)) e.respondWith(kept(url).then(r => r || fetch(request)));
});
