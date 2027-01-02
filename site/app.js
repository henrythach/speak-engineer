/* Only for people who opened Speak Engineer from their home screen (partials.html loads it for nobody else).
   It keeps a copy for when there is no connection (sw.js), also of the front page alone, and picks up a new version while the app stays open:
   an app on a phone can sleep for days without loading its page again, and has no reload button. */
"use strict";
{
  const root = new URL("./", document.currentScript.src), AWAY = 60e3;
  /* Tells sw.js that this is an app, and offline.js when it was last used. */
  const used = () => { if ("caches" in window) caches.open("speak-engineer-app").then(c => c.put(new URL("opened", root), new Response(Date.now()))).catch(() => { }); };
  if ("serviceWorker" in navigator) addEventListener("load", () => {
    used();
    navigator.serviceWorker.register(new URL("sw.js", root), { updateViaCache: "none" }).catch(() => { });
  });

  /* Back after a minute or more: is the site newer than this page? Then load it, unless you are already doing something. In that case, next time. */
  const build = document.querySelector("meta[name=build]").content;
  let left = 0, touched = false;
  ["pointerdown", "touchstart", "keydown", "wheel"].forEach(n => addEventListener(n, () => { touched = true; }, { passive: true, capture: true }));
  document.addEventListener("visibilitychange", async () => {
    if (document.hidden) { left = Date.now(); return; }
    used();
    if (Date.now() - left < AWAY) return;
    touched = false;
    try {
      const r = await fetch(location.pathname, { cache: "no-cache" }), now = r.ok && /<meta name="build" content="(\w+)"/.exec(await r.text());
      if (now && now[1] !== build && !touched && !document.hidden) { sessionStorage.setItem("se-at", scrollY); location.reload(); }
    } catch { }  // no connection: stay as we are
  });

  /* After such a reload the library has only its first topic at first, so the browser can't go back to where you were. Do it once the list is complete. */
  const back = () => {
    const at = sessionStorage.getItem("se-at"), list = document.querySelector("#l-list"); sessionStorage.removeItem("se-at");
    if (!at || !list) return;
    const go = () => { if (list.hasAttribute("aria-busy")) return; watch.disconnect(); if (!touched) scrollTo(0, at); }, watch = new MutationObserver(go);
    watch.observe(list, { attributeFilter: ["aria-busy"] }); go();
  };
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", back); else back();

  /* The strip behind the clock and battery has the colour of the page, also after the light and dark button. */
  const strip = document.createElement("meta"); strip.name = "theme-color"; document.head.append(strip);
  const paint = () => { if (document.body) strip.content = getComputedStyle(document.body).backgroundColor; };
  new MutationObserver(paint).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", paint);
  paint(); addEventListener("load", paint);
}
