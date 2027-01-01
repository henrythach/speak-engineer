"""Check the site's layout at phone, tablet and desktop size, and photograph every screen.

    pip install -r requirements.txt -r site/check-requirements.txt && playwright install chromium webkit firefox
    python site/check.py                            # rules only, plus pictures of every screen
    python site/check.py --against origin/main      # also shows which screens look different from main
    python site/check.py --only "Library, words"    # one screen
    python site/check.py --shard 2/7                # a seventh of it, for one of seven computers; then, with all their results:
    python site/check.py --merge <folder>           # one report

Two parts:
- Rules that a computer can judge (RULES and the steps in SCREENS). Any broken rule makes this exit with 1.
- site/_check/report.html and report.png: every screen at every size, changed ones first, for a person to judge.
A changed screen is not a failure. It is there so that a change you did not mean to make gets seen.
"""
import argparse, atexit, base64, concurrent.futures, functools, glob, html, http.server, io, os, pickle, re, subprocess, sys, tempfile, threading, time

from PIL import Image, ImageChops, ImageDraw
from playwright.sync_api import Error, sync_playwright

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "lib"))
import speak  # noqa: E402
from note import as_html  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)

# Each size is a different layout: one column, list beside topics, and three columns.
# WebKit is the engine inside Safari, and the only one iPhones use.
SIZES = {
    "Phone": {"webkit": "iPhone 15", "chromium": "Pixel 7"},
    "Tablet": {"webkit": "iPad (gen 7) landscape", "chromium": "iPad (gen 7) landscape"},
    "Desktop": {"webkit": "Desktop Safari", "chromium": "Desktop Chrome", "firefox": "Desktop Firefox"},
}
DESKTOP = {"width": 1440, "height": 900}

NAMES = {"firefox": "Firefox", "webkit": "Safari", "chromium": "Chrome"}
# How many screens to open at the same time. Chrome mostly waits, while WebKit keeps a processor core busy.
WORKERS = {"webkit": os.cpu_count(), "firefox": os.cpu_count(), "chromium": 3 * os.cpu_count()}
CLEAR = .02  # a picture with more than this part changed really is different: what the browser draws differently by chance is smaller
MOST = 4  # one mistake can break a rule for everything on a screen, so list only the first few

# Runs in the page and returns a list of what is wrong. The names in quotes are the few places allowed to break a rule.
RULES = r"""() => {
  const wrong = [], W = document.documentElement.clientWidth, H = innerHeight;
  const dlg = document.querySelector("dialog[open]"), root = dlg || document.body;
  const name = e => { const t = (e.getAttribute("aria-label") || e.textContent).trim().replace(/\s+/g, " ").slice(0, 40); return `<${e.localName}${e.id ? "#" + e.id : e.classList.length ? "." + e.classList[0] : ""}>${t ? ` “${t}”` : ""}`; };
  const seen = e => e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !e.closest("[inert], [aria-hidden=true], .sr");
  const all = [root, ...root.querySelectorAll("*")].filter(e => !(e instanceof SVGElement));

  /* Nothing is tilted or skewed. */
  for (const e of all) {
    if (e.closest(".wall, #fx, .theme")) continue;
    const s = getComputedStyle(e), m = new DOMMatrix(s.transform);
    if (Math.abs(m.b) > .001 || Math.abs(m.c) > .001 || !/^(none|0deg)$/.test(s.rotate || "none")) wrong.push(`tilted: ${name(e)}`);
  }

  /* The page, or an open word, does not scroll sideways. */
  for (const e of [document.scrollingElement, dlg]) if (e && e.scrollWidth > e.clientWidth + 1) wrong.push(`scrolls sideways by ${e.scrollWidth - e.clientWidth}px: ${e === dlg ? "the open word" : "the page"}`);

  /* Text and controls end inside the screen. Two rows on the front page are meant to scroll sideways. */
  const text = e => [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim());
  for (const e of all) {
    if (!(text(e) || e.matches("button, input, select")) || !seen(e) || e.closest(".strip, .chips")) continue;
    const r = e.getBoundingClientRect(); if (r.width < 2 || r.height < 2) continue;
    if (r.left < -1 || r.right > W + 1) wrong.push(`runs off the side of the screen: ${name(e)}`);
    else if (e.matches("button:not([data-tip]), .btn") && e.scrollWidth > e.clientWidth + 1) wrong.push(`words do not fit the button: ${name(e)}`);
  }

  /* Nothing lies on top of a control. Content sliding under a bar that stays put is fine, because it scrolls back out. */
  const stuck = e => { for (; e && e !== dlg && e !== document.body; e = e.parentElement) if (/fixed|sticky/.test(getComputedStyle(e).position)) return true; return false; };
  for (const e of root.querySelectorAll("a[href], button, input, select")) {
    if (!seen(e)) continue;
    const r = e.getClientRects()[0]; if (!r || r.width < 2) continue;
    const x = r.x + r.width / 2, y = r.y + r.height / 2; if (x < 0 || y < 0 || x >= W || y >= H) continue;
    const list = e.closest("#l-index, #l-pane")?.getBoundingClientRect(); if (list && (y < list.top || y > list.bottom)) continue;  // scrolled out of its own panel
    const top = document.elementFromPoint(x, y);
    if (!top || e.contains(top) || top.contains(e) && !stuck(top) || e.labels?.[0]?.contains(top)) continue;
    if (stuck(top) && !stuck(e)) continue;
    wrong.push(`covered by ${name(top)}: ${name(e)}`);
  }
  return wrong;
}"""

# An open word covers the whole height, and the whole width on a phone. On a desktop it is the panel on the right.
WORD = """phone => {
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
}"""

# Follows the toolbar for a second, on every frame, while something else happens.
WATCH = """() => { const t = document.querySelector("#l-tools"), top = () => t.getBoundingClientRect().top, from = top(); window.moved = 0;
  const end = performance.now() + 1000, f = () => { window.moved = Math.max(window.moved, Math.abs(top() - from)); performance.now() < end ? requestAnimationFrame(f) : window.watched = true; }; f(); }"""


def scrolled(page, size):
    page.evaluate("scrollTo(0, 1500)")


def search(page, size):
    page.evaluate("scrollTo(0, 1500)")
    page.wait_for_timeout(200)
    page.evaluate(WATCH)
    page.fill("#l-q", "cache")
    page.wait_for_function("window.watched")
    moved = page.evaluate("window.moved")
    if moved > 1:
        yield f"the toolbar jumps by {moved:.0f}px when you search"


def cleared(page, size):
    """The X in the search box is there only with something to clear. It brings back the list where it was and keeps the cursor."""
    if not page.evaluate("document.querySelector('#l-q').matches('form[role=search] input[type=search][name*=search]')"):
        yield "nothing tells Safari the search box is a search, so an iPhone offers contacts in it"
    x = page.locator(".wipe")
    if x.is_visible():
        yield "the empty search box has an X"
    yield from search(page, size)
    page.locator("#l-q").blur()  # as after scrolling through the results
    x.click()
    page.wait_for_timeout(300)
    state = page.evaluate("[document.querySelector('#l-q').value, document.activeElement.id, scrollY, document.body.classList.contains('searching')].join()")
    if state != ",l-q,1500,false" or x.is_visible():
        yield f"the X did not clear the search: {state}"


def typing(page, size):
    """While you type a search, the bar at the bottom is out of the way: an iPhone lifts it above the keyboard. It is back as soon as the keyboard is gone."""
    shown = lambda: [page.locator(s).is_visible() for s in (".acts", ".acts [data-lucky]", "#l-top")]
    page.evaluate("scrollTo(0, 6000)")
    page.wait_for_timeout(400)
    if shown() != [True] * 3:
        yield "the bar or the way back to the top is missing before you search"
    page.click("#l-q")
    page.wait_for_timeout(400)
    if any(shown()):
        yield "the bar or the way back to the top stays above the keyboard while you type"
    page.locator("#l-q").blur()
    page.wait_for_timeout(400)
    if shown() != [True] * 3:
        yield "the bar does not come back after you type"
    # Android's Back puts the keyboard away and leaves the cursor in the box. No keyboard here, so say that what you can see gets smaller and larger.
    page.click("#l-q")
    for height in "innerHeight - 300", "innerHeight":
        page.evaluate(f"() => {{ Object.defineProperty(visualViewport, 'height', {{ value: {height}, configurable: true }}); visualViewport.dispatchEvent(new Event('resize')); }}")
    page.wait_for_timeout(400)
    if not shown()[0]:
        yield "the bar does not come back when Android puts the keyboard away"
    page.click("#l-q")
    page.fill("#l-q", "cache")
    page.wait_for_function("document.body.classList.contains('searching')")


def one_result(page, size):
    """On a desktop the only result opens beside the list while you type. Elsewhere it waits for Enter, the Go key on a phone."""
    page.locator("#l-q").press_sequentially("hunk", delay=40)
    page.wait_for_function("document.querySelector('#l-list section').dataset.k === 'found'")
    settle(page)
    if not page.evaluate("document.activeElement.id === 'l-q'"):
        yield "the search box lost the cursor while typing"
    if size == "Desktop":
        if page.evaluate("document.querySelector('#l-pane').dataset.id") != "hunk":
            yield "the only result did not open beside the list"
        page.keyboard.press("Enter")
        settle(page)
        if "?" in page.url:
            yield "Enter in the search box reloads the page"
        return
    if page.locator("dialog[open]").count():
        yield "a word opened over the list while typing"
    page.keyboard.press("Enter")
    settle(page)
    yield from word(page, size)


def keys(page, start, steps):
    """Presses keys one after another. Each step is (key, where the cursor should be): a word whose card has it and is open beside the list, "search", or "" for nowhere."""
    if start:
        page.locator("#l-q").press_sequentially(start, delay=30)
        page.wait_for_function("q => document.querySelector('#l-list section').dataset.k === 'found' && document.querySelector('#l-q').value === q", arg=start)
        settle(page)
    for key, want in steps:
        page.keyboard.press(key)
        page.wait_for_timeout(250)
        settle(page)
        at, opened, seen = page.evaluate("""() => { const a = document.activeElement, c = a.closest(".it"), r = c?.getBoundingClientRect();
          return [c ? c.dataset.id : a.id === "l-q" ? "search" : "", document.querySelector("#l-pane").dataset.id, !r || r.top >= document.querySelector("#l-tools").offsetHeight && r.bottom <= innerHeight]; }""")
        if at != want or want not in ("search", "") and (opened != want or not seen):
            yield f"{key} leads to “{at}” with “{opened}” open{'' if seen else ', out of sight'}, and not to “{want}”"
            return


