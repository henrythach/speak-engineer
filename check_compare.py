"""Tries the before-and-after page in a browser, the way the owner uses it, on a desktop and on a phone.

    python check_compare.py      # about 20 seconds

  menu      every category with its number of cards; it follows the page and says how many are left; behind a button on a phone
  slider    off at the start; then both pictures lie on top of each other, and dragging moves the line. None where nothing changed in the picture
  comments  a box on every card. A comment is saved, comes back, and is removed when the box is empty again; without the database it can be copied
  yes       an empty box is never a yes on a card that needs one
  fit       nothing is wider than the screen, and the floating buttons do not cover each other
The database of a published page is played by STORE, so this can't see whether the real one lets the owner write: try that after publishing.
"""
import os
import sys

import yaml
from playwright.sync_api import sync_playwright

import compare

# what claude.use("db") gives a page, as far as the template uses it
STORE = """window.saved = JSON.parse(sessionStorage.saved || "{}"); window.claude = {use: async () => ({collection: path => {
  let tell; const snap = () => ({metadata: {fromCache: false}, docs: Object.entries(saved).map(([id, d]) => ({id, data: () => d}))});
  const done = () => { sessionStorage.saved = JSON.stringify(saved); window.path = path; tell(snap()); };
  return {doc: id => ({set: async d => { saved[id] = d; done(); }, delete: async () => { delete saved[id]; done(); }}), onSnapshot: next => { tell = next; setTimeout(() => next(snap()), 50); }};
}})};"""


ADDRESS = "http://review.test/"  # a page from a file sometimes forgets what it stored when it is loaded again


