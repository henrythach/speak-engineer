"""Build the Speak Engineer site into site/_site/: a front page and the browsable word library.

Reads words/*.yaml and renders the illustrations with lib/art.py, so the site always shows the same words
and pictures as the deck. It only reads deck files; it never changes them.

    python site/make_site.py                       # version from VERSION, download links to Releases
    python site/make_site.py --version 2.1 --apkg speak-engineer-v2.1.apkg   # what the Pages workflow runs
"""
import argparse, glob, hashlib, html, json, os, re, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))
import art  # noqa: E402
import yaml  # noqa: E402

REPO_URL = "https://github.com/henrythach/speak-engineer"
SITE_URL = "https://henrythach.com/speak-engineer/"  # where GitHub Pages serves this repo (custom domain)

# "One word replaces a paragraph" on the front page.
SWAP = ["debounce", "layout-shift", "race-condition", "skeleton-screen", "blast-radius"]
# The strip of pictures above "Browse the library".
STRIP = ["throttle", "optimistic-ui", "props", "coupling", "derived-data", "n-plus-one-query", "circuit-breaker", "feature-flag",
         "test-double", "yak-shaving"]
# The faint wall of pictures behind the headline: three columns, reused by the page to fill the width.
# Pick pictures with a bold shape and little text; they are shown small and faded.
WALL = [
    ["graph", "ethos-pathos-logos", "tail-latency", "build-measure-learn", "spaghetti-code", "stateless-service", "moat", "grid-system"],
    ["pit-of-success", "single-source-of-truth", "market-segment", "monotonic", "leader-election", "focus-trap", "feature-branch", "distribution"],
    ["grounding", "economies-of-scale", "first-principles", "red-method", "simpsons-paradox", "gossip-protocol", "commanders-intent", "data-residency"],
]


# The lists of words under a word, in the order they are shown. The file has a key for each, except the last.
KINDS = {"confused": "Easily confused with", "opposite": "Opposite", "similar": "Similar", "part": "Part of", "with": "Goes with"}


def links(words):
    """For every word, which words are listed under it: {id: [[heading, [ids]], ...]}, without empty lists.

    site/links.yaml says how two words are linked. Every kind counts both ways, except that `part` shows only on the part.
    What a word's `related` names and has no such label here goes under "Goes with"."""
    terms = {w["id"]: w["term"] for w in words}
    related = {w["id"]: [r for r in w.get("related", []) if r in terms] for w in words}
    named = yaml.safe_load(open(os.path.join(HERE, "links.yaml")))
    assert set(named) == set(KINDS) - {"with"}, f"links.yaml: the keys must be {', '.join(k for k in KINDS if k != 'with')}"
    kind, seen = {}, set()
    for k, pairs in named.items():
        for pair in pairs:
            a, b = pair.split(" > " if k == "part" else " = ")
            assert a in terms and b in terms and a != b, f"links.yaml, {k}: no such words: {pair}"
            assert frozenset((a, b)) not in seen, f"links.yaml, {k}: these two are already linked: {pair}"
            seen.add(frozenset((a, b)))
            kind[a, b] = k
            if k != "part":
                kind[b, a] = k
    out = {i: {k: [] for k in KINDS} for i in terms}
    for i in terms:  # the deck's own order first, then what only links.yaml or the other word names
        for r in related[i]:
            out[i][kind.get((i, r), "with")].append(r)
    for (a, b), k in sorted(kind.items(), key=lambda x: terms[x[0][1]].lower()):
        if b not in out[a][k]:
            out[a][k].append(b)
    return {i: [[KINDS[k], ids] for k, ids in ks.items() if ids] for i, ks in out.items()}


