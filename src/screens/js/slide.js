// Counts the different places the list is in on the way, because a jump has none. The page's clock moves 16 ms per frame meanwhile:
// in real time, a busy computer draws so few frames that a slide looks like a jump.
// The same for the mark in the side index, which travels to the topic of the word meanwhile (travel() in library.js).
() => { const seen = new Set([scrollY]), from = performance.now(); let n = 0; window.places = seen; performance.now = () => from + n * 16;
  const side = document.querySelector("#l-index"), marked = () => side.querySelector(":scope > [aria-current]")?.dataset.k; window.was = marked(); window.marks = new Set();
  const f = () => { seen.add(scrollY); n++; const lit = side.querySelector(".lit"); if (lit) window.marks.add(lit.style.clipPath); if (window.places === seen) requestAnimationFrame(f); }; f(); }
