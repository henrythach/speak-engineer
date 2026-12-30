"""Checks the repository itself: do the guardrails run, do the instructions still fit the files, and do the two style sheets stay out of each other's way?

    python check_repo.py     # a second

  wired     every check runs on pull requests, also when only the check itself changes, and CLAUDE.md says what it does
  files     every file that CLAUDE.md or site/README.md names exists, and every script is named in one of them
  words     every word that an exception list, a rule, or a list for the site names is still in the deck
  css       no class or variable means one thing on the front page and another in the library
  waiting   the browser checks wait for what is drawn, not for the clock, so they do not fail by chance
  built     nothing that is built is committed
"""
import ast
import glob
import os
import re
import subprocess
import sys

import yaml

ROOT = os.path.dirname(os.path.abspath(__file__))
Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)
# classes that site.css sets for every page and library.css or changes.css refines on purpose
SHARED = set("hold it pic nav".split())  # the picture and the card are on both pages; "What's new" only moves the menu


def read(*path):
    path = os.path.join(ROOT, *path)
    return open(path, encoding="utf-8").read() if os.path.exists(path) else ""


def wired():
    flows = {f: read(".github", "workflows", os.path.basename(f)) for f in glob.glob(os.path.join(ROOT, ".github", "workflows", "*.yml"))}
    guide = read("CLAUDE.md")
    for path in sorted(glob.glob(os.path.join(ROOT, "check*.py")) + glob.glob(os.path.join(ROOT, "site", "check*.py"))):
        name = os.path.relpath(path, ROOT)
        runs = [text for text in flows.values() if re.search(rf"python {re.escape(name)}\b", text) and "pull_request" in text]
        if not runs:
            yield f"{name} does not run on pull requests"
        for text in runs:
            paths = re.search(r"paths:[^\[\n]*\[([^\]]*)\]", text)
            globs = re.findall(r'"([^"]+)"', paths[1]) if paths else ["**"]
            if not any(re.fullmatch(re.escape(g).replace(r"\*\*", ".*").replace(r"\*", "[^/]*"), name) for g in globs):
                yield f"{name} is not in the `paths` of its workflow, so a change to it is not tested"
        if f"`{name}`" not in guide:
            yield f"CLAUDE.md does not say what {name} does"


def files():
    guide, site = read("CLAUDE.md"), read("site", "README.md")
    for where, text, folders in (("CLAUDE.md", guide, [""]), ("site/README.md", site, ["site", ""])):
        for name in sorted(set(re.findall(r"`([\w./-]+\.(?:py|js|css|yaml|yml|html|md|sh|txt|woff2))`", text))):
            bare = [os.path.join(ROOT, f, name) for f in (*folders, "site", "lib", "templates", "media", "readme", ".github/workflows")]
            if not any(map(os.path.exists, bare)) and not re.search(r"^_|/_|NN-|^words/\w+/|^(?:index\.html|words\.json)$", name):
                yield f"{where} names {name}, which does not exist"
    for path in sorted(p for pattern in ("*.py", "lib/*.py", "site/*.py", "readme/*.py", ".github/workflows/*.yml") for p in glob.glob(os.path.join(ROOT, pattern))):
        if os.path.basename(path) not in guide + site:
            yield f"neither CLAUDE.md nor site/README.md says what {os.path.relpath(path, ROOT)} is"


def listed(path):
    """Words in the exception lists of a script: the capital names at the top, as sets, dicts, or one long text."""
    for node in ast.parse(read(path)).body:
        if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name) and node.targets[0].id.isupper():
            yield node.targets[0].id, [w for c in ast.walk(node.value) if isinstance(c, ast.Constant) and isinstance(c.value, str) for w in c.value.split()]


