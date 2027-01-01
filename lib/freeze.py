"""Writes what changed in every released version to history/, so that a build does not have to work it out again from the git tags.

    python lib/freeze.py

A released version never changes, but its pictures can only be drawn by the lib/art.py of that time. So they are drawn once, here, and kept:
one file per version, and in latest.json.gz every word of the newest one, because the next version is compared with it. The Rust build (src/) reads them.
"""
import gzip, json, os

import changelog

OUT = os.path.join(changelog.ROOT, "history")


def write(name, data):
    with open(os.path.join(OUT, name), "wb") as f, gzip.GzipFile("", "wb", 9, f, mtime=0) as z:  # no name and time inside: the same facts give the same file
        z.write(json.dumps(data, ensure_ascii=False, separators=(",", ":"), default=str).encode())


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
            write("latest.json.gz", {"version": v.name, "words": {i: {"topic": topic, "svg": v.svg(i), "word": w} for i, (topic, w) in v.words.items()}})
    print(f"{OUT}: {len(os.listdir(OUT))} files")


if __name__ == "__main__":
    main()
