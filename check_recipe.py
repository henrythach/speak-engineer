"""Reads the recipe of every picture and finds what a drawing got wrong before, without opening a browser.

    python check_recipe.py             # every word, a few seconds
    python check_recipe.py trade-off   # only these words

  ignored   a key or a name in the recipe that lib/art.py never reads: a typing mistake, so something is missing from the picture
  zero      a shape that grows from nothing, so half of the time the picture shows the wrong size
  arrow     an arrow between two boxes that stand too close, so nothing of it shows; or an arrowhead that aims wrong
  color     a dot in another color than its red, green, or amber line, or a label that names a color that is not in the picture
  drift     parts of one thing that turn or move separately, each around its own middle
  letters   words that move around, or come in one after the other, while someone reads them
  tail      a speech bubble that points at nobody
  person    a user, a customer, or an attacker drawn as a box or a dot
  device    a laptop, a phone, or a browser drawn as a box
  boxes     nothing but boxes with words in them, for a word that is not about software
  still     something that moves in the Diagrams topic
  strips    a smooth blend built from strips, which shows seams
  frame     an empty frame that moves from step to step, which distracts
  crooked   a lock, a check mark, or another small icon that is a little off the line of its neighbors, its row, or the words beside it
  magnifier a magnifying glass whose handle does not point down and to the right, at about five o'clock
  icon      a word that people know by an icon, such as search or payments, in a plain box; the wrong icon for it; or an icon on some boxes of a set, and not on the others
  overlap   two spans on one line of a timeline that cover each other: they look like one bar with a mistake in it
  place     a café, a store, or another building drawn as a box with its name in it
  code      digits such as 0-1-0 that nothing on the card explains
  verdict   something said in red and something said in green: only one of them can be the word, and nobody can tell which
  growth    a list of numbers that shoots up, instead of a chart
  agree     a picture that disagrees with itself or its card: a total that is not where the last step ended, a time without its unit
            ("done at 4.4"), k = 3 next to an example that says 5 times, or a constant such as ONE_DAY_SEC that the text calls something else
  answer    the word itself, on the question side of its card, also in the description that a screen reader reads out

What is right for a reason is in check_recipe_ok.yaml: {rule: [words]}. A word that is no longer found there has to go, so that the list stays short.
Speech, servers, and votes are in check_drawing.py. Text that runs out of its box is in check_fit.py.
"""
import html
import itertools
import math
import os
import re
import sys

import yaml

import build
from build import art
from check_drawing import BOXES, flat, scenes

ROOT = os.path.dirname(os.path.abspath(__file__))
Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)
LETTERS = re.compile(r"[A-Za-z]{2}")
PERSON = re.compile(r"^(?:(?:the|a|an|your|our|new|other|first|second|each|same|angry|happy|real) )*(?:users?|customers?|attackers?|hackers?|you|me|manager|team lead|lead|engineers?|developers?|devs?|reviewers?|author|boss|colleagues?|teammates?|visitors?|buyers?|sellers?|employees?|new hire|"
                    r"mentor|sponsor|facilitator|patients?|students?|teachers?|designers?|expert|beginner|CEO|founder|admin|intern|everyone|somebody|someone|nobody|human|person|people|owner|speaker|listener)(?: [A-Z0-9])?$", re.I)
DEVICE = re.compile(r"^(?:(?:the|a|your|my|user's|client's|old|new) )*(?:laptop|phone|mobile|tablet|browser|computer|desktop|smartphone)(?: [A-Z0-9])?$", re.I)
COLORS = {"red": "red", "green": "green", "amber": "amber", "blue": "accent"}
ICONS = ("check", "cross", "lock", "key", "toggle", "spinner", "heart")  # small, with a clear middle
SOFTWARE = set("""frontend-architecture resilience-failure-handling correctness-concurrency data-state distributed-systems security observability databases-queries apis-networking performance-engineering
    algorithms-data-structures logic-precise-language code-shape-api-design design-patterns architecture-styles refactoring-moves code-smells testing-verification build-deploy-ops version-control-review
    privacy-compliance agent-collaboration cloud-networking talking-about-code machine-learning diagrams""".split())  # services and functions have no looks of their own, so a box is right


