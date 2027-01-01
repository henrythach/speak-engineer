// Follows the toolbar for a second, on every frame, while something else happens.
() => { const t = document.querySelector("#l-tools"), top = () => t.getBoundingClientRect().top, from = top(); window.moved = 0;
  const end = performance.now() + 1000, f = () => { window.moved = Math.max(window.moved, Math.abs(top() - from)); performance.now() < end ? requestAnimationFrame(f) : window.watched = true; }; f(); }
