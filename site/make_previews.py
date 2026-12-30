"""Draw link-preview pictures (1200x630) for words: what Slack, iMessage and others show when a word is shared.

    pip install -r requirements.txt -r site/check-requirements.txt && playwright install chromium
    python site/make_previews.py debounce circuit-breaker   # -> site/_previews/<id>.png
    python site/make_previews.py                            # every word
    python site/make_previews.py --cache <folder>           # every word, but draws only those that are not in the folder yet

A preview is a still picture. It shows the illustration as people with reduced motion see it, unless parts that take turns
would then lie on top of each other. In that case it shows the clearest moment of the animation (HOLD).
Chats shrink it to about 360 px wide. That is why the drawing gets nearly all the room and the definition
is left out: chats print it as text above or below the picture.
"""
import argparse, base64, concurrent.futures, hashlib, html, importlib.metadata, inspect, os, re, shutil, sys

from playwright.sync_api import sync_playwright

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import make_site  # noqa: E402  (also puts lib/ on the path)
import art  # noqa: E402
import logo  # noqa: E402

W, H = 1200, 630
JOBS = min(4, os.cpu_count() or 1)

# Pictures whose point is only clear at one moment, as a part of the loop (0 to 1). Found by looking at every preview.
AT = {
    # a highlight that spreads: show it near the end
    "breadth-first-search": .42, "trie": .45,
    # one of two states is the word
    "active-state": .5, "crossfade": .42, "rubber-banding": .35,
    # removal is the lesson: the part is gone and its outline is left
    "blue-green-deployment": .75, "bus-factor": .8, "cattle-not-pets": .8, "compaction": .8, "container-orchestration": .8, "crypto-shredding": .8, "force-push": .7,
    "git-reset": .8, "hedging": .8, "immutable-infrastructure": .8, "orphaned-record": .8, "price-elasticity": .8, "remove-dead-code": .8,
    "soft-delete": .8, "squash-merge": .8, "throwaway-prototype": .8, "tree-shaking": .8, "undo-window": .5, "write-skew": .8,
    # what is sent is the lesson: halfway its arrow
    "consensus": .17, "service-worker": .08, "crdt": .22, "build-artifact": .5,
    # things that move: where they are furthest apart
    "batching": .35, "big-o-notation": .7,
    "anticipation": .20, "churn": .45, "autonomy-level": .4, "compositor-friendly-properties": .29, "damping": .16, "delta-time": .29, "duration": .18,
    "ease-in": .27, "ease-out": .24, "easing-curve": .18, "fill-mode": .41, "first-mover-advantage": .62, "follow-through": .20, "frame-rate": .29,
    "interruptible-animation": .25, "iterator-pattern": .35, "jank": .29, "keyframe": .21, "knockback": .35, "lerp": .2, "livelock": .25,
    "magnetism": .25, "momentum-scrolling": .28, "overshoot": .25, "parallax": .25, "ping-pong-loop": .25, "render-interpolation": .16,
    "round-trip-time": .45, "scroll-snapping": .15, "smooth-scrolling": .45, "spring-physics": .18, "squash-and-stretch": .44, "stagger": .2,
}