# {icon: the words that people know it by}, without a word in front such as "real" or "your"
FAMILIAR = {
    "cloud": "internet|network",  # as a shape, with the word in it: that is how people have always drawn it
    "bag": "orders", "bell": "alerts?|alert badge|notifications?", "book": "catalog", "box": "inventory|stock", "card": "payments?|payment provider|charge card",
    "cart": "cart|checkout", "chart": "analytics|reports|charts?", "clock": "clock", "file": "files|logs?", "gear": "config|settings", "globe": "web", "headset": "support|support tool",
    "mail": "e?mails?|newsletter", "person": "accounts|users", "receipt": "billing|invoic(?:e|es|ing)", "return": "refunds", "search": "search|search index", "shield": "fraud check|new fraud check",
    "shop": "shop|store|web store", "tag": "prices", "truck": "shipping", "warehouse": "warehouse",
}
ALSO = {"plane": ["flight"], "bed": ["hotel"], "db": ["db", "database"], "clock": [r"\d+:\d\d"], "card": ["stand-in"]}  # right where they are used, and not worth asking for elsewhere
BEFORE = r"(?:(?:the|a|an|your|our|real|fake|public) )?"


def familiar(label):
    """The icon that people know this word by, or None. A second line in the box, such as “(source)”, does not matter."""
    first = label.split("\n")[0].strip()
    whole = label.replace("\n", " ").strip()
    return next((icon for icon, words in FAMILIAR.items() for t in (whole, first) if re.fullmatch(BEFORE + f"(?:{words})", t, re.I)), None)


class Watched(dict):
    """A part of a recipe that remembers which of its keys were asked for."""

    def __init__(self, d):
        super().__init__({k: watched(v) for k, v in d.items()})
        self.read = set()

    def __getitem__(self, k):
        self.read.add(k)
        return super().__getitem__(k)

    def get(self, k, default=None):
        self.read.add(k)
        return super().get(k, default)

    def __contains__(self, k):
        self.read.add(k)
        return super().__contains__(k)

    def items(self):
        self.read |= set(self)
        return super().items()

    def __iter__(self):  # without this, {**part} copies the keys without asking for them
        return super().__iter__()

    def __or__(self, other):  # a copy, with some keys changed: who reads that copy can't be seen
        self.read |= set(self)
        return super().__or__(other)


def watched(o):
    return Watched(o) if isinstance(o, dict) else [watched(x) for x in o] if isinstance(o, list) else o


def parts(o, name=""):
    """(what it is, the part itself) of everything in a recipe, such as ("box", {...}) and ("box anim", {...})."""
    if isinstance(o, Watched):
        name = dict.get(o, "p") or dict.get(o, "preset") or dict.get(o, "kind") or name
        yield name, o
        for k, v in dict.items(o):
            yield from parts(v, k)
    elif isinstance(o, list):
        for x in o:
            yield from parts(x, name)


def gap(a, b):
    """The free space between two boxes, in a straight line."""
    dx = max(b["x"] - a["x"] - a["w"], a["x"] - b["x"] - b["w"], 0)
    dy = max(b["y"] - a["y"] - a.get("h", 30), a["y"] - b["y"] - b.get("h", 30), 0)
    return math.hypot(dx, dy)


def moves(e):
    """Whether this part goes somewhere else, instead of only getting brighter or darker."""
    a = e.get("anim") or {}
    return a.get("preset") in ("move", "pop", "follow", "swing", "tip", "pull", "spin") or a.get("preset") == "keys" and any(abs(x) > 6 for f in a.get("frames", []) for x in f[1:3])


def words_in(r):
    return [(e, str(e["label"])) for e in flat(r.get("els")) if e.get("label")] + [(n, str(n["label"])) for n in r.get("nodes") or [] if n.get("label")] + [(n, str(n["text"])) for n in r.get("notes") or [] if n.get("text")]


def icon_middle(e):
    """The middle of a small icon as it is drawn: a lock, a key, and a toggle do not hang from their middle."""
    x, y = e["x"], e["y"]
    return {"lock": (x, y + 1.5), "key": (x + 7, y), "toggle": (x + 18, y + 10)}.get(e["p"], (x, y))


