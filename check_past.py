"""Replays the mistakes of the past: would the checks of today have caught them?

    python check_past.py                        # every mistake in past_mistakes.yaml, about four minutes
    python check_past.py --only drift-apart     # some of them
    python check_past.py --checks e71e836       # the same mistakes, with the checks as they were in that commit

Each mistake in past_mistakes.yaml is one kind of thing that went wrong, with the version that still had it. This takes the words and the code of that
version (`before`), or puts the mistake back into the files of today (`put_back`), runs the check, and looks for the rule and the words it should name.
A mistake that no script can see says why (`judgment`). It counts as missed, also when check_review.py makes sure that somebody looks for it (`review`).
So this proves two things: that a check really fails on the mistake it was made for, and that nobody weakens it later.
Fails when a mistake that should be caught is not, or when less than LEAST of all mistakes are caught.
"""
import argparse
import concurrent.futures
import glob
import io
import os
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading

import yaml

ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ROOT, "lib"))
from speak import program  # noqa: E402

LEAST = .8
COMPILE = threading.Lock()
PROGRAM = program()
JOBS = max(2, (os.cpu_count() or 2) // 2)  # most checks use several processor cores themselves
# Up to version 1.15, lib/art.py drew the pictures. This is that one as it was, with what the checks need and it did not have taken from the one of today
SHIM = '''import inspect
import art_now, art_then
globals().update({k: v for k, v in vars(art_now).items() if not k.startswith("__")})
globals().update({k: v for k, v in vars(art_then).items() if not k.startswith("__")})
def fewer(f):
    n = len(inspect.signature(f).parameters)
    return lambda *a, **k: f(*a[:n], **{x: v for x, v in k.items() if x in inspect.signature(f).parameters})
render = fewer(art_then.render)
if hasattr(art_then, "hide_pattern"):
    hide_pattern = fewer(art_then.hide_pattern)
    def hide_word(s, term):
        pattern = hide_pattern(term)
        return art_then.blank(s, pattern) if pattern else s
class Watched(dict):
    """A part of a recipe that remembers which of its keys were asked for, as src/art.rs does now."""
    def __init__(self, d):
        super().__init__({k: watched(v) for k, v in d.items() if k != PART})
        self.part, self.read = d[PART], set()
        ALL.append(self)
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
    def __or__(self, other):
        self.read |= set(self)
        return super().__or__(other)
ALL = []
def watched(o):
    return Watched(o) if isinstance(o, dict) else [watched(x) for x in o] if isinstance(o, list) else o
def draw(key, recipe, label="", term=None):
    ALL.clear()
    svg = render(key, watched(recipe), label, term)
    return svg, [[w.part, k] for w in ALL for k in w.read]
'''


def as_list(x):
    return x if isinstance(x, list) else [x]


def git(*args):
    return subprocess.run(["git", "-C", ROOT, *args], check=True, capture_output=True).stdout


def unpack(ref, folder, *paths):
    if subprocess.run(["git", "-C", ROOT, "cat-file", "-e", ref + "^{commit}"], capture_output=True).returncode:
        git("fetch", "--no-tags", "origin", ref)  # a commit of a pull request that was squashed: GitHub keeps it
    with tarfile.open(fileobj=io.BytesIO(git("archive", ref, *paths))) as tar:
        tar.extractall(folder, filter="data")


def guards(folder):
    """The files that make up the checks, in this folder. All of lib/ but art.py, which is what they check."""
    return [os.path.relpath(f, folder) for p in ("check_*.py", "check_*_ok.yaml", "names.yaml", "notes/*.md", "lib/us_first_names.txt", "release_notes.py", "lib/*.py", "site/check.py", "site/check_app.py") for f in glob.glob(os.path.join(folder, p)) if not f.endswith(("lib/art.py", "lib/art_now.py", "lib/art_then.py"))]


def scene_of(m, folder, checks):
    """A copy of the project with the mistake in it and the checks of `checks` (a folder) over it."""
    if "before" in m:
        unpack(m["before"], folder)
        then, now = os.path.join(folder, "lib", "art.py"), os.path.join(checks, "lib", "art.py")
        shutil.move(then, os.path.join(folder, "lib", "art_then.py"))
        shutil.copy(now, os.path.join(folder, "lib", "art_now.py"))
        with open(then, "w", encoding="utf-8") as f:
            f.write(SHIM)
        for f in guards(checks):
            if not (f == "site/check.py" or f == "release_notes.py"):
                os.makedirs(os.path.dirname(os.path.join(folder, f)), exist_ok=True)
                shutil.copy(os.path.join(checks, f), os.path.join(folder, f))
    else:
        shutil.copytree(ROOT, folder, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".git", "target", "dist", "_site", "_check", "_previews", "__pycache__"))
        if checks != ROOT:
            for f in guards(folder):
                os.remove(os.path.join(folder, f))
            for f in guards(checks):
                shutil.copy(os.path.join(checks, f), os.path.join(folder, f))
            app = os.path.join(folder, "site", "check_app.py")  # it could not run outside the repository
            text = open(app, encoding="utf-8").read().replace('env={**os.environ, "SPEAK_ENGINEER_REPO": ROOT}', "env=os.environ")
            with open(app, "w", encoding="utf-8") as f:
                f.write(text)
        for change in as_list(m["put_back"]):
            path = os.path.join(folder, change["file"])
            if "write" in change:
                with open(path, "w", encoding="utf-8") as f:
                    f.write(change["write"])
                continue
            if "find" not in change:  # a new file, or more lines at the end
                with open(path, "a", encoding="utf-8") as f:
                    f.write(change["add"])
                continue
            text = open(path, encoding="utf-8").read()
            assert change["find"] in text, f"{m['id']}: {change['file']} no longer has “{change['find'][:60]}”. Put the mistake back in another way"
            with open(path, "w", encoding="utf-8") as f:
                f.write(text.replace(change["find"], change["replace"], 1))
        if any(c["file"].startswith("src/") for c in as_list(m["put_back"])):  # the program with the mistake in it
            with COMPILE:
                made = os.path.join(ROOT, "target", "past")
                subprocess.run(["cargo", "build", "--quiet", "--manifest-path", os.path.join(folder, "Cargo.toml"), "--target-dir", made], check=True)
                shutil.copy(os.path.join(made, "debug", "speak"), os.path.join(folder, "speak"))
        site = os.path.join(folder, "site", "check.py")
        if m["check"].startswith("site/check.py"):
            log = os.path.join(folder, "changelog.yaml")  # older versions are not needed here, and take most of the time to build
            text = open(log, encoding="utf-8").read()
            versions = [v.start() for v in re.finditer(r"^- version:", text, re.M)]
            with open(log, "w", encoding="utf-8") as f:
                f.write(text[:versions[1]] + re.sub(r"(?m)^  show:\n(?:    .*\n)+", "", text[versions[1]:versions[2]]))  # the last one has nothing to compare with
            text = open(site, encoding="utf-8").read()
            if '"--only"' not in text:  # checks from before it could open one screen
                text = text.replace("    a = ap.parse_args()\n", """    ap.add_argument("--only", nargs="+", default=[])
    a = ap.parse_args()
    for name in set(SCREENS) - set(a.only):
        del SCREENS[name]
""", 1)
                with open(site, "w", encoding="utf-8") as f:
                    f.write(text)


