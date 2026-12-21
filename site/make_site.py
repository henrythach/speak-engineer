"""Build the Speak Engineer marketing site into site/_site/.

Reads the deck's words/*.yaml and renders real card illustrations with lib/art.py,
so the site always shows the same words and pictures as the deck.
It only reads deck files; it never changes them.

    python site/make_site.py                       # version from VERSION, download links to Releases
    python site/make_site.py --version 2.1 --apkg speak-engineer-v2.1.apkg   # what the Pages workflow runs
"""
import argparse, glob, json, os, re, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))
import art  # noqa: E402
import yaml  # noqa: E402

REPO_URL = "https://github.com/henrythach/speak-engineer"
SITE_URL = "https://henrythach.com/speak-engineer/"  # where GitHub Pages serves this repo (custom domain)

# Words shown in full on the page itself (hero, examples, card demos). Everything else loads from words.json.
FEATURED = [
    # hero card rotation
    "debounce", "optimistic-ui", "skeleton-screen", "circuit-breaker", "idempotency-key", "n-plus-one-query",
    "exponential-backoff", "feature-flag",
    # "one word replaces a paragraph"
    "race-condition", "cache-invalidation", "minimal-diff", "stop-condition",
    # agent example
    "cancellation", "acceptance-criteria", "non-goal", "in-scope-vs-out-of-scope", "ask-before",
    "context-rot", "hallucination", "handoff-note",
    # team example
    "check-then-act", "unique-constraint", "nit", "blocking-comment", "bikeshedding", "yak-shaving",
    "trade-off", "blast-radius", "roll-forward", "spike", "vertical-slice",
    # tell them apart
    "throttle", "authentication-vs-authorization", "deploy-vs-release",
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
        out.append({
            "id": w["id"], "term": w["term"], "cat": cat, "c": slug, "level": w.get("level", "Core"),
            "def": w["def"], "scen": w["scenario"], "long": w["long"], "prompt": w["prompt"],
            "contrast": w.get("contrast", ""),
            "rel": [[r, terms[r]] for r in w.get("related", []) if r in terms],
            "svg": art.render(w["id"], w["art"], w.get("alt", w["term"])),
        })
    return cats, out


def art_css():
    """Dark-mode recolouring for illustrations, taken from the deck's own style.css so the two never drift."""
    css = open(os.path.join(ROOT, "templates", "style.css")).read()
    night = re.search(r":is\(\.nightMode,\.night_mode\) \.card[^{]*\{([^}]*)\}", css).group(1)
    avars = ";".join(re.findall(r"--a\d+[fs]:#[0-9a-fA-F]+", night))
    rules = "\n".join(l for l in css.splitlines() if l.startswith("svg.art ["))
    return avars, rules


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", default=open(os.path.join(ROOT, "VERSION")).read().strip())
    ap.add_argument("--apkg", default="", help="file name of the .apkg placed in _site/download/ (empty = link to Releases)")
    ap.add_argument("--out", default=os.path.join(HERE, "_site"))
    a = ap.parse_args()

    cats, words = load()
    by_id = {w["id"]: w for w in words}
    missing = [i for i in FEATURED if i not in by_id]
    assert not missing, f"featured ids not in the deck: {missing}"
    featured = [by_id[i] for i in FEATURED]
    avars, rules = art_css()

    download = f"download/{a.apkg}" if a.apkg else f"{REPO_URL}/releases/latest"
    n_words = len(words)
    page = open(os.path.join(HERE, "index.html")).read()
    for k, v in {
        "__VERSION__": a.version,
        "__N_WORDS__": f"{n_words:,}",
        "__N_CATS__": str(len(cats)),
        "__DOWNLOAD__": download,
        "__REPO__": REPO_URL,
        "__SITE_URL__": SITE_URL,
        "__ART_DARK_VARS__": avars,
        "__ART_RULES__": rules,
        "__FEATURED_JSON__": json.dumps(featured, ensure_ascii=False).replace("</", "<\\/"),
        "__CATS_JSON__": json.dumps(cats, ensure_ascii=False).replace("</", "<\\/"),
    }.items():
        page = page.replace(k, v)
    left = re.findall(r"__[A-Z_]+__", page)
    assert not left, f"unfilled placeholders: {left}"

    if os.path.isdir(a.out):
        for name in os.listdir(a.out):
            if name != "download":
                p = os.path.join(a.out, name)
                shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)
    os.makedirs(os.path.join(a.out, "fonts"), exist_ok=True)
    open(os.path.join(a.out, "index.html"), "w").write(page)
    for name in ("site.css", "site.js", "og.png", "favicon.svg", "henry.jpg"):
        src = os.path.join(HERE, name)
        if os.path.exists(src):
            shutil.copy(src, a.out)
    for f in ("_inter.woff2", "_bricolage.woff2"):
        shutil.copy(os.path.join(ROOT, "media", f), os.path.join(a.out, "fonts", f.lstrip("_")))
    json.dump(words, open(os.path.join(a.out, "words.json"), "w"), ensure_ascii=False, separators=(",", ":"))
    open(os.path.join(a.out, ".nojekyll"), "w").close()
    print(f"{a.out}: {n_words} words in {len(cats)} categories, version {a.version}, download -> {download}")


if __name__ == "__main__":
    main()