def crooked(r):
    """Small icons that are nearly in line. Far off is meant that way, such as a check on the corner of a box; a little off is a slip."""
    els = list(flat(r.get("els")))
    icons = [(e, *icon_middle(e)) for e in els if e["p"] in ICONS]
    for (a, x, y), (b, u, v) in itertools.combinations(icons, 2):
        if math.hypot(x - u, y - v) <= 45 and (off := min(abs(x - u), abs(y - v))) > .5 and off <= 6:
            yield f"a {a['p']} and a {b['p']} are {off:g} out of line"
    boxes = [e for e in els + (r.get("nodes") or []) if e.get("p", "box") in ("row", "box", "field", "button", "chip") and e.get("w", 0) >= 40 and 14 <= e.get("h", 0) <= 36]
    words = [e for e in els if e["p"] == "text" and e.get("anchor", "start") == "start"]
    for e, x, y in icons:
        for b in boxes:
            off = abs(y - b["y"] - b["h"] / 2)
            if max(b["x"] - x, x - b["x"] - b["w"]) < 30 and .6 < off < b["h"] / 2 - 4:
                yield f"a {e['p']} is {off:g} above or below the middle of its {b.get('p', 'box')}"
        for t in els:  # its caption; a long line belongs to the whole picture
            if t["p"] == "text" and t.get("anchor") == "middle" and len(str(t["label"])) <= 20 and abs(t["y"] - y) < 36 and .5 < (off := abs(x - t["x"])) <= 6:
                yield f"a {e['p']} is {off:g} left or right of the middle of “{t['label']}”"
        for t in words:
            off = abs(y - t["y"] + t.get("size", 11) * .36)  # the middle of a capital letter
            two_lines = any(o is not t and o["x"] == t["x"] and abs(o["y"] - t["y"]) < 18 for o in words)  # the icon is then in the middle of both
            if 0 < t["x"] - x < 30 and 1.6 < off < 8 and not two_lines:
                yield f"a {e['p']} is {off:.1f} above or below the words “{t['label']}”"


def iconless(els, nodes):
    """Words in plain boxes that people know by an icon. A script can only suggest: whether the icon helps on this card is for a person to judge."""
    boxes = [(e, e.get("p") or e.get("shape", "box")) for e in [*els, *nodes] if e.get("label")]
    boxes = [(e, str(e["label"])) for e, kind in boxes if kind in ("box", "chip", "pill")]
    size = lambda e: (e.get("w", 80), e.get("h"), e.get("p"))
    with_icon = [e for e, _ in boxes if e.get("icon")]

    def left_out(e):  # in one row or column with at least two boxes of its size that have an icon
        same = [o for o in with_icon if size(o) == size(e)]
        return any(sum(o[k] == e[k] for o in same) > 1 for k in "xy")
    for e, t in boxes:
        want, has, short = familiar(t), e.get("icon"), t.replace("\n", " ")
        if want == "cloud":
            yield f"“{short}” is a box: draw a cloud with the word in it"
        elif has and want and want != has:
            yield f"“{short}” has the icon {has}, and {want} on other cards"
        elif has and not want and not any(re.search(rf"\b(?:{w})\b", t, re.I) for w in (*FAMILIAR.get(has, "-").split("|"), *ALSO.get(has, ()))):
            yield f"“{short}” has the icon {has}, which FAMILIAR does not know it by"
        elif want and not has:
            yield f"“{short}” is a plain box: give it `icon: {want}`"
        elif not has and left_out(e):
            yield f"“{short}” has no icon, and boxes of the same set do"


def magnifiers(r):
    """A ring with a thicker line that starts on its edge and points away from it is a magnifying glass. People hold it in the right hand."""
    rings, lines = ([e for e in r.get("els", []) if e.get("p") == p] for p in ("ring", "line"))
    for o, e in itertools.product(rings, lines):
        (sx, sy), (dx, dy) = (e["x"] - o["x"], e["y"] - o["y"]), (e["x2"] - e["x"], e["y2"] - e["y"])
        start, long = math.hypot(sx, sy), math.hypot(dx, dy)
        if long and e.get("sw", 2) > o.get("sw", 2) and abs(start - o["r"]) <= 6 and sx * dx + sy * dy > .95 * start * long and not (dx > 0 and dy > 0):
            yield f"the handle points to {(math.degrees(math.atan2(dx, -dy)) % 360 / 30) or 12:.0f} o'clock"


