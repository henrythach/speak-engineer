"""Reads every text that a reader sees and finds the slips that a rule can name.

    python check_text.py             # cards, words in pictures, the website, the README, and changelog.yaml, a few seconds
    python check_text.py deep-link   # only these words

  ending    a sentence that stops halfway, the sign that YAML cut it at an unquoted # or comma
  british   words, phrases, and examples that are not American (`build.py` refuses British spellings)
  comma     a list of three or more without the comma before "and" or "or"
  short     an abbreviation that its card never spells out, also when only the picture has it
  money     an amount without its dollar sign
  escaped   &gt; or &amp; where a reader would see it as code
  dash      an em dash
  mixup     two ideas that people mix up, one said where the other is meant: a stacking context (what is on top) that cuts something off (clipping)
  direction something that goes the wrong way: less of a color dial gives a paler color, a letter moves under its neighbor, or a color is made lighter on a dark background to look the same (it already looks lighter there)
  promise   a definition or its long way that says that something can never go wrong. That is true of a guarantee, and not of most tools
  belittles an example with commits called wip or oops, which makes a neutral word look like a way to hide mistakes
  missing   a card without a part that every card has, or a misspelled key that would silently be ignored
  pitch     a page that sells fewer words instead of the exact word, or promises that Anki keeps MyNotes

Some hits are right as they are. Those are in check_text_ok.yaml, with a piece of the sentence, so that the next slip on the same card is still found.
Whether a sentence is clear, a fact is true, or a title is the most common name is not something a script can see: read the rules in CLAUDE.md.
"""
import glob
import html
import os
import re
import sys

import yaml

import build
from build import art

ROOT = os.path.dirname(os.path.abspath(__file__))
Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)
SENTENCES = ("def", "scenario", "long", "prompt", "catch", "choose")
NEEDED = {"id", "term", "def", "scenario", "long", "prompt", "related", "art"}
KEYS = NEEDED | {"contrast", "details", "catch", "aka", "choose", "story", "source", "alt", "back_art", "back_alt"}

# what a British writer says and an American does not. Words that an American uses in another sense ("the store shelf", "in one go-around") are not here.
BRITISH = re.compile(r"""\b(
    work(?:s|ed|ing)?\ (?:\w+\ )?out\ (?:the|a|an|which|what|who|how|where|when|why|whether|if|for|from|on)|carr(?:y|ies|ied|ying)\ on|in\ one\ go(?!-)|straight\ away|any\ more\ (?=[,.;:]|because|so|than\ that)|
    every\ second\ (?:mon|tues|wednes|thurs|fri|satur|sun)day|the\ other\ way\ round|goes?\ round|going\ round|way\ round|at\ (?:the\ )?weekends?|on\ holidays?|bank\ holiday|(?:just|people|they|you|who)\ turn\ up|
    agree\ (?:a|the)\ \w+|have\ a\ look|afterwards|backwards(?=[\ .,;])(?!-)|towards|tick(?:s|ed|ing)?\ (?:off|the|a|it|them)|a\ green\ tick|untick\w*|queues?\ (?:up\ (?:at|for)|at\ the|out\ the|in\ the\ (?:shop|store|bank))|
    autumn|payslips?|satnav|pavements?|lorr(?:y|ies)|rotas?|till\ receipt|new\ till|the\ lift|canteens?|courier|car\ park|mobile\ phone|post\ code|chemist'?s?|maths|bin\ it|whilst|
    kilomet\w+|centimet\w+|pounds\ sterling|\d\ quid|half\ (?:past\ )?(?:one|two|three|four|five|six|seven|eight|nine)\ o'clock|fill(?:s|ed)?\ in\ a\ form|(?<!real\ )estate\ agents?|cooker|jumper|trousers|holidaymakers?|cv|a\ tidy[\ -]up|meant\ to\ be\ \w+ing
)\b""", re.I | re.X)
BRITISH_DATE = re.compile(r"\b\d{1,2} (?:January|February|March|April|May|June|July|August|September|October|November|December)(?: \d{4})?\b")

# a stacking context or a z-index decides what is on top, and cuts nothing off. "The z-index doesn't help, because it is clipped" is right, so only a cause counts
MIXUP = re.compile(r"\b(?:clipp?(?:ed|ing)?|cut(?:ting)? off|cropp?(?:ed|ing)?) (?:by|because of|due to|behind|under|in|inside) (?:\w+ ){0,3}?(?:stacking (?:context|order)|z-index)|\b(?:stacking (?:context|order)|z-index) (?:is |that )?(?:clip|cut|crop|hid(?:e|ing) (?:everything|what\w*) (?:outside|past))", re.I)