def load():
    cats, words = [], []
    for path in sorted(glob.glob(os.path.join(ROOT, "words", "*.yaml"))):
        d = yaml.safe_load(open(path))
        slug = re.sub(r"[^a-z0-9]+", "-", d["category"].lower()).strip("-")
        cats.append({"slug": slug, "name": d["category"], "n": len(d["words"])})
        for w in d["words"]:
            words.append((slug, d["category"], w))
    rel, out = links([w for _, _, w in words]), []
    for slug, cat, w in words:
        svg = art.render(w["id"], w["art"], w.get("alt", w["term"]))
        out.append({
            "id": w["id"], "term": w["term"], "c": slug, "def": w["def"], "scen": w["scenario"], "long": w["long"],
            "prompt": w["prompt"], "contrast": w.get("contrast", ""), "rel": rel[w["id"]],
            "ar": "/".join(re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', svg).groups()), "svg": svg,
        })
    # Topics A to Z, and the words A to Z inside each. Only the site: the deck keeps the order of the files.
    return sorted(cats, key=lambda c: c["name"].lower()), sorted(out, key=lambda w: (w["c"], w["term"].casefold()))


def art_css():
    """Dark-mode recolouring for illustrations, taken from the deck's own style.css so the two never drift."""
    css = open(os.path.join(ROOT, "templates", "style.css")).read()
    night = re.search(r":is\(\.nightMode,\.night_mode\) \.card[^{]*\{([^}]*)\}", css).group(1)
    avars = ";".join(re.findall(r"--a\d+[fs]:#[0-9a-fA-F]+", night))
    rules = "\n".join(l for l in css.splitlines() if l.startswith("svg.art ["))
    return avars, rules


def words_in(s):
    return len(re.findall(r"[\w'’-]+", re.sub(r"<[^>]*>", " ", html.unescape(s))))


def front_page(by_id, page):
    """Fills in the parts of the front page that come from the deck."""
    chips, swaps = [], []
    for i, w in enumerate(by_id[x] for x in SWAP):
        term = html.escape(w["term"])
        chips.append(f'<button type="button" data-id="{w["id"]}" aria-pressed="{str(i == 0).lower()}">{term}</button>')
        swaps.append(
            f'<div class="swap" data-id="{w["id"]}"{" hidden" if i else ""}>'
            f'<div class="long"><h3>Without the word, {words_in(w["long"])} words</h3><p>{w["long"]}</p></div>'
            f'<div class="short"><div class="pic frame">{w["svg"]}</div><h3>With it, {words_in(w["prompt"])} words</h3><p>{w["prompt"]}</p>'
            f'<a href="words/{w["id"]}/">See “{term}”</a></div></div>')
    strip = [f'<a href="words/{w["id"]}/"><div class="pic frame">{w["svg"]}</div><b>{html.escape(w["term"])}</b></a>' for w in (by_id[x] for x in STRIP)]
    for i in re.findall(r'data-w="([^"]+)"', page):
        assert i in by_id, f"the front page links to {i}, which is not in the deck"
    page = re.sub(r'<a data-w="([^"]+)">', r'<a href="words/\1/">', page)
    swap = f'<div class="chips" role="group" aria-label="Pick a word">{"".join(chips)}</div>\n  <div aria-live="polite">{"".join(swaps)}</div>'
    return page.replace("__SWAP__", swap).replace("__STRIP__", "".join(strip))


def wall(by_id):
    """The three columns of the wall, as HTML. The front page loads them once the rest of it is on screen."""
    return ["".join(['<div class="col">', *(f'<div class="tile"><div class="pic frame">{by_id[x]["svg"]}</div></div>' for x in col), "</div>"]) for col in WALL]


def first_topic(cat, words):
    """The library's first topic as HTML, so there are words to read before any script or data has arrived.
    library.js (item, section) draws the same HTML for the other topics. Change both together."""
    items = [f'<a class="it" href="{w["id"]}/" data-id="{w["id"]}"><div class="pic" data-art="{w["id"]}" style="aspect-ratio:{w["ar"]}"></div>'
             f'<b>{html.escape(w["term"])}</b><span>{w["def"]}</span></a>' for w in words if w["c"] == cat["slug"]]
    return (f'<section data-k="{cat["slug"]}"><div class="hd"><h2>{html.escape(cat["name"])}</h2><span>{len(items)}</span></div>'
            f'<div class="items">{"".join(items)}</div></section>')


def entry(w, by_id, topic):
    """One word as HTML. library.js (entry) draws the same. Change both together."""
    rel = "".join(f'<h3>{name}</h3><p>{"".join(f'<a href="../{i}/">{html.escape(by_id[i]["term"])}</a>' for i in ids)}</p>' for name, ids in w["rel"])
    return (f'<article class="entry"><p class="in-topic"><a href="../#topic-{w["c"]}">{html.escape(topic)}</a></p>'
            f'<h2 class="term">{html.escape(w["term"])}</h2><p class="def">{w["def"]}</p>'
            f'<div class="pic" data-art="{w["id"]}" style="aspect-ratio:{w["ar"]}">{w["svg"]}</div><p class="scen">{w["scen"]}</p>'
            f'<div class="say"><h3>Say it like</h3><p>{w["prompt"]}</p><button type="button" data-copy="{w["id"]}">Copy</button></div>'
            f'<div><h3>The long way, without the word</h3><p>{w["long"]}</p></div>'
            + (f'<div><h3>The difference</h3><p>{w["contrast"]}</p></div>' if w["contrast"] else "")
            + (f'<div class="rel">{rel}</div>' if rel else "") + "</article>")


# On a wide screen the word belongs in the panel beside the list. Runs before the first paint.
PLACE = ('<script>if(matchMedia("(min-width:1240px)").matches){var d=document.getElementById("l-word"),p=document.getElementById("l-pane"),e=d.querySelector(".entry");'
         'p.dataset.id=e.querySelector(".pic").dataset.art;p.append(e);d.removeAttribute("open");d.replaceChildren()}</script>')


def word_page(library, w, by_id, topic, in_order, i):
    """words/<id>/index.html: the library with this word already open, and a title, text and picture of its own for link previews and search engines.

    `library` is the finished words/index.html and `in_order` all words as the list has them, with this one at `i`."""
    plain = lambda s: html.escape(html.unescape(re.sub(r"<[^>]*>", "", s)))
    term, meaning, url = plain(html.escape(w["term"])), plain(w["def"]), f"{SITE_URL}words/{w['id']}/"
    about = f"""<meta charset="utf-8">
<title>{term} · Speak Engineer</title>
<meta name="description" content="{meaning}">
<meta property="og:site_name" content="Speak Engineer">
<meta property="og:title" content="{term}">
<meta property="og:description" content="{meaning}">
<meta property="og:type" content="article">
<meta property="og:url" content="{url}">
<meta property="og:image" content="{SITE_URL}previews/{w['id']}.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{term}, drawn">
<meta name="twitter:card" content="summary_large_image">
<link rel="canonical" href="{url}" data-root="{SITE_URL}words/">
"""
    near = lambda k: in_order[(i + k) % len(in_order)]
    turn = lambda k, name, arrow: (f'<a data-turn="{k}" href="../{near(k)["id"]}/" aria-label="{name} word: {html.escape(near(k)["term"])}"><i aria-hidden="true">{arrow}</i>'
                                   f'<span><small>{name}</small><b>{html.escape(near(k)["term"])}</b></span></a>')
    die = re.search(r'<svg class="die".*?</svg>', library).group(0)
    nav = (f'<nav class="turn" aria-label="Previous and next word">{turn(-1, "Previous", "←")}<button type="button" data-lucky aria-label="Surprise me">{die}</button>'
           f'{turn(1, "Next", "→")}</nav>')
    sheet = (f'<div class="sheet"><div class="bar"><span>{i + 1} of {len(in_order)}</span><button type="button" data-x aria-label="Close">×</button></div>'
             f'<div class="track">{entry(w, by_id, topic)}</div>{nav}</div>')
    parts = [(r"<!-- about this page.*?<!-- /about this page -->\n", about), (r'(?<=<main id="l-list" aria-busy="true">).*?(?=</main>)', ""),
             (r'<dialog id="l-word" aria-label="Word"></dialog>', f'<dialog id="l-word" aria-label="Word" open>{sheet}</dialog>{PLACE}'), (r"<noscript>.*?</noscript>\n", "")]
    page = re.sub(r"""(["'(])\.\./""", r"\1../../", library)  # one folder deeper; what is put in below has its own way back
    for find, new in parts:
        page, n = re.subn(find, lambda m: new, page, flags=re.S)
        assert n == 1, f"word page: {find} found {n} times"
    return page


def sitemap(words):
    """Every address, for search engines."""
    urls = [SITE_URL, f"{SITE_URL}words/", *(f"{SITE_URL}words/{w['id']}/" for w in words)]
    return '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' + "".join(f"<url><loc>{u}</loc></url>\n" for u in urls) + "</urlset>\n"


def slim(code):
    """CSS or JavaScript without the comments and blank lines. Only comments that start a line go, so no string can be hit."""
    return re.sub(r"\n\s*\n", "\n", re.sub(r"^[ \t]*/\*.*?\*/[ \t]*\n?", "", code, flags=re.S | re.M)).strip()


def style(css):
    """The CSS goes into the page itself: a separate file would keep the screen empty for one more round trip."""
    return f"<style>\n{slim(css)}\n</style>"


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data if isinstance(data, bytes) else data.encode())


