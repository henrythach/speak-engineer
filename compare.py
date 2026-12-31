"""The before-and-after page that the owner reviews: everything of the coming version on one page, from compare.yaml and templates/compare.html.

    python compare.py            # -> dist/compare-v1.13.html, one file with everything in it
    python compare.py --check    # is every new or changed card on the page, and does the list to look at first make sense?

Before is on the left and after on the right, by category, with a number per card. A switch for light and dark stays on the screen. The page draws
the old pictures with the art.py of the old version, and shows a changed text by itself, so compare.yaml only holds the categories and the notes.
Needs the version tags: git fetch --tags --unshallow
"""
import argparse
import base64
import glob
import html
import mimetypes
import os
import re
import sys
import tempfile

import yaml

ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ROOT, "lib"))
import changelog  # noqa: E402
import check_review  # noqa: E402

TEXTS = {"term": "Title", "def": "Meaning", "scenario": "Example", "long": "The long way", "prompt": "Say it like", "details": "Details to give", "catch": "The catch", "choose": "Which one", "aka": "Also called", "story": "Story"}
MOST = 10  # a longer list to look at first asks for as much attention as the whole page


def data(path):
    with open(path, "rb") as f:
        return f"data:{mimetypes.guess_type(path)[0] or 'font/woff2'};base64,{base64.b64encode(f.read()).decode()}"


def faults(plan, need):
    """What is wrong with compare.yaml. `need`: the new and changed cards."""
    if not need:
        return  # nothing is staged: the file still holds the version that went out
    version = open(os.path.join(ROOT, "VERSION"), encoding="utf-8").read().strip()
    if str(plan["version"]) != version:
        yield f"compare.yaml is about version {plan['version']}, and the coming one is {version}: write a new one"
        return
    listed = [i for g in plan["groups"] for i in g["cards"]]
    yield from (f"{i} is new or changed, and not on the page" for i in need if i not in listed)
    yield from (f"{i} is on the page, and did not change" for g in plan["groups"] for i, c in g["cards"].items() if i not in need and not isinstance(c, dict))
    yield from (f"{i} is marked as kept, and it changed" for g in plan["groups"] for i, c in g["cards"].items() if isinstance(c, dict) and c.get("kept") and i in need)
    yield from (f"{i} is on the page twice" for i in sorted({i for i in listed if listed.count(i) > 1}))
    yield from (f"{i} is under `first`, and not in a category" for i in plan["first"] if i not in listed)
    yield from (f"{i} is under `first` without a reason" for i, why in plan["first"].items() if len(str(why or "")) < 15)
    later = [i for g in plan.get("next", {}).get("lists", []) for i in g["cards"]]
    known = {i for f in glob.glob(os.path.join(ROOT, "words", "*.yaml")) for i in re.findall(r"^- id: (\S+)", open(f, encoding="utf-8").read(), re.M)}
    yield from (f"{i} is under `next`, and already on the page" for i in later if i in listed)
    yield from (f"{i} is under `next` twice" for i in sorted({i for i in later if later.count(i) > 1}))
    yield from (f"{i} is under `next`, and is no word" for i in later if i not in known)
    if not 1 <= len(plan["first"]) <= MOST:
        yield f"`first` has {len(plan['first'])} cards: pick 1 to {MOST}"


def wording(value):
    if isinstance(value, dict):  # a story
        return value["text"]
    return "<br>".join(value) if isinstance(value, list) else value


def shot(paths, alt):
    """A screenshot of the website: one path, or one for each mode."""
    if isinstance(paths, str):
        return f'<img src="{data(os.path.join(ROOT, paths))}" alt="{alt}">'
    return "".join(f'<img class="{mode}" src="{data(os.path.join(ROOT, paths[mode]))}" alt="{alt}">' for mode in ("light", "dark"))


def pair(left, right):
    return f'<div class="two"><figure><figcaption>Before</figcaption>{left}</figure><figure><figcaption class="now">After</figcaption>{right}</figure></div>'


