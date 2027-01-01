// What is wrong with the mark at the side after the slide, or nothing.
() => { const side = document.querySelector("#l-index"), m = side.querySelectorAll("[aria-current]"), n = side.getBoundingClientRect(), r = m[0]?.getBoundingClientRect();
  if (m.length !== 1 || side.querySelector(".lit")) return `${m.length} topics are marked at the side after the slide`;
  if (r.top < n.top - 1 || r.bottom > n.bottom + 1) return "the marked topic at the side is out of sight";
  return window.was && window.was !== m[0].dataset.k && window.marks.size < 4 ? "the mark at the side jumps instead of travelling" : ""; }
