/* Lets the site open without a connection. In a browser tab offline.js starts it, for somebody who turned that on, and app.js does for the installed app.
   It can't bring back an old page: pages always come from the internet, and the saved copy is used only when that fails.
   The other files carry a fingerprint of their content in their name, so a saved one is never out of date. Nothing is saved that does not fit its fingerprint:
   a wrong file would otherwise go along into every later version.
   src/site.rs fills in the names. Every build is saved whole, next to the one in use, and takes over once it is complete.
   Never just delete or rename this file: everybody would keep the last one. To stop, turn it off in site/offline.yaml, which publishes sw-off.js in its place.
   When something here goes wrong, the answer has to be what the browser would do without it: ask the internet. */
"use strict";
const CACHE = "speak-engineer-__BUILD__", PAGES = __PAGES__, FILES = __FILES__;
const APP = "speak-engineer-app";  // app.js makes this empty cache, so that we know that the site is installed here
const OURS = /^(speak-engineer|se)-[0-9a-f]{10}$/;  // "se-" until January 2027. Everything else belongs to another site on this domain
const root = registration.scope;

/* "What's new" is not saved: hardly anybody reads it, and it would be an eighth of the download. */
const font = name => `@font-face{font-family:${name};src:url("${root}${FILES.find(f => f.startsWith(`fonts/${name}`))}")}`;
const LATER = `<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>What's new needs a connection</title>
<style>${font("bricolage")}${font("inter")}:root{color-scheme:light dark;--bg:#fffaf3;--ink:#1c1917;--link:#1d4ed8}@media(prefers-color-scheme:dark){:root:not([data-theme=light]){--bg:#0d1428;--ink:#e9eefb;--link:#a9c2ff}}:root[data-theme=dark]{--bg:#0d1428;--ink:#e9eefb;--link:#a9c2ff}
body{margin:0;min-height:90vh;display:grid;place-content:center;padding:24px;background:var(--bg);color:var(--ink);font:18px/1.5 inter,sans-serif}h1{font:800 32px/1.15 bricolage,sans-serif;margin:0 0 8px}p{margin:0 0 20px}a{color:var(--link)}</style>
<script>try{const t=localStorage.getItem("se-theme");if(t)document.documentElement.dataset.theme=t}catch{}</script>
<h1>What's new needs a connection</h1><p>The library works without one.</p><a href="${root}words/">Open the library</a>`;

const fits = async (f, r) => {
  if (!r || !r.ok) return false;
  /* Virus scanners and company networks may add something to a page on its way. That is fine, as long as it is the page of this version. */
  if (f.endsWith(".html")) return (await r.clone().text()).includes(`<meta name="build" content="${CACHE.slice(-10)}">`);
  const sum = new Uint8Array(await crypto.subtle.digest("SHA-256", await r.clone().arrayBuffer()));
  return f.includes(`.${[...sum.slice(0, 5)].map(b => b.toString(16).padStart(2, "0")).join("")}.`);
};
/* From an earlier version when it is there, and otherwise from the internet: the second time past the browser's own cache. */
const get = async f => {
  for (const ask of [() => caches.match(root + f), () => fetch(root + f), () => fetch(root + f, { cache: "reload" })]) {
    const r = await ask().catch(() => { }); if (await fits(f, r)) return r;
  }
  throw Error(`${f} is not what it should be`);
};

const save = async () => {
  const all = await Promise.all(FILES.map(get)), cache = await caches.open(CACHE);
  await Promise.all(all.map((r, k) => cache.put(root + FILES[k], r))).catch(async e => { await caches.delete(CACHE); throw e; });  // all of it, or nothing
};
addEventListener("install", e => e.waitUntil(save().then(() => skipWaiting())));
/* offline.js asks for it again when everything was deleted while this stayed. */
addEventListener("message", e => { if (e.data === "save") e.waitUntil(save().then(() => e.ports[0].postMessage(true), () => e.ports[0].postMessage(false))); });

/* The version before this one stays: a tab that is still open, or a page that the browser kept for 10 minutes, asks for its files. */
addEventListener("activate", e => e.waitUntil((async () => {
  const old = (await caches.keys()).filter(k => OURS.test(k) && k !== CACHE);
  await Promise.all(old.slice(0, -1).map(k => caches.delete(k)));
  await clients.claim();
})()));

/* A tab asks as it would without us: a page from a few minutes ago opens at once. An installed app has no reload button, so there "no-cache" asks the server every time.
   Nothing may wait long for what is saved: after a moment we go on without it. */
const within = (ms, what) => Promise.race([what.catch(() => { }), new Promise(done => setTimeout(done, ms))]);
const app = () => within(300, caches.has(APP));
const open = async request => fetch(await app() ? new Request(request, { cache: "no-cache" }) : request);
const kept = async url => await within(3000, caches.match(url, { cacheName: CACHE })) || await within(3000, caches.match(url));

addEventListener("fetch", e => {
  const { request } = e, url = request.url.split(/[?#]/)[0];
  if (request.method !== "GET" || !url.startsWith(root)) return;
  const path = url.slice(root.length);
  const word = /^words\/([\w-]+)\/$/.exec(path);
  /* The page of one word is not saved. Without a connection the saved library opens that word. */
  if (request.mode === "navigate" && word) e.respondWith(open(request).catch(() => Response.redirect(`${root}words/#${word[1]}`)));
  else if (request.mode === "navigate" && path in PAGES) e.respondWith(open(request).catch(async err => { const page = await kept(root + PAGES[path]); if (page) return page; throw err; }));
  else if (request.mode === "navigate" && path === "changes/") e.respondWith(open(request).catch(() => new Response(LATER, { status: 503, headers: { "Content-Type": "text/html; charset=utf-8" } })));
  /* Also a file of the version before. */
  else if (/\.[0-9a-f]{10}\.\w+$/.test(path) && !path.startsWith("changes")) e.respondWith(kept(url).then(r => r || fetch(request)));
});