def entry(n, i, note, old, new):
    head = lambda name, extra="": f'<section id="c{n}"><h3><i class="n">{n}</i>{name}{extra}</h3>'
    if isinstance(note, dict) and note.get("kept"):  # a card that keeps its number after its new picture was dropped
        return f'{head(new.words[i][1]["term"], " <em>stays as it is</em>")}<p>{note["note"]}</p><div class="two"><div class="card">{new.svg(i)}</div></div></section>'
    if isinstance(note, dict):  # something else than a card, such as a screen of the website
        return f'{head(html.escape(note["title"]))}<p>{note["note"]}</p>{pair(shot(note["before"], "Before"), shot(note["after"], "After"))}</section>'
    w = new.words[i][1]
    said = f"<p>{note}</p>" if note else ""
    if i not in old.words:
        texts = "".join(f'<p><b class="k">{label}</b>{wording(w[k])}</p>' for k, label in TEXTS.items() if k != "term" and w.get(k))
        return f'{head(w["term"], " <em>new card</em>")}{said}<div class="two"><div class="card">{new.svg(i)}</div><div class="words" style="margin:0">{texts}</div></div></section>'
    was = old.words[i][1]
    sides = [f'<div class="card">{v.svg(i)}</div>' for v in (old, new)]
    changed = [(k, label) for k, label in TEXTS.items() if was.get(k) != w.get(k)]
    for s, x in enumerate((was, w)):
        if changed:
            sides[s] += '<div class="words">' + "".join(f'<p><b class="k">{label}</b>{wording(x[k]) if x.get(k) else "(nothing)"}</p>' for k, label in changed) + "</div>"
    return f'{head(w["term"])}{said}{pair(*sides)}</section>'


def page(plan, tmp):
    tags = [t[1:] for t in changelog.git("tag", text=True).split() if re.fullmatch(r"v[\d.]+", t)]
    newest = max((t for t in tags if t != str(plan["version"])), key=lambda t: [int(n) for n in t.split(".")])
    new, old = changelog.Version(str(plan["version"]), tmp, {f"v{t}" for t in tags}), changelog.Version(newest, tmp, {f"v{newest}"})
    changelog.parse_all([new.folder, old.folder])
    new.words, old.words = changelog.words_in(new.folder), changelog.words_in(old.folder)
    css = open(os.path.join(ROOT, "templates", "style.css"), encoding="utf-8").read()
    css = re.sub(r"prefers-color-scheme:\s*dark", "max-width:0", css)  # the switch decides, not the device
    for font in glob.glob(os.path.join(ROOT, "media", "*.woff2")):
        css = css.replace(f'url("{os.path.basename(font)}")', f'url("{data(font)}")')
    number, groups, menu = {}, "", []
    for k, g in enumerate(plan["groups"], 1):
        start = len(number) + 1
        groups += f'<h2 id="g{k}">{g["title"]}</h2>' + (f'<p>{g["intro"]}</p>' if g.get("intro") else "")
        for i, note in g["cards"].items():
            number[i] = len(number) + 1
            groups += entry(number[i], i, note, old, new)
        menu.append(f'<a href="#g{k}">{g["title"]}</a> ({start} to {len(number)})' if start < len(number) else f'<a href="#g{k}">{g["title"]}</a> ({start})')
    if plan.get("next"):  # ideas for a later round: folded, because reading them is optional
        groups += f'<h2 id="next">{plan["next"]["title"]}</h2><p>{plan["next"]["intro"]}</p>'
        for g in plan["next"]["lists"]:
            ideas = "".join(f'<li><b>{new.words[i][1]["term"]}</b><br>{idea}</li>' for i, idea in g["cards"].items())
            groups += f'<details><summary>{g["title"]} ({len(g["cards"])})</summary><ul>{ideas}</ul></details>'
        menu.append(f'<a href="#next">{plan["next"]["title"]}</a>')
    names = {i: note["title"] if isinstance(note, dict) and "title" in note else new.words[i][1]["term"] for g in plan["groups"] for i, note in g["cards"].items()}
    first = "".join(f'<li><a href="#c{number[i]}"><i class="n">{number[i]}</i>{names[i]}</a><br>{why}</li>' for i, why in plan["first"].items())
    out = open(os.path.join(ROOT, "templates", "compare.html"), encoding="utf-8").read()
    fill = {"css": css, "name": f"release {plan['version']}", "title": plan["title"], "first": first, "menu": " · ".join(menu), "groups": groups}
    return re.sub(r"@@(\w+)@@", lambda m: fill[m[1]], out)


def main():
    ask = argparse.ArgumentParser(description="The before-and-after page of the coming version.")
    ask.add_argument("--check", action="store_true", help="only check compare.yaml")
    only = ask.parse_args().check
    plan = yaml.safe_load(open(os.path.join(ROOT, "compare.yaml"), encoding="utf-8"))
    bad = list(faults(plan, check_review.changed()))
    for what in bad:
        print(what)
    if bad or only:
        print(f"{len(bad)} things are wrong with the before-and-after page" if bad else "The before-and-after page has every new and changed card.")
        return bool(bad)
    with tempfile.TemporaryDirectory() as tmp:
        text = page(plan, tmp)
    os.makedirs(os.path.join(ROOT, "dist"), exist_ok=True)
    path = os.path.join(ROOT, "dist", f"compare-v{plan['version']}.html")
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"{path}: {len(text) // 1000} kB")


if __name__ == "__main__":
    sys.exit(main())
