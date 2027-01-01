// An open word covers the whole height, and the whole width on a phone. On a desktop it is the panel on the right.
phone => {
  const s = document.querySelector("dialog[open] .sheet"), e = document.querySelector(s ? "dialog[open] .entry" : "#l-pane .entry"), W = document.documentElement.clientWidth;
  if (!e || !e.checkVisibility()) return ["no word is open"];
  const wrong = [], t = e.querySelector(".term").getBoundingClientRect();
  if (t.top < 0 || t.bottom > innerHeight) wrong.push("the word's name is not on screen when it opens");
  if (!e.querySelector(".pic svg")) wrong.push("the word has no picture");
  if (s) {
    const r = s.getBoundingClientRect();
    if (r.top > 1 || r.bottom < innerHeight - 1 || Math.abs(r.right - W) > 1 || (phone && r.left > 1)) wrong.push(`the open word does not fill the screen: ${[r.left, r.top, r.right, r.bottom].map(Math.round)} on ${W}x${innerHeight}`);
  }
  return wrong;
}