def words():
    ids, topics = set(), set()
    for f in glob.glob(os.path.join(ROOT, "words", "*.yaml")):
        text = open(f, encoding="utf-8").read()
        ids |= set(re.findall(r"^- id: *([\w-]+)", text, re.M))
        topics.add(re.sub(r"[^a-z0-9]+", "-", re.search(r"^category: *(.*)", text, re.M)[1].strip("\"'").lower()).strip("-"))
    lists = {"check_hidden.py": ("MOVEMENT", "MARKER", "OUTLINE"), "check_motion.py": ("REAL_SPEED", "QUICK"), "check_drawing.py": ("NOT_SAID", "NOT_A_MACHINE", "NOT_VOTES")}
    for path, names in lists.items():
        for name, some in listed(path):
            if name in names:
                yield from (f"{path}: {name} lists {w}, which is not in the deck" for w in some if w not in ids)
    for name, some in listed("check_recipe.py"):
        if name == "SOFTWARE":
            yield from (f"check_recipe.py: SOFTWARE lists {t}, which is not a topic" for t in some if t not in topics)
    for w in re.findall(r"^\s+\"([a-z][\w-]+)\": \d", read("site", "make_previews.py"), re.M):
        if w not in ids:
            yield f"site/make_previews.py: AT lists {w}, which is not in the deck"
    guide = read("CLAUDE.md")
    for w in sorted(set(re.findall(r"\(`([a-z][a-z0-9]*(?:-[a-z0-9]+)+)`", guide))):  # an example in brackets: (`stable-sort`)
        if w not in ids:
            yield f"CLAUDE.md gives {w} as an example, which is not in the deck"


def rules(css):
    """(selector, body) of every rule, also inside @media."""
    css = re.sub(r"(?s)/\*.*?\*/", "", css)
    css = re.sub(r"@(?:media|supports|layer|container)[^{]*\{", "", css)
    for sel, body in re.findall(r"([^{}]+)\{([^{}]*)\}", css):
        if not sel.strip().startswith("@"):
            yield from ((s.strip(), body) for s in sel.split(","))


def css():
    sheets = {f: list(rules(read("site", f))) for f in ("site.css", "library.css", "changes.css")}
    root = {f: {v for s, body in some if s in (":root", "html", "body") for v in re.findall(r"(--[\w-]+)\s*:", body)} for f, some in sheets.items()}
    first = {f: {m[1] for s, _ in some if (m := re.match(r"\.([\w-]+)(?![\w-])", s))} for f, some in sheets.items()}  # not inside another part: .sheet {...}, but not .wall .sheet {...}
    for other in ("library.css", "changes.css"):
        for v in sorted(root["site.css"] & root[other]):
            yield f"{v} is set for the whole page in site.css and again in {other}: the second one changes everything that uses the first"
        for c in sorted(first["site.css"] & first[other] - SHARED):
            yield f".{c} is styled for every page in site.css and again in {other}: put the first one inside its section, or give it another name"


def waiting():
    for path in glob.glob(os.path.join(ROOT, "site", "check*.py")) + glob.glob(os.path.join(ROOT, "check*.py")):
        if re.search(r"wait_for_function\([^\n]*polling\s*=", open(path, encoding="utf-8").read()) and not path.endswith("check_repo.py"):
            yield f"{os.path.relpath(path, ROOT)} asks every so many milliseconds whether a movement is over (`polling=`). On a busy computer that is too early: ask on every frame"


def refuses():
    """A tool that takes a wrong setting without a word shows you something else than you asked for."""
    for command in (["preview.py", "words/06-accessibility.yaml", "drak"], ["site/check.py", "--only", "No such screen"], ["check_past.py", "--only", "no-such-mistake"], ["compare.py", "--chek"]):
        if subprocess.run([sys.executable, *command], cwd=ROOT, capture_output=True, timeout=60).returncode == 0:
            yield f"python {' '.join(command)} says nothing about the last word, which it does not know"


def built():
    done = subprocess.run(["git", "-C", ROOT, "ls-files", "*.apkg", "dist", "site/_site", "site/_check", "*.pyc"], capture_output=True, text=True)
    yield from (f"{f} is built by a script: do not commit it" for f in done.stdout.split())


def main():
    bad = [(rule.__name__, what) for rule in (wired, files, words, css, waiting, refuses, built) for what in dict.fromkeys(rule())]
    for rule, what in bad:
        print(f"{rule}: {what}")
    print(f"{len(bad)} things do not fit" if bad else "The checks run, and the instructions fit the files.")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
