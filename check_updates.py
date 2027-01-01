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
import hashlib
import os
import re
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "lib"))
import changelog  # noqa: E402
import freeze  # noqa: E402
import speak  # noqa: E402

# What people have in their Anki. These lines never change: the point is that src/deck.rs can't drift away from them.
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


def guid(i):
    """The hidden id of a word, as genanki made it from the first version on: the start of a SHA-256, written with 91 signs."""
    signs = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&()*+,-./:;<=>?@[]^_`{|}~"
    n, out = int.from_bytes(hashlib.sha256(f"{GUID_NS}__{i}".encode()).digest()[:8], "big"), ""
    while n:
        n, k = divmod(n, len(signs))
        out = signs[k] + out
    return out


def note_type(models, decks, notes):
    if set(models) != {str(MODEL_ID)} or {m for *_, m in notes} != {MODEL_ID} or str(DECK_ID) not in decks:
        yield "MODEL_ID or DECK_ID changed: every learner would get a second copy of the deck"
        return
    model = models[str(MODEL_ID)]
    if [f["name"] for f in model["flds"]] != FIELDS:
        yield f"the fields changed: Anki then refuses the update. They have to be {FIELDS}"
    if [t["name"] for t in model["tmpls"]] != TEMPLATES:
        yield f"the card templates changed: they have to be {TEMPLATES}"


def faults():
    models, decks, notes = freeze.deck()
    yield from note_type(models, decks, notes)
    before, tags = released()
    if not tags:
        yield "there are no version tags to compare with: git fetch --tags --unshallow"
    now, terms = set(), {}
    for i, hidden, fields, _ in notes:
        now.add(i)
        if hidden != guid(i):
            yield f"{i}: its GUID is not made from its id"
        for name, value in zip(FIELDS, fields):
            if name in EMPTY and value:
                yield f"{i}: {name} has to stay empty"
        term = fields[1]
        if terms.setdefault(term.casefold(), i) != i:
            yield f"{i} and {terms[term.casefold()]} have the same name, {term}"
    for i in sorted(set(before) - now - set(changelog.RETIRED)):
        yield f"{i}: people have had this word since {before[i]}, and now it is gone. Its id never changes, also when its title does"
    for i, instead in changelog.RETIRED.items():
        if i in now or instead not in now | {None}:
            yield f"{i} is in RETIRED: " + ("take it out of words/, or out of that list" if i in now else f"{instead}, which should take its place, does not exist")
    version = open(os.path.join(speak.ROOT, "VERSION")).read().strip()
    if f"v{version}" in tags:
        changed = changelog.changed_since(f"v{version}", "words", "templates", "media")
        if changed:
            yield f"version {version} is already released, and these files changed since: {', '.join(changed[:4])}. Raise VERSION and add its entry to changelog.yaml"
        frozen = freeze.newest()
        if frozen["version"] != version:
            yield f"history/ does not have version {version} yet: python lib/freeze.py, and commit the new files"
        elif not changed and frozen["deck"] != freeze.print_of(notes):
            yield f"version {version} is already released, and the program in src/ makes its cards in another way now. Raise VERSION and add its entry to changelog.yaml"


if __name__ == "__main__":
    bad = list(dict.fromkeys(faults()))
    print(*bad, sep="\n", end="\n" * bool(bad))
    print("An update would go wrong." if bad else "The deck can be imported over every released version.")
    sys.exit(bool(bad))
