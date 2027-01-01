// Whether fonts and the pictures on screen are there, and everything that moves once has finished moving.
() => document.fonts.status === "loaded" && (!document.querySelector("#l-list") || document.querySelector("#l-list:not([aria-busy]) .it")) && !document.querySelector(".hero:not(.ready), .settling")
      && [...document.querySelectorAll("[data-art]")].every(p => { const r = p.getBoundingClientRect(); return !r.width || r.bottom < 0 || r.top > innerHeight || p.closest("[inert]") || p.firstChild; })
      && document.getAnimations().every(a => a.playState !== "running" || a.effect.getComputedTiming().iterations === Infinity || a.timeline !== document.timeline)
