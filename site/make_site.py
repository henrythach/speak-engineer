"""Build the Speak Engineer site into site/_site/: a front page and the browsable word library.

Reads words/*.yaml and renders the illustrations with lib/art.py, so the site always shows the same words
and pictures as the deck. It only reads deck files; it never changes them.

    python site/make_site.py                       # version from VERSION, download links to Releases
    python site/make_site.py --version 2.1 --apkg speak-engineer-v2.1.apkg   # what the Pages workflow runs
"""
import argparse, glob, html, json, os, re, shutil, sys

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

# How the library groups its topics. Every topic must be in exactly one group; the build checks.
GROUPS = [
    ("Look and feel", ["interaction-game-feel", "perceived-performance", "ux-information-design", "visual-design", "motion-animation",
                       "accessibility", "text-copy"]),
    ("Writing code", ["frontend-architecture", "code-shape-api-design", "design-patterns", "architecture-styles", "refactoring-moves",
                      "code-smells", "logic-precise-language", "algorithms-data-structures"]),
    ("Data and networks", ["data-state", "databases-queries", "apis-networking", "distributed-systems", "correctness-concurrency"]),
    ("Keeping it running", ["resilience-failure-handling", "observability", "performance-engineering", "build-deploy-ops", "security",
                            "privacy-compliance"]),
    ("Working together", ["testing-verification", "version-control-review", "product-requirements", "steering-the-work",
                          "agent-collaboration"]),
]


def load():
    cats, words = [], []
    for path in sorted(glob.glob(os.path.join(ROOT, "words", "*.yaml"))):
        d = yaml.safe_load(open(path))
        slug = re.sub(r"[^a-z0-9]+", "-", d["category"].lower()).strip("-")
        cats.append({"slug": slug, "name": d["category"], "n": len(d["words"])})
        for w in d["words"]:
            words.append((slug, d["category"], w))
    terms = {w["id"]: w["term"] for _, _, w in words}
    out = []
    for slug, cat, w in words:
        svg = art.render(w["id"], w["art"], w.get("alt", w["term"]))
        out.append({
            "id": w["id"], "term": w["term"], "c": slug, "def": w["def"], "scen": w["scenario"], "long": w["long"],
            "prompt": w["prompt"], "contrast": w.get("contrast", ""), "rel": [r for r in w.get("related", []) if r in terms],
            "ar": "/".join(re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', svg).groups()), "svg": svg,
        })
    return cats, out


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
            f'<a href="words/#{w["id"]}">See “{term}”</a></div></div>')
    strip = [f'<a href="words/#{w["id"]}"><div class="pic frame">{w["svg"]}</div><b>{html.escape(w["term"])}</b></a>' for w in (by_id[x] for x in STRIP)]
    for i in re.findall(r'data-w="([^"]+)"', page):
        assert i in by_id, f"the front page links to {i}, which is not in the deck"
    page = re.sub(r'<a data-w="([^"]+)">', r'<a href="words/#\1">', page)
    swap = f'<div class="chips" role="group" aria-label="Pick a word">{"".join(chips)}</div>\n  <div aria-live="polite">{"".join(swaps)}</div>'
    return page.replace("__SWAP__", swap).replace("__STRIP__", "".join(strip))


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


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
    missing = [i for i in SWAP + STRIP if i not in by_id]
    assert not missing, f"front page ids not in the deck: {missing}"
    grouped, slugs = [c for _, cs in GROUPS for c in cs], [c["slug"] for c in cats]
    assert sorted(grouped) == sorted(slugs), f"GROUPS and the topics in words/ differ: {sorted(set(grouped) ^ set(slugs))}"

    if os.path.isdir(a.out):  # keep download/, which the Pages workflow fills first
        for name in os.listdir(a.out):
            if name != "download":
                p = os.path.join(a.out, name)
                shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)

    partials = open(os.path.join(HERE, "partials.html")).read()
    part = {k: re.search(rf"<!-- {k} -->\n(.*?)\n<!-- /{k} -->", partials, re.S).group(1) for k in ("head", "theme", "foot")}
    for name, root in (("index.html", ""), ("words/index.html", "../")):
        page = open(os.path.join(HERE, name)).read()
        if name == "index.html":
            page = front_page(by_id, page)
        for k, v in {
            "__HEAD__": part["head"], "__THEME__": part["theme"], "__FOOT__": part["foot"],
            "__ROOT__": root,
            "__VERSION__": a.version,
            "__N_WORDS__": f"{len(words):,}",
            "__DOWNLOAD__": f"download/{a.apkg}" if a.apkg else f"{REPO_URL}/releases/latest",
            "__DOWNLOAD_ATTR__": "download" if a.apkg else "",
            "__REPO__": REPO_URL,
            "__SITE_URL__": SITE_URL,
        }.items():
            page = page.replace(k, v)
        left = re.findall(r"__[A-Z_]+__", page)
        assert not left, f"unfilled placeholders in {name}: {left}"
        write(os.path.join(a.out, name), page)

    text = [{k: v for k, v in w.items() if k != "svg"} for w in words]
    write(os.path.join(a.out, "words.json"), to_json({"groups": GROUPS, "topics": cats, "words": text}))
    for c in slugs:  # one file per topic, so a visitor only downloads the pictures they scroll to
        write(os.path.join(a.out, "art", f"{c}.json"), to_json({w["id"]: w["svg"] for w in words if w["c"] == c}))
    dark, rules = art_css()
    write(os.path.join(a.out, "art.css"), f':root[data-theme="dark"]{{{dark}}}\n@media (prefers-color-scheme:dark){{:root:not([data-theme="light"]){{{dark}}}}}\n{rules}\n')
    for name in ("site.css", "library.css", "search.js", "library.js", "og.png", "favicon.svg", "henry.jpg"):
        shutil.copy(os.path.join(HERE, name), a.out)
    os.makedirs(os.path.join(a.out, "fonts"), exist_ok=True)
    for f in ("_inter.woff2", "_bricolage.woff2"):
        shutil.copy(os.path.join(ROOT, "media", f), os.path.join(a.out, "fonts", f.lstrip("_")))
    write(os.path.join(a.out, ".nojekyll"), "")
    print(f"{a.out}: {len(words)} words in {len(cats)} topics, version {a.version}, download -> {a.apkg or 'Releases'}")


if __name__ == "__main__":
    main()
