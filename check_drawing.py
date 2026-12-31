"""Finds pictures that draw a thing as a box when the deck has a drawing for it.

    python check_drawing.py             # every word, a few seconds
    python check_drawing.py consensus   # only these words

1. What a person says is in a speech bubble (`speech`), not in a box, a chip, or a loose quote, also when nobody is drawn.
2. A machine is drawn as a machine (`server`), not as a box with "prod" or "replica" in it.
3. When boxes send different things to one place, such as votes for A and B, the traveling dots say which (`carry`).
4. A signature is handwriting (`signature`), not a wave.
It reads the recipes in words/*.yaml. Where a plain box or quote is right, the word is in a list below, with the reason.
Whether a chart, a still picture, or a step-by-step story would teach more is not something a script can see: read the rules in CLAUDE.md.
"""
import glob
import re
import sys

import yaml

# quoted words that nobody in the picture says out loud
NOT_SAID = set("""
    captions alt-text idor structured-logging oltp-vs-olap linter pull-quote re-identification worked-example few-shot-prompting zero-shot-prompting temperature model-drift
    random-seed stemming cattle-not-pets hash-map hash-collision truthy-and-falsy robustness-principle
    preempting-objections dot-voting brainwriting round-robin go-and-see spike route-guard pair-programming crux
    bystander-effect intent-vs-impact interview-debrief feedback-sandwich catastrophizing rumination
    loaded-question gish-gallop xy-problem
""".split())
# line 1: text on a screen or in data; line 2: values in code; line 3: written on a page or a board, a result, or a question that a step asks;
# line 4: thoughts, what several people share, and what is not said; line 5: words that belong to a bubble next to them, or that stay unsaid
# the Diagrams topic: real diagrams use boxes
NOT_A_MACHINE = set("sequence-diagram diagrams-as-code".split())
NOT_VOTES = set("graph".split())  # the letters are the names of the boxes, not what they send

BOXES = ("box", "chip", "button", "field", "pill", "circle")
QUOTED = re.compile(r"""^\s*["“][^"“”]*[A-Za-z]{2}|[.,!?…]["”]\s*$""")
# "sorry, I'm on it" or "it crashed!", without quotation marks
SPOKEN = re.compile(r"\b(I|I'm|I'll|I've|we|We|let's|Let's|you|You|sorry|Sorry|please|Please)\b.*\s|[a-z][!?]$|[a-z]\?\s")
MACHINE = re.compile(r"^((old|new|the|same|your|our) )*(server|node|host|machine|prod|production|staging|replica|leader|follower|primary|secondary)( ?[A-Z0-9]\b| \(\w+\))?(\n.*)?$", re.I)


def flat(els):
    for e in els or []:
        yield e
        yield from flat(e.get("els"))


SIGNED = re.compile(r"(?i)\bsigned\b|\bsignature\b")
HANDWRITTEN = {"responsibility-vs-accountability"}  # a real name in handwriting: Mo


def scenes(recipe):
    if recipe.get("panels") and recipe["kind"] == "split":
        for p in recipe["panels"]:
            yield from scenes(p)
    else:
        yield recipe


def faults(word):
    for r in scenes(word["art"]):
        nodes = r.get("nodes") or []
        parts = [(e["p"], str(e.get("label", "")), e) for e in flat(r.get("els"))] + [(n.get("shape", "box"), str(n.get("label", "")), n) for n in nodes]
        parts += [("text", str(n["text"]), n) for n in r.get("notes") or []]
        people = any(kind == "person" for kind, *_ in parts)
        for kind, label, e in parts:
            short = label.replace("\n", " ")
            if kind == "speech" and QUOTED.search(label):
                yield "said", f"“{short}” is in a bubble, so it needs no quotation marks"
            elif kind in (*BOXES, "text", "person") and QUOTED.search(label):
                yield "said", f"“{short}” is a quote: use a speech bubble"
            elif people and kind in BOXES and SPOKEN.search(label):
                yield "said", f"“{short}” sounds like something a person says: use a speech bubble"
            if kind in BOXES and MACHINE.match(label):
                yield "machine", f"“{short}” is a box: draw a server"
        if any(SIGNED.search(label) for _, label, _ in parts):
            for kind, _, e in parts:
                d = str(e.get("d", ""))
                if kind == "path" and not e.get("fill") and not e.get("head") and len(re.findall("[QCSqcs]", d)) > 2:
                    yield "scribble", "the signature is a wave drawn by hand: use `p: signature`, which looks like handwriting"
        name = {n["id"]: str(n.get("label", "")) for n in nodes}
        for to in name:
            into = [e for e in r.get("edges") or [] if e["to"] == to and e.get("dots") and not e.get("carry")]
            sent = {name[e["from"]] for e in into}
            if len(into) > 1 and len(sent) > 1 and all(0 < len(s) <= 2 for s in sent):
                yield "votes", f"{', '.join(sorted(sent))} all send the same dot: give each arrow a `carry`"


if __name__ == "__main__":
    words = [w for f in sorted(glob.glob("words/*.yaml")) for w in yaml.load(open(f, encoding="utf-8"), getattr(yaml, "CSafeLoader", yaml.SafeLoader))["words"]]
    if sys.argv[1:]:
        words = [w for w in words if w["id"] in sys.argv[1:]]
    allowed = {"said": NOT_SAID, "machine": NOT_A_MACHINE, "votes": NOT_VOTES, "scribble": HANDWRITTEN}
    bad = 0
    for w in words:
        found = [text for rule, text in faults(w) if w["id"] not in allowed[rule]]
        if found:
            bad += 1
            print(f"{w['id']}: " + "; ".join(dict.fromkeys(found)))
    print(f"{len(words)} pictures, {bad} draw a thing as a box or a quote")
    sys.exit(bool(bad))