PLACE = re.compile(r"^(?:(?:the|a|an|your|our|new|old) )*(?:cafés?|cafe|coffee shop|restaurant|bakery|shop|store|bank|school|hospital|hotel|house|library building|museum|factory|airport)(?: [A-Z0-9])?$", re.I)
CODE = re.compile(r"(?<![\w-])\d(?:-\d){2,}(?![\w-])")


def scene_faults(r, word, category):
    els, nodes, edges = list(flat(r.get("els"))), r.get("nodes") or [], r.get("edges") or []
    people = [e for e in els if e["p"] == "person"] + [n for n in nodes if n.get("shape") == "person"]
    # arrow
    at = {n["id"]: {"w": 60, "h": 30} | n for n in nodes}
    for e in edges:
        a, b = at[e["from"]], at[e["to"]]
        if not e.get("nohead") and e["from"] != e["to"] and (space := gap(a, b)) < 18:
            yield "arrow", f"only {space:.0f} between {a.get('label', a['id'])} and {b.get('label', b['id'])}"
    for e in els:
        if e["p"] == "path" and e.get("head") and re.search(r"[HVZhvzA-Z]", re.sub(r"[MLQC S]", "", re.sub(r"[-\d.,\s]", "", e["d"]))) and re.search(r"[HVZhvz]", e["d"]):
            yield "arrow", f"the arrowhead ignores H, V, and Z in {e['d'][:40]}"
    # color
    said = [t for _, t in words_in(r)]
    drawn = set(re.findall(r"red|green|amber|accent", " ".join(str(v) for e in els + nodes + edges for k, v in e.items() if k in ("tone", "fill", "stroke", "dot_tone", "text_tone"))))
    drawn |= {"accent"} & {"accent" for e in els if e["p"] in ("button", "toggle", "spinner", "check") and "fill" not in e and "tone" not in e}  # blue by themselves
    own = lambda c: any(re.search(rf"#(?:{c})", str(v), re.I) for e in els + nodes for v in e.values())  # a color written out, such as #1d4ed8
    shades = {"red": "[b-f]\\w[0-5]\\w[0-5]\\w", "green": "[0-8]\\w[6-f]\\w[0-9]\\w", "amber": "[c-f]\\w[6-c]\\w[0-6]\\w", "blue": "[0-9]\\w[0-b]\\w[c-f]\\w"}
    for t in said:
        for name in re.findall(r"\b(red|green|amber|blue) (?:\w+ )?(?:button|box|card|line|dot|check(?:mark)?|light|heart|bar|circle|text|banner)\b|\b(?:turns|is|goes) (red|green|amber|blue)\b", t, re.I):
            c = "".join(name).lower()
            if COLORS[c] not in drawn and not own(shades[c]):
                yield "color", f"“{t}”, and nothing in the picture is {c}"
    # drift: a seesaw, or anything else that turns, in separate parts
    for preset in ("swing", "tip", "spin"):
        some = [e for e in els if (e.get("anim") or {}).get("preset") == preset]
        if len({str((e["anim"].get("pivot"))) for e in some}) < len(some) or len(some) > 1 and any(not e["anim"].get("pivot") for e in some):
            yield "drift", f"{len(some)} parts each {preset} by themselves: put them in one group"
    # frame
    for e in els:
        if e["p"] == "box" and e.get("fill") == "none" and not e.get("label") and e.get("w", 0) > 24 and e.get("h", 0) > 14 and (e.get("anim") or {}).get("preset") == "keys":
            rests = {tuple(a[1:3]) for a, b in itertools.pairwise(e["anim"]["frames"]) if list(a[1:3]) == list(b[1:3])}
            if len(rests) > 2:
                yield "frame", f"an empty frame moves to {len(rests)} places: light the steps up one by one instead (`step`)"
    # overlap
    for t in r.get("tracks") or []:
        spans = sorted((w["from"], w["to"]) for w in t.get("windows", []))
        if any(b[0] < a[1] - .01 for a, b in itertools.pairwise(spans)):
            yield "overlap", f"two spans on “{t['label']}” cover each other: give each its own line"
    # place
    for e, t in words_in(r):
        if build.slug(category) not in SOFTWARE and e.get("p") in ("box", "chip", "button") and not e.get("icon") and PLACE.match(t.strip()):
            yield "place", f"“{t}” is a box: draw the building"
    # code
    for t in said:
        for c in CODE.findall(t):
            if c not in " ".join(str(word.get(k, "")) for k in ("term", "def", "scenario", "long", "prompt", "details", "choose")):
                yield "code", f"“{c}” is not explained on the card"
    # verdict
    if {"red", "green"} <= {e.get("tone") for e in els if e["p"] == "speech"}:
        yield "verdict", "one thing is said in red and another in green: show only what the word means"
    # letters
    carried = [t for e, t in words_in(r) if e.get("p") in (*BOXES, "text") and moves(e) and re.search(r"\w", t)]
    if carried:
        yield "letters", ", ".join(f"“{t}”" for t in carried[:3]).replace("\n", " ") + " move" + "s" * (len(carried) == 1)
    # tail
    for e in els:
        if e["p"] == "speech":
            near = min((math.dist(e["tail"], (p["x"] + p.get("w", 0) / 2, p["y"])) for p in people), default=None) if e.get("tail") else None
            devices = any(x["p"] in ("phone", "laptop", "mobile", "tablet", "browser", "window", "server") for x in els)
            if not e.get("tail"):
                yield "tail", f"“{e.get('label', '')}” has no tail"
            elif near is None and not devices or near is not None and near > 60 and not devices:
                yield "tail", f"“{str(e.get('label', ''))[:30]}” points at nobody".replace("\n", " ")
    # person, device
    for e, t in words_in(r):
        kind = e.get("p") or e.get("shape", "box" if "id" in e else "text")
        if kind in (*BOXES, "box", "circle"):
            if PERSON.match(t.split("\n")[0]):
                yield "person", f"“{t}” is a {kind}".replace("\n", " ")
            if DEVICE.match(t.split("\n")[0]):
                yield "device", f"“{t}” is a {kind}".replace("\n", " ")
    dots = [e for e in els if e["p"] in ("dot", "ring") and e.get("r", 6) >= 5]
    for e, t in words_in(r):
        if e.get("p") == "text" and PERSON.match(t) and not people:
            close = [d for d in dots if abs(d["x"] - e["x"]) < 26 and abs(d["y"] - e["y"]) < 34]
            if close:
                yield "person", f"“{t}” is a dot"
    # boxes
    drawn = [e for e in els if e["p"] not in ("text", "arrow", "line", "group") and not e.get("side")] + nodes
    plain = [e for e in drawn if e.get("p", e.get("shape", "box")) in (*BOXES, "box", "circle", "none")]
    if len(plain) >= 2 and len(plain) == len(drawn) and all(e.get("label") for e in plain) and build.slug(category) not in SOFTWARE and r["kind"] in ("scene", "flow"):
        yield "boxes", "only boxes with words in them: draw the thing itself"
    # still
    if category == "Diagrams" and (any(e.get("dot") or e.get("anim") for e in els) or any(e.get("dots") for e in edges) or r.get("order")):
        yield "still", "a diagram is read standing still"
    # strips
    row = []
    for e in els:
        m = re.fullmatch(r"M([\d.]+) ([\d.]+) H([\d.]+) V([\d.]+) H([\d.]+) Z", str(e.get("d", "")))
        if e["p"] == "box" and not e.get("label") and e.get("stroke") in (None, "none"):
            x, y, x2, y2 = e["x"], e["y"], e["x"] + e["w"], e["y"] + e["h"]
        elif m and e.get("tone") == "none":
            x, y, x2, y2 = map(float, m.groups()[:4])
        else:
            continue
        row.append((y, y2, x, x2, str(e.get("fill"))))
    for _, same in itertools.groupby(sorted(row), key=lambda s: s[:2]):
        same = list(same)
        if len(same) >= 12 and len({s[4] for s in same}) > 6 and all(abs(a[3] - b[2]) < 1.5 for a, b in zip(same, same[1:])):
            yield "strips", f"{len(same)} strips side by side: use a gradient"
    # growth
    columns = {}
    for e, t in words_in(r):
        if re.fullmatch(r"(?:over )?\d+(?:,\d{3})*(?:\.\d+)?(?: (?:thousand|million|billion))?(?: →)?", t.strip()):
            big = float(re.sub(r"[^\d.]", "", t)) * {"thousand": 1e3, "million": 1e6, "billion": 1e9}.get((re.search("thousand|million|billion", t) or [""])[0], 1)
            columns.setdefault(e.get("tone") or e.get("fill"), []).append((e["y"], big))
    for some in columns.values():
        up = [n for _, n in sorted(some)]
        if len(up) >= 4 and up == sorted(set(up)) and up[-1] >= 50 * max(up[0], 1) and len({y for y, _ in some}) >= 4 and not any(e["p"] == "path" and not e.get("fill") for e in els):
            yield "growth", f"{', '.join(f'{n:g}' for n in up)}: draw a chart"
    if category != "Diagrams":  # real diagrams use boxes
        for what in iconless(els, nodes):
            yield "icon", what
    for what in crooked(r):
        yield "crooked", what
    for what in magnifiers(r):
        yield "magnifier", what