# only the directions that were once wrong. Less saturation or opacity does make a color paler, so a sentence that names those is fine
DIRECTION = re.compile(r"""
    \b(?:[Tt]urn(?:ed|ing)?|[Dd]ial(?:ed|ing)?)\ down\b(?![^.!?]*\b(?:saturation|opacity|alpha|chroma)\b)[^.!?]*\b(?:paler|lighter)\b|\b(?:lower|drop|reduce|decrease)\w*\ the\ lightness\b[^.!?]*\b(?:paler|lighter)\b|
    \b(?:pull|push|move|slide|tuck|nudge)\w*\ (?:the\ )?[A-Z]\ (?:\w+\ )?(?:under|below|beneath)\ the\ [A-Z]\b|
    \blighter\ \w+\ on\ (?:the|a)\ dark\ [^.!?]*\blooks?\ the\ same\b|\bdarker\ \w+\ on\ (?:the|a)\ (?:light|white|pale)\ [^.!?]*\blooks?\ the\ same\b
""", re.X)

# everyone at work knows these without their long form, or they are names
EVERYDAY = set("""
    API HTML HTTP HTTPS UI UX CPU GPU JSON URL SQL CSV ID PR CSS PDF AI IP OK README KB MB GB TB DB CI JS ZIP XML SVG PNG TV OS US UK USD EUR IT CEO GPS FAQ PIN UTC IBM IKEA MIT DIY SMS QA VP HR
    AA RFC SHA SSL SSH XY ES DR ISO JPEG GIF AM PM
    GET PUT POST PATCH DELETE HEAD SELECT UPDATE INSERT FROM WHERE FOR COMMIT BEGIN OFFSET LIKE NULL TRUE FALSE AND OR NOT ON IN IS LIMIT JOIN EXPLAIN ANALYZE COALESCE RESTRICT TODO FIXME MUST SHOULD MAY MAJOR MINOR
""".split())  # last line: words of a language, which are always in capitals
LITTLE = {"of", "and", "the", "to", "for", "in", "a", "an", "as", "on", "or", "by", "is", "with", "per", "at", "vs"}

# a word that starts a new clause, not the last item but one of a list
CLAUSE = set("""
    so then with in to where it they we you i he she and but or for from on at by as if when while because since which who that until before after not no even also than like such each both either let make
    keep give without within into over under between through during just still this these those there their its your our his her is are was were be been has have had can could will would should might must do
    does did never always sometimes often usually rather instead including plus though although unless once about across against along around how what why whether nothing nobody everyone someone anyone
    something everything one another using ignoring showing based used
""".split())
OPENER = re.compile(r"^\W*(?:if|when|once|before|after|from|next|with|in|at|by|on|for|to|whenever|wherever|without|instead|as|between|above|below|under|while|during|given|since|around|because)\b", re.I)
LIST = re.compile(r"([^,.;:!?()\"“”]+), ([^,.;:!?()\"“”]{1,60}?) (?:and|or) ([^,.;:!?()\"“”]+)")
MONEY = re.compile(r"\b(?:costs?|pays?|paid|earns?|price[ds]?(?: of| at)?|salary of|worth|budget of|revenue of|loses?|charges?|fee of|saves?)(?: about| only| over| up to)? ((?>\d+(?:[.,]\d+)*)(?: (?:thousand|million|billion))?)(?! ?(?:%|x\b|\w*(?:second|minute|hour|day|week|month|year|point|time|ms|MB|GB|KB|user|token|request|row|item|people|engineer|row|quer|cent|of\b|lines?\b)))", re.I)


def plain(text):
    """A text as it is read: without tags and codes."""
    return re.sub(r"</?[bi]>", "", html.unescape(str(text)))


def labels(recipe):
    """The words in a picture."""
    if isinstance(recipe, dict):
        return [str(v) for k, v in recipe.items() if k in ("label", "text", "title", "note", "sub", "playhead_label", "frozen_label", "flash_label") and v is not None] + [x for v in recipe.values() for x in labels(v)]
    return [x for v in recipe for x in labels(v)] if isinstance(recipe, list) else []


def prose(w):
    """[key, text] of everything on a card that is written in sentences."""
    out = [(k, w[k]) for k in (*SENTENCES, "alt", "back_alt") if w.get(k)] + [("details", d) for d in w.get("details", [])]
    return out + ([("story", w["story"]["text"])] if w.get("story") else [])


def lists(text):
    """Lists of three or more that miss the comma before the last item."""
    for m in LIST.finditer(plain(text)):
        first, middle, last = (x.split() for x in m.groups())
        if not (first and middle and last) or OPENER.match(m[1]) and "," not in text[:m.start()][-30:]:
            continue
        ends = lambda x: x[0][-3:] == "ing" or x[0][-2:] == "ed"  # "a saved result, refreshed on a schedule or trigger": this describes the first part, and is no list
        if ends(middle) and not any(ends([x]) for x in first[:1] + last[:1]):
            continue
        if len(middle) <= 4 and middle[0].lower() not in CLAUSE and last[0].lower() not in ("so", "then", "it", "they", "you", "we", "i", "that", "which", "not"):
            yield m[0].strip()


