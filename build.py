"""Build the Speak Engineer .apkg from words/*.yaml.

IDs here are permanent. Never change MODEL_ID, DECK_ID, the field list,
the template names, or any word's `id` once released (see docs/plan).
"""
import glob, os, sys, yaml, genanki, re
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "lib"))
import art
from note import as_html
from sections import ICONS
from story import HEADINGS

ROOT = os.path.dirname(os.path.abspath(__file__))
MODEL_ID = 1734567101
DECK_ID = 1734567102
GUID_NS = "speak-engineer"
FIELDS = ["ID", "Term", "Category", "Level", "Definition", "Scenario", "LongWay", "Prompt", "Contrast", "Related",
          "Illustration", "IllustrationBack", "Source", "Spare1", "Spare2", "MyNotes"]
# "Level" and "Contrast" are retired: they stay in the list because removing a field breaks updates, and they are always empty.
# "Spare1" holds the word's story (`story` in the yaml) and "Spare2" the sections after "Say it like": `details`, `catch` and `choose`, with their labels.
# `aka` (other names) is the last line of "Definition".
# "3 Tell them apart" is retired too, for the same reason. Anki makes no card from it because "Contrast" is empty.
# People who imported v1.4 or older keep those cards until they use Empty Cards; the template tells them so.
TEMPLATE_NAMES = ["1 Name it", "2 Explain it", "3 Tell them apart"]


def load_words():
    cats = []
    for path in sorted(glob.glob(os.path.join(ROOT, "words", "*.yaml"))):
        d = yaml.load(open(path), getattr(yaml, "CSafeLoader", yaml.SafeLoader))
        cats.append(d)
    return cats


def with_icons(page):
    """Puts the icon of each section in front of its label."""
    for label, icon in ICONS.items():
        page = page.replace(f"<i>{label}</i>", f"<i>{icon}{label}</i>")
    return page


def model():
    css = open(os.path.join(ROOT, "templates", "style.css")).read()
    t = {n: with_icons(open(os.path.join(ROOT, "templates", f)).read()) for n, f in
         [("q1", "name_front.html"), ("a1", "name_back.html"), ("q2", "explain_front.html"), ("a2", "explain_back.html"),
          ("q3", "apart_front.html"), ("a3", "apart_back.html")]}
    return genanki.Model(MODEL_ID, "Speak Engineer", fields=[{"name": f} for f in FIELDS], css=css, sort_field_index=0,
                         templates=[{"name": TEMPLATE_NAMES[0], "qfmt": t["q1"], "afmt": t["a1"]},
                                    {"name": TEMPLATE_NAMES[1], "qfmt": t["q2"], "afmt": t["a2"]},
                                    {"name": TEMPLATE_NAMES[2], "qfmt": t["q3"], "afmt": t["a3"]}])


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")


def cut_values(o):
    """Keys with no value inside an `art:` recipe: the sign of an unquoted comma cutting a value short."""
    if isinstance(o, dict):
        return [k for k, v in o.items() if v is None] + [x for v in o.values() for x in cut_values(v)]
    return [x for v in o for x in cut_values(v)] if isinstance(o, list) else []


def boolean_labels(o):
    """Words such as yes, no, on and off that YAML read as true or false because they were not quoted."""
    if isinstance(o, dict):
        return [k for k, v in o.items() if isinstance(v, bool) and k in ("label", "text", "title", "note", "sub")] + [x for v in o.values() for x in boolean_labels(v)]
    return [x for v in o for x in boolean_labels(v)] if isinstance(o, list) else []


def hide_word(s, term):
    """The scenario is only shown on the question side, so the word itself becomes a blank."""
    pattern = art.hide_pattern(term)
    return art.blank(s, pattern) if pattern else s


BRITISH = re.compile(r"\b(\w*(?:behaviour|colour|favour|flavour|honour|neighbour|rumour|armour|labour|catalogue|sceptic)\w*|(?:data-?)?centres?|greys?|greyed|cheques?|maths|"
                     r"licences?|judgements?|acknowledgements?|kilomet\w+|metres?|litres?|whilst|amongst|learnt|spelt|programmes?|(?:cancel|label|model|travel|signal)l(?:ed|ing)|practis(?:e[sd]?|ing)|"
                     r"(?:popular|organ|recogn|optim|normal|summar|prior\w+|minim|maxim|real|custom|categor|general|serial|synchron|initial|emphas|critic|author|standard|visual|final|apolog)is(?:e[sdr]?|ing|ations?|able)|"
                     r"analys(?:e[sd]?|ing)|fortnights?|postcodes?|satnav|timetables?|(?:pre-|un)?ticked|parcels?)\b", re.I)


def british(w):
    """British spellings and words on a card. The deck is in American English; quotes and the titles in a source keep their own."""
    def texts(o):
        if isinstance(o, dict):
            return [x for k, v in o.items() if k not in ("id", "source", "url", "related", "story") for x in texts(v)]
        return [x for v in o for x in texts(v)] if isinstance(o, list) else [o] if isinstance(o, str) else []
    prose = re.sub(r'"[^"]*"|<i>.*?</i>', "", w.get("source") or "")
    return sorted({m[0] for t in [*texts(w), prose] for m in BRITISH.finditer(t)})


