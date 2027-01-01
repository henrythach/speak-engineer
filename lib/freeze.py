"""Writes what changed in every released version to history/, so that a build does not have to work it out again from the git tags.

    python lib/freeze.py

A released version never changes, but its pictures can only be drawn by the lib/art.py of that time. So they are drawn once, here, and kept:
one file per version, and in latest.json.gz every word of the newest one, because the next version is compared with it. The Rust build (src/) reads them.
"""
import gzip, hashlib, json, os, sqlite3, tempfile, zipfile

import changelog
import speak

OUT = os.path.join(changelog.ROOT, "history")
VERSION = open(os.path.join(changelog.ROOT, "VERSION")).read().strip()


def write(name, data):
    with open(os.path.join(OUT, name), "wb") as f, gzip.GzipFile("", "wb", 9, f, mtime=0) as z:  # no name and time inside: the same facts give the same file
        z.write(json.dumps(data, ensure_ascii=False, separators=(",", ":"), default=str).encode())


def deck():
    """The deck as people get it: its note types, its decks, and (id, GUID, fields, note type) of every note."""
    with tempfile.TemporaryDirectory() as tmp:
        speak.build("deck", "0", "--out", os.path.join(tmp, "deck.apkg"))
        with zipfile.ZipFile(os.path.join(tmp, "deck.apkg")) as z:
            z.extract("collection.anki2", tmp)
        db = sqlite3.connect(os.path.join(tmp, "collection.anki2"))
        models, decks = (json.loads(x) for x in db.execute("select models, decks from col").fetchone())
        notes = [(f.split("\x1f")[0], g, f.split("\x1f"), m) for g, f, m in db.execute("select guid, flds, mid from notes order by id")]
        db.close()
    return models, decks, notes


def print_of(notes):
    """A fingerprint of every card, so that check_updates.py sees a change that no file in words/ has."""
    return hashlib.sha256(json.dumps([n[:3] for n in notes], ensure_ascii=False).encode()).hexdigest()


def newest():
    with gzip.open(os.path.join(OUT, "latest.json.gz"), "rt", encoding="utf-8") as f:
        return json.load(f)


def main():
    os.makedirs(OUT, exist_ok=True)
    tags, newest = set(changelog.git("tag", text=True).split()), None
    for e in changelog.load():
        if "site" in e or f"v{e['v'].name}" not in tags:
            continue
        v, old = e["v"], e["old"]
        pictures = e["new"] + changelog.ids(e["redrawn"])
        named = {*pictures, *e["corrections"], *(x[0] for k in ("text", "renamed", "moved") for x in e[k]), *(changelog.RETIRED.get(i) for i, _ in e["retired"])}
        write(f"v{v.name}.json.gz", {
            "date": str(v.date), **{k: e[k] for k in changelog.NOTHING},
            "words": {i: {"term": w["term"], "def": w["def"], "topic": topic} for i, (topic, w) in v.words.items() if i in named},
            "now": {i: v.svg(i) for i in pictures}, "before": {i: old.svg(i) for i in pictures if i in old.words}})
        if newest is None:
            newest = v
            write("latest.json.gz", {"version": v.name, "deck": print_of(deck()[2]) if v.name == VERSION else newest()["deck"], "words": {i: {"topic": topic, "svg": v.svg(i), "word": w} for i, (topic, w) in v.words.items()}})
    print(f"{OUT}: {len(os.listdir(OUT))} files")


if __name__ == "__main__":
    main()