CONSTANT = re.compile(r"\b[A-Z]{2,}(?:_[A-Z]+)+\b")


def disagrees(word, recipe):
    """Numbers and names in the picture that do not fit each other, or the text of the card."""
    seen = []
    for _, o in parts(recipe):
        seen += [o[k] for k in ("label", "text", "title", "axis") if isinstance(o.get(k), str)]
        labels = {lb["i"]: str(lb["text"]) for lb in o.get("labels", []) if isinstance(lb, dict) and "i" in lb} if "values" in o else {}
        for i, t in labels.items():
            if i and re.match("total|score", t, re.I) and labels.get(i - 1, "").startswith("+") and o["values"][i] != o["values"][i - 1]:
                yield f"the steps add up to {o['values'][i - 1]}, and the {t.split()[0]} is {o['values'][i]}"
    yield from (f"“{t}” has no unit" for t in seen if re.search(r"\b(?:at|after|in) \d+\.\d+$", t))
    least = re.findall(r"at least (\d+) times", str(word.get("scenario", "")))
    yield from (f"the picture says {t}, and the example at least {least[0]} times" for t in seen if least and (m := re.fullmatch(r"[a-z] = (\d+)", t)) and m[1] != least[0])
    said = CONSTANT.findall(" ".join(str(word.get(k, "")) for k in ("def", "scenario", "long", "prompt", "alt")))
    yield from (f"the picture says {c}, and the text {said[0]}" for t in seen for c in CONSTANT.findall(t) if said and c not in said)