def light_only(svg, css):
    """Colours in a picture that style.css has no dark version of. They would stay light on a dark card."""
    return sorted({f"{a} {c}" for a, c in re.findall(r'(fill|stroke)="(#[0-9a-fA-F]+)"', svg) if f'svg.art [{a}="{c.lower()}" i]' not in css})


def story_html(s):
    """A word's story for the "Spare1" field: its heading with an icon, the text and a link to its source."""
    label = HEADINGS[s["kind"]]
    return f'<i>{ICONS[label]}{label.upper()}</i>{s["text"]}<small>Source: <a href="{s["url"]}">{s["source"]}</a></small>'


def section(label, body):
    return f'<div class="long"><i>{ICONS[label]}{label}</i>{body}</div>' if body else ""


def extras_html(w):
    """The "Spare2" field: every optional section that comes after "Say it like"."""
    details = "".join(f"<li>{d}</li>" for d in w.get("details", []))
    return section("Details to give", details and f"<ul>{details}</ul>") + section("The catch", w.get("catch")) + section("When to use which", w.get("choose"))


def notes(cats, m):
    terms = {w["id"]: w["term"] for c in cats for w in c["words"]}
    seen = set()
    css = open(os.path.join(ROOT, "templates", "style.css")).read()
    for c in cats:
        for w in c["words"]:
            assert w["id"] not in seen, f"duplicate id {w['id']}"
            seen.add(w["id"])
            assert "art" in w, f"{w['id']} has no illustration"
            assert not british(w), f"{w['id']} has British wording {british(w)}; the deck is in American English"
            for k in ("term", "def", "scenario", "long", "prompt", "contrast", "choose", "catch", "details", "aka", "source", "alt"):
                text = " ".join(w[k]) if isinstance(w.get(k), list) else str(w.get(k, ""))
                bad = re.findall(r"<(?!/?[bi]>)[^>]*>?", text)
                assert not bad, f"{w['id']}.{k} has raw HTML {bad}; write &lt; and &gt;"
                assert not re.search(r"\\[\"']", text), f"{w['id']}.{k} shows a backslash before a quote; inside '...' write \" as is and ' as ''"
            assert not w.get("choose") or len(set(re.findall(r"<b>(.*?)</b>", w["choose"]))) == 2, f"{w['id']}.choose must name both sides in bold"
            if w.get("story"):
                assert set(w["story"]) == {"kind", "text", "source", "url"} and w["story"]["kind"] in HEADINGS and w["story"]["url"].startswith("https://"), \
                    f"{w['id']}.story needs kind (origin or fact), text, source and an https url"
                assert not re.search(r"<(?!/?[bi]>)|\\[\"']", w["story"]["text"] + w["story"]["source"]), f"{w['id']}.story has raw HTML or a stray backslash"
            cut = cut_values(w["art"]) + cut_values(w.get("back_art"))
            assert not cut, f"{w['id']}.art has a value cut at a comma (stray {cut}); quote it"
            flag = boolean_labels(w["art"]) + boolean_labels(w.get("back_art"))
            assert not flag, f"{w['id']}.art has yes/no/on/off without quotes in {flag}; quote it"
            missing = [r for r in w.get("related", []) if r not in terms]
            assert not missing, f"{w['id']} relates to unknown ids {missing}"
            f = {k: "" for k in FIELDS}
            f.update(ID=w["id"], Term=w["term"], Category=c["category"],
                     Definition=w["def"] + (f'<div class="aka">Also called: {", ".join(w["aka"])}</div>' if w.get("aka") else ""), Scenario=hide_word(w["scenario"], w["term"]), LongWay=w["long"], Prompt=w["prompt"],
                     Source=w.get("source", ""),
                     Related=" · ".join(terms.get(r, r) for r in w.get("related", [])))
            f["Spare1"], f["Spare2"] = story_html(w["story"]) if w.get("story") else "", extras_html(w)
            f["Illustration"] = art.render(w["id"], w["art"], w.get("alt", "Illustration"), w["term"])
            if w.get("back_art"):
                f["IllustrationBack"] = art.render(w["id"] + ":back", w["back_art"], w.get("back_alt", "Illustration"))
            stuck = light_only(f["Illustration"] + f["IllustrationBack"], css)
            assert not stuck, f"{w['id']}.art uses {stuck}, which has no dark mode entry in templates/style.css; add one, or set keep: true if it must look the same in both"
            tags = ["vocab::" + slug(c["category"])]
            yield w, genanki.Note(model=m, fields=[f[k] for k in FIELDS], guid=genanki.guid_for(GUID_NS, w["id"]), tags=tags)


def main(version):
    cats = load_words()
    m = model()
    deck = genanki.Deck(DECK_ID, "Speak Engineer", as_html("front-page-and-deck"))
    n = 0
    for w, note in notes(cats, m):
        deck.add_note(note)
        n += 1
    media = [os.path.join(ROOT, "media", x) for x in sorted(os.listdir(os.path.join(ROOT, "media")))]
    os.makedirs(os.path.join(ROOT, "dist"), exist_ok=True)
    out = os.path.join(ROOT, "dist", f"speak-engineer-v{version}.apkg")
    genanki.Package(deck, media_files=media).write_to_file(out)
    print(f"{out}: {n} notes in {len(cats)} categories")


if __name__ == "__main__":
    main(sys.argv[1])
