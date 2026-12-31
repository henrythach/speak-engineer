"""Makes sure that a new version can be imported over every version that people already have.

    python check_updates.py     # needs the version tags: git fetch --tags --unshallow

Anki finds a note by its hidden id (GUID) and refuses an update when the note type changed. So this compares the deck of today, note by note, with
every released version, and fails when:
  - a released word is gone or got another id (list it in RETIRED in lib/changelog.py only when the owner retired it)
  - a retired word is still there, or the word that took its place is not
  - the note type changed: its number, its 16 fields and their order, or the names of its card templates
  - a retired field is filled again, or MyNotes, which belongs to the learner
  - two words have the same name, so nobody can answer the card
  - what is in the deck changed, and VERSION did not
"""
import os
import re
import sys

import genanki

import build
import changelog

# What people have in their Anki. These lines never change: the point is that build.py can't drift away from them.
MODEL_ID, DECK_ID, GUID_NS = 1734567101, 1734567102, "speak-engineer"
FIELDS = ["ID", "Term", "Category", "Level", "Definition", "Scenario", "LongWay", "Prompt", "Contrast", "Related", "Illustration", "IllustrationBack", "Source", "Spare1", "Spare2", "MyNotes"]
TEMPLATES = ["1 Name it", "2 Explain it", "3 Tell them apart"]
EMPTY = ("Level", "Contrast", "MyNotes")


def released():
    """{id: the first version that had it} over all released versions."""
    out, tags = {}, [t for t in changelog.git("tag", text=True).split() if re.fullmatch(r"v[\d.]+", t)]
    for tag in sorted(tags, key=lambda t: [int(n) for n in t[1:].split(".")]):
        lines = changelog.git("grep", "-hE", r"^ *(- )?id: ", tag, "--", "words", text=True)
        for i in re.findall(r"^- id: *([\w-]+)", lines, re.M):
            out.setdefault(i, tag)
    return out, tags


def note_type(model):
    if (model.model_id, build.DECK_ID, build.GUID_NS) != (MODEL_ID, DECK_ID, GUID_NS):
        yield "MODEL_ID, DECK_ID, or GUID_NS changed: every learner would get a second copy of the deck"
    if [f["name"] for f in model.fields] != FIELDS:
        yield f"the fields changed: Anki then refuses the update. They have to be {FIELDS}"
    if [t["name"] for t in model.templates] != TEMPLATES:
        yield f"the card templates changed: they have to be {TEMPLATES}"


def faults():
    model, cats = build.model(), build.load_words()
    yield from note_type(model)
    before, tags = released()
    if not tags:
        yield "there are no version tags to compare with: git fetch --tags --unshallow"
    now, terms = set(), {}
    for w, note in build.notes(cats, model):
        now.add(w["id"])
        if note.guid != genanki.guid_for(GUID_NS, w["id"]):
            yield f"{w['id']}: its GUID is not made from its id"
        for name, value in zip(FIELDS, note.fields):
            if name in EMPTY and value:
                yield f"{w['id']}: {name} has to stay empty"
        if terms.setdefault(w["term"].casefold(), w["id"]) != w["id"]:
            yield f"{w['id']} and {terms[w['term'].casefold()]} have the same name, {w['term']}"
    for i in sorted(set(before) - now - set(changelog.RETIRED)):
        yield f"{i}: people have had this word since {before[i]}, and now it is gone. Its id never changes, also when its title does"
    for i, instead in changelog.RETIRED.items():
        if i in now or instead not in now | {None}:
            yield f"{i} is in RETIRED: " + ("take it out of words/, or out of that list" if i in now else f"{instead}, which should take its place, does not exist")
    version = open(os.path.join(build.ROOT, "VERSION")).read().strip()
    if f"v{version}" in tags:
        changed = changelog.changed_since(f"v{version}", "words", "templates", "media", "lib/art.py", "lib/sections.py", "lib/story.py")
        if changed:
            yield f"version {version} is already released, and these files changed since: {', '.join(changed[:4])}. Raise VERSION and add its entry to changelog.yaml"


if __name__ == "__main__":
    bad = list(dict.fromkeys(faults()))
    print(*bad, sep="\n", end="\n" * bool(bad))
    print("An update would go wrong." if bad else "The deck can be imported over every released version.")
    sys.exit(bool(bad))
