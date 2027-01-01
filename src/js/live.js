/* Only `speak serve` adds this to a page, on its way to the browser. It is never in the website itself. */
(() => {
  const root = document.documentElement, KEY = "speak-live";
  let mine = document.querySelector("meta[name=build]")?.content, box, touched = false;

  /* Back where you were after a reload. The library has only its first topic at first, so wait until its list is complete,
     and until no height in it is a guess (.rough). */
  const parts = () => [document.scrollingElement, document.querySelector("#l-pane"), document.querySelector("dialog[open]")];
  const at = JSON.parse(sessionStorage.getItem(KEY) || "null"); sessionStorage.removeItem(KEY);
  if (at && at.page === location.href) {
    ["pointerdown", "touchstart", "keydown", "wheel"].forEach(n => addEventListener(n, () => { touched = true; }, { passive: true, capture: true, once: true }));
    const until = Date.now() + 5000, back = () => {
      if (touched) return;
      if ((document.readyState !== "complete" || document.querySelector("#l-list[aria-busy], #l-list .items.rough")) && Date.now() < until) { setTimeout(back, 50); return; }
      parts().forEach((p, k) => p?.scrollTo({ top: at.top[k], behavior: "instant" }));
    };
    back();
  }

  const say = (text, bad) => {
    box?.remove(); box = null;
    if (!text) return;
    box = document.createElement("pre"); box.id = "speak-live"; box.textContent = text; box.setAttribute("role", bad ? "alert" : "status");
    box.style.cssText = `all:initial;position:fixed;inset:auto 12px 12px;box-sizing:border-box;max-height:60vh;overflow:auto;padding:14px 16px;border-radius:10px;background:${bad ? "#7f1d1d" : "#1e293b"};color:#fff;font:14px/1.5 system-ui,sans-serif;white-space:pre-wrap;overflow-wrap:anywhere;z-index:2147483647`;
    (document.body || root).append(box);
    /* above an open word too */
    if (box.showPopover) { box.popover = "manual"; box.showPopover(); }
  };

  /* A browser opens only six connections to one server, so a tab that you don't see lets go of its own. */
  let line;
  const listen = () => {
    line?.close(); line = null;
    if (document.hidden) return;
    line = new EventSource("/__live");
    line.onmessage = e => {
      const now = JSON.parse(e.data);
      mine ??= now.build;
      if (now.build && now.build !== mine) {
        line.close();
        sessionStorage.setItem(KEY, JSON.stringify({ page: location.href, top: parts().map(p => p?.scrollTop || 0) }));
        location.reload();
      } else say(now.said, now.bad);
    };
    line.onerror = () => { if (line?.readyState === 2) setTimeout(listen, 300); };
  };
  document.addEventListener("visibilitychange", listen);
  addEventListener("pagehide", () => line?.close());
  addEventListener("pageshow", e => { if (e.persisted) listen(); });
  listen();
})();