def answers(word):
    """The word itself, where the question side of the card can show it."""
    if word["art"].get("show_term"):
        return
    term = re.sub(r"\(.*?\)", "", word["term"]).strip()
    svg = art.render(word["id"], word["art"], word.get("alt", ""), word["term"])
    shown = [html.unescape(m) for m in re.findall(r'aria-label="([^"]*)"', svg)]  # the description that a screen reader reads out
    shown += [html.unescape(t) for c, t in re.findall(r'<text([^>]*)>([^<]*)</text>', svg) if not re.search(r'class="[^"]*\bans\b', c)]
    # stems, so that "debouncing", "stable sorted", and "orchestrator" for orchestration count too
    stem = [short if len(short := re.sub(r"(?:ations?|ators?|ions?|ors?|ing|ed|es|s|e|y|ies)$", "", x)) > 2 else x for x in re.findall(r"[a-z0-9]+", term.lower()) if x not in ("vs", "the", "a", "an", "of", "to", "and", "in", "on", "for")]
    text = " | ".join([*shown, build.hide_word(html.unescape(re.sub("<[^>]+>", "", word["scenario"])), word["term"])]).lower()
    if len("".join(stem)) > 2 and re.search(r"[\s/-]+".join(rf"\b{re.escape(s)}\w{{0,4}}" for s in stem), text):
        where = next((t for t in shown if stem[0] in t.lower()), "the scenario")
        yield "answer", f"“{term}” can be read on the question side: {where}"