def read(*path):
    with open(os.path.join(*path), "rb") as f:
        return f.read()


class Assets:
    """Writes files under names that carry a fingerprint of their content: words.json -> words.3f9a1c2b4d.json.

    Changed content gets a new name, so no browser or CDN can answer with an old copy. A fingerprint in the query
    (words.json?v=...) would not do: the GitHub Pages CDN ignores the query."""

    def __init__(self, out):
        self.out, self.names = out, {}

    def add(self, name, data):
        data = data if isinstance(data, bytes) else data.encode()
        stem, ext = os.path.splitext(name)
        self.names[name] = f"{stem}.{hashlib.sha256(data).hexdigest()[:10]}{ext}"
        write(os.path.join(self.out, self.names[name]), data)
        return self.names[name]

    def link(self, text, *names):
        """Points the quoted or url() mentions of these files at their fingerprinted names."""
        for name in names:
            text, n = re.subn(rf"""(["'(](?:\.\./)?){re.escape(name)}(?=["')])""", lambda m: m[1] + self.names[name], text)
            assert n, f"nothing links to {name}"
        return text


ICONS = ("apple-180.png", "icon-192.png", "icon-512.png", "maskable-512.png")


def manifest(files):
    """What a phone needs to put the site on the home screen. It opens on the library. Never change `id`: it is how phones know the app."""
    icon = lambda name, size, purpose: {"src": files.names[f"icons/{name}"], "sizes": f"{size}x{size}", "type": "image/png", "purpose": purpose}
    return {
        "id": "/speak-engineer/", "name": "Speak Engineer", "short_name": "Speak Engineer", "lang": "en",
        "description": "The words engineers need to think clearly and be understood, drawn and explained.",
        "start_url": "words/", "scope": "./", "display": "standalone", "background_color": "#fffaf3", "theme_color": "#fffaf3",
        "icons": [icon("icon-192.png", 192, "any"), icon("icon-512.png", 512, "any"), icon("maskable-512.png", 512, "maskable")],
    }