def tries(plan, browser, text):
    cards = [i for g in plan["groups"] for i in g["cards"]]
    asked = list(plan.get("approve") or {})
    for screen, size in (("desktop", (1200, 610)), ("phone", (360, 740))):
        context = browser.new_context(viewport={"width": size[0], "height": size[1]}, has_touch=screen == "phone")
        page = context.new_page()
        page.route("**/*", lambda route: route.fulfill(body=text, content_type="text/html; charset=utf-8"))
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(STORE)
        page.goto(ADDRESS)
        has = lambda js, arg=None: page.evaluate(js, arg)
        settle = lambda: page.wait_for_timeout(120)
        says = lambda ok, what: [] if ok else [f"{screen}: {what}"]

        # menu
        counts = has("[...document.querySelectorAll('.menu a[data-cards] b')].map(b => b.textContent).filter(Boolean).map(Number)")
        yield from says(counts == [len(plan["first"])] + [len(g["cards"]) for g in plan["groups"]], f"the numbers in the menu are {counts}")
        yield from says(page.locator("#menu").is_visible() == (screen == "desktop"), "the menu is not where it belongs")
        for k in (1, len(plan["groups"]) // 2 + 1, len(plan["groups"])):
            has("k => document.querySelector('#g' + k).scrollIntoView({behavior: 'instant'})", k)
            settle()
            at, left = has("document.querySelector('.menu [aria-current]').getAttribute('href')"), has("document.querySelector('.menu .at').textContent")
            yield from says(screen == "phone" or has("document.querySelector('.menu .at').getBoundingClientRect().top >= 0"), f"at category {k}, how many cards are left has scrolled out of the menu")
            yield from says(at == f"#g{k}", f"at category {k}, the menu lights up {at}")
            before = sum(len(g["cards"]) for g in plan["groups"][:k - 1])
            yield from says(any(f"Card {n} of {len(cards)}, {len(cards) - n} left" == left for n in (before, before + 1, before + 2)), f"at category {k}, the menu says “{left}”")
        if screen == "phone":
            page.click("#open")
            yield from says(page.locator("#menu").is_visible(), "the button does not open the menu")
            page.click(".menu a[href='#g1']")
            settle()
            yield from says(not page.locator("#menu").is_visible() and abs(has("document.querySelector('#g1').getBoundingClientRect().top")) < 80, "a category in the menu does not lead there")
        fit = "document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('main *')].every(e => e.closest('svg') || e.getBoundingClientRect().right <= innerWidth + 1)"
        yield from says(has(fit), "something is wider than the screen")
        yield from says(has("(() => { const a = document.querySelector('#open'), b = document.querySelector('.sw').getBoundingClientRect(); return b.right <= innerWidth && (!a.offsetWidth || a.getBoundingClientRect().right < b.left && a.getBoundingClientRect().left >= 0); })()"), "the floating buttons cover each other")

        # slider
        yield from says(not has("document.body.classList.contains('slide')"), "the slider is on at the start")
        if page.locator(".pics.differ").count():
            box = page.locator(".pics.differ").first
            tops = "[...document.querySelector('.pics.differ').querySelectorAll('.pic')].map(e => Math.round(e.getBoundingClientRect().top) + ' ' + Math.round(e.getBoundingClientRect().left))"
            box.scroll_into_view_if_needed()
            yield from says(len(set(has(tops))) == 2, "the pictures are not beside each other at the start")
            was = has("document.querySelector('.pics.differ').closest('section').getBoundingClientRect().top")
            page.click("#slide")
            settle()
            now = has("document.querySelector('.pics.differ').closest('section').getBoundingClientRect().top")
            yield from says(len(set(has(tops))) == 1, "the slider does not lay the pictures on top of each other")
            yield from says(abs(now - was) < 3 or has("scrollY") == 0, f"the page jumps {now - was:.0f} when the slider goes on")
            box.scroll_into_view_if_needed()
            r = box.bounding_box()
            page.mouse.move(r["x"] + r["width"] / 2, r["y"] + 90)
            page.mouse.down()
            page.mouse.move(r["x"] + r["width"] / 4, r["y"] + 90)
            page.mouse.up()
            yield from says(has("document.querySelector('.grip').getAttribute('aria-valuenow')") == "25", "dragging does not move the line")
            cuts = has("['.was', '.is'].map(q => getComputedStyle(document.querySelector('.pics.differ ' + q + ' .pic')).clipPath)")
            yield from says("75%" in cuts[0] and "25%" in cuts[1], f"the pictures are not cut off at the line: {cuts}")
            yield from says(has(fit), "with the slider, something is wider than the screen")
            page.click("#slide")

        # comments
        boxes = has("[...document.querySelectorAll('section[data-id]')].filter(s => s.querySelectorAll('textarea').length === 1).map(s => s.dataset.id)")
        yield from says(boxes == cards, "not every card has one comment box")
        yield from says(has("[...document.querySelectorAll('section[data-id]')].every(s => ['textarea', '.verdict'].every(q => !s.querySelector(q) || Math.abs(s.querySelector(q).getBoundingClientRect().left - s.getBoundingClientRect().left) < 1))"), "a box is not in line with its card: does the page use a class name of style.css?")
        one = page.locator(f"section[data-id='{cards[0]}'] textarea")
        one.fill("The arrow is <b>wrong</b>")
        one.blur()
        settle()
        kept = has("saved")
        yield from says(list(kept) == [cards[0]] and kept[cards[0]]["comment"] == "The arrow is <b>wrong</b>" and kept[cards[0]]["number"] == 1, f"a comment is saved as {kept}")
        yield from says(has("window.path") == f"releases/{plan['version']}/comments", "the comments are saved somewhere else than CLAUDE.md says")
        yield from says("1 comment" in has("document.querySelector('.menu a[href=\"#g1\"] em').textContent"), "the menu does not say where the comment is")
        yield from says(has("document.querySelector('#sum').textContent").startswith("1 comment."), "the comment is not in the list at the end")
        page.reload()
        settle()
        yield from says(one.input_value() == "The arrow is <b>wrong</b>", "the comment is gone after a reload")
        one.fill("")
        one.blur()
        settle()
        yield from says(has("saved") == {}, "an empty box still counts as a comment")

        # yes
        yield from says(has("[...document.querySelectorAll('.verdict')].map(a => a.closest('section').dataset.id)") == sorted(asked, key=cards.index), "the question is not on the cards that need a yes")
        if asked:
            yield from says("needs your yes or no" in has("document.querySelector('#sum').textContent") and "needs your yes or no" in has("document.querySelector('#menu').textContent"), "nothing says that a yes is still needed")
            page.click(f"section[data-id='{asked[0]}'] .verdict [value=yes]")
            settle()
            yield from says(has("saved")[asked[0]]["answer"] == "yes", "a yes is not saved")
        yield from (f"{screen}: {e}" for e in errors)
        context.close()

    # without the database: the browser keeps the comment, and the page says to copy it
    page = browser.new_page()
    page.route("**/*", lambda route: route.fulfill(body=text, content_type="text/html; charset=utf-8"))
    page.goto(ADDRESS)
    page.locator("section textarea").first.fill("Too small")
    page.wait_for_timeout(800)
    page.reload()
    if page.locator("section textarea").first.input_value() != "Too small" or "Copy them" not in page.locator("#sum").inner_text():
        yield "without the database, a comment is lost or nobody is told to copy it"


def main():
    plan = yaml.safe_load(open(os.path.join(compare.ROOT, "compare.yaml"), encoding="utf-8"))
    text = compare.build(plan)
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH"))
        bad = list(tries(plan, browser, text))
        browser.close()
    for what in bad:
        print(what)
    print(f"{len(bad)} things are wrong with the before-and-after page" if bad else "The before-and-after page works on a desktop and on a phone.")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