def card_keys(page, size):
    """Down goes from the search to the cards. There the arrows, or H J K L, move by position and open each card. /, Escape or Up from the first row goes back."""
    page.locator("#l-q").focus()
    page.wait_for_function("heard")  # the search phrases, which can change the order of the results
    yield from keys(page, "index", [
        ("ArrowDown", "database-index"), ("ArrowRight", "index-selectivity"), ("ArrowDown", "covering-index"), ("ArrowDown", "composite-index"), ("ArrowUp", "covering-index"),
        ("h", "partial-index"), ("k", "database-index"), ("l", "index-selectivity"), ("j", "covering-index"), ("/", "search"),
        ("Enter", "database-index"), ("ArrowUp", "search"), ("ArrowDown", "database-index")])
    page.keyboard.press("Tab")
    page.wait_for_timeout(300)
    if page.evaluate("document.querySelector('#l-pane').dataset.id") != "database-index":
        yield "Tab opens a word, and it should only move on to the next link"
    page.locator("#l-q").focus()
    page.keyboard.type("jk")
    if page.locator("#l-q").input_value() != "indexjk":
        yield "H, J, K and L do not type in the search box"
    page.fill("#l-q", "index")
    page.wait_for_function("document.querySelectorAll('#l-list .it').length === 5")
    yield from keys(page, "", [("ArrowDown", "database-index"), ("ArrowRight", "index-selectivity")])


def escape(page, size):
    """Escape takes one step at a time: from a card to the search, then it clears it, then it leaves the box."""
    first = page.evaluate("document.querySelector('#l-list .it').dataset.id")
    yield from keys(page, "index", [("ArrowDown", "database-index"), ("Escape", "search")])
    if page.locator("#l-q").input_value() != "index":
        yield "Escape on a card clears the search"
    yield from keys(page, "", [("Escape", "search")])
    if page.locator("#l-q").input_value() or page.evaluate("document.body.classList.contains('searching')"):
        yield "Escape in the search box does not clear it"
    yield from keys(page, "", [("Escape", "")])
    page.reload()
    settle(page)
    yield from keys(page, "", [("/", "search"), ("Escape", first), ("Escape", ""), ("j", "")])


def long_way(page, size):
    """The arrows go on through the topics, and Back returns to the list in one step."""
    first = page.locator("#l-list .it").nth(1)
    first.click()
    seen = []
    for _ in range(24):
        page.keyboard.press("ArrowDown")
        page.wait_for_timeout(40)
        seen.append(page.evaluate("(c => { const r = c?.getBoundingClientRect(); return r && r.top >= document.querySelector('#l-tools').offsetHeight && r.bottom <= innerHeight ? c.dataset.id : ''; })(document.activeElement.closest('.it'))"))
    if len(set(seen)) < 24 or "" in seen:
        yield f"24 times Down does not show 24 different cards: {seen}"
    settle(page)
    page.go_back()
    page.wait_for_timeout(300)
    if page.evaluate("location.pathname") != "/words/":
        yield f"Back after the arrows leads to {page.evaluate('location.pathname')} and not to the list"
    page.go_forward()
    page.wait_for_timeout(300)
    settle(page)


def misspelled(page, size):
    """A slip still finds the word, and says so. What is spelled right is left alone."""
    for typed, meant in {"debounse": "debounce", "race conditon": "race condition", "back pressure": "backpressure", "rubberduck": "rubber duck debugging", "retry": "", "slow query": "", "xyzzyq": ""}.items():
        got = page.evaluate("async t => { window.all ||= (await (await fetch(performance.getEntriesByType('resource').find(e => e.name.includes('/words.')).name)).json()).words; return guess(window.all, t); }", typed)
        if got != meant:
            yield f"“{typed}” is read as “{got}” and not as “{meant}”"
    page.fill("#l-q", "constructor")  # every JavaScript object has something by this name
    page.wait_for_timeout(500)
    if page.locator("#l-list .it").count() > 80:
        yield "a search for constructor still shows every word"
    page.fill("#l-q", "debounse")
    page.wait_for_function("document.querySelector('#l-list h2').textContent.includes('“debounce”')")
    if page.locator("#l-list .it").first.get_attribute("data-id") != "debounce":
        yield "the search for debounse does not find debounce"


def by_phrase(page, size):
    """What people call a word finds it (site/phrases), also from a shared link, but a word with that name always comes first."""
    page.wait_for_function("document.querySelector('#l-list .it')?.dataset.id === 'debounce'")
    if size == "Desktop" and page.get_attribute("#l-pane", "data-id") != "debounce":
        yield "the panel does not show the top result"
    bad, lost, other, short, hidden = page.evaluate("""async () => {
        const [words, said] = await Promise.all([fetch(performance.getEntriesByType('resource').find(e => e.name.includes('/words.')).name).then(r => r.json()).then(d => d.words), fetch(performance.getEntriesByType('resource').find(e => e.name.includes('/phrases.')).name).then(r => r.json())]);
        const names = words.filter((w, i) => i % 12 === 0).map(w => w.term), first = () => names.map(n => search(words, n)[0].term);
        for (const t in df) delete df[t]; todo = [...words]; heard = null; const before = first(); await new Promise(done => hear(words, said, done)); const after = first();
        const told = words.filter((w, i) => i % 12 === 0).map(w => [said[w.id].split(/[;|]/)[0].trim(), w.id]);
        return [names.filter((n, i) => before[i] !== after[i]), told.filter(([p, id]) => !search(words, p).slice(0, 5).some(w => w.id === id)).map(([p]) => p),
          words.flatMap(w => w.aka || []).filter(a => { const w = search(words, a)[0]; return ![w.term, ...w.aka || []].some(n => n.toLowerCase() === a.toLowerCase()); }),
          words.flatMap(w => [...w.term.matchAll(/\\(([A-Z][A-Za-z]*[A-Z][A-Za-z]*)\\)/g)].map(m => m[1])).filter(a => !search(words, a)[0].term.includes(`(${a})`)),
          [...new Set(words.flatMap(w => w.def.match(/\\b[A-Z]{3,}\\b/g) || []))].filter(a => { const has = k => words.filter(w => new RegExp(`\\\\b${a}\\\\b`, "i").test(w[k])).map(w => w.id), uses = has("def");
            return !STOP.has(a.toLowerCase()) && !has("term").length && !search(words, a).some(w => uses.includes(w.id)); })];
    }""")
    if bad:
        yield f"phrases push another word above these names: {bad}"
    if other:
        yield f"these other names, typed in full, do not find their word first: {other[:5]}"
    if short:
        yield f"these short names from a title do not find their word first: {short[:5]}"
    if hidden:
        yield f"these abbreviations find none of the cards that use them, because a longer word in a title starts the same: {hidden[:5]}"
    if lost:
        yield f"these phrases, typed in full, do not find their word: {lost}"


def landed(page):
    """Waits for a slide to end: the page has been still for ten frames. Counted in frames, because a computer without a graphics card draws only a few a second."""
    page.evaluate("""() => new Promise(done => { let last = -1, still = 0;
      const f = () => { still = scrollY === last ? still + 1 : 0; last = scrollY; still < 10 ? requestAnimationFrame(f) : done(); }; requestAnimationFrame(f); })""")


def far_down(page, size):
    """The way back to the top is there after a long scroll, works, and is gone again at the top."""
    down = "scrollTo(0, 6000)"
    page.evaluate(down)
    page.wait_for_timeout(400)
    page.click("#l-top")
    landed(page)
    page.wait_for_timeout(300)
    if page.evaluate("scrollY") or page.locator("#l-top").is_visible():
        yield "back to top did not go all the way to the top"
    page.evaluate(down)
    page.wait_for_timeout(400)
    own = page.evaluate("document.querySelectorAll('#l-list .pic style').length")
    if own:
        yield f"{own} pictures that came into view brought their own <style>: Safari then works out the look of the whole page again for each one, and scrolling stutters"


def topic(page, size):
    """A click on a topic slides to its heading and lands right under the toolbar."""
    for k in ("security", "agent-collaboration", "visual-design"):
        page.click(f"#l-index [data-k={k}]")
        landed(page)
        off = page.evaluate("k => document.querySelector(`#l-list [data-k=${k}]`).getBoundingClientRect().top - document.querySelector('#l-tools').offsetHeight", k)
        if abs(off) > 1:
            yield f"the jump to {k} lands {off:.0f}px off"
        if page.evaluate("document.querySelector('#l-index [aria-current]')?.dataset.k") != k:
            yield f"{k} is not marked in the topic list after the jump"


def any_note(page):
    """Puts a long note in place of the one of the owner, who may write anything there, at any time, without running these checks first."""
    page.evaluate("document.querySelectorAll('.note').forEach(n => n.innerHTML = '<p>👋 Hello! I made this as an Anki deck first, after I read <a href=\"https://example.com\">a post</a> about words.</p>'.repeat(8))")


def own_note(page, name):
    """Each place shows its own text: the personal note of the owner is for the library only."""
    here = page.evaluate("[...document.querySelectorAll('.note')].map(n => n.textContent.replace(/\\s+/g, ' ').trim())")
    if here != [" ".join(html.unescape(re.sub(r"<[^>]+>", "", as_html(name))).split())]:
        yield f"this page does not show its own note (notes/{name}.md), and only that one"


def front_note(page, size):
    """The short note is about all the words, so it stands apart from the flashcards, under a hairline of its own."""
    yield from own_note(page, "front-page-and-deck")
    if page.locator("#get .note").count() or page.evaluate("getComputedStyle(document.querySelector('.note')).borderTopWidth") == "0px":
        yield "the note reads as if it were about the flashcards only"


def quiet(page, size):
    """The library does not advertise the deck, but the note of the owner may name it. The search box shows its key on a computer only, and only while the key works."""
    any_note(page)
    if page.evaluate("[...document.querySelectorAll('body *:not(.note, .note *, #l-list *, #l-pane *, #l-word *)')].some(e => [...e.childNodes].some(n => n.nodeType === 3 && /anki/i.test(n.data)) && !e.matches('script, style') || /anki/i.test(e.ariaLabel) || e.matches('a[href$=\"#get\"]'))"):  # a word may name it, the page around the words does not
        yield "the library page mentions the Anki deck"
    key, box = page.locator(".find kbd"), page.locator("#l-q")
    if key.is_visible() != (size == "Desktop"):
        yield f"the / in the search box is {'there' if key.is_visible() else 'missing'}"
    box.focus()
    if key.is_visible():
        yield "the / stays in the search box while you are in it"
    box.fill("cache")
    box.blur()
    if key.is_visible():
        yield "the / lies under the X of the search box"
    box.fill("")
    box.blur()
    settle(page)


ABOUT = ":is(.info, .who):visible"  # the button that opens About: in the toolbar on a phone, under the topics on a wide screen


