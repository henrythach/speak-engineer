"""What changed in every version of the deck: the facts from git, the words around them from changelog.yaml.

    python lib/changelog.py        # a line per version, to check that changelog.yaml is complete

Two versions are compared word by word, using the tags that a release puts on its commit. So nobody lists new words or redrawn
pictures by hand. The version in VERSION counts as the newest: until it is released, that is the working tree.
A picture counts as redrawn when its recipe (`art:`) changed. A serial comma that came or went is no change: v1.8.1 added them to
hundreds of cards. In a version with `timing: true`, a picture whose recipe only got another speed or movement is no change either:
before and after look the same side by side. A change to lib/art.py can move a label by a few pixels in hundreds
of pictures; when readers should know, say it in the summary.
Used by site/make_site.py (the "What's new" page) and release_notes.py (the GitHub release).
"""
import concurrent.futures, datetime, glob, hashlib, importlib.util, io, json, os, re, subprocess, sys, tarfile, tempfile

import yaml

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO = os.environ.get("SPEAK_ENGINEER_REPO", ROOT)  # where the git history is, for a copy of these files outside it (site/check_app.py)
TEXT = {"def": "Meaning", "scenario": "Example", "long": "The long way", "prompt": "Say it like"}
KEYS = {"version": {"version", "title", "summary", "show", "todo", "corrections", "thanks", "timing"}, "site": {"site", "title", "changes"}}
MOTION = {"anim", "L", "pace", "rest", "dur", "frames", "quick", "real_speed", "seamless", "dots", "dot", "order", "step", "steps"}  # recipe keys that say how a picture moves
Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)


def git(*args, **how):
    return subprocess.run(["git", "-C", REPO, *args], check=True, stdout=subprocess.PIPE, **how).stdout


def changed_since(tag, *paths):
    """The files under these paths that are not the same as in that version. It reads the files themselves, so it also works in a copy without git."""
    then = {line.split("\t")[1]: line.split()[2] for line in git("ls-tree", "-r", tag, "--", *paths, text=True).splitlines()}
    now = {os.path.relpath(f, ROOT) for p in paths for f in ([os.path.join(ROOT, p)] if os.path.isfile(os.path.join(ROOT, p)) else glob.glob(os.path.join(ROOT, p, "**"), recursive=True)) if os.path.isfile(f)}

    def blob(f):
        data = open(os.path.join(ROOT, f), "rb").read()
        return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()
    return sorted((set(then) ^ now) | {f for f in set(then) & now if blob(f) != then[f]})


def entries():
    """changelog.yaml, checked: newest first, and nothing misspelled or left out."""
    out = yaml.load(open(os.path.join(ROOT, "changelog.yaml")), Loader)
    for e in out:
        kind = "version" if "version" in e else "site"
        name = f"changelog.yaml, {e.get('version') or e.get('site')}"
        need = {"title", "summary"} if kind == "version" else KEYS["site"]
        assert not set(e) - KEYS[kind], f"{name}: unknown {sorted(set(e) - KEYS[kind])}"
        assert not need - set(e), f"{name}: write {sorted(need - set(e))}"
        assert isinstance(e[kind], str if kind == "version" else datetime.date), f'{name}: write version: "1.7" with quotes, and site: 2026-12-24 without'
    now, listed = open(os.path.join(ROOT, "VERSION")).read().strip(), [e["version"] for e in out if "version" in e]
    assert listed[0] == now, f"changelog.yaml starts with version {listed[0]}, but VERSION says {now}. Every version needs an entry: a title and a sentence or two."
    assert listed == sorted(set(listed), key=lambda v: [int(n) for n in v.split(".")], reverse=True), "changelog.yaml: versions must be newest first, each once"
    return out


PARSED = {}  # most files are the same in many versions, so each is read only once


def parse(text):
    return yaml.load(text, Loader)


def word_files(folder):
    out = []
    for path in sorted(glob.glob(os.path.join(folder, "words", "*.yaml"))):
        with open(path, "rb") as f:
            out.append(f.read())
    return out


def parse_all(folders):
    """Reads the words of several versions at once, on every processor core."""
    texts = list({t for folder in folders for t in word_files(folder)} - set(PARSED))
    with concurrent.futures.ProcessPoolExecutor() as pool:
        PARSED.update(zip(texts, pool.map(parse, texts, chunksize=4)))


def words_in(folder):
    out = {}
    for text in word_files(folder):
        d = PARSED[text]
        out |= {w["id"]: (d["category"], w) for w in d["words"]}
    return out


def drawing(folder, name):
    """The lib/art.py of one version, so that old pictures are drawn as they were. Up to 1.15 that is all of it, and since then it asks the program in src/."""
    spec = importlib.util.spec_from_file_location(f"art_{re.sub(r'[^0-9]', '_', name)}", os.path.join(folder, "lib", "art.py"))
    module = importlib.util.module_from_spec(spec)
    sys.path.insert(0, os.path.join(folder, "lib"))  # it may need world.py of that version
    try:
        spec.loader.exec_module(module)
    finally:
        sys.path.pop(0)
    return module


