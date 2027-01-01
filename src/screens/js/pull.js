// One finger that moves down by `by` in small steps. Made by hand, because the WebKit of the tests has no touch gestures.
async by => { const at = document.querySelector("dialog .scen"), tick = () => new Promise(r => setTimeout(r, 16));
  const send = (type, y) => at.dispatchEvent(Object.assign(new Event(type, { bubbles: true, cancelable: true }), { touches: type === "touchend" ? [] : [{ clientX: 150, clientY: 300 + y }] }));
  send("touchstart", 0); for (let y = 2; y <= by; y += 6) { send("touchmove", y); await tick(); } await new Promise(r => setTimeout(r, 150)); send("touchend"); }