def beside(page, size, sel, opener):
    """A click beside an open panel closes it and does nothing else. A click on its own edge, or a drag that starts inside, leaves it open."""
    is_open = f"document.querySelector('{sel}').matches('[open]')"
    # where something waits behind the panel for a click that comes through
    spots = page.evaluate("""() => { const l = []; for (let y = 5; y < innerHeight; y += 12) for (let x = 5; x < innerWidth; x += 12)
      if (document.elementFromPoint(x, y)?.closest("a, button, summary, input")) l.push([x, y]); return l; }""")
    page.click(opener)
    page.wait_for_function(is_open)
    settle(page)
    box = page.evaluate("s => { const d = document.querySelector(s), r = (d.querySelector('.sheet') || d).getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]; }", sel)
    free = [(x, y) for x, y in spots if x < box[0] - 3 or x > box[2] + 3 or y < box[1] - 3 or y > box[3] + 3]
    free = free or [(3, 200)]  # on a phone the word of "What's new" leaves only an edge
    page.mouse.click(box[0] + 5, (box[1] + box[3]) / 2)
    settle(page)
    if not page.evaluate(is_open):
        yield f"a click inside {sel}, on its edge, closes it"
        return
    title = page.locator(f"{sel} h2").first.bounding_box()  # text, and not a link: dragging a link is a different thing, and Safari then skips the next click
    page.mouse.move(title["x"] + 5, title["y"] + title["height"] / 2)
    page.mouse.down()
    page.mouse.move(*free[0])
    page.mouse.up()
    settle(page)
    if not page.evaluate(is_open):
        yield f"selecting text in {sel} and letting go beside it closes it"
        return
    page.evaluate("s => addEventListener('click', e => { if (!e.target.closest(s)) window.through = e.target.localName; }, true)", sel)
    at = page.url
    (page.mouse.click if size == "Desktop" else page.touchscreen.tap)(*free[len(free) // 2])
    settle(page)
    if page.evaluate(is_open):
        yield f"a click beside {sel} does not close it"
    if page.evaluate("window.through") or page.url != at and "l-word" not in sel:
        yield f"a click beside {sel} also presses what lies behind it"


def beside_about(page, size):
    yield from beside(page, size, "#l-about", ABOUT)


def beside_word(page, size):
    """On a tablet the word covers only the right side."""
    yield from beside(page, size, "#l-word", "#l-list .it >> nth=2")


def beside_change(page, size):
    page.locator("#v1-7 .rows, #v1-7 details").first.scroll_into_view_if_needed()
    yield from beside(page, size, "#one", "[data-id]:visible >> nth=0")


def about(page, size):
    """About opens from its button, closes with Escape and with its X, and shows every link and the note of the owner."""
    button = ABOUT
    if not page.locator(button).count():
        yield "nothing on this screen opens About, so nobody reads the note there"
        return
    is_open = "document.querySelector('#l-about').matches('[open]')"
    page.click(button)
    settle(page)
    page.keyboard.press("Escape")
    settle(page)
    if page.evaluate(is_open):
        yield "Escape does not close the about sheet"
    page.click(button)
    settle(page)
    page.click("#l-about .shut")
    settle(page)
    if page.evaluate(is_open):
        yield "the X does not close the about sheet"
    page.click(button)
    settle(page)
    yield from own_note(page, "library")
    for note in "the note", "a long note":  # a long one makes the sheet scroll
        if note != "the note":
            any_note(page)
        off = page.evaluate("Math.max(...[...document.querySelectorAll('#l-about a')].map(a => { a.scrollIntoView({ block: 'nearest' }); const r = a.getBoundingClientRect(); return Math.max(-r.top, r.bottom - innerHeight); }))")
        if off > 1:  # browsers round where they scroll to, by less than a pixel
            yield f"with {note}, a link in the about sheet is {off:.1f}px off the screen, also after scrolling to it"
    page.keyboard.press("r")
    settle(page)
    if not page.evaluate(is_open) or "/words/" != page.evaluate("location.pathname"):
        yield "R opens a random word behind the about sheet"
    text = page.locator("#l-about").inner_text() + "".join(page.locator("#l-side:visible footer").all_inner_texts())
    lost = [w for w in ("words for engineers", "What's new", "GitHub", "Suggest a word", "Henry Thach") if w not in text]
    if lost:
        yield f"About no longer has {lost}"
    if size != "Phone" and page.evaluate("document.querySelector('#l-about').getBoundingClientRect().bottom > document.querySelector('.who').getBoundingClientRect().top"):
        yield "About covers the row it opens from"


def bars(page, size):
    """The bar at the top starts at the very top, and on a phone the toggles end at the very bottom, also after a scroll."""
    for y in (0, 3000):
        page.evaluate("y => scrollTo(0, y)", y)
        page.wait_for_timeout(200)
        top, bottom = page.evaluate("[document.querySelector('#l-tools').getBoundingClientRect().top, innerHeight - (document.querySelector('.acts').getBoundingClientRect().bottom || innerHeight)]")
        if abs(top) > 1 or abs(bottom) > 1:
            yield f"at {y}px the top bar is {top:.0f}px from the top and the bottom bar {bottom:.0f}px from the bottom"


def names(page, size):
    """Pointing at an icon in the bar shows its name, on the screen and whole. A click puts it away."""
    shown = """b => { const s = getComputedStyle(b, "::after"); if (s.display === "none") return null;
      const r = b.getBoundingClientRect(), x = r.left + parseFloat(s.left), y = r.top + parseFloat(s.top), w = parseFloat(s.width), h = parseFloat(s.height), dx = s.translate === "none" ? 0 : -w / 2;
      return { text: s.content.replace(/^"|"$/g, ""), in: x + dx >= 0 && x + dx + w <= document.documentElement.clientWidth && y >= 0 && y + h <= innerHeight }; }"""
    buttons = page.locator("#l-tools [data-tip]")
    if buttons.count() != 6:
        yield f"{buttons.count()} buttons in the bar have a name to show, not 6"
    for b in buttons.all():
        label = b.get_attribute("aria-label")
        b.hover()
        tip = b.evaluate(shown)
        if not tip or tip["text"] != label:
            yield f"pointing at “{label}” shows {tip and tip['text']}"
        elif not tip["in"]:
            yield f"the name “{label}” runs off the screen"
    b = page.locator("[data-view-to=both]")
    b.click()
    if b.evaluate(shown):
        yield "the name of a button stays after a click"
    page.mouse.move(0, 400)
    b.hover()
    page.wait_for_timeout(700)


def view(name):
    return lambda page, size: page.click(f"[data-view-to={name}]")


# Presses a button and follows the place of every word and heading until all is still. offsetTop leaves out the effect of a transform,
# so words may rise and fade in. It counts from the nearest parent that has one, so all parents are added up. Each word has to be in its final place from the first frame on.
SWITCH = """b => new Promise(done => {
  document.querySelector(b).click();
  const all = [...document.querySelectorAll("#l-list .it, #l-list .hd")], at = () => all.map(e => { let x = 0, y = 0; for (; e; e = e.offsetParent) { x += e.offsetLeft; y += e.offsetTop; } return [x, y]; }), first = at(), y = scrollY, start = performance.now(), end = start + 700, tall = document.documentElement.scrollHeight;
  const f = () => {
    const now = at(), moved = all.filter((_, i) => Math.abs(now[i][0] - first[i][0]) > 1 || Math.abs(now[i][1] - first[i][1]) > 1);
    if (moved.length) return done(`${moved.length} words and headings move after the switch, the first is \u201c${moved[0].querySelector("b, h2").textContent}\u201d`);
    if (Math.abs(scrollY - y) > 1) return done(`the list scrolls by ${Math.round(scrollY - y)}px, ${Math.round(performance.now() - start)} ms after the switch, from ${y} to ${scrollY}. The page was ${tall} high and is ${document.documentElement.scrollHeight}, and the browser ${CSS.supports("overflow-anchor", "auto") ? "can" : "can't"} scroll along by itself`);
    performance.now() < end || document.getAnimations().some(a => a.playState === "running" && a.effect.target?.closest(".items") && a.effect.getComputedTiming().iterations !== Infinity) ? requestAnimationFrame(f) : done("");
  };
  f(); })"""
# Safari measures a word that moves as taller, and then divides the columns of the Words view again. No other browser shows that, so ask for the cause.
RISES = """b => { document.querySelector(b).click(); const l = document.getAnimations().filter(a => a.effect.target?.matches?.(".it") && a.effect.getKeyframes().some(k => k.transform && k.transform !== "none"));
  return l.length ? `${l.length} words move by themselves in the Words view: Safari puts them in other columns` : ""; }"""


def switches(y):
    """From the top, and from far down: two screens, because this takes long."""
    return lambda page, size: switches_from(page, y)


def switches_from(page, y):
    """Every switch of the view or the order puts the words in their final place at once. In Safari the columns of the Words view once divided again when the words had faded in."""
    for b in ("view-to=words", "view-to=pictures", "view-to=words", "view-to=both", "view-to=words", "sort=az", "sort=topic", "view-to=both"):
        if b == "view-to=words":
            page.evaluate("y => scrollTo(0, y)", y)
            page.wait_for_timeout(100)
        wrong = page.evaluate(SWITCH, f"[data-{b}]")
        if wrong:
            yield f"[data-{b}] from {y}px down: {wrong}"
    # A browser that scrolls along by itself picks a word to hold on to, and loses it when the words fade in. That happens on some runs only, so ask for the cause.
    if page.evaluate("CSS.supports('overflow-anchor', 'none') && getComputedStyle(document.querySelector('#l-list')).overflowAnchor !== 'none'"):
        yield "the browser may scroll the list by itself, on top of the page keeping your word in place"
    wrong = page.evaluate(RISES, "[data-view-to=words]")
    if wrong:
        yield wrong
    settle(page)
    page.click("[data-view-to=words]")


def word(page, size):
    yield from page.evaluate(WORD, size == "Phone")
    if size == "Desktop" and not page.evaluate("document.querySelector('#l-list .it[aria-current]')?.closest('section').dataset.k === document.querySelector('#l-index [aria-current]')?.dataset.k"):
        yield "the topic marked at the side is not the open word's"


def own_page(page, size):
    """The page of a word shows the same before library.js arrives as after. Otherwise it jumps while it opens."""
    parts = "[...document.querySelectorAll('dialog[open] .bar span, dialog[open] .entry, dialog[open] .turn, #l-pane .entry')].filter(e => e.checkVisibility()).map(e => { const r = e.getBoundingClientRect(); return [e.textContent.replace(/\\s+/g, ' ').replace(/> </g, '><').trim(), ...[r.x, r.y, r.width, r.height].map(Math.round)].join('|'); })"
    after = page.evaluate(parts)
    page.route("**/library.*.js", lambda r: r.abort())
    page.reload()
    page.wait_for_function("document.fonts.status === 'loaded' && document.querySelector('.entry .pic svg')")
    page.wait_for_timeout(300)
    yield from page.evaluate(WORD, size == "Phone")
    before = page.evaluate(parts)
    squash = lambda l: [x.replace(" ", "") for x in l]
    if squash(before) != squash(after):
        yield f"the page of a word jumps while it opens: {before} becomes {after}"
    page.unroute("**/library.*.js")
    page.reload()


# Runs before the page. shown: how the page looked at the moment it appeared. jumps: everything that moved by itself after that (only Chrome reports it).
# On a busy computer the fonts can take longer than the second the page waits for them, and it then rightly appears without them. So here it waits longer.
FIRST = """window.jumps = []; window.shown = "";
  { const real = window.setTimeout; window.setTimeout = (f, ms, ...a) => real(f, ms === 1000 ? 20000 : ms, ...a); }
  try { new PerformanceObserver(l => l.getEntries().forEach(e => { if (!e.hadRecentInput && e.value > .0005) window.jumps.push(e.value.toFixed(4) + " " + e.sources.map(s => s.node && (s.node.id || s.node.className || s.node.nodeName)).join()); })).observe({ type: "layout-shift", buffered: true }); } catch { }
  { const r = () => document.documentElement; let held = false; const look = () => { if (!r()) return; if (r().classList.contains("hold")) held = true; else if (held && !window.shown) window.shown = document.fonts.size && [...document.fonts].every(f => f.status === "loaded") ? "with its fonts" : "without its fonts"; };
    new MutationObserver(look).observe(document, { attributes: true, childList: true, subtree: true }); addEventListener("DOMContentLoaded", () => { if (!held) window.shown = "without waiting for its fonts"; }); }"""


def first_screen(page, size):
    """What you see first stays as it is: the page appears with its own fonts, looks the same before any script or data arrives as after, and nothing moves."""
    page.emulate_media(reduced_motion="reduce")  # so the two pictures can be compared: everything holds still in its finished state
    page.add_init_script(FIRST)
    late = lambda r: r.abort()

    def look_at():
        """Two things may come later, with a fade: the wall behind the headline, and on the page of a word the pictures in the list. The last pixels at the side are half ones on some phones."""
        shot = Image.open(io.BytesIO(page.screenshot(style=".wall, .own #l-list .pic svg { visibility: hidden }"))).convert("RGB")
        return shot.crop((0, 0, shot.width - 2, shot.height))
    page.route(re.compile(r"\.(js|json|svg)$"), late)
    fonts = []
    page.route("**/*.woff2", lambda r: fonts.append(r))  # the fonts come a little later than the page
    page.reload(wait_until="commit")
    page.wait_for_timeout(400)
    for r in sorted(fonts, key=lambda r: r.request.url):  # and one after the other, so that a page that waits for only one is found out
        r.continue_()
        page.wait_for_timeout(200)
    page.unroute("**/*.woff2")
    page.wait_for_function("window.shown")
    page.wait_for_timeout(300)
    if page.evaluate("window.shown") != "with its fonts":
        yield "the page appears before its fonts are there"
    card = "document.querySelector('#l-list .it[aria-current]')?.getBoundingClientRect().top"
    before, was = look_at(), page.evaluate(card)
    page.unroute(re.compile(r"\.(js|json|svg)$"), late)
    page.reload()
    settle(page)
    after = look_at()
    box = changed(before, after)
    if box and share_changed(before, after) > .0002:
        os.makedirs(os.path.join(HERE, "_check"), exist_ok=True)
        name = os.path.join(HERE, "_check", re.sub(r"[^a-z0-9]+", "-", f"first {size} {page.url.split('/', 3)[3]}".lower()))
        before.save(name + "-1.png"), after.save(name + "-2.png")
        yield f"the first screen changes while it loads, inside {box} of {after.size}" + (f". The open word's card was at {was:.2f}px and is at {page.evaluate(card):.2f}px" if was else "")
    jumps = page.evaluate("window.jumps")
    if jumps:
        yield f"something moves while the page loads: {jumps[:3]}"


def chosen(page, size):
    """The same with everything you can choose set to something else."""
    page.evaluate("""() => { localStorage.setItem("se-view", "pictures"); localStorage.setItem("se-theme", "dark"); localStorage.setItem("se-panels", '{"side":300,"pane":500}'); }""")
    yield from first_screen(page, size)
    kept = page.evaluate("[document.body.dataset.view, document.querySelector('#l-side')?.offsetWidth > 290 || innerWidth < 1240].join()")
    if kept != "pictures,true":
        yield f"the view and the panels you chose are not kept: {kept}"


def gray_bars(page, size):
    """What the address asks for shows as gray bars until it is there, never as other words first. What you press meanwhile happens afterwards."""
    held = []
    page.route("**/words.*.json", lambda r: held.append(r))
    page.reload()
    page.wait_for_function("!document.documentElement.classList.contains('hold')")
    if page.evaluate("getComputedStyle(document.querySelector('#l-list .it b')).color") != "rgba(0, 0, 0, 0)":
        yield "words that the address does not ask for show first"
    if page.locator("#l-list h2").inner_text() != "Security":
        yield "the topic of the address is not named from the start"
    page.click("[data-view-to=pictures]")
    page.wait_for_timeout(200)
    for r in held:
        r.continue_()
    page.unroute("**/words.*.json")
    page.wait_for_selector("body[data-view=pictures]")
    settle(page)
    landed(page)
    if page.locator(".waiting").count():
        yield "the gray bars stay"
    top = page.evaluate("document.querySelector('#l-list [data-k=security]').getBoundingClientRect().top - document.querySelector('#l-tools').offsetHeight")
    if abs(top) > 60:  # the view changed meanwhile, which keeps the card at the top in place and not the heading
        yield f"the topic of the address lands {top:.0f}px off"


def old_link(page, size):
    """Links from before each word had a page of its own still open the word, and turn into its new address."""
    yield from word(page, size)
    if page.evaluate("location.pathname + location.hash") != "/words/debounce/":
        yield f"the old link did not turn into the new address: {page.url}"


def links(page, size):
    """The address follows the word that is open, together with what the Share button sends. The links that came with the page keep leading to the right place."""
    for want in ("throttle", "input-buffering"):
        page.locator(f"{'#l-pane' if size == 'Desktop' else 'dialog[open]'} .entry a[href$='/{want}/'], dialog[open] .turn a[href$='/{want}/']").first.click()
        settle(page)
        now = page.evaluate("[location.pathname, new URL(document.querySelector('link[rel=canonical]').href).pathname.slice(-want.length - 2), document.title].join()".replace("want", f"'{want}'"))
        if not now.startswith(f"/words/{want}/,/{want}/,"):
            yield f"after a click on {want}, the page is at {now}"
        page.go_back()
        settle(page)
        if page.evaluate("location.pathname") != "/words/debounce/":
            yield f"Back from {want} leads to {page.url}"
    page.reload()
    settle(page)
    yield from word(page, size)
    if page.evaluate("new URL(document.querySelector('#l-tools .logo').href).pathname") != "/":
        yield "the logo does not lead to the front page"


def linked_words(page, size):
    """Every kind of linked word shows under its own heading, once, and never without words."""
    end = "document.querySelector('#l-pane .rel, dialog[open] .rel')"
    page.evaluate(f"{end}.scrollIntoView({{ block: 'end' }})")
    settle(page)
    heads = page.evaluate(f"[...{end}.querySelectorAll('h3')].map(h => h.textContent + (h.nextElementSibling.querySelector('a') ? '' : ' (empty)')).join()")
    if heads != "Easily confused with,Similar,Part of,Goes with":
        yield f"the words linked to debounce are under: {heads}"


def extras(page, size):
    """A word with every extra shows its other name, "Details to give" and "The catch", in that order and with their icons."""
    got = page.evaluate("[...document.querySelectorAll('#l-pane .entry .aka, #l-pane .entry h3, dialog[open] .entry .aka, dialog[open] .entry h3')].filter(e => e.checkVisibility()).map(e => e.matches('.aka') ? 'Also called' : (e.querySelector('svg') ? '' : 'no icon: ') + e.textContent.trim())")
    want = ["Also called", "Details to give", "The catch"]
    if [g for g in got if any(w in g for w in want)] != want:
        yield f"the extras are not all there, in order and with icons: {got}"
        return
    page.evaluate("[...document.querySelectorAll('#l-pane .entry h3, dialog[open] .entry h3')].find(h => h.checkVisibility() && h.textContent.trim() === 'The catch').scrollIntoView({ block: 'center' })")
    settle(page)


def other_name(page, size):
    """The other name of a word, "Also called", finds that word first."""
    first = page.evaluate("[...document.querySelectorAll('#l-list .it')].find(e => e.checkVisibility())?.dataset.id")
    if first != "soft-delete":
        yield f"\"logical deletion\" finds {first} first, not soft delete"


def story(page, size):
    """The word's story, or its "when to use which", is there with a heading and, for a story, a link to the source."""
    box = "[...document.querySelectorAll('#l-pane .entry h3, dialog[open] .entry h3')].find(h => h.checkVisibility() && ['Where the word comes from', 'Did you know?', 'When to use which'].includes(h.textContent))?.parentNode"
    if not page.evaluate(f"!!{box}"):
        yield "no story or \"when to use which\" on this word"
        return
    if page.evaluate(f"{box}.matches('.story') && !{box}.querySelector('.src a[href^=https]')"):
        yield "the story has no link to its source"
    if page.evaluate(f"{box}.matches('.story') && !!{box}.nextElementSibling"):
        yield "the story is not the last thing on the word"
    bare = page.evaluate("[...document.querySelectorAll('#l-pane .entry h3, dialog[open] .entry h3')].filter(h => h.checkVisibility() && !h.closest('.rel') && !h.querySelector('svg')).map(h => h.textContent).join()")
    if bare:
        yield f"no icon beside: {bare}"
    page.evaluate(f"{box}.scrollIntoView({{ block: 'center' }})")
    settle(page)


def to_topic(page, size):
    """The topic above an open word leads to that topic in the list."""
    page.locator(".in-topic a").first.click()
    settle(page)
    landed(page)
    if page.evaluate("location.pathname + location.hash") != "/words/#topic-interaction-game-feel" or page.locator("dialog[open]").count():
        yield f"the link to the topic leads to {page.url}"


def next_word(page, size):
    """From word to word is one step, so Back returns to where you were before the first one. The X does too."""
    page.goto(page.url.split("/words/")[0] + "/words/")
    page.wait_for_selector("#l-list:not([aria-busy]) .it")
    page.locator("#l-list .it").first.click()
    settle(page)
    for _ in range(3):
        page.locator("dialog[open] [data-turn='1']").click()
        settle(page)
    yield from word(page, size)
    page.go_back()
    page.wait_for_timeout(300)
    if page.evaluate("location.pathname") != "/words/":
        yield f"Back after going from word to word leads to {page.url} and not to the list"
    page.go_forward()
    settle(page)


def closed(page, size):
    """Closing a word brings back the list where it was, even when the X is tapped twice, and Back does not open the word again."""
    page.evaluate("scrollTo(0, 1500)")
    page.wait_for_timeout(200)
    page.locator("#l-list .it").evaluate_all("l => l.find(i => i.getBoundingClientRect().top > 200).click()")
    settle(page)
    # Safari can report the end of the fade twice
    page.evaluate("() => { const w = document.querySelector('#l-word'); w.addEventListener('animationend', e => e.isTrusted && e.target === w && w.dispatchEvent(new AnimationEvent('animationend')), { once: true }); }")
    page.evaluate("() => { const x = document.querySelector('[data-x]'); x.click(); x.click(); }")
    page.wait_for_function("!document.querySelector('#l-word').open")
    page.wait_for_timeout(300)
    if page.evaluate("[location.pathname, scrollY].join()") != "/words/,1500":
        yield f"closing a word does not bring back the list as it was: {page.evaluate('[location.pathname, scrollY].join()')}"
    page.go_back()
    if "/words/" in page.url:
        yield f"Back after closing a word leads to {page.url} and not to the page before the library"
    page.go_forward()
    page.wait_for_selector("#l-list .it")


def in_place(page, what, was=None):
    """After a word is closed, the list shows that word's card, and does not move on the way. `was` is the word that was open."""
    page.wait_for_function("!document.querySelector('#l-word').open")
    at = page.evaluate("scrollY")
    page.wait_for_timeout(600)
    if page.evaluate("scrollY") != at:
        yield f"{what}: the list moves from {at} to {page.evaluate('scrollY')} after the word is closed"
    if not page.evaluate("""id => { const r = document.querySelector(`#l-list [data-id="${id}"]`)?.getBoundingClientRect(), y = r && (r.top + r.bottom) / 2; return !!r && y > document.querySelector("#l-tools").getBoundingClientRect().bottom && y < innerHeight; }""", was):
        yield f"{what}: the card of {was} is not on screen"


def closed_elsewhere(page, size):
    """The list is at the card of the last word you saw, however you got there and however you close it."""
    word_id = lambda: page.evaluate("location.pathname.split('/')[2]")
    x = lambda: page.click("[data-x]")
    page.evaluate("scrollTo(0, 1500)")
    page.wait_for_timeout(200)
    for what, close in {"Surprise me, then the X": x, "Surprise me, then Back": page.go_back}.items():
        page.click("#l-tools [data-lucky]")
        settle(page)
        page.click("dialog[open] [data-lucky]")
        settle(page)
        was = word_id()
        close()
        yield from in_place(page, what, was)
    page.go_forward()
    settle(page)
    page.locator("dialog[open] .rel a").first.click()  # one step further: the X still leads to the list
    settle(page)
    was = word_id()
    x()
    yield from in_place(page, "A linked word, then the X", was)
    if page.evaluate("location.pathname") != "/words/":
        yield f"closing a linked word leads to {page.url}"


def no_keyboard(hows):
    """Two screens, because this takes long: one for the X and Back, and one for the other ways."""
    return lambda page, size: closes_without_keyboard(page, size, hows)


def closes_without_keyboard(page, size, hows):
    """Nothing that closes puts the cursor back in the search box: that brings up the keyboard of a phone. With keys you are at the word's card, and you see it."""
    # An iPhone leaves the cursor in the box when you tap a link or a button. A click by script does the same in every browser.
    tap = lambda sel: page.evaluate("sel => [...document.querySelectorAll(sel)].find(e => e.checkVisibility()).click()", sel)
    def type_in(text):
        page.evaluate("scrollTo(0, 0)")
        page.click("#l-q")
        page.fill("#l-q", text)
        page.wait_for_function("t => document.body.classList.contains('searching') === !!t", arg=text)
        settle(page)
        page.evaluate("() => { window.typing = 0; document.querySelector('#l-q').addEventListener('focus', () => typing++); }")
    def look(what, sel):
        page.wait_for_function("sel => !document.querySelector(sel).open", arg=sel)
        page.wait_for_timeout(400)
        if page.evaluate("typing || document.activeElement.id === 'l-q'"):
            yield f"{what}: the search box has the cursor again, so the keyboard of a phone comes up"
    if size != "Desktop":  # there a word opens beside the list
        ways = {"the X": lambda: page.click("#l-word [data-x]"), "Back": page.go_back, "Escape": lambda: page.keyboard.press("Escape")}
        if size == "Tablet":
            ways["a click beside it"] = lambda: page.mouse.click(20, 400)
        for how, close in ways.items():
            if how not in hows:
                continue
            for what, text, sel in ("a word you found", "cache", "#l-list .it"), ("a random word", "", "#l-tools [data-lucky]"):
                type_in(text)
                tap(sel)
                settle(page)
                if what == "a random word":
                    page.click("#l-word [data-lucky]")
                    settle(page)
                was = page.evaluate("location.pathname.split('/')[2]")
                close()
                yield from look(f"{what}, closed with {how}", "#l-word")
                at, ring = page.evaluate("[document.activeElement.dataset.id, getComputedStyle(document.activeElement).outlineStyle !== 'none']")
                if at != was:
                    yield f"{what}, closed with {how}: the focus is not on the card of {was}"
                elif ring != (how == "Escape") and how != "Back":
                    yield f"{what}, closed with {how}: the card has {'a' if ring else 'no'} ring around it"
    if "the X" not in hows:
        return
    type_in("")
    tap(".info, .who")
    settle(page)
    page.keyboard.press("Escape")
    yield from look("About", "#l-about")


def closed_link(page, size):
    """A word opened by its own link has no list to go back to. Closing it still shows the list, at the word's card, and does not lead off the site."""
    page.click("[data-x]")
    yield from in_place(page, "A word opened by its link", "debounce")
    settle(page)
    if page.evaluate("location.pathname") != "/words/":
        yield f"closing a word that was opened by its link leads to {page.url}"


def closed_in_topic(page, size):
    """Closing a word opened from a link to a topic keeps the list where it was, instead of at the start of the topic."""
    page.evaluate("scrollBy(0, 700)")
    page.wait_for_timeout(200)
    was = page.evaluate("scrollY")
    page.locator("#l-list .it").evaluate_all("l => l.find(i => i.getBoundingClientRect().top > 200).click()")
    settle(page)
    page.click("[data-x]")
    page.wait_for_function("!document.querySelector('#l-word').open")
    page.wait_for_timeout(300)
    if abs(page.evaluate("scrollY") - was) > 1 or "#topic-security" not in page.url:
        yield f"the list was at {was} and is at {page.evaluate('scrollY')}, {page.url}"


def back_to_results(page, size):
    """A search is in the address, survives a reload, and is one step: Back from a word returns to the results, and Back again to the whole list where it was."""
    page.evaluate("scrollTo(0, 1500)")
    page.wait_for_timeout(200)
    state = lambda: page.evaluate("[location.pathname + location.search, document.querySelector('#l-q').value, document.querySelector('#l-list h2').textContent.includes('“'), Math.round(scrollY)].join()")
    page.locator("#l-q").press_sequentially("slow", delay=250)
    page.wait_for_function("location.search === '?q=slow'")
    settle(page)
    if "?q=slow" not in page.evaluate("document.querySelector('link[rel=canonical]').href"):
        yield "an iPhone's Share button leaves out the search"
    page.locator("#l-list .it").nth(2).click()
    settle(page)
    page.go_back()
    page.wait_for_timeout(300)
    if not state().startswith("/words/?q=slow,slow,true"):
        yield f"Back from a word does not return to the results: {state()}"
    page.go_back()
    page.wait_for_timeout(300)
    if state() != "/words/,,false,1500":
        yield f"Back from the results does not return to the list as it was: {state()}"
    page.go_forward()
    page.wait_for_timeout(300)
    page.reload()
    settle(page)
    if not state().startswith("/words/?q=slow,slow,true"):
        yield f"a reload loses the search: {state()}"
    if size != "Phone":
        page.locator("#l-index button").nth(3).click()
        landed(page)
        if "?" in page.url:
            yield "the address keeps the search after a jump to a topic"
        page.go_back()
        page.go_forward()
        page.goto(page.url.split("?")[0] + "?q=slow")
        settle(page)


def from_front(page, size):
    """The search box on the front page leads to the results in the library, and Back returns to the front page."""
    page.fill("#ask", "two people edit")
    page.keyboard.press("Enter")
    page.wait_for_selector("#l-list .it")
    settle(page)
    if page.evaluate("document.querySelector('#l-q').value") != "two people edit" or not page.evaluate("document.querySelector('#l-list h2').textContent.includes('“two people edit”')"):
        yield f"the front page search does not show its results: {page.url}"
    page.go_back()
    if not page.locator("#ask").count():
        yield f"Back from the results leads to {page.url} and not to the front page"
    page.go_forward()
    page.wait_for_selector("#l-list .it")


def not_found(page, size):
    """An address that doesn't exist, however deep, shows our own page. It searches for the mistyped word."""
    if page.locator(".lost h1").count() != 1 or page.locator("#ask").input_value() != "debouncing":
        yield "a wrong address does not show our own page with the word in the search box"
        return
    page.click(".ask button")
    page.wait_for_selector("#l-list .it")
    settle(page)
    if page.locator("#l-list .it").first.get_attribute("data-id") != "debounce":
        yield "the search for debouncing does not find debounce"
    page.go_back()
    page.wait_for_selector(".lost")


def back_from_search(page, size):
    """A word that opens by itself during a search is one step: Back returns to the whole list, where it was before the search."""
    page.evaluate("scrollTo(0, 1500)")
    page.wait_for_timeout(200)
    page.locator("#l-q").press_sequentially("retry", delay=250)  # slow enough to open more than one word on the way
    page.wait_for_function("location.pathname === '/words/retry/'")
    settle(page)
    page.go_back()
    page.wait_for_timeout(300)
    settle(page)
    state = page.evaluate("[location.pathname, document.querySelector('#l-q').value, document.body.classList.contains('searching'), scrollY].join()")
    if state != "/words/,,false,1500":
        yield f"Back after a search does not return to the list as it was: {state}"


# One finger that moves down by `by` in small steps. Made by hand, because WebKit's test browser has no touch gestures.
PULL = """async by => { const at = document.querySelector("dialog .scen"), tick = () => new Promise(r => setTimeout(r, 16));
  const send = (type, y) => at.dispatchEvent(Object.assign(new Event(type, { bubbles: true, cancelable: true }), { touches: type === "touchend" ? [] : [{ clientX: 150, clientY: 300 + y }] }));
  send("touchstart", 0); for (let y = 2; y <= by; y += 6) { send("touchmove", y); await tick(); } await new Promise(r => setTimeout(r, 150)); send("touchend"); }"""


def pulled(page, size):
    """A short pull springs back, a pull inside a scrolled word does nothing, and a long pull from the top closes it."""
    still_open = "document.querySelector('#l-word').open && location.pathname === '/words/debounce/'"
    page.evaluate(PULL, 60)
    settle(page)
    if not page.evaluate(still_open) or page.evaluate("document.querySelector('#l-word').getBoundingClientRect().top"):
        yield "a short pull does not spring back"
    page.evaluate("document.querySelector('#l-word').scrollTop = 40")
    page.evaluate(PULL, 240)
    settle(page)
    if not page.evaluate(still_open):
        yield "scrolling up inside a word closes it"
    page.evaluate("document.querySelector('#l-word').scrollTop = 0")
    page.evaluate(PULL, 240)
    settle(page)
    if page.evaluate("document.querySelector('#l-word').open || location.pathname !== '/words/'"):
        yield "a long pull does not close the word"


def surprise(page, size):
    page.click("#l-tools [data-lucky]")
    landed(page)  # the topic at the side is marked when the slide ends, which takes longer on a busy computer
    settle(page)
    yield from word(page, size)


# Where the open word's card is in the list: how far its middle is from the middle of the part you can see.
CARD = """() => { const c = document.querySelector("#l-list .it[aria-current]"), t = document.querySelector("#l-tools").offsetHeight; if (!c) return null;
  const r = c.getBoundingClientRect(); return { off: Math.round((r.top + r.bottom) / 2 - (t + innerHeight) / 2), seen: r.top >= t - 1 && r.bottom <= innerHeight + 1, id: c.dataset.id }; }"""
# Counts the different places the list is in on the way, because a jump has none. The page's clock moves 16 ms per frame meanwhile:
# in real time, a busy computer draws so few frames that a slide looks like a jump.
# The same for the mark in the side index, which travels to the topic of the word meanwhile (travel() in library.js).
SLIDE = """() => { const seen = new Set([scrollY]), from = performance.now(); let n = 0; window.places = seen; performance.now = () => from + n * 16;
  const side = document.querySelector("#l-index"), marked = () => side.querySelector(":scope > [aria-current]")?.dataset.k; window.was = marked(); window.marks = new Set();
  const f = () => { seen.add(scrollY); n++; const lit = side.querySelector(".lit"); if (lit) window.marks.add(lit.style.clipPath); if (window.places === seen) requestAnimationFrame(f); }; f(); }"""

TRAVELLED = """() => { const side = document.querySelector("#l-index"), m = side.querySelectorAll("[aria-current]"), n = side.getBoundingClientRect(), r = m[0]?.getBoundingClientRect();
  if (m.length !== 1 || side.querySelector(".lit")) return `${m.length} topics are marked at the side after the slide`;
  if (r.top < n.top - 1 || r.bottom > n.bottom + 1) return "the marked topic at the side is out of sight";
  return window.was && window.was !== m[0].dataset.k && window.marks.size < 4 ? "the mark at the side jumps instead of travelling" : ""; }"""


def slides(page, what, act, home=None):
    """Does one thing and follows the list on its way to the word's card, or back to where it was (`home`)."""
    page.evaluate(SLIDE)
    act()
    page.wait_for_timeout(250)  # Back and Forward take a moment to start
    landed(page)
    settle(page)
    if page.evaluate("window.places.size") < 4:
        yield f"{what}: the list jumps instead of sliding"
    if page.evaluate(TRAVELLED):
        yield f"{what}: {page.evaluate(TRAVELLED)}"
    card = page.evaluate(CARD)
    if home is not None:
        if abs(page.evaluate("scrollY") - home) > 1:
            yield f"{what}: the list is at {page.evaluate('scrollY'):.0f}px and was at {home}px"
    elif not card or not card["seen"] or card["id"] != page.evaluate("location.pathname.split('/')[2]"):
        yield f"{what}: the word's card is not on screen: {card}"


def follows(page, size):
    """The list slides to the card of a random word, to the next one, and to the right place again on Back."""
    press = lambda: page.click("#l-tools [data-lucky]")
    page.evaluate("scrollTo(0, 1500)")
    page.wait_for_timeout(200)
    yield from slides(page, "Surprise me", press)
    yield from slides(page, "Surprise me again", press)
    yield from slides(page, "Back", page.go_back)


def follows_back(page, size):
    """The same back to the list itself, on Forward, and during a search. Two screens, because this is the slowest thing to check."""
    press = lambda: page.click("#l-tools [data-lucky]")
    page.evaluate("scrollTo(0, 1500)")
    page.wait_for_timeout(200)
    yield from slides(page, "Surprise me", press)
    yield from slides(page, "Back to the list", page.go_back, home=1500)
    yield from slides(page, "Forward", page.go_forward)
    page.fill("#l-q", "cache")
    page.wait_for_function("document.querySelector('#l-list section').dataset.k === 'found'")
    yield from slides(page, "Surprise me during a search", press)


def surprise_from_word(page, size):
    """Surprise me sits in the middle under an open word, a second tap in the same place gives another word, and Previous leads back to where you were."""
    at = lambda: page.evaluate("location.pathname")
    b, bar = page.locator("dialog[open] [data-lucky]").bounding_box(), page.locator("dialog[open] .turn").bounding_box()
    x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
    if abs(x - bar["x"] - bar["width"] / 2) > 1:
        yield "Surprise me is not in the middle between Previous and Next"
    seen = [at()]
    for _ in range(2):
        page.mouse.click(x, y)
        settle(page)
        seen.append(at())
    if len(set(seen)) < 3:
        yield f"two taps on Surprise me in the same place do not give two new words: {seen}"
    yield from word(page, size)
    for was in seen[1::-1]:
        page.locator("dialog[open] [data-turn='-1']").click()
        settle(page)
        if at() != was:
            yield f"Previous leads to {at()} and not back to {was}"
    if not page.locator("dialog[open] [data-turn='1']").count():
        yield "back at the first word, there is no Next"
    page.mouse.click(x, y)
    settle(page)


def changes(page, size):
    """Every version has its words: a tap shows one, with before and now when it was redrawn. Next goes on, and Escape closes it."""
    tall = page.evaluate("[...document.querySelectorAll('.log>section')].filter(s => s.getBoundingClientRect().height > 10 * innerHeight).map(s => s.id)")
    if tall:  # v1.8 once took 51 phone screens to get past
        yield f"{tall} take more than ten screens each: fold the long lists"
    page.click("#v1-7 details summary")
    page.locator("#v1-7 .rows a").nth(1).click()
    page.wait_for_function("document.querySelector('#one[open] .ba')")
    first = page.locator("#one h2").inner_text()
    page.locator("#one [data-to]").nth(1).click()
    page.wait_for_function("t => document.querySelector('#one h2').textContent !== t", arg=first)
    if page.locator("#one .ba svg.art").count() != 2 or not page.evaluate("document.activeElement.textContent.startsWith('Next')"):
        yield "Next does not show the next word before and now, with the cursor still on Next"
    page.keyboard.press("Escape")
    if page.locator("#one[open]").count():
        yield "Escape does not close the word"
    page.click("[data-show=site]")
    if page.locator(".log>section:not(.site)").evaluate_all("l => l.some(s => s.checkVisibility())") or not page.locator(".log>.site").first.is_visible():
        yield "Website does not show only the website's changes"
    page.click("[data-show=all]")
    page.locator("#v1-7 .rows a").nth(1).click()
    page.wait_for_function("document.querySelector('#one[open] .ba')")


def new_words(page, size):
    """A link to one version lands on it, and every new word is there."""
    top = page.evaluate("document.querySelector('#v1-4').getBoundingClientRect().top")
    if abs(top) > 2:
        yield f"the link to v1.4 lands {top:.0f}px off"
    n = page.locator("#v1-4 a[data-id]").count()
    if n != 80:
        yield f"v1.4 shows {n} of its 80 new words"


def pointing(page, size):
    """In the Words view, moving across the list shows no pictures on the way, resting on a word shows it, and a random word stays when the list slides under the mouse."""
    page.click("[data-view-to=words]")
    settle(page)
    open_now, spots = "document.querySelector('#l-pane').dataset.id", page.evaluate("""() => [...document.querySelectorAll('#l-list .it')].map(i => [i.dataset.id, i.getBoundingClientRect()])
      .filter(([, r]) => r.top > 200 && r.bottom < innerHeight - 40).slice(0, 7).map(([id, r]) => [id, r.x + 20, r.y + r.height / 2])""")
    start = page.evaluate(open_now)
    page.evaluate(f"() => {{ window.shows = []; new MutationObserver(() => window.shows.push({open_now})).observe(document.querySelector('#l-pane'), {{ attributeFilter: ['data-id'] }}); }}")
    for _, x, y in spots:
        page.mouse.move(x, y)
        page.wait_for_timeout(150)
    page.mouse.move(700, 5)
    page.wait_for_timeout(50)
    if passed := page.evaluate("window.shows.filter(i => i !== '" + start + "')"):
        yield f"moving across the list shows words on the way: {passed}"
    word_id, x, y = next(s for s in spots[::-1] if s[0] != start)
    page.mouse.move(x, y)
    page.wait_for_timeout(700)
    if page.evaluate(open_now) != word_id:
        yield f"resting on {word_id} does not show it"
    page.keyboard.press("r")
    page.wait_for_timeout(1500)
    if page.evaluate(open_now) != page.url.rstrip("/").split("/")[-1]:
        yield f"Surprise me opens {page.url}, and the panel shows {page.evaluate(open_now)}"


def left_alone(page, size):
    """Nothing pushes the page around while you read it, however long that takes."""
    page.add_init_script("window.pushed = []; new PerformanceObserver(l => l.getEntries().forEach(e => window.pushed.push(e.value.toFixed(4)))).observe({ type: 'layout-shift', buffered: true });")
    page.reload()
    page.wait_for_timeout(7000)
    if page.evaluate("window.pushed.length"):
        yield f"the page moves by itself: {page.evaluate('window.pushed')[:4]}"


def small_laptop(page, size):
    """On a low window, the button under the headline is on screen without scrolling."""
    page.set_viewport_size({"width": 1280, "height": 650})
    page.wait_for_timeout(200)
    low = page.evaluate("[...document.querySelectorAll('.hero .btn')].map(b => Math.round(b.getBoundingClientRect().bottom)).filter(y => y > innerHeight)")
    if low or not page.locator(".hero .btn").count():
        yield f"a button under the headline is below the edge of a small laptop: {low}"


def in_parts(page, size):
    """The word list is drawn bit by bit, because all at once freezes a phone, and every file has a fingerprint in its name, because browsers keep old ones."""
    asked = []
    page.on("request", lambda r: asked.append(r.url))
    page.add_init_script("""window.most = 0; new MutationObserver(l => { const n = l.flatMap(m => [...m.addedNodes]).reduce((k, e) => k + (e.querySelectorAll ? e.querySelectorAll(".it").length : 0), 0); window.most = Math.max(window.most, window.first ? n : 0); window.first = true; })
      .observe(document, { childList: true, subtree: true });""")
    page.reload()
    settle(page)
    page.wait_for_function("document.querySelectorAll('#l-list section').length > 50")
    n, most = page.locator("#l-list .it").count(), page.evaluate("window.most")
    if most > n / 4:
        yield f"{most} of {n} words are drawn in one go"
    plain = [u.split("/")[-1] for u in asked if re.search(r"\.(?:css|js|json|woff2)$", u) and not re.search(r"\.[0-9a-f]{10}\.\w+$", u)]
    if plain:
        yield f"no fingerprint in the name of {sorted(set(plain))}, so browsers keep showing the old one"


# name: (address, what to do there, options). Add a screen here when the site gets one.
# Browsers differ most in what keys do, so the screens about keys also run in Firefox ("firefox": True).
SCREENS = {
    "A word": ("words/debounce/", word, {}),
    "A word, dark": ("words/debounce/", word, {"dark": True}),
    "A word with a story": ("words/accordion/", story, {}),
    "A word with a story, dark": ("words/accordion/", story, {"dark": True}),
    "A word with every extra": ("words/soft-delete/", extras, {}),
    "A word with every extra, dark": ("words/soft-delete/", extras, {"dark": True}),
    "A word, when to use which": ("words/continuous-delivery-vs-deployment/", story, {}),
    "A word, before its script": ("words/debounce/", own_page, {}),
    "First screen, library": ("words/", first_screen, {}),
    "First screen, library as you left it": ("words/", chosen, {}),
    "First screen, a word": ("words/debounce/", first_screen, {}),
    "First screen, a word from the last topic": ("words/working-agreement/", first_screen, {}),
    "First screen, front page": ("", first_screen, {}),
    "First screen, what's new": ("changes/", first_screen, {}),
    "First screen, a link to a topic": ("words/#topic-security", gray_bars, {}),
    "A word, old link": ("words/#debounce", old_link, {}),
    "A word, its links": ("words/debounce/", links, {}),
    "A word, linked words": ("words/debounce/", linked_words, {}),
    "A word, linked words, dark": ("words/debounce/", linked_words, {"dark": True}),
    "A word, to its topic": ("words/debounce/", to_topic, {}),
    "The next word": ("words/debounce/", next_word, {"skip": "Desktop"}),
    "A closed word": ("words/", closed, {"skip": "Desktop"}),
    "A closed word, somewhere else in the list": ("words/", closed_elsewhere, {"skip": "Desktop"}),
    "Closed, without the keyboard": ("words/", no_keyboard(("the X", "Back")), {}),
    "Closed with a key or beside it, without the keyboard": ("words/", no_keyboard(("Escape", "a click beside it")), {"skip": "Desktop"}),  # there a word opens beside the list
    "A closed word, from its link": ("words/debounce/", closed_link, {"skip": "Desktop"}),
    "A closed word, from a topic": ("words/#topic-security", closed_in_topic, {"skip": "Desktop"}),
    "A search and back": ("words/", back_to_results, {}),
    "A search, from its link": ("words/?q=slow", None, {}),
    "A search, by another name": ("words/?q=logical+deletion", other_name, {}),
    "A search, from the front page": ("", from_front, {}),
    "Back after a search": ("words/", back_from_search, {"only": "Desktop"}),
    "A word pulled down": ("words/debounce/", pulled, {"only": "Phone"}),
    "A random word": ("words/", surprise, {}),
    "Random words, and back": ("words/", follows, {"only": "Desktop"}),
    "Random words, back to the list and forward": ("words/", follows_back, {"only": "Desktop"}),
    "A random word, from a word": ("words/debounce/", surprise_from_word, {"skip": "Desktop"}),
    "Library": ("words/", None, {}),
    "Library, quiet": ("words/", quiet, {}),
    "Library, about": ("words/", about, {}),
    "Library, beside about": ("words/", beside_about, {}),
    "Library, beside a word": ("words/", beside_word, {"only": "Tablet"}),
    "Library, both bars": ("words/", bars, {}),
    "Library, scrolled": ("words/", scrolled, {}),
    "Library, searching": ("words/", search, {}),
    "Library, typing a search": ("words/", typing, {"only": "Phone"}),
    "Library, search cleared": ("words/", cleared, {}),
    "Library, one result": ("words/", one_result, {}),
    "Library, a misspelled search": ("words/", misspelled, {}),
    "Library, a search by phrase": ("words/?q=sends+the+form+twice", by_phrase, {}),
    "Library, card keys": ("words/", card_keys, {"only": "Desktop", "firefox": True}),
    "Library, card keys, dark": ("words/", card_keys, {"only": "Desktop", "dark": True}),
    "Library, Escape": ("words/", escape, {"only": "Desktop", "firefox": True}),
    "Library, arrows through the topics": ("words/", long_way, {"only": "Desktop", "firefox": True}),
    "Library, far down": ("words/", far_down, {}),
    "Library, topic jump": ("words/", topic, {"skip": "Phone"}),
    "Library, pictures": ("words/", view("pictures"), {}),
    "Library, words": ("words/", view("words"), {}),
    "Library, switching": ("words/", switches(0), {}),
    "Library, switching far down": ("words/", switches(3000), {}),
    "Library, names of the icons": ("words/", names, {"only": "Desktop"}),
    "Library, names of the icons, dark": ("words/", names, {"only": "Desktop", "dark": True}),
    "Library, pointing at words": ("words/", pointing, {"only": "Desktop"}),
    "Library, drawn in parts": ("words/", in_parts, {"only": "Phone"}),
    "Library, dark": ("words/", None, {"dark": True}),
    "What's new": ("changes/", None, {}),
    "What's new, dark": ("changes/", None, {"dark": True}),
    "What's new, new words": ("changes/#v1-4", new_words, {}),
    "What's new, beside a word": ("changes/", beside_change, {}),
    "What's new, a word": ("changes/", changes, {}),
    "What's new, a word, dark": ("changes/", changes, {"dark": True}),
    "Not found": ("words/debouncing/", not_found, {"missing": True}),
    "Not found, dark": ("words/debouncing/", not_found, {"missing": True, "dark": True}),
    "Front page": ("", None, {"full": True}),
    "Front page, note": ("", front_note, {}),
    "Front page, left alone": ("", left_alone, {"skip": "Tablet"}),
    "Front page, small laptop": ("", small_laptop, {"only": "Desktop"}),
    "Front page, dark": ("", None, {"dark": True}),
}
# The same "random" word and die on every run, so two runs can be compared.
SEED = "{ let s = 7; Math.random = () => (s = s * 16807 % 2147483647) / 2147483647; }"


def settle(page):
    """Waits until fonts and the pictures on screen are there, and everything that moves once has finished moving."""
    page.wait_for_function("""() => document.fonts.status === "loaded" && (!document.querySelector("#l-list") || document.querySelector("#l-list:not([aria-busy]) .it")) && !document.querySelector(".hero:not(.ready), .settling")
      && [...document.querySelectorAll("[data-art]")].every(p => { const r = p.getBoundingClientRect(); return !r.width || r.bottom < 0 || r.top > innerHeight || p.closest("[inert]") || p.firstChild; })
      && document.getAnimations().every(a => a.playState !== "running" || a.effect.getComputedTiming().iterations === Infinity || a.timeline !== document.timeline)""")  # asked on every frame. Asked by the clock, WebKit on a busy computer says that a movement is over before it has drawn its end
    page.wait_for_timeout(150)


@functools.cache
def playwright():
    """One per worker process, like the browsers."""
    p = sync_playwright().start()
    atexit.register(p.stop)
    return p


@functools.cache
def launch(engine):
    return getattr(playwright(), engine).launch()


def visit(engine, size, screen, base):
    """Opens one screen. Returns its picture and the rules it breaks."""
    path, act, opt = SCREENS[screen]
    browser = launch(engine)
    device = {k: v for k, v in playwright().devices[SIZES[size][engine]].items() if k != "default_browser_type"}
    if size == "Desktop":
        device |= {"viewport": DESKTOP, "screen": DESKTOP}
    context = browser.new_context(**device, color_scheme="dark" if opt.get("dark") else "light")
    context.add_init_script(SEED)
    page, wrong = context.new_page(), []
    page.set_default_timeout(15000)
    # Safari calls it an access error when you leave a page that is still loading a file. The files are all on this server, so it can't be a real one.
    left = lambda e: base.split("/")[2] in str(e) and str(e).rstrip().endswith("due to access control checks.")
    page.on("pageerror", lambda e: None if left(e) else wrong.append(f"script error: {e}"))
    page.on("response", lambda r: wrong.append(f"{r.status}: {r.url[len(base):]}") if r.status >= 400 and not (opt.get("missing") and r.request.is_navigation_request()) else None)
    try:
        page.goto(base + path)
        settle(page)
        wrong += (act(page, size) if act else None) or []
        settle(page)
        wrong += page.evaluate(RULES)
    except Error as e:
        wrong.append("could not finish: " + e.message.splitlines()[0])
    page.emulate_media(reduced_motion="reduce")  # the rules saw it moving; the picture holds still
    page.wait_for_timeout(700 if "Front" in screen else 100)
    shot = Image.open(io.BytesIO(page.screenshot(full_page=opt.get("full", False)))).convert("RGB")
    context.close()
    return shot, list(dict.fromkeys(wrong))


def old_pictures(folder, engine, size, screen):
    """Where the pictures of one screen of the old site are kept: one, and a second one if a second look was needed."""
    name = re.sub(r"[^a-z0-9]+", "-", f"{engine} {size} {screen}".lower())
    return [os.path.join(folder, f"{name}.{k}.png") for k in (1, 2)]


def timed(look):
    @functools.wraps(look)
    def inner(engine, size, screen, *rest):
        start = time.time()
        out = look(engine, size, screen, *rest)
        print(f"{time.time() - start:5.1f} s  {screen}, {size.lower()}, {engine}", flush=True)  # what cost() is about
        return out
    return inner


@timed
def look(engine, size, screen, new, old, keep):
    """Opens one screen now and, given the old site, as it was before. Returns its picture, the rules it breaks and the old picture.

    `old` is empty when the folder `keep` has the old pictures already. With both empty there is nothing to compare."""
    shot, wrong = visit(engine, size, screen, new)
    if not old and not keep:
        return shot, wrong, None
    files = old_pictures(keep, engine, size, screen) if keep else []
    olds = [Image.open(f).convert("RGB") for f in files if os.path.exists(f)]
    fresh = not olds
    if fresh:
        olds = [visit(engine, size, screen, old)[0]]
    before = olds[0]
    if all(share_changed(o, shot) > CLEAR for o in olds):
        pass  # no need for a second look
    elif all(changed(o, shot) for o in olds):
        # The browser now and then draws the same page slightly differently. A real change shows up every time, so look again.
        again = visit(engine, size, screen, new)[0]
        if fresh:
            olds.append(visit(engine, size, screen, old)[0])
        if not all(changed(a, b) for a in olds for b in (shot, again)):
            before = shot
    else:
        before = shot
    if fresh:
        for f, o in zip(files, olds):
            o.save(f, compress_level=1)
    return shot, wrong, before


def serve(folder):
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def send_error(self, code, *a):  # as GitHub Pages does, but here the site is at the root
            body = open(os.path.join(folder, "404.html")).read().replace('<base href="/speak-engineer/">', '<base href="/">').encode() if os.path.exists(os.path.join(folder, "404.html")) else b""
            self.send_response(code)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=folder))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_port}/"