class Version:
    """The deck as it was in one version."""

    def __init__(self, name, tmp, tags):
        self.name, tag = name, f"v{name}"
        if tag in tags:
            self.folder = os.path.join(tmp, name)
            with tarfile.open(fileobj=io.BytesIO(git("archive", tag, "words", "lib"))) as tar:
                tar.extractall(self.folder, filter="data")
            self.date = datetime.date.fromisoformat(git("log", "-1", "--format=%cd", "--date=format-local:%Y-%m-%d", tag, env={**os.environ, "TZ": "UTC"}, text=True).strip())
        else:
            assert name == open(os.path.join(ROOT, "VERSION")).read().strip(), f"there is no git tag {tag}. Fetch them with: git fetch --tags --unshallow"
            self.folder, self.date = ROOT, datetime.datetime.now(datetime.timezone.utc).date()
        self.art = drawing(self.folder, name)

    def svg(self, i):
        w = self.words[i][1]
        return self.art.render(f"{i}@{self.name}", w["art"], w.get("alt", w["term"]))  # a name of its own: before and after are on one page


def topics(ids, words):
    """[[topic, [ids]], ...], both A to Z."""
    out = {}
    for i in sorted(ids, key=lambda i: words[i][1]["term"].casefold()):
        out.setdefault(words[i][0], []).append(i)
    return sorted(out.items(), key=lambda t: t[0].lower())


def differ(a, b):
    """Whether two texts or recipes differ in more than the comma before the last "and" or "or" of a list."""
    return a != b and len({re.sub(r",(?= (?:and|or) )", "", json.dumps(x)) for x in (a, b)}) > 1


def still(recipe):
    """A recipe without its movement."""
    if isinstance(recipe, dict):
        return {k: still(v) for k, v in recipe.items() if k not in MOTION}
    return [still(v) for v in recipe] if isinstance(recipe, list) else recipe


def same_picture(art, a, b):
    """Whether two recipes give the very same picture, so that only the way it was written down changed."""
    try:
        return art.render("x", a) == art.render("x", b)
    except Exception:  # the old recipe asks for something that art.py no longer draws
        return False


def compare(old, new, timing=False):
    """The facts between two versions. `timing`: leave out pictures that only move differently."""
    look = still if timing else lambda recipe: recipe
    a, b = old.words, new.words
    both = [i for i in b if i in a]
    known = {topic for topic, _ in a.values()}
    added = topics([i for i in b if i not in a], b)
    return {
        "new_topics": [t for t in added if t[0] not in known], "added": [t for t in added if t[0] in known],
        "redrawn": topics([i for i in both if differ(look(a[i][1]["art"]), look(b[i][1]["art"])) and not same_picture(new.art, a[i][1]["art"], b[i][1]["art"])], b),
        "text": [(i, name, a[i][1][k], b[i][1][k]) for i in both for k, name in TEXT.items() if differ(a[i][1][k], b[i][1][k])],
        "renamed": [(i, a[i][1]["term"], b[i][1]["term"]) for i in both if differ(a[i][1]["term"], b[i][1]["term"])],
        "moved": [(i, a[i][0], b[i][0]) for i in both if a[i][0] != b[i][0]],
        "retired": [(i, a[i][1]["term"]) for i in a if i not in b],
    }


# Words that the owner took out of the deck: the id, and the id of the word that took its place (or None). Its old address on the site leads there.
RETIRED = {"make-the-change-easy": "preparatory-refactoring"}

NOTHING = {k: [] for k in ("new_topics", "added", "redrawn", "text", "renamed", "moved", "retired")}


def ids(groups):
    return [i for _, some in groups for i in some]


def load(only=None):
    """changelog.yaml with the facts filled in, newest first. `only` is one version, to save time.

    A version gets: v (its Version), old (the one before, or None), date, what compare() found, and `new`, the ids of all its new words."""
    out, tags = entries(), set(git("tag", text=True).split())
    names = [e["version"] for e in out if "version" in e]
    assert only is None or only in names, f"changelog.yaml has no version {only}"
    need = names if only is None else names[names.index(only):][:2]
    with tempfile.TemporaryDirectory() as tmp:
        made = {n: Version(n, tmp, tags) for n in need}
        parse_all([v.folder for v in made.values()])
        for v in made.values():
            v.words = words_in(v.folder)
    result = []
    for e in out:
        if "site" in e:
            result += [] if only else [e | {"date": e["site"]}]
            continue
        if e["version"] not in need or only and e["version"] != only:
            continue
        k = names.index(e["version"])
        v, old = made[e["version"]], made.get(names[k + 1]) if k + 1 < len(names) else None
        e = {"show": {}, "corrections": {}} | e | {"v": v, "old": old, "date": v.date} | (compare(old, v, e.get("timing", False)) if old else NOTHING)
        if old and "timing" not in e and e["version"] not in ("1.2", "1.6", "1.7"):  # in those, parts that used to disappear stay on screen
            slower = [i for i in ids(e["redrawn"]) if not differ(*(still(x.words[i][1]["art"]) for x in (old, v)))]
            assert len(slower) < 20, f"changelog.yaml, {v.name}: {len(slower)} pictures only move differently, such as {slower[0]}. Add timing: true, or readers look for a difference that is not there"
        e["new"] = ids(e["new_topics"] + e["added"])
        for i in e["show"]:
            assert i in ids(e["redrawn"]), f"changelog.yaml, {v.name}: show names {i}, whose picture did not change in this version"
        for i in e["corrections"]:
            assert i in v.words, f"changelog.yaml, {v.name}: corrections names {i}, which is not in the deck"
        result.append(e)
    return result


def day(date):
    return f"{date:%B} {date.day}, {date.year}"


if __name__ == "__main__":
    for e in load():
        print(day(e["date"]), *([f"v{e['version']}:", e["title"]] + [f"{len(ids(v) if k in ('new_topics', 'added', 'redrawn') else v)} {k}" for k, v in e.items() if k in NOTHING and v] if "v" in e else ["website:", e["title"]]), sep="  ")