def spelled_out(short, text):
    """Whether the words that an abbreviation stands for are in the text: the first letters of words in a row, little words left out or not."""
    letters, words = short.lower(), [x for x in re.split(r"[^a-z0-9]+", text.lower()) if x]

    def fits(rest, at):
        if not rest:
            return True
        return at < len(words) and (words[at][0] == rest[0] and words[at] != letters and fits(rest[1:], at + 1) or words[at] in LITTLE and len(rest) < len(letters) and fits(rest, at + 1))
    return any(fits(letters, k) for k in range(len(words)))


def short_forms(w):
    text = " ".join(plain(x) for x in [w["term"], *(t for k, t in prose(w) if "alt" not in k), *labels(w["art"])])  # not `contrast`: no card shows it
    shouted = lambda a: a.lower() in {x.lower() for x in re.findall(r"\b[A-Za-z]?[a-z]+\b", text)}  # CUSTOMER in a sentence that also says customer
    for a in sorted({re.sub(r"s$", "", a) for a in re.findall(r"\b[A-Z][A-Z0-9]*[A-Z][A-Z0-9]*s?\b", text)}):
        if (a not in EVERYDAY and not re.fullmatch(r"[A-Z]+\d+", a) and not shouted(a) and not re.search(rf"\({a}\)|\b{a} \(|\b{a}, an? ", text) and not re.search("[Ss]hort for|stands for", text) and not spelled_out(a, text)
                and not (len(a) > 3 and re.search(r"\b" + r"\w*\W+(?:\w+\W+){0,3}?".join(a) + r"\w*", text, re.I))):  # with other words in between, such as "conflict-free replicated data type"
            yield a


def words_of(text):
    """The slips that any text can have, on a card, in a picture, or on a page."""
    text = plain(text)
    yield from (("british", m[0]) for m in BRITISH.finditer(text))
    yield from (("british", m[0]) for m in BRITISH_DATE.finditer(text))
    yield from (("comma", x) for x in lists(text))
    yield from (("money", m[0]) for m in MONEY.finditer(text) if "$" not in m[0])
    yield from (("mixup", m[0]) for m in MIXUP.finditer(text))
    yield from (("direction", m[0]) for m in DIRECTION.finditer(text))
    yield from (("dash", m[0].strip()) for m in re.finditer(r".{0,25}—.{0,25}", text))


PROMISE = re.compile(r"\bso (?:[\w'’]+ ){0,5}?(?:there's )?(?:never|always)\b[^.;,]*|\bcan't (?:happen again|spread|go wrong|fail)\b[^.;,]*")


# names of people in examples: ones that people in the US know at once. Two or three letters is where the odd ones slipped in, to follow A, B, C, D
NAMES = set("Ada Ana Ann Ben Bob Dan Eve Joe Kim Lee Leo Mei Mia Mo Raj Sam Sue Tom".split())
UNUSUAL = re.compile(r"\b(?:Bo|Chi|Dev|Jo|Ines|Noor|Ivo|Dov|Cleo|Hana|Pia|Una|Ola)\b")  # longer ones, and ones that also look like a piece of code
NOT_A_NAME = set("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec Mon Tue Wed Thu Fri Sat Sun Mo Tu We Th Fr Sa Su Vue Lax Hz Wi Fi Seq Cs Qv Aa Tin II Hxa Di\u00e1".split())


def odd_names(text, usual):
    """`usual`: every word that the deck also writes without a capital, such as "app"."""
    text = plain(text)
    yield from (m[0] for m in UNUSUAL.finditer(text))
    yield from (m for m in re.findall(r"(?<![\w’'-])[A-Z][a-z]{1,2}(?![\w-])", text) if m not in NAMES | NOT_A_NAME and m.lower() not in usual)