def build(root, out):
    speak.site(root, out)
    return serve(out)


def changed(a, b):
    """The box around everything that differs between two pictures, or None."""
    if a is b:
        return None
    if a.size != b.size:
        return (0, 0, *b.size)
    return ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > 16 else 0).getbbox()


def share_changed(a, b):
    """How much of a picture is different, from 0 to 1."""
    if a.size != b.size:
        return 1
    same = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > 16 else 0).histogram()[0]
    return 1 - same / (a.width * a.height)


def data_uri(img):
    img = img.copy()
    img.thumbnail((1440, 20000))
    f = io.BytesIO()
    img.save(f, "JPEG", quality=80)
    return "data:image/jpeg;base64," + base64.b64encode(f.getvalue()).decode()


CSS = """body{margin:0;padding:20px;background:#f3efe8;color:#1c1917;font:16px/1.5 system-ui,sans-serif}h1{margin:0;font-size:26px}h2{margin:36px 0 10px;font-size:21px}h3{margin:20px 0 8px;font-size:17px}
.bad{padding:12px 16px;border-radius:10px;background:#fde2dd}.row{display:flex;flex-wrap:wrap;gap:16px;align-items:flex-start}figure{margin:0}figcaption{font-size:14px;color:#57534e}
img{display:block;max-width:100%;border:1px solid #dcd4c6;border-radius:8px}.Phone{width:230px}.Tablet{width:440px}.Desktop{width:620px}figure{max-width:100%}.tall{max-height:900px;overflow:auto}"""