def run(command, folder):
    own = os.path.join(folder, "speak")
    speak, words = own if os.path.exists(own) else PROGRAM, shlex.split(command)
    if words[0] != "speak" and not os.path.exists(os.path.join(folder, words[0])):
        return "(this check did not exist)"
    start = [speak] if words[0] == "speak" else [sys.executable, words[0]]
    done = subprocess.run([*start, *words[1:]], cwd=folder, capture_output=True, text=True, timeout=600, env={**os.environ, "SPEAK": speak, "SPEAK_ENGINEER_REPO": ROOT, "PYTHONDONTWRITEBYTECODE": "1"})
    return done.stdout + done.stderr + ("" if done.returncode else "\n(passed)")


def caught(m, out):
    """Whether the check failed, and said what the mistake is: every text in `says`, each on a line of its own or not."""
    return not out.endswith("(passed)") and all(re.search(s, out, re.M) for s in m["says"])


def replay(some, checks):
    """All mistakes that need the same copy of the project and the same command, at once: {id: caught}"""
    with tempfile.TemporaryDirectory() as folder:
        scene_of(some[0], folder, checks)
        out = {}
        for m in some:
            if m["check"] not in out:
                out[m["check"]] = run(m["check"], folder)
    return {m["id"]: (caught(m, out[m["check"]]), out[m["check"]]) for m in some}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", nargs="+", default=[])
    ap.add_argument("--checks", default="", help="a git ref: use the checks as they were then")
    ap.add_argument("--show", action="store_true", help="also print what the checks said")
    ap.add_argument("--skip-browser", action="store_true", help="leave out the mistakes on the website, which take minutes")
    ap.add_argument("--part", default="1/1", help="which part of them, such as 2/4, to divide the work over several computers")
    a = ap.parse_args()
    every = yaml.safe_load(open(os.path.join(ROOT, "past_mistakes.yaml"), encoding="utf-8"))
    assert len({m["id"] for m in every}) == len(every), "past_mistakes.yaml: two mistakes have the same id"
    assert not set(a.only) - {m["id"] for m in every}, f"no such mistake: {sorted(set(a.only) - {m['id'] for m in every})}"
    for m in every:
        assert ("judgment" in m) != ("check" in m), f"{m['id']}: give either `check` or `judgment`"
        assert "judgment" in m or ("before" in m) != ("put_back" in m) and m.get("says"), f"{m['id']}: give `before` or `put_back`, and `says`"
    for m in every:
        for c in as_list(m.get("put_back", [])):
            assert "find" not in c or c["find"] in open(os.path.join(ROOT, c["file"]), encoding="utf-8").read(), f"{m['id']}: {c['file']} no longer has “{c['find'][:60]}”. Put the mistake back in another way"
    some = [m for m in every if (not a.only or m["id"] in a.only) and "check" in m and not (a.skip_browser and m["check"].startswith("site/check"))]
    groups = {}
    for m in some:
        groups.setdefault(m.get("before") or m["id"], []).append(m)
    k, parts = map(int, a.part.split("/"))
    groups = dict(sorted(groups.items(), key=lambda g: not g[1][0]["check"].startswith("site/"))[k - 1::parts])  # the slow ones first, shared out evenly
    some = [m for g in groups.values() for m in g]
    with tempfile.TemporaryDirectory() as tmp:
        checks = ROOT
        if a.checks:
            checks = os.path.join(tmp, "checks")
            unpack(a.checks, checks)
        with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
            result = {k: v for part in pool.map(lambda g: replay(g, checks), groups.values()) for k, v in part.items()}
    for m in some:
        ok, out = result[m["id"]]
        print(("caught  " if ok else "MISSED  ") + f"{m['id']}: {m['what']}")
        if a.show or not ok and not a.checks:
            print("        " + "\n        ".join(out.strip().split("\n")[-6:]))
    n = sum(ok for ok, _ in result.values())
    if a.only or a.skip_browser or parts > 1:
        print(f"{n} of {len(some)} caught")
    else:
        for m in every:
            if "judgment" in m:
                print(f"{'review  ' if 'review' in m else 'judgment'}  {m['id']}: {m['what']}. {m['judgment']}")
        seen, asked = [m for m in every if "check" in m], [m for m in every if "review" in m]
        print(f"{n} of {len(every)} kinds of past mistakes are caught by a script: {n / len(every):.0%}")
        if not a.checks:
            print(f"{len(asked)} more need eyes, and check_review.py asks for them on every new or changed card. {len(every) - len(seen) - len(asked)} have only a rule")
    share = sum("check" in m for m in every) / len(every)
    if share < LEAST:
        print(f"only {share:.0%} of all kinds have a check, at least {LEAST:.0%} is the goal: find what a script can see about the new ones")
    return not a.checks and (n < len(some) or share < LEAST)


if __name__ == "__main__":
    sys.exit(main())
