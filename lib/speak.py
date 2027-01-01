"""Runs the program in src/, which builds the website and the deck and draws every picture, for the checks that are written in Python.

    cargo build --release     # first, and again after a change in src/
"""
import atexit, glob, json, os, re, subprocess, sys

import yaml

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)
RUNNING = {}  # one for each process of a check


def program():
    """Where it is. check_past.py works in copies of the project, and says with SPEAK which program they use."""
    path = os.environ.get("SPEAK") or os.path.join(ROOT, "target", "release", "speak")
    source = [os.path.join(ROOT, f) for f in ("Cargo.toml", "Cargo.lock")] + glob.glob(os.path.join(ROOT, "src", "*"))
    assert os.path.exists(path), "the program is not there yet: cargo build --release"
    assert os.environ.get("SPEAK") or os.environ.get("CI") or os.path.getmtime(path) > max(map(os.path.getmtime, source)), "src/ changed since the program was made: cargo build --release"
    return path


def build(*args, root=ROOT):
    """`speak site` or `speak deck` in some folder."""
    subprocess.run([program(), *args], check=True, stdout=subprocess.DEVNULL, env={**os.environ, "SPEAK_ENGINEER": root})


def site(root, out):
    """Builds the website of any folder with this project in it, also of an older version, with the code of that folder."""
    old, source = os.path.join(root, "site", "make_site.py"), lambda at: {f: open(os.path.join(at, "src", f), "rb").read() for f in os.listdir(os.path.join(at, "src"))}
    if os.path.exists(old):  # up to version 1.15, Python made it
        subprocess.run([sys.executable, old, "--out", out], check=True, stdout=subprocess.DEVNULL, env={"SPEAK_ENGINEER_REPO": ROOT, **os.environ})
    elif os.environ.get("SPEAK") or source(root) == source(ROOT):
        build("site", "--out", out, root=root)
    else:
        made = os.path.join(ROOT, "target", "other")
        subprocess.run(["cargo", "build", "--release", "--quiet", "--manifest-path", os.path.join(root, "Cargo.toml"), "--target-dir", made], check=True)
        subprocess.run([os.path.join(made, "release", "speak"), "site", "--out", out], check=True, stdout=subprocess.DEVNULL, env={**os.environ, "SPEAK_ENGINEER": root})


def ask(**question):
    """One question of src/answer.rs, and its answer. Fails when the program can't do it, such as a picture that can't be drawn."""
    p = RUNNING.get(os.getpid())
    if not p:
        p = RUNNING[os.getpid()] = subprocess.Popen([program(), "answer"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8", env={**os.environ, "SPEAK_ENGINEER": ROOT})
        atexit.register(p.kill)
    p.stdin.write(json.dumps(question, ensure_ascii=False) + "\n")
    p.stdin.flush()
    said = json.loads(p.stdout.readline())
    if "error" in said:
        raise ValueError(said["error"])
    return said


def load_words():
    """Every file in words/, in the order of the deck."""
    out = []
    for path in sorted(glob.glob(os.path.join(ROOT, "words", "*.yaml"))):
        with open(path, encoding="utf-8") as f:
            out.append(yaml.load(f, Loader))
    return out


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")
