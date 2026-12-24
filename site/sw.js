/* Lets the installed app open without a connection. Only app.js starts it, so a visitor in a normal browser tab never gets it.
   It can't bring back an old page: pages always come from the internet, and the saved copy is used only when that fails.
   The other files carry a fingerprint of their content in their name, so a saved one is never out of date.
   make_site.py fills in the names. Every build is saved whole, next to the one in use, and takes over once it is complete.
   Never just delete this file: installed apps would keep the last one. To stop, publish one that deletes the "se-" caches and unregisters itself. */
"use strict";
const CACHE = "se-__BUILD__", PAGES = __PAGES__, FILES = __FILES__;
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

addEventListener("fetch", e => {
  const { request } = e, url = request.url.split(/[?#]/)[0];
  if (request.method !== "GET" || !url.startsWith(root)) return;
  const path = url.slice(root.length);
  /* "no-cache" also asks the server again when the browser still holds a page from a few minutes ago. */
  const word = /^words\/([\w-]+)\/$/.exec(path);
  /* The page of one word is not saved. Without a connection the saved library opens that word. */
  if (request.mode === "navigate" && word) e.respondWith(fetch(new Request(request, { cache: "no-cache" })).catch(() => Response.redirect(`${root}words/#${word[1]}`)));
  else if (request.mode === "navigate" && path in PAGES) e.respondWith(fetch(new Request(request, { cache: "no-cache" })).catch(async err => { const page = await caches.match(root + PAGES[path]); if (page) return page; throw err; }));
  else if (saved.has(path)) e.respondWith(caches.match(url).then(r => r || fetch(request)));
});