# Stops the picture on the page at the given moment (AT) or at its clearest one. Returns that in ms, or null when the picture just rests.
# A fault is a word that lies on another word, or is hidden by something drawn over it.
HOLD = r"""set => {
  const root = document.querySelector(".pic svg"), moving = root.getAnimations({ subtree: true }), moments = 24;
  const opacity = e => { let o = 1; for (; e !== root; e = e.parentNode) o *= getComputedStyle(e).opacity; return o; };
  const words = [...root.querySelectorAll("text")].filter(e => e.textContent.trim() && getComputedStyle(e).display !== "none");
  const parts = [...root.querySelectorAll("text, rect, circle, ellipse, path, line, polygon")].slice(1);
  const look = () => {
    const seen = words.map(e => [e, e.getBoundingClientRect(), opacity(e)]).filter(([, r, o]) => o > .15 && r.width > 1);
    let faults = 0;
    seen.forEach(([a, r, o], i) => {
      seen.slice(i + 1).forEach(([, q]) => {
        const w = Math.min(r.right, q.right) - Math.max(r.left, q.left), h = Math.min(r.bottom, q.bottom) - Math.max(r.top, q.top);
        if (w > 4 && h > .35 * Math.min(r.height, q.height)) faults++;
      });
      let hidden = 0;
      for (let k = 0; k < 9; k++) {
        for (const e of document.elementsFromPoint(r.left + r.width * (k + .5) / 9, r.top + r.height * .5)) {
          if (e === a || !(a.compareDocumentPosition(e) & 4)) break;
          const s = getComputedStyle(e), fill = s.fill.match(/[\d.]+/g);
          if (e instanceof SVGGeometryElement && s.fill !== "none" && (fill?.[3] ?? 1) * s.fillOpacity * opacity(e) > .5) { hidden++; break; }
        }
      }
      if (hidden > 1) faults++;
    });
    const o = parts.map(opacity), half = o.filter(v => v > .1 && v < .85).length;
    return { faults, half, shown: o.reduce((a, b) => a + b, 0) };
  };
  const rest = () => moving.forEach(a => a.cancel());
  rest();
  if (set === null && (!moving.length || !look().faults)) return null;
  const loop = Math.max(...moving.map(a => { const t = a.effect.getTiming(); return t.duration + Math.max(0, t.delay); }));
  let best = null;  // of equally good moments the last one, because an animation ends with its point
  if (set !== null) best = { at: loop * set };
  else for (let m = 0; m < moments; m++) {
    const at = loop * (m + .5) / moments; moving.forEach(a => { a.currentTime = at; });
    const l = look(), bad = 20 * l.faults + l.half - l.shown;
    if (!best || bad <= best.bad + .01) best = { bad, at, faults: l.faults };
  }
  if (best.faults >= (rest(), look().faults)) return null;
  /* Written into the picture as plain styles: a screenshot can miss an animation that was just moved to another moment. */
  moving.forEach(a => { a.currentTime = best.at; });
  const keep = moving.flatMap(a => { const e = a.effect.target, s = getComputedStyle(e);
    return [...new Set(a.effect.getKeyframes().flatMap(Object.keys))].filter(k => !/^(offset|computedOffset|easing|composite)$/.test(k)).map(k => [e, k, s[k]]); });
  rest();
  keep.forEach(([e, k, v]) => { e.style[k] = v; });
  return Math.round(best.at);
}"""


def font(name):
    return base64.b64encode(make_site.read(make_site.ROOT, "media", name)).decode()


def css():
    return f"""
@font-face{{font-family:Inter;src:url(data:font/woff2;base64,{font("_inter.woff2")});font-weight:100 900}}
@font-face{{font-family:Bricolage;src:url(data:font/woff2;base64,{font("_bricolage.woff2")});font-weight:800}}
*{{box-sizing:border-box;margin:0}}
body{{width:{W}px;height:{H}px;padding:32px;display:flex;flex-direction:column;gap:24px;background:#1d4ed8;color:#fff;font-family:Inter}}
.pic{{flex:1;min-height:0;border-radius:24px;overflow:hidden;background:{art.BG}}}
.pic svg{{display:block;width:100%;height:100%}}
.word{{display:flex;align-items:center;gap:32px;padding:0 12px 4px}}
.word div{{flex:1}}
h1{{font:800 88px/1 Bricolage;letter-spacing:-.015em;text-wrap:balance}}
h1.long{{font-size:58px}}
p{{font-weight:500;font-size:34px;line-height:1.2;margin-top:4px;color:#dbe6fd}}
.logo{{flex:none;width:104px;height:104px;margin:-10px 0}}"""