def to_json(x):
    return json.dumps(x, ensure_ascii=False, separators=(",", ":"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", default=open(os.path.join(ROOT, "VERSION")).read().strip())
    ap.add_argument("--apkg", default="", help="file name of the .apkg placed in _site/download/ (empty = link to Releases)")
    ap.add_argument("--out", default=os.path.join(HERE, "_site"))
    a = ap.parse_args()

    cats, words = load()
    by_id = {w["id"]: w for w in words}
    missing = [i for i in SWAP + STRIP + sum(WALL, []) if i not in by_id]
    assert not missing, f"front page ids not in the deck: {missing}"

    if os.path.isdir(a.out):  # keep download/, which the Pages workflow fills first
        for name in os.listdir(a.out):
            if name != "download":
                p = os.path.join(a.out, name)
                shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)

    # Files that others link to come first: a file's fingerprint has to cover the names inside it.
    files = Assets(a.out)
    for f in ("inter.woff2", "bricolage.woff2"):
        files.add(f"fonts/{f}", read(ROOT, "media", f"_{f}"))
    for f in ("favicon.svg", "henry.jpg"):
        files.add(f, read(HERE, f))
    files.add("search.js", slim(read(HERE, "search.js").decode()))
    files.add("wall.json", to_json(wall(by_id)))
    dark, rules = art_css()
    art_rules = (f':root[data-theme="dark"]{{{dark}}}\n@media (prefers-color-scheme:dark){{:root:not([data-theme="light"]){{{dark}}}}}\n{rules}\n')
    for c in cats:  # one file per topic, so a visitor only downloads the pictures they scroll to
        c["art"] = files.add(f"art/{c['slug']}.json", to_json({w["id"]: w["svg"] for w in words if w["c"] == c["slug"]}))
    text = [{k: v for k, v in w.items() if k != "svg"} for w in words]
    files.add("words.json", to_json({"topics": cats, "words": text}))
    files.add("library.js", files.link(slim(read(HERE, "library.js").decode()), "words.json"))
    files.add("app.js", slim(read(HERE, "app.js").decode()))
    offline = [n for n in files.names.values() if n.endswith((".js", ".json", ".woff2", ".svg", ".jpg"))]  # everything the installed app saves
    for f in ICONS:
        files.add(f"icons/{f}", read(HERE, "icons", f))
    write(os.path.join(a.out, "manifest.webmanifest"), to_json(manifest(files)))
    shutil.copy(os.path.join(HERE, "og.png"), a.out)  # keeps its name: other sites hold on to the link-preview address

    partials = open(os.path.join(HERE, "partials.html")).read()
    part = {k: re.search(rf"<!-- {k} -->\n(.*?)\n<!-- /{k} -->", partials, re.S).group(1) for k in ("head", "theme", "foot")}
    pages = {}
    for name, root in (("index.html", ""), ("words/index.html", "../")):
        page = open(os.path.join(HERE, name)).read()
        if name == "index.html":
            page = front_page(by_id, page)
        for k, v in {
            "__HEAD__": part["head"], "__CSS__": style(read(HERE, "site.css").decode().replace('url("', f'url("{root}') + art_rules),
            "__LIBRARY_CSS__": style(read(HERE, "library.css").decode()),
            "__FIRST_ART__": cats[0]["art"], "__FIRST_TOPIC__": first_topic(cats[0], words), "__THEME__": part["theme"], "__FOOT__": part["foot"],
            "__ROOT__": root,
            "__FIT__": ", viewport-fit=cover" if root else "",  # the library keeps clear of the notch and the home bar itself
            "__VERSION__": a.version,
            "__N_WORDS__": f"{len(words):,}",
            "__DOWNLOAD__": f"download/{a.apkg}" if a.apkg else f"{REPO_URL}/releases/latest",
            "__DOWNLOAD_ATTR__": "download" if a.apkg else "",
            "__REPO__": REPO_URL,
            "__SITE_URL__": SITE_URL,
        }.items():
            page = page.replace(k, v)
        left = set(re.findall(r"__[A-Z_]+__", page)) - {"__BUILD__"}
        assert not left, f"unfilled placeholders in {name}: {left}"
        page = files.link(page, "favicon.svg", "fonts/inter.woff2", "fonts/bricolage.woff2", "henry.jpg", "icons/apple-180.png", "app.js")
        if name == "words/index.html":
            page = files.link(page, "words.json", "search.js", "library.js")
        else:
            page = files.link(page, "wall.json")
        pages[name] = page

    # The build's name changes when anything on the site does: the pages hold the names of all other files.
    sw = slim(read(HERE, "sw.js").decode())
    build = hashlib.sha256("".join([sw, *pages.values()]).encode()).hexdigest()[:10]
    saved = {}
    for name, page in pages.items():
        page = page.replace("__BUILD__", build)
        write(os.path.join(a.out, name), page)
        # A second copy under a name of its own, so the installed app never saves a page from one version with files from another.
        folder = name.removesuffix("index.html")
        saved[folder] = files.add(f"{folder}offline.html", page)
    # One page per word. The pictures that chats show with them come from make_previews.py.
    library = pages["words/index.html"].replace("__BUILD__", build)
    in_order = [w for c in cats for w in words if w["c"] == c["slug"]]  # as in the list
    for c in cats:
        base = library.replace(cats[0]["art"], c["art"])  # fetches the pictures of its own topic early
        for i, w in enumerate(in_order):
            if w["c"] == c["slug"]:
                write(os.path.join(a.out, "words", w["id"], "index.html"), word_page(base, w, by_id, c["name"], in_order, i))
    write(os.path.join(a.out, "sitemap.xml"), sitemap(words))
    write(os.path.join(a.out, "sw.js"), sw.replace("__BUILD__", build).replace("__PAGES__", to_json(saved)).replace("__FILES__", to_json([*saved.values(), *offline])))

    write(os.path.join(a.out, ".nojekyll"), "")
    print(f"{a.out}: {len(words)} words in {len(cats)} topics, version {a.version}, download -> {a.apkg or 'Releases'}")


if __name__ == "__main__":
    main()