def report(shots, faults, against):
    fig = lambda size, label, uri: f'<figure class="{size}"><figcaption>{label}</figcaption><div class="tall"><img src="{uri}" alt=""></div></figure>'

    def shrink(shot):
        """The box around what changed, and the pictures for the report: the new one, and if it changed also the old one and the new one with the box."""
        new, old = shot
        box = old and changed(old, new)
        if not box:
            return None, data_uri(new), "", ""
        x0, y0, x1, y1 = box
        marked = new.copy()
        ImageDraw.Draw(marked).rectangle((max(0, x0 - 6), max(0, y0 - 6), min(new.width - 1, x1 + 6), min(new.height - 1, y1 + 6)), outline="#dc2626", width=max(3, new.width // 200))
        return box, data_uri(new), data_uri(old), data_uri(marked)

    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:  # this takes the most time
        small = dict(zip(shots, pool.map(shrink, shots.values())))
    diffs = {k: v for k, v in small.items() if v[0]}
    out = [f"<h1>{f'Layout problems on {len(faults)} screens' if faults else 'Every layout rule passed'}</h1>"]
    if faults:
        out.append('<ul class="bad">' + "".join(f"<li><b>{html.escape(w)}</b>: {html.escape('; '.join(m))}</li>" for w, m in faults) + "</ul>")
    if against:
        out.append(f"<p>{len(diffs)} of {len(shots)} pictures look different from before this change.</p>")
    if diffs:
        out.append("<h2>Changed: before, then after</h2><p>The red box is around what changed.</p>")
    for (screen, size), (_, _, old, marked) in diffs.items():
        out.append(f"<h3>{screen}, {size.lower()}</h3><div class='row'>{fig(size, 'Before', old)}{fig(size, 'After', marked)}</div>")
    out.append("<section><h2>Every screen</h2>")
    for screen in SCREENS:
        row = [fig(size, size, new) for (s, size), (_, new, _, _) in small.items() if s == screen]
        out.append(f"<h3>{screen}</h3><div class='row'>{''.join(row)}</div>")
    return f'<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Site check</title><style>{CSS}</style>' + "\n".join(out) + "</section>", [f"{screen}, {size.lower()} (from {x0},{y0} to {x1},{y1})" for (screen, size), ((x0, y0, x1, y1), *_) in diffs.items()]


def photograph(engine, path, short):
    """The report as one picture, to post where a person will see it. With changes to show, it leaves out the rest."""
    page = launch(engine).new_page(viewport={"width": 1400, "height": 900})
    page.goto("file://" + os.path.abspath(path))
    if short:
        page.add_style_tag(content="section{display:none}")
    page.screenshot(path=path.replace(".html", ".png"), full_page=True)
    page.close()


def pack(result):
    """What look() found, small enough to send to another computer, without losing anything."""
    def png(img):
        f = io.BytesIO()
        img.save(f, "PNG", compress_level=1)
        return f.getvalue()
    shot, wrong, before = result
    return shot and png(shot), wrong, "same" if before is shot else before and png(before)


def unpack(result):
    image = lambda png: png and Image.open(io.BytesIO(png)).convert("RGB")
    shot, wrong, before = result
    shot = image(shot)
    return shot, wrong, shot if before == "same" else image(before)


def every_job(browsers):
    return [(engine, size, screen) for engine in browsers for size in SIZES for screen in SCREENS
            if SCREENS[screen][2].get("skip") != size and SCREENS[screen][2].get("only", size) == size
            and (engine != "firefox" or size == "Desktop" and SCREENS[screen][2].get("firefox"))]


ORDER = lambda job: every_job(NAMES).index(job)


def visit_all(a, which, count):
    """Opens the screens of this shard: {(engine, size, screen): (picture or None, rules it breaks, old picture or None)}."""
    jobs = share(every_job(a.browsers), which, count)
    show = lambda engine, size: len(a.browsers) == 1 and not a.shard or shown(engine, size)
    if a.keep:
        os.makedirs(a.keep, exist_ok=True)
    start = time.time()
    kept = lambda job: a.keep and os.path.exists(old_pictures(a.keep, *job)[0])
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor() as threads:
        new, old = threads.submit(build, ROOT, os.path.join(tmp, "new")), None
        if a.against and any(show(*job[:2]) and not kept(job) for job in jobs):
            tree = os.path.join(tmp, "tree")
            subprocess.run(["git", "-C", ROOT, "worktree", "add", "--quiet", "--detach", tree, a.against], check=True)
            try:
                old = build(tree, os.path.join(tmp, "old"))
            finally:
                subprocess.run(["git", "-C", ROOT, "worktree", "remove", "--force", tree], check=True)
        new, results = new.result(), {}
        print(f"{time.time() - start:5.1f} s  to build the site{' and the old one' if old else ''}", flush=True)
        with concurrent.futures.ProcessPoolExecutor(WORKERS[a.browsers[0]] if len(a.browsers) == 1 else os.cpu_count()) as pool:
            running = {}
            for job in sorted(jobs, key=lambda j: -cost(*j)):  # the slowest first, so that none is left for the end
                compare = a.against and show(*job[:2])
                running[job] = pool.submit(look, *job, new, old if compare and not kept(job) else None, a.keep if compare else "")
            for job, done in running.items():
                shot, wrong, before = done.result()
                results[job] = (shot if show(*job[:2]) else None), wrong, before
    return results


def shown(engine, size):
    """One set of pictures for the report: phone and tablet as Safari draws them, desktop as Chrome does."""
    return engine == ("chromium" if size == "Desktop" else "webkit")


def cost(engine, size, screen):
    """About how much work a screen is, to give every computer as much to do. Measured on GitHub; a wrong guess only costs time."""
    slow = {links: 3, switches: 4, first_screen: 2, chosen: 2, gray_bars: 2, surprise_from_word: 3, closed_elsewhere: 4, follows: 5, follows_back: 5, own_page: 2, far_down: 2, closed: 2, back_to_results: 2, topic: 2, surprise: 2, pulled: 2, card_keys: 3, escape: 2, long_way: 2}
    return slow.get(SCREENS[screen][1], 1) * (2 if shown(engine, size) else 1)  # these are opened again when they look different


def share(jobs, which, count):
    """The jobs for one of several computers: the slowest first, each to the computer with the least to do."""
    loads = [[0, k, []] for k in range(count)]
    for job in sorted(jobs, key=lambda j: -cost(*j)):
        least = min(loads)
        least[0] += cost(*job)
        least[2].append(job)
    return loads[which - 1][2]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--against", default="", help="git ref to compare the pictures with, such as origin/main")
    ap.add_argument("--browsers", nargs="+", default=list(NAMES), choices=list(NAMES))
    ap.add_argument("--out", default=os.path.join(HERE, "_check"))
    ap.add_argument("--only", nargs="+", default=[], metavar="SCREEN", help="open only these screens, such as \"A word\"")
    ap.add_argument("--shard", default="", help="which part of the screens to open, such as 2/7. Leaves its results in --out for --merge")
    ap.add_argument("--merge", default="", help="opens nothing: makes the report from the results of every shard, somewhere in this folder")
    ap.add_argument("--keep", default="", help="folder for the pictures of the old site, so that a next run with the same old site need not take them again")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    which, count = map(int, (a.shard or "1/1").split("/"))
    for name in set(SCREENS) - set(a.only) if a.only else ():
        del SCREENS[name]
    assert SCREENS, f"no such screen: {a.only}"

    if a.merge:
        results = {}
        for part in glob.glob(os.path.join(a.merge, "**", "*.part"), recursive=True):
            with open(part, "rb") as f:
                results |= pickle.load(f)
        with concurrent.futures.ThreadPoolExecutor() as pool:
            results = dict(zip(results, pool.map(unpack, results.values())))
    else:
        results = visit_all(a, which, count)
        if a.shard:
            with open(os.path.join(a.out, f"{a.browsers[0]}-{which}.part"), "wb") as f:
                pickle.dump({job: pack(result) for job, result in results.items()}, f)

    faults, shots = [], {}
    for (engine, size, screen), (shot, wrong, before) in sorted(results.items(), key=lambda r: ORDER(r[0])):
        where = f"{screen}, {size.lower()}, {NAMES[engine]}"
        wrong = wrong[:MOST] + ([f"and {len(wrong) - MOST} more"] if len(wrong) > MOST else [])
        faults += [(where, wrong)] if wrong else []
        if wrong or not a.merge:
            print("FAIL" if wrong else "ok  ", where, *(f"\n       {w}" for w in wrong), flush=True)
        if shot:
            shots[screen, size] = shot, before
    if a.shard:
        sys.exit(bool(faults))
    if a.merge:  # a computer that never finished must not look like a pass
        missing = [k for k in every_job(NAMES) if k not in results]
        faults += [(", ".join(k), ["was not checked"]) for k in missing]
    path = os.path.join(a.out, "report.html")
    page_html, diffs = report(shots, faults, a.against or a.merge)
    with open(path, "w") as f:
        f.write(page_html)
    photograph("chromium" if a.merge else a.browsers[-1], path, bool(diffs))
    lines = [f"Layout problems on {len(faults)} screens." if faults else "Every layout rule passed."]
    lines += [f"- {where}: {'; '.join(wrong)}" for where, wrong in faults]
    if a.against or a.merge:
        lines += ["", f"{len(diffs)} of {len(shots)} pictures look different from before this change.", *(f"- {d}" for d in diffs)]
    print("\n" + "\n".join(lines) + f"\nPictures: {path}")
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f:
            f.write("\n".join(lines).replace("<", "&lt;") + "\n")
    sys.exit(bool(faults))


if __name__ == "__main__":
    main()