def body(word):
    # "BATNA (best alternative to ...)": the part in brackets goes on a smaller line of its own.
    term, extra = re.fullmatch(r"(.*?)(?: \((.*)\))?", word["term"]).groups()
    long = ' class="long"' if len(term) > 24 else ""
    return (f'<div class="pic">{word["svg"]}</div><div class="word"><div><h1{long}>{html.escape(term)}</h1>'
            f'{f"<p>{html.escape(extra)}</p>" if extra else ""}</div><svg class="logo" viewBox="0 0 64 64">{logo.mark("#1d4ed8")}</svg></div>')


def fingerprints(words):
    """A name for every picture that changes when anything it is drawn from does: {word id: name}."""
    same = [css(), HOLD, inspect.getsource(draw), importlib.metadata.version("playwright")]  # playwright stands for the browser it brings
    start = hashlib.sha256("\0".join(same).encode())
    out = {}
    for w in words:
        h = start.copy()
        h.update(f"{body(w)}\0{AT.get(w['id'])}".encode())
        out[w["id"]] = h.hexdigest()[:20]
    return out


def draw(job):
    words, out = job
    held = {}
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH"))
        page = browser.new_page(viewport={"width": W, "height": H}, reduced_motion="no-preference")
        page.set_content(f"<style>{css()}</style>")
        for w in words:
            page.evaluate("html => { document.body.innerHTML = html; return document.fonts.ready.then(() => 0) }", body(w))
            over = page.evaluate(f"document.documentElement.scrollHeight > {H} || [...document.querySelectorAll('h1,p')].some(e => e.scrollWidth > e.clientWidth)")
            assert not over, f"{w['id']}: the word does not fit"
            held[w["id"]] = page.evaluate(HOLD, AT.get(w["id"]))
            page.screenshot(path=os.path.join(out, f"{w['id']}.png"))
        browser.close()
    return held


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("ids", nargs="*", help="word ids (default: all)")
    ap.add_argument("--out", default=os.path.join(HERE, "_previews"))
    ap.add_argument("--cache", default="", help="folder that keeps the pictures between runs")
    a = ap.parse_args()
    words = {w["id"]: w for w in make_site.load()[1]}
    unknown = set(a.ids) - set(words)
    assert not unknown, f"not in the deck: {sorted(unknown)}"
    assert set(AT) <= set(words), f"in AT but not in the deck: {sorted(set(AT) - set(words))}"
    os.makedirs(a.out, exist_ok=True)
    todo = [words[i] for i in a.ids or words]
    held, every = {}, todo
    if a.cache:
        os.makedirs(a.cache, exist_ok=True)
        name = fingerprints(todo)
        kept = set(os.listdir(a.cache))
        todo = [w for w in every if f"{name[w['id']]}.png" not in kept]
        for w in every:
            if f"{name[w['id']]}.png" in kept:
                shutil.copy(os.path.join(a.cache, f"{name[w['id']]}.png"), os.path.join(a.out, f"{w['id']}.png"))
    with concurrent.futures.ProcessPoolExecutor(JOBS) as pool:
        for h in pool.map(draw, [(todo[k::JOBS], a.out) for k in range(JOBS) if todo[k::JOBS]]):
            held |= h
    if a.cache:  # only pictures that passed get here
        for w in todo:
            shutil.copy(os.path.join(a.out, f"{w['id']}.png"), os.path.join(a.cache, f"{name[w['id']]}.png"))
        for old in kept - {f"{n}.png" for n in name.values()}:
            os.remove(os.path.join(a.cache, old))
    moved = sorted(f"{i} ({t / 1000:.1f} s)" for i, t in held.items() if t is not None)
    print(f"{a.out}: {len(every)} previews, {len(todo)} of them drawn now, {len(moved)} of those stopped at a clearer moment: {', '.join(moved)}")


if __name__ == "__main__":
    main()
