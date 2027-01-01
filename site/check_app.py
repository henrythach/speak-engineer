"""Check the installed app: it works without a connection, and never shows an old version when there is one.

    python site/check_app.py                       # Chrome and WebKit
    python site/check_app.py --browsers chromium   # when WebKit is not installed

Serves the site the way GitHub Pages does (browsers may keep every file for 10 minutes), publishes a new version
half way, and cuts the connection. The browser is told that it was opened from the home screen.
"""
import argparse, concurrent.futures, hashlib, http.server, os, shutil, subprocess, sys, tempfile, threading

from playwright.sync_api import Error, sync_playwright

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SITE = {"folder": "", "online": True, "asked": []}


class Pages(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def translate_path(self, path):
        self.directory = SITE["folder"]
        return super().translate_path(path.removeprefix("/speak-engineer"))

    def do_GET(self):
        if not SITE["online"]:
            self.close_connection = True  # hangs up without an answer
            return
        SITE["asked"].append(self.path)
        del self.headers["If-Modified-Since"]  # compare content like GitHub Pages, not dates
        path = self.translate_path(self.path)
        path = os.path.join(path, "index.html") if os.path.isdir(path) else path
        self.tag = None
        if os.path.isfile(path):
            with open(path, "rb") as f:
                self.tag = f'"{hashlib.sha256(f.read()).hexdigest()[:16]}"'
            if self.headers.get("If-None-Match") == self.tag:
                self.send_response(304)
                self.end_headers()
                return
        super().do_GET()

    def end_headers(self):
        self.send_header("Cache-Control", "max-age=600")
        if self.tag:
            self.send_header("ETag", self.tag)
        super().end_headers()


def build(tmp, name, change=False):
    """The site as it is, or as a later version where one meaning on the first screen is different."""
    src = os.path.join(tmp, "src-" + name)
    for d in ("words", "lib", "templates", "media", "site"):
        shutil.copytree(os.path.join(ROOT, d), os.path.join(src, d), ignore=shutil.ignore_patterns("_*site", "_check", "__pycache__"))
    for f in ("VERSION", "changelog.yaml", "note.md"):
        shutil.copy(os.path.join(ROOT, f), src)
    if change:
        path = os.path.join(src, "site", "words", "index.html")
        text = open(path).read()
        open(path, "w").write(text.replace("<title>", "<title>New: ", 1).replace('data-title="', 'data-title="New: ', 1))
        path = os.path.join(src, "site", "library.js")
        open(path, "a").write("\ndocument.documentElement.dataset.newScript = 1;\n")
    out = os.path.join(tmp, name)
    subprocess.run([sys.executable, os.path.join(src, "site", "make_site.py"), "--out", out], check=True, stdout=subprocess.DEVNULL, env={"SPEAK_ENGINEER_REPO": ROOT, **os.environ})
    return out


READY = "document.querySelector('#l-list:not([aria-busy])') && !document.querySelector('.settling')"
CACHES = "async () => (await caches.keys()).filter(k => k.startsWith('se-')).join()"
SAVED = "async n => { const k = (await caches.keys()).filter(k => k.startsWith('se-')); return k.length === 1 && k[0] === 'se-' + n && navigator.serviceWorker.controller?.state === 'activated'; }"
# Puts the app away and opens it again `minutes` later.
SLEEP = """minutes => { const real = Date.now, set = h => { Object.defineProperty(document, "hidden", { value: h, configurable: true }); document.dispatchEvent(new Event("visibilitychange")); };
  set(true); Date.now = () => real() + minutes * 60e3; set(false);
  delete document.hidden; }"""  # deleted, so that a page that is really going away says so


def saved(page):
    """Waits until the version on screen is saved, and older ones are gone."""
    build = page.get_attribute("meta[name=build]", "content")
    for _ in range(100):
        if page.evaluate(SAVED, build):
            return
        page.wait_for_timeout(100)
    raise Error(f"version {build} was not saved, there is only: {page.evaluate(CACHES)}")


def run(browser, url, old, new):
    SITE.update(folder=old, online=True, asked=[])
    is_new = lambda page: page.title().startswith("New: ") and page.evaluate("document.documentElement.dataset.newScript === '1'")

    # In a normal tab nothing is saved and nothing extra is loaded.
    context = browser.new_context(viewport={"width": 390, "height": 844})
    page = context.new_page()
    page.goto(url + "words/")
    page.wait_for_function(READY)
    page.wait_for_timeout(500)
    alone = not page.evaluate("navigator.serviceWorker.getRegistrations().then(r => r.length)") and not any("/app." in p or "sw.js" in p for p in SITE["asked"])
    yield "a normal browser tab is left alone", alone
    context.close()

    context = browser.new_context(viewport={"width": 390, "height": 844})
    context.add_init_script("Object.defineProperty(navigator, 'standalone', { value: true })")
    page = context.new_page()
    page.set_default_timeout(15000)
    errors = []
    page.on("pageerror", lambda e: errors.append(f"{page.url[len(url):] or 'front page'}: {e.message} {e.stack}"))
    page.goto(url + "words/")
    page.wait_for_function(READY)
    saved(page)
    color = lambda: page.evaluate("document.querySelector('meta[name=theme-color]').content === getComputedStyle(document.body).backgroundColor")
    first = color()
    page.click(".theme")
    page.wait_for_timeout(1500)
    yield "the strip behind the clock follows light and dark", first and color()

    SITE["online"] = False
    page.goto(url + "words/")
    page.wait_for_function(READY)
    page.evaluate("document.querySelector('#l-list [data-k=visual-design]').scrollIntoView()")
    page.wait_for_function("(() => { const s = document.querySelector('#l-list [data-k=visual-design] .pic'); return s && s.querySelector('svg'); })()")
    yield "offline: every word is there, with its picture", page.locator("#l-list .it").count() > 1000
    page.goto(url + "words/?q=sends+the+form+twice")
    page.wait_for_function("document.querySelector('#l-list .it')?.dataset.id === 'debounce'")
    yield "offline: search still knows the search phrases", True
    page.goto(url + "words/debounce/")
    page.wait_for_function("document.querySelector('dialog[open] .entry .pic svg')")
    yield "offline: the page of a word opens that word", page.locator("dialog[open] .term").inner_text() == "debounce" and page.url.endswith("/words/debounce/")
    page.goto(url)
    yield "offline: the front page opens", page.locator(".hero h1").count() == 1
    page.goto(url + "changes/")
    page.locator("a[data-id=event-sourcing]").first.dispatch_event("click")
    page.wait_for_function("document.querySelector('dialog[open] .entry .pic svg')")
    yield "offline: what's new opens, and a word on it opens in the library", page.url.endswith("/words/event-sourcing/")
    # app.js finds sw.js from its own address, which must stay right when the library changes the one of the page.
    app = page.evaluate("[...document.scripts].map(s => s.src).find(s => /\\/app\\.\\w+\\.js$/.test(s))")
    yield "app.js keeps its address when the page changes its own", bool(app) and app.rsplit("/", 1)[0] + "/" == url

    SITE.update(online=True, folder=new)
    page.goto(url + "words/")
    page.wait_for_function(READY)
    yield "a new version shows the first time you open the app", is_new(page)
    saved(page)
    SITE["online"] = False
    page.reload()
    page.wait_for_function(READY)
    yield "offline: the new version is the saved one", is_new(page)

    SITE.update(online=True, folder=old)  # any other version is a newer one
    page.evaluate("scrollTo(0, 5000)")
    page.wait_for_timeout(300)
    page.evaluate(SLEEP, .5)
    page.wait_for_timeout(700)
    yield "a short look at another app changes nothing", is_new(page)
    page.evaluate("minutes => { (" + SLEEP + ")(minutes); dispatchEvent(new Event('touchstart')); }", 5)  # at once, before the answer can arrive
    page.wait_for_timeout(700)
    yield "it does not reload while you are doing something", is_new(page)
    page.evaluate(SLEEP, 5)
    page.wait_for_function("!document.title.startsWith('New: ')")
    page.wait_for_function(READY)
    page.wait_for_timeout(300)
    yield "an app left open picks up a new version when you come back", not is_new(page)
    yield "and you are still at the same place in the list", abs(page.evaluate("scrollY") - 5000) < 5
    yield "no script errors" + "".join(f"\n       {e}" for e in errors), not errors
    context.close()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--browsers", nargs="+", default=["webkit", "chromium"], choices=["webkit", "chromium"])
    a = ap.parse_args()
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pages)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    bad = 0
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as p:
        with concurrent.futures.ThreadPoolExecutor() as both:
            old, new = both.map(lambda b: build(tmp, *b), [("old",), ("new", True)])
        for engine in a.browsers:
            browser = getattr(p, engine).launch()
            try:
                for name, ok in run(browser, f"http://127.0.0.1:{server.server_port}/speak-engineer/", old, new):
                    bad += not ok
                    print("ok  " if ok else "FAIL", f"{name} ({engine})", flush=True)
            except Error as e:
                bad += 1
                print("FAIL", f"could not finish ({engine}): {e.message.splitlines()[0]}", flush=True)
            browser.close()
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