def halves(word):
    """A part of the title that is as good as the answer, on the question side: one side of “X vs Y”, or a few words in a row from a long title."""
    if word["art"].get("show_term"):
        return
    svg = art.render(word["id"], word["art"], word.get("alt", ""), word["term"])
    shown = [" ".join(re.findall(r"[a-z0-9]+", html.unescape(t).lower())) for c, t in [*re.findall(r'<text([^>]*)>([^<]*)</text>', svg), *re.findall(r'(aria)-label="([^"]*)"', svg)] if not re.search(r'class="[^"]*\bans\b', c)]
    title = re.sub(r"\(.*?\)", "", word["term"]).lower()
    sides = [" ".join(re.findall(r"[a-z0-9]+", t)) for t in art.sides(title)]
    small = {"vs", "the", "a", "an", "of", "to", "and", "in", "on", "for", "with", "by", "or", "then"}
    words = re.findall(r"[a-z0-9]+", title)
    if not sides and len([x for x in words if x not in small]) > 2:
        runs = [words[i:j] for i in range(len(words)) for j in range(i + 2, len(words) + 1)]
        sides = [" ".join(r) for r in runs if r[0] not in small and r[-1] not in small]
    for t in dict.fromkeys(sides):
        if t and any(re.search(rf"\b{re.escape(t)}s?\b", x) for x in shown):
            yield "answer", f"“{t}” is part of the answer, and can be read on the question side"


KNOWN = {}  # {what it is: the keys that lib/art.py reads from it, in some picture}


def learn(cats):
    """Draws the whole deck once, and remembers which keys were read. Returns [word, category, picture, recipe]."""
    out = []
    for c in cats:
        for w in c["words"]:
            recipe = watched(w["art"])
            out.append((w, c["category"], art.render(w["id"], recipe, "", w["term"]), recipe))
            for name, o in parts(recipe):
                KNOWN.setdefault(name, set()).update(o.read)
    return out


def faults(word, category, svg, recipe):
    lost = [f"{name} has `{k}: {str(dict.__getitem__(o, k))[:30]}`" for name, o in parts(recipe) for k in o if k not in KNOWN[name]]
    if lost:
        yield "ignored", "; ".join(dict.fromkeys(lost))
    for m in re.finditer(r"@keyframes (\w+)\{((?:[^{}]*\{[^{}]*\})*)\}", svg):
        if re.search(r"scale[XY]?\((?:0?\.0\d*|0)[,)]", m[2]):
            yield "zero", "a shape grows from nothing"
            break
    yield from answers(word)
    yield from halves(word)
    yield from (("agree", what) for what in disagrees(word, recipe))
    if word["art"]["kind"] == "flow" and not any(e.get("dot_tone") for e in word["art"]["edges"]):
        name = {art.tone(c): c for c in ("red", "green", "amber", "accent")}
        line = None
        for m in re.finditer(r'<(line|path|circle)\b([^>]*)>', svg):
            color = (re.findall(r'\b(?:stroke|fill)="(#\w+)"', m[2]) or [None])[0 if m[1] != "circle" else -1]
            if m[1] == "line":
                line = color
            elif m[1] == "circle" and 'class="' in m[2] and "stroke" not in m[2] and name.get(line, "accent") != "accent" and color in name and color != line:
                yield "color", f"a {name[color]} dot on a {name[line]} line"
    for r in scenes(word["art"]):
        yield from scene_faults(r, word, category)


def main(only=()):
    path = os.path.join(ROOT, "check_recipe_ok.yaml")
    fine = {rule: set(some) for rule, some in (yaml.load(open(path, encoding="utf-8"), Loader) or {}).items()} if os.path.exists(path) else {}
    n, bad, used = 0, 0, set()
    for w, *rest in learn(build.load_words()):
        if only and w["id"] not in only:
            continue
        n += 1
        found = {}
        for rule, what in faults(w, *rest):
            found.setdefault(rule, []).append(what)
        for rule, what in found.items():
            if w["id"] in fine.get(rule, ()):
                used.add((rule, w["id"]))
                continue
            bad += 1
            print(f"{w['id']}, {rule}: " + "; ".join(list(dict.fromkeys(what))[:3]))
    stale = [] if only else sorted({(r, i) for r, some in fine.items() for i in some} - used)
    for rule, i in stale:
        print(f"check_recipe_ok.yaml: {rule}, {i} is no longer found, so take it out")
    print(f"{n} recipes, {bad} faults")
    return bool(bad or stale)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