def faults(w):
    """(rule, what) of every slip on one card."""
    if set(w) - KEYS:
        yield "missing", f"unknown keys {sorted(set(w) - KEYS)}"
    if NEEDED - {k for k, v in w.items() if v}:
        yield "missing", f"no {', '.join(sorted(NEEDED - {k for k, v in w.items() if v}))}"
    for k, t in prose(w):
        if "alt" not in k and not re.search(r"[.!?…][\"'”’)]*$", plain(t).strip()):
            yield "ending", f"{k} ends with “{plain(t)[-40:]}”"
        yield from words_of(t)
    for k in ("def", "long"):
        yield from (("promise", m[0]) for m in PROMISE.finditer(plain(w.get(k, ""))))
    for t in labels(w["art"]):
        yield from words_of(t)
    for t in [*(t for _, t in prose(w)), *labels(w["art"])]:
        yield from (("belittles", m[0]) for m in re.finditer(r"\b(?:wip|oops)\b", t))
    # the finished picture and the finished text, because lib/art.py escapes too
    shown = art.render(w["id"], w["art"], w.get("alt", ""), w["term"]) + " ".join(str(t) for _, t in prose(w))
    yield from (("escaped", m[0]) for m in re.finditer(r"&amp;(?:amp|lt|gt|quot|#\d+);\w*", shown))
    yield from (("short", a) for a in short_forms(w))


PITCH = re.compile(r"\b(?:fewer words|less typing|type less|shorter prompts?|say (?:it|more) (?:with|in) (?:less|fewer)|in fewer|replaces? a (?:whole )?paragraph|(?:turns?|shrinks?) a paragraph|\d+ words (?:instead|become)|reviews? gets? shorter|saves? you (?:words|typing))\b", re.I)
KEPT = re.compile(r"MyNotes`?[^.\n]{0,60}\b(?:is|are|stays?|will be) (?:kept|preserved|safe|untouched)|(?:keeps?|preserves?|never (?:touch|overwrit|wip)\w*)[^.\n]{0,30}MyNotes", re.I)


def pages():
    """(file, text) of what a visitor reads that is not on a card."""
    for path in ["README.md", *sorted(glob.glob(os.path.join(ROOT, "site", "*.html")) + glob.glob(os.path.join(ROOT, "site", "*", "index.html")))]:
        path = os.path.join(ROOT, path)
        if not os.path.exists(path):
            continue
        text = open(path, encoding="utf-8").read()
        if path.endswith(".html"):
            text = re.sub(r"(?s)<(script|style|svg)\b.*?</\1>|<!--.*?-->|<[^>]+>", " \n", text)
        else:
            text = re.sub(r"(?s)```.*?```", "", text)
        yield os.path.relpath(path, ROOT), re.sub(r"[ \t]+", " ", text)
    path = os.path.join(ROOT, "changelog.yaml")
    if os.path.exists(path):
        for e in yaml.load(open(path, encoding="utf-8"), Loader):
            name = f"changelog.yaml, {e.get('version') or e.get('site')}"
            for t in [e["title"], e.get("summary", ""), e.get("todo", ""), *(e.get("show") or {}).values(), *(e.get("corrections") or {}).values(), *e.get("changes", [])]:
                yield name, str(t)


def page_faults(text):
    for line in text.split("\n"):
        yield from words_of(line)
        yield from (("pitch", m[0]) for r in (PITCH, KEPT) for m in r.finditer(line) if not re.search(r"\b(?:not|never|n't)\b", m[0]))


def accepted():
    """{rule: {where: [pieces of sentences that are right as they are]}}"""
    path = os.path.join(ROOT, "check_text_ok.yaml")
    return yaml.load(open(path, encoding="utf-8"), Loader) or {} if os.path.exists(path) else {}


def main(only=()):
    every = [w for c in build.load_words() for w in c["words"]]
    cards = [w for w in every if not only or w["id"] in only]
    usual = {x for w in every for t in [*(t for _, t in prose(w)), *labels(w["art"])] for x in re.findall(r"\b[a-z]+\b", plain(t))}
    names = [(w["id"], "name", n) for w in cards for t in [*(t for k, t in prose(w) if k != "story"), *labels(w["art"])] for n in odd_names(t, usual)]
    found = names + [(w["id"], rule, what) for w in cards for rule, what in faults(w)] + ([] if only else [(name, rule, what) for name, text in pages() for rule, what in page_faults(text)])
    fine, used, bad = accepted(), set(), {}
    for where, rule, what in dict.fromkeys(found):
        ok = [x for x in fine.get(rule, {}).get(where, []) if str(x) in what]
        used |= {(rule, where, str(x)) for x in ok}
        if not ok:
            bad.setdefault((where, rule), []).append(what)
    for (where, rule), what in bad.items():
        print(f"{where}, {rule}: " + "; ".join(f"“{x}”" for x in what[:4]))
    stale = [] if only else [(r, w, str(x)) for r, some in fine.items() for w, xs in some.items() for x in xs if (r, w, str(x)) not in used]
    for r, w, x in stale:
        print(f"check_text_ok.yaml: {r}, {w}: “{x}” is no longer found, so take it out")
    print(f"{len(cards)} cards{'' if only else ' and the pages'}, {len(bad)} slips")
    return bool(bad or stale)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
