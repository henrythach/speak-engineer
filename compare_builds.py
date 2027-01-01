"""Proves that the Rust build (src/) and the Python build make the same website and the same Anki deck.

    cargo build --release && python compare_builds.py

The website has to be the same in every byte of every file. In the deck only the moment it was made may differ:
the same notes with the same hidden ids, the same cards, pictures, fonts, templates, and settings.
It also prints how long both took.
"""
import concurrent.futures, filecmp, json, os, re, sqlite3, subprocess, sys, tempfile, time, zipfile

ROOT = os.path.dirname(os.path.abspath(__file__))
SPEAK = os.path.join(ROOT, "target", "release", "speak")
VERSION = open(os.path.join(ROOT, "VERSION")).read().strip()


def run(*command):
    start = time.perf_counter()
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    assert not done.returncode, f"{' '.join(command)} failed:\n{done.stdout}{done.stderr}"
    return time.perf_counter() - start


def files(folder):
    return {os.path.relpath(os.path.join(at, f), folder) for at, _, some in os.walk(folder) for f in some}


def site_faults(a, b):
    one, two = files(a), files(b)
    return [f"only in the Python site: {f}" for f in sorted(one - two)] + [f"only in the Rust site: {f}" for f in sorted(two - one)] \
        + [f"not the same: {f}" for f in sorted(one & two) if not filecmp.cmp(os.path.join(a, f), os.path.join(b, f), shallow=False)], len(one)


def deck(path, tmp):
    """Everything in an .apkg, without the time it was made."""
    with zipfile.ZipFile(path) as z:
        assert z.testzip() is None, f"{path} is damaged"
        db = os.path.join(tmp, os.path.basename(path) + ".db")
        with open(db, "wb") as f:
            f.write(z.read("collection.anki2"))
        media = {name: z.read(number) for number, name in json.loads(z.read("media")).items()}
    c = sqlite3.connect(db)
    assert c.execute("PRAGMA integrity_check").fetchone() == ("ok",), f"{path} holds a damaged database"
    first = c.execute("SELECT min(id) FROM notes").fetchone()[0]
    row = [json.loads(v) if isinstance(v, str) else v for v in c.execute("SELECT * FROM col").fetchone()]
    for part in row:
        for v in part.values() if isinstance(part, dict) else ():
            if isinstance(v, dict) and "tmpls" in v:
                v["mod"] = 0  # when the deck was made
    return {
        "notes": c.execute(f"SELECT id - {first}, guid, mid, usn, tags, flds, sfld, csum, flags, data FROM notes ORDER BY id").fetchall(),
        "cards": c.execute(f"SELECT id - {first}, nid - {first}, did, ord, usn, type, queue, due, ivl, factor, reps, lapses, left, odue, odid, flags, data FROM cards ORDER BY id").fetchall(),
        "settings": row, "media": media,
        "tables": sorted(re.sub(r"\s+", " ", sql) for sql, in c.execute("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL")),
    }


def main():
    assert len(sys.argv) == 1, "this script takes no settings"
    with tempfile.TemporaryDirectory() as tmp:
        at = lambda name: os.path.join(tmp, name)
        with concurrent.futures.ThreadPoolExecutor() as pool:  # the Python builds are slow, and have nothing to do with each other
            site = pool.submit(run, sys.executable, "site/make_site.py", "--out", at("python"))
            cards = pool.submit(run, sys.executable, "-c", "import sys, build; build.main(sys.argv[1])", VERSION)
            old = site.result(), cards.result()
        new = run(SPEAK, "site", "--out", at("rust")), run(SPEAK, "deck", VERSION, "--out", at("rust.apkg"))
        faults, n = site_faults(at("python"), at("rust"))
        a, b = deck(os.path.join(ROOT, "dist", f"speak-engineer-v{VERSION}.apkg"), tmp), deck(at("rust.apkg"), tmp)
        faults += [f"the deck has other {k}" for k in a if a[k] != b[k]]
        faults += [f"the card of {x[6]} is not the same" for x, y in zip(a["notes"], b["notes"]) if x != y][:20]
    for name, was, now in zip(("website", "deck"), old, new):
        print(f"{name}: Python {was:.1f} s, Rust {now:.2f} s, {was / now:.0f} times as fast")
    if faults:
        sys.exit("\n".join(faults[:60]))
    print(f"The same: {n} files of the website, and {len(a['notes'])} notes with {len(a['cards'])} cards in the deck.")


if __name__ == "__main__":
    main()
