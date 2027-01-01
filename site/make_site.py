"""Build the Speak Engineer site into site/_site/: a front page, the browsable word library and what's new.

Reads words/*.yaml and renders the illustrations with lib/art.py, so the site always shows the same words
and pictures as the deck. It only reads deck files; it never changes them. "What's new" also needs the git tags (lib/changelog.py).

    python site/make_site.py                       # version from VERSION, download links to Releases
    python site/make_site.py --version 2.1 --apkg speak-engineer-v2.1.apkg   # what the Pages workflow runs
"""
import argparse, glob, hashlib, html, io, json, os, re, shutil, sys, urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))
import art  # noqa: E402
import changelog  # noqa: E402
from note import PLACEHOLDER, as_html  # noqa: E402
from sections import ICONS as SECTION_ICONS  # noqa: E402
from story import HEADINGS  # noqa: E402
from fontTools import subset  # noqa: E402
from fontTools.ttLib import TTFont  # noqa: E402
import yaml  # noqa: E402

REPO_URL = "https://github.com/henrythach/speak-engineer"
SITE_URL = "https://henrythach.com/speak-engineer/"  # where GitHub Pages serves this repo (custom domain)

# "There's probably a word for it" on the front page.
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
    named = yaml.load(open(os.path.join(HERE, "links.yaml")), changelog.Loader)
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
        d = yaml.load(open(path), changelog.Loader)
        slug = re.sub(r"[^a-z0-9]+", "-", d["category"].lower()).strip("-")
        cats.append({"slug": slug, "name": d["category"], "n": len(d["words"])})
        for w in d["words"]:
            words.append((slug, d["category"], w))
    rel, out = links([w for _, _, w in words]), []
    for slug, cat, w in words:
        svg = art.render(w["id"], w["art"], w.get("alt", w["term"]))
        out.append({
            "id": w["id"], "term": w["term"], "c": slug, "def": w["def"], "scen": w["scenario"], "long": w["long"],
            # contrast is not shown on the site, but search looks in it
            "prompt": w["prompt"], "contrast": w.get("contrast", ""), "rel": rel[w["id"]],
            # only the words that have them, to keep the data small
            **{k: w[k] for k in ("details", "catch", "choose", "aka") if w.get(k)},
            **({"story": [HEADINGS[w["story"]["kind"]], w["story"]["text"], w["story"]["source"], w["story"]["url"]]} if w.get("story") else {}),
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


def front_page(by_id, page):
    """Fills in the parts of the front page that come from the deck."""
    chips, swaps = [], []
    for i, w in enumerate(by_id[x] for x in SWAP):
        term = html.escape(w["term"])
        chips.append(f'<button type="button" data-id="{w["id"]}" aria-pressed="{str(i == 0).lower()}">{term}</button>')
        swaps.append(
            f'<div class="swap" data-id="{w["id"]}"{" hidden" if i else ""}>'
            f'<div class="long"><h3>What you’re picturing</h3><p>{w["long"]}</p></div>'
            f'<div class="short"><div class="pic frame">{w["svg"]}</div><h3>How to say it exactly</h3><p>{w["prompt"]}</p>'
            f'<a href="words/{w["id"]}/">See “{term}”</a></div></div>')
    strip = [f'<a href="words/{w["id"]}/"><div class="pic frame">{w["svg"]}</div><b>{html.escape(w["term"])}</b></a>' for w in (by_id[x] for x in STRIP)]
    for i in re.findall(r'data-w="([^"]+)"', page):
        assert i in by_id, f"the front page links to {i}, which is not in the deck"
    page = re.sub(r"<!--pic:([a-z0-9-]+)-->", lambda m: by_id[m[1]]["svg"], page)
    page = re.sub(r'<a data-w="([^"]+)">', r'<a href="words/\1/">', page)
    swap = f'<div class="chips" role="group" aria-label="Pick a word">{"".join(chips)}</div>\n  <div aria-live="polite">{"".join(swaps)}</div>'
    return page.replace("__SWAP__", swap).replace("__STRIP__", "".join(strip))


def wall(by_id):
    """The three columns of the wall, as HTML. The front page loads them once the rest of it is on screen."""
    return ["".join(['<div class="col">', *(f'<div class="tile"><div class="pic frame">{by_id[x]["svg"]}</div></div>' for x in col), "</div>"]) for col in WALL]


def topic_index(cats, current):
    """The list of topics at the side, and the same for the menu on a phone. library.js (index) draws the same HTML. Change both together."""
    name = lambda c: html.escape(c["name"])
    side = "".join(f'<button type="button" data-k="{c["slug"]}"{" aria-current" if c is current else ""}><span>{name(c)}</span> <small>{c["n"]}<span class="sr"> words</span></small></button>' for c in cats)
    return side, "".join(f'<option value="{c["slug"]}"{" selected" if c is current else ""}>{name(c)} ({c["n"]})</option>' for c in cats)


def first_topic(cat, words, up="", pictures=True):
    """The topic that is in the page itself, so the first screen is complete before any script or data has arrived: the first one, with its
    pictures, or on the page of a word its own, without them (they would double what the site weighs). `up` is the way to words/.
    library.js (item, section) draws the same HTML for the other topics. Change both together."""
    items = [f'<a class="it" href="{up}{w["id"]}/" data-id="{w["id"]}"><div class="pic" data-art="{w["id"]}" style="aspect-ratio:{w["ar"]}">{w["svg"] if pictures else ""}</div>'
             f'<b>{html.escape(w["term"])}</b><span>{w["def"]}</span></a>' for w in words if w["c"] == cat["slug"]]
    return (f'<section data-k="{cat["slug"]}"><div class="hd"><h2>{html.escape(cat["name"])}</h2><span>{len(items)}</span></div>'
            f'<div class="items">{"".join(items)}</div></section>')


def sec(label):
    return f'<h3 class="sec">{SECTION_ICONS[label]}{label}</h3>'


def entry(w, by_id, topic, up="../"):
    """One word as HTML. `up` is the way to words/. library.js (entry) draws the same. Change both together."""
    rel = "".join(f'<h3>{name}</h3><p>{"".join(f'<a href="{up}{i}/">{html.escape(by_id[i]["term"])}</a>' for i in ids)}</p>' for name, ids in w["rel"])
    more = f'<div>{sec("When to use which")}<p>{w["choose"]}</p></div>' if "choose" in w else ""
    details = f'<div>{sec("Details to give")}<ul>{"".join(f"<li>{d}</li>" for d in w["details"])}</ul></div>' if "details" in w else ""
    catch = f'<div>{sec("The catch")}<p>{w["catch"]}</p></div>' if "catch" in w else ""
    aka = f'<p class="aka">Also called: {", ".join(w["aka"])}</p>' if "aka" in w else ""
    story = ""
    if "story" in w:
        name, text, source, url = w["story"]
        story = f'<div class="story">{sec(name)}<p>{text}</p><p class="src">Source: <a href="{url}">{source}</a></p></div>'
    return (f'<article class="entry"><p class="in-topic"><a href="{up}#topic-{w["c"]}">{html.escape(topic)}</a></p>'
            f'<h2 class="term">{html.escape(w["term"])}</h2><p class="def">{w["def"]}</p>{aka}'
            f'<div class="pic" data-art="{w["id"]}" style="aspect-ratio:{w["ar"]}">{w["svg"]}</div><p class="scen">{w["scen"]}</p>'
            f'<div class="say">{sec("Say it like")}<p>{w["prompt"]}</p><button type="button" data-copy="{w["id"]}">Copy</button></div>{details}{catch}'
            f'<div>{sec("The long way, without the word")}<p>{w["long"]}</p></div>{more}'
            + (f'<div class="rel">{rel}</div>' if rel else "") + story + "</article>")


def word_page(library, w, by_id, cat, cats, in_order, i):
    """words/<id>/index.html: the library with this word already open, and a title, text and picture of its own for link previews and search engines.

    `library` is the finished words/index.html, `cat` the word's topic, and `in_order` all words as the list has them, with this one at `i`."""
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
             f'<div class="track">{entry(w, by_id, cat["name"])}</div>{nav}</div>')
    side, menu = topic_index(cats, cat)
    parts = [(r"<!-- about this page.*?<!-- /about this page -->\n", about), (r'(?<=<main id="l-list" aria-busy="true">).*?(?=</main>)', first_topic(cat, in_order, "../", pictures=False)),
             (r'(?<=<nav id="l-index" aria-label="Jump to">).*?(?=</nav>)', side), (r'(?<=<select id="l-jump">).*?(?=</select>)', menu),
             (r'(?<=<aside id="l-pane" aria-label="Word") data-id="[^"]*">.*?(?=</aside>)', ">"),
             # at the end of the list there is nothing further down that would make room
             (r'(?<=<body class="lib)(?=")', " own last" if cat is cats[-1] else " own"),
             (r'<dialog id="l-word" aria-label="Word"></dialog>', f'<dialog id="l-word" aria-label="Word" open>{sheet}</dialog>'), (r"<noscript>.*?</noscript>\n", "")]
    page = re.sub(r"""(["'(])\.\./""", r"\1../../", library)  # one folder deeper; what is put in below has its own way back
    for find, new in parts:
        page, n = re.subn(find, lambda m: new, page, flags=re.S)
        assert n == 1, f"word page: {find} found {n} times"
    return page


MANY, FEW, TEXTS = 100, 20, 8  # "What's new" folds more new words than this, more moved words than this, and more changed texts than this (each one is long)


def forward(i):
    """The page at the address of a retired word: it leads to the word that took its place, so links that people saved keep working."""
    return f'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Speak Engineer</title><meta name="robots" content="noindex"><meta name="color-scheme" content="light dark">
<link rel="canonical" href="{SITE_URL}words/{i}/"><meta http-equiv="refresh" content="0; url=../{i}/"></head>
<body><a href="../{i}/">This word moved</a></body></html>
'''


def changes_page(log, by_id, files):
    """The entries of "What's new" as HTML. The pictures you see right away are in the page. Those behind the other words
    are in one file per version, which changes.js gets on the first tap."""
    esc, out = html.escape, []
    for e in log:
        when = f'<time datetime="{e["date"]}">{changelog.day(e["date"])}</time>'
        if "site" in e:
            out.append(f'<section class="site"><div class="when"><b>Website</b>{when}</div><div class="what"><h2>{esc(e["title"])}</h2><ul>{"".join(f"<li>{esc(x)}</li>" for x in e["changes"])}</ul></div></section>')
            continue
        v, old, redrawn = e["v"], e["old"], changelog.ids(e["redrawn"])
        term = lambda i: esc(v.words[i][1]["term"])
        # A word that a later version retired has no page to go to, but its pictures are still here.
        link = lambda i, inside: f'<a data-id="{i}" href="../{f"words/{i}/" if i in by_id else ""}">{inside}</a>'
        name = lambda i: link(i, term(i))
        page_link = lambda i: f'<a href="../words/{i}/">{term(i)}</a>' if i in by_id else f"<span>{term(i)}</span>"
        frame = lambda svg: f'<div class="pic frame">{svg}</div>'
        rows = lambda groups: '<div class="rows">' + "".join(f'<h4>{esc(t)}</h4><div class="names">{"".join(map(name, some))}</div>' for t, some in groups) + "</div>"
        counts = [f"{len(some)} {one if len(some) == 1 else many}" for some, one, many in (
            (e["new"], "new word", "new words"), (redrawn, "picture redrawn", "pictures redrawn"), (e["text"], "text changed", "texts changed"),
            (e["renamed"], "word renamed", "words renamed"), (e["moved"], "word moved", "words moved"), (e["retired"], "word retired", "words retired")) if some]
        cards = lambda some: '<div class="cards">' + "".join(link(i, f'{frame(v.svg(i))}<b>{term(i)}</b><span>{v.words[i][1]["def"]}</span>') for i in some) + "</div>"
        fold = lambda label, inside: f"<details><summary>{label}</summary>{inside}</details>"
        body = [f'<h2>{esc(e["title"])}</h2><p class="sum">{esc(e["summary"])}</p>']
        if "todo" in e:
            body.append(f'<div class="todo"><b>Do this once</b>{esc(e["todo"])}</div>')
        for i, right in e["corrections"].items():
            body.append(f'<div class="fix"><b>{term(i)}</b><span>Correction</span><p>If you learned this before v{v.name}, it was wrong. {esc(right)}</p></div>')
        new = [f'<h3>{esc(t)}<small>New topic, {len(some)} words</small></h3>{cards(some[:3])}<div class="names">{"".join(map(name, some[3:]))}</div>' for t, some in e["new_topics"]]
        if e["added"]:
            some = changelog.ids(e["added"])
            head = f'<h3>Added to topics that were already there<small>{len(some)} words</small></h3>' if e["new_topics"] else f'<div style="margin-top:28px">{cards(some[:3])}</div>'
            new.append(head + rows(e["added"]))
        if len(e["new"]) > MANY:  # one word from each of three topics, and the rest behind a tap
            some = [some[0] for _, some in (e["new_topics"] + e["added"])[:3]]
            new = [f'<div style="margin-top:28px">{cards(some)}</div>', fold(f"See all {len(e['new'])} new words, by topic", "".join(new))]
        body += new
        for i, why in e["show"].items():
            body.append(f'<div class="feat"><p><b>{term(i)}</b>{esc(why)}</p><div class="ba"><figure><figcaption>Before</figcaption>{frame(old.svg(i))}</figure>'
                        f'<figure><figcaption>Now</figcaption>{frame(v.svg(i))}</figure></div></div>')
        texts = "".join(f'<div class="fix"><b>{term(i)}</b><span>{part}</span><p><del>{was}</del></p><p><ins>{now}</ins></p></div>' for i, part, was, now in e["text"])
        body.append(fold(f"See all {len(e['text'])} changed texts", texts) if len(e["text"]) > TEXTS else texts)
        lists = [("Renamed", [f"<del>{esc(was)}</del> is now {page_link(i)}" for i, was, _ in e["renamed"]]),
                 ("Moved to another topic", [f"{page_link(i)}: from {esc(was)} to {esc(now)}" for i, was, now in e["moved"]]),
                 ("Retired", [esc(was) + (f" is now part of {page_link(changelog.RETIRED[i])}" if changelog.RETIRED.get(i) else "") for i, was in e["retired"]])]
        for head, items in lists:
            if items:
                items_html = f'<ul>{"".join(f"<li>{x}</li>" for x in items)}</ul>'
                body.append(fold(f"{head} ({len(items)})", items_html) if len(items) > FEW else f"<h3>{head}</h3>{items_html}")
        if e["retired"]:
            body.append("<p class=\"sum\">Anki keeps the cards of a retired word. To remove them, search for the word in Anki's browser and delete its note.</p>")
        if redrawn:
            every = f"See all {len(redrawn)} redrawn pictures, by topic" if len(redrawn) > 1 else "See the redrawn picture"
            body.append(f"<details><summary>{every}</summary>{rows(e['redrawn'])}</details>")
        if "thanks" in e:
            body.append(f'<p class="sum">{esc(e["thanks"])}</p>')
        art_file = ""
        if e["new"] or redrawn:
            pictures = {i: {"term": v.words[i][1]["term"], "def": v.words[i][1]["def"], "topic": v.words[i][0], "now": v.svg(i), "here": i in by_id,
                            **({"before": old.svg(i)} if i in old.words else {}), **({"why": esc(e["show"][i])} if i in e["show"] else {})} for i in e["new"] + redrawn}
            art_file = f' data-art="{files.add(f"changes/v{v.name}.json", to_json(pictures))}"'
        out.append(f'<section id="v{v.name.replace(".", "-")}"{art_file}><div class="when"><b>v{v.name}</b>{when}{"".join(f"<span>{c}</span>" for c in counts)}'
                   f'<a href="{REPO_URL}/releases/tag/v{v.name}" rel="noopener">On GitHub</a></div><div class="what">{"".join(body)}</div></section>')
    return "\n".join(out)


def sitemap(words):
    """Every address, for search engines."""
    urls = [SITE_URL, f"{SITE_URL}words/", f"{SITE_URL}changes/", *(f"{SITE_URL}words/{w['id']}/" for w in words)]
    return '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' + "".join(f"<url><loc>{u}</loc></url>\n" for u in urls) + "</urlset>\n"


def slim(code):
    """CSS or JavaScript without the comments and blank lines. Only comments that start a line go, so no string can be hit."""
    return re.sub(r"\n\s*\n", "\n", re.sub(r"^[ \t]*/\*.*?\*/[ \t]*\n?", "", code, flags=re.S | re.M)).strip()


def style(css):
    """The CSS goes into the page itself: a separate file would keep the screen empty for one more round trip."""
    return f"<style>\n{slim(css)}\n</style>"


def phrases(words):
    """site/phrases/<file of the topic>.yaml: other ways to say each word, which only search reads. {id: "one; two; three | loose words"}."""
    found = {}
    for name in sorted(os.path.basename(p) for p in glob.glob(os.path.join(ROOT, "words", "*.yaml"))):
        path = os.path.join(HERE, "phrases", name)
        assert os.path.exists(path), f"site/phrases/{name} is missing: every topic needs search phrases, see site/README.md"
        said = yaml.load(open(path), changelog.Loader)
        ids = {w["id"] for w in yaml.load(open(os.path.join(ROOT, "words", name)), changelog.Loader)["words"]}
        assert set(said) == ids, f"site/phrases/{name}: these words need phrases, or are not in this topic: {sorted(set(said) ^ ids)}"
        for i, text in said.items():
            text, _, loose = text.partition("|")
            each, loose = [p.strip() for p in text.split(";")], loose.split()
            assert 3 <= len(each) <= 8 and all(each) and len(set(each)) == len(each), f"site/phrases/{name}, {i}: give 3 to 8 different phrases, with a semicolon between them"
            assert 5 <= len(loose) <= 20 and len(set(loose)) == len(loose), f"site/phrases/{name}, {i}: give 5 to 20 different loose words after a |, with spaces between them"
            found[i] = ";".join(each) + "|" + " ".join(loose)
    return found


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data if isinstance(data, bytes) else data.encode())


def read(*path):
    with open(os.path.join(*path), "rb") as f:
        return f.read()


def font(name, chars):
    """A bundled font with only the characters the site uses. Half the size, and the first screen waits for it."""
    f = TTFont(os.path.join(ROOT, "media", f"_{name}"), recalcTimestamp=False)  # the same font has to give the same file every time
    keep = subset.Options()
    keep.layout_features += ["tnum"]  # digits of one width (font-variant-numeric in library.css)
    cut = subset.Subsetter(keep)
    cut.populate(text="".join(chars))
    cut.subset(f)
    out = io.BytesIO()
    f.save(out)
    return out.getvalue(), set(map(chr, f.getBestCmap()))


def has(name):
    return set(map(chr, TTFont(os.path.join(ROOT, "media", f"_{name}")).getBestCmap()))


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
    # the dash: “What's new” shows older texts, also when no card has one anymore
    used = set(map(chr, range(32, 127))) | set("—") | set("".join(html.unescape(read(p).decode()) for g in ("site/*.html", "site/*/*.html", "site/*.js", "words/*.yaml", "lib/*.py", "changelog.yaml") for p in glob.glob(os.path.join(ROOT, g))))
    kept = {}
    for f in ("inter.woff2", "bricolage.woff2"):
        data, kept[f] = font(f, used)
        files.add(f"fonts/{f}", data)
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
    files.add("phrases.json", to_json(phrases(words)))
    files.add("library.js", files.link(slim(read(HERE, "library.js").decode().replace("__ICONS__", to_json(SECTION_ICONS))), "words.json", "phrases.json"))
    files.add("changes.js", slim(read(HERE, "changes.js").decode()))
    files.add("app.js", slim(read(HERE, "app.js").decode()))
    offline = [n for n in files.names.values() if n.endswith((".js", ".json", ".woff2", ".svg", ".jpg"))]  # everything the installed app saves
    log = changes_page(changelog.load(), by_id, files)  # its pictures are not saved: they would triple what a phone keeps
    for f in ICONS:
        files.add(f"icons/{f}", read(HERE, "icons", f))
    write(os.path.join(a.out, "manifest.webmanifest"), to_json(manifest(files)))
    shutil.copy(os.path.join(HERE, "og.png"), a.out)  # keeps its name: other sites hold on to the link-preview address

    partials = open(os.path.join(HERE, "partials.html")).read()
    part = {k: re.search(rf"<!-- {k} -->\n(.*?)\n<!-- /{k} -->", partials, re.S).group(1) for k in ("head", "theme", "foot")}
    pages, (side, menu), top = {}, topic_index(cats, cats[0]), next(w for w in words if w["c"] == cats[0]["slug"])
    logo = read(HERE, "favicon.svg").decode().strip().replace("<svg ", '<svg width="36" height="36" aria-hidden="true" ')  # in the page: a file of its own comes later than the rest
    log = log.replace("</section>", "</section><script>drawn()</script>", 1)  # the newest version fills the first screen; the rest is a long page
    for name, root in (("index.html", ""), ("words/index.html", "../"), ("changes/index.html", "../"), ("404.html", "")):
        page = open(os.path.join(HERE, name)).read()
        if name == "index.html":
            page = front_page(by_id, page)
        for k, v in {
            "__HEAD__": part["head"], "__CSS__": style(read(HERE, "site.css").decode().replace('url("', f'url("{root}') + art_rules),
            "__LIBRARY_CSS__": style(read(HERE, "library.css").decode()),
            "__CHANGES_CSS__": style(read(HERE, "changes.css").decode()), "__CHANGES__": log,
            "__FIRST_JS__": slim(read(HERE, "first.js").decode()), "__FIRST_TOPIC__": first_topic(cats[0], words), "__INDEX__": side, "__JUMP__": menu,
            "__FIRST_WORD__": entry(top, by_id, cats[0]["name"], ""), "__FIRST_ID__": top["id"], "__LOGO__": logo, "__THEME__": part["theme"], "__FOOT__": part["foot"],
            "__ROOT__": root,
            "__FIT__": ", viewport-fit=cover" if name == "words/index.html" else "",  # the library keeps clear of the notch and the home bar itself
            "__NOTE__": as_html("library" if name == "words/index.html" else "front-page-and-deck").replace("<a ", '<a target="_blank" '),
            "__VERSION__": a.version,
            "__N_WORDS__": f"{len(words):,}",
            "__DOWNLOAD__": f"download/{a.apkg}" if a.apkg else f"{REPO_URL}/releases/latest",
            "__DOWNLOAD_ATTR__": "download" if a.apkg else "",
            "__REPO__": REPO_URL,
            "__SITE_URL__": SITE_URL, "__BASE__": urllib.parse.urlparse(SITE_URL).path,
        }.items():
            page = page.replace(k, v)
        left = set(re.findall(r"__[A-Z_]+__", page)) - {"__BUILD__", PLACEHOLDER}  # lib/note.py keeps the last one from going live
        assert not left, f"unfilled placeholders in {name}: {left}"
        page = files.link(page, "favicon.svg", "fonts/inter.woff2", "fonts/bricolage.woff2", *(["henry.jpg"] if "henry.jpg" in page else []), "icons/apple-180.png", "app.js")
        if name == "words/index.html":
            page = files.link(page, "search.js", "library.js")
        elif name == "changes/index.html":
            page = files.link(page, "changes.js")
        elif name == "index.html":
            page = files.link(page, "wall.json")
        pages[name] = page

    shown = set("".join([*pages.values(), to_json(text), *(w["svg"] for w in words)]))
    for f, chars in kept.items():
        assert not (shown & has(f)) - chars, f"the site's copy of {f} misses {(shown & has(f)) - chars}: look for them in one more file (`used`)"

    # The build's name changes when anything on the site does: the pages hold the names of all other files.
    sw = slim(read(HERE, "sw.js").decode())
    build = hashlib.sha256("".join([sw, *pages.values()]).encode()).hexdigest()[:10]
    saved = {}
    for name, page in pages.items():
        page = page.replace("__BUILD__", build)
        write(os.path.join(a.out, name), page)
        if name == "404.html":
            continue  # GitHub Pages picks it by its name; without a connection there is nothing to look up
        # A second copy under a name of its own, so the installed app never saves a page from one version with files from another.
        folder = name.removesuffix("index.html")
        saved[folder] = files.add(f"{folder}offline.html", page)
    # One page per word. The pictures that chats show with them come from make_previews.py.
    library = pages["words/index.html"].replace("__BUILD__", build)
    in_order = [w for c in cats for w in words if w["c"] == c["slug"]]  # as in the list
    for c in cats:
        base = library.replace("</head>", f'<link rel="preload" href="../{c["art"]}" as="fetch" fetchpriority="low" crossorigin media="(min-width:641px)">\n</head>', 1)  # fetches the pictures of its own topic early. On a phone the word covers them
        for i, w in enumerate(in_order):
            if w["c"] == c["slug"]:
                write(os.path.join(a.out, "words", w["id"], "index.html"), word_page(base, w, by_id, c, cats, in_order, i))
    for was, now in changelog.RETIRED.items():
        if now:
            write(os.path.join(a.out, "words", was, "index.html"), forward(now))
    write(os.path.join(a.out, "sitemap.xml"), sitemap(words))
    write(os.path.join(a.out, "sw.js"), sw.replace("__BUILD__", build).replace("__PAGES__", to_json(saved)).replace("__FILES__", to_json([*saved.values(), *offline])))

    write(os.path.join(a.out, ".nojekyll"), "")
    print(f"{a.out}: {len(words)} words in {len(cats)} topics, version {a.version}, download -> {a.apkg or 'Releases'}")


if __name__ == "__main__":
    main()
