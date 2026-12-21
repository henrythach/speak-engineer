"""Build the five word-library prototypes into site/prototypes/_out/.

    python site/prototypes/build.py
    cd site/prototypes/_out && python -m http.server 8000

Text for all words goes in words.json; illustrations go in art/<topic>.json so a page only loads the topics it shows.
"""
import glob, json, os, re, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SITE = os.path.dirname(HERE)
ROOT = os.path.dirname(SITE)
sys.path.insert(0, SITE)
import make_site  # noqa: E402
import yaml  # noqa: E402
from make_site import art  # noqa: E402

OUT = os.path.join(HERE, "_out")


def lines(rows):
    """A JSON array with one record per line, so diffs and edits stay readable."""
    return "[\n" + ",\n".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in rows) + "\n]\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


def gives_away(w):
    """True when the picture or the situation already says the word, so it makes a poor "What's the word?" card."""
    svg = re.sub(r'<text [^>]*class="[^"]*\bans"[^>]*>[^<]*</text>', "", w["svg"])  # hidden until the card is turned
    shown = " ".join(re.findall(r">([^<>]+)</text>", svg) + [w["ask"]]).lower()
    return re.search(rf"\b{re.escape(re.sub(r' *[(].*', '', w['term']).lower())}\b", shown) is not None


def main():
    cats, words = make_site.load()
    recipes = {w["id"]: w for f in glob.glob(f"{ROOT}/words/*.yaml") for w in yaml.safe_load(open(f))["words"]}
    for w in words:  # same blanks as the deck: the picture carries both versions, `ask` is the scenario without the word
        r = recipes[w["id"]]
        w["svg"] = art.render(w["id"], r["art"], r.get("alt", "Illustration"), w["term"])
        pattern = art.hide_pattern(w["term"])
        w["ask"] = art.blank(w["scen"], pattern) if pattern else w["scen"]
    shutil.rmtree(OUT, ignore_errors=True)
    text = []
    for w in words:
        vw, vh = re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', w["svg"]).groups()
        text.append({"id": w["id"], "term": w["term"], "c": w["c"], "def": w["def"], "scen": w["scen"], "long": w["long"],
                     "prompt": w["prompt"], "contrast": w["contrast"], "rel": [r[0] for r in w["rel"]], "ar": f"{vw}/{vh}", **({"ask": w["ask"]} if w["ask"] != w["scen"] else {}),
                     **({"leak": 1} if gives_away(w) else {})})
    write(f"{OUT}/words.json", lines(text))
    write(f"{OUT}/topics.json", lines(cats))
    for c in cats:
        write(f"{OUT}/art/{c['slug']}.json", lines([{"id": w["id"], "svg": w["svg"]} for w in words if w["c"] == c["slug"]]))
    avars, rules = make_site.art_css()
    write(f"{OUT}/art.css", f':root[data-theme="dark"]{{{avars}}}\n@media (prefers-color-scheme:dark){{:root:not([data-theme="light"]){{{avars}}}}}\n{rules}\n')
    for name in os.listdir(HERE):
        if name.endswith((".html", ".css", ".js")):
            shutil.copy(os.path.join(HERE, name), OUT)
    if os.path.isdir(f"{HERE}/shots"):
        shutil.copytree(f"{HERE}/shots", f"{OUT}/shots")
    os.makedirs(f"{OUT}/fonts")
    for f in ("inter", "bricolage"):
        shutil.copy(os.path.join(ROOT, "media", f"_{f}.woff2"), f"{OUT}/fonts/{f}.woff2")
    print(f"{OUT}: {len(words)} words, {len(cats)} topics")


if __name__ == "__main__":
    main()
