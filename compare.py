"""The before-and-after page that the owner reviews: everything of the coming version on one page, from compare.yaml and templates/compare.html.

    python compare.py            # -> dist/compare-v1.13.html, one file with everything in it
    python compare.py --check    # is every new or changed card on the page, and does the list to look at first make sense?

Before is on the left and after on the right, by category, with a number per card. The menu on the left counts the cards and follows the page, and
a switch for light and dark, and for a slider over the two pictures, stays on the screen. Every card has a comment box, and an empty one means that the
card is fine. Only a card under `approve` needs a yes or a no. In a published page that declares `db`, the comments are saved with it, under
releases/<version>/comments (see "The before-and-after page" in CLAUDE.md). `python check_compare.py` tries all of this in a browser. The page draws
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

TEXTS = {"term": "Title", "def": "Meaning", "scenario": "Example", "long": "The long way", "prompt": "Say it like", "details": "Details to give", "catch": "The catch", "choose": "Which one", "aka": "Also called", "story": "Story", "source": "Source"}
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
    yield from (f"{i} is on the page twice" for i in sorted({i for i in listed if listed.count(i) > 1}))
    yield from (f"{i} is under `first`, and not in a category" for i in plan["first"] if i not in listed)
    yield from (f"{i} is under `first` without a reason" for i, why in plan["first"].items() if len(str(why or "")) < 15)
    yield from (f"{i} is under `approve`, and not under `first`" for i in plan.get("approve") or {} if i not in plan["first"])
    yield from (f"{i} says that it needs a yes, and is not under `approve`: an empty comment box would count as one" for i, why in plan["first"].items() if re.search(r"(?i)\byour (?:yes|approval)\b", str(why)) and i not in (plan.get("approve") or {}))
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


def looks(svg):
    """A picture without what nobody sees: its description, and the names of its movements, which are new every time."""
    names = {}
    return re.sub(r"\bv[0-9a-f]{5,}\b", lambda m: names.setdefault(m[0], f"v{len(names)}"), re.sub(r' aria-label="[^"]*"', "", svg))


def pair(left, right, differ=True):
    """The two pictures. `differ`: they are not the same, so the slider has something to show."""
    same = "" if differ else ' <span class="same">(the same picture)</span>'
    grip = '<div class="grip" role="slider" tabindex="0" aria-label="How much of the old picture you see" aria-valuemin="0" aria-valuemax="100" aria-valuenow="50"></div>' if differ else ""
    return (f'<div class="two pics{" differ" if differ else ""}"><figure class="was"><figcaption>Before</figcaption><div class="pic">{left}</div></figure>'
            f'<figure class="is"><figcaption class="now">After{same}</figcaption><div class="pic">{right}</div></figure>{grip}</div>')


def entry(n, i, note, old, new, ask):
    """One card. `ask`: the question that needs a yes or a no, if there is one."""
    said, extra = note, ""
    if isinstance(note, dict):  # something else than a card, such as a screen of the website
        name, said = html.escape(note["title"]), note["note"]
        shown = pair(shot(note["before"], "Before"), shot(note["after"], "After"))
    else:
        w = new.words[i][1]
        name, picture = w["term"], f'<div class="card">{new.svg(i)}</div>'
        if i not in old.words:
            extra = " <em>new card</em>"
            texts = "".join(f'<p><b class="k">{label}</b>{wording(w[k])}</p>' for k, label in TEXTS.items() if k != "term" and w.get(k))
            shown = f'<div class="two">{picture}<div class="words" style="margin:0">{texts}</div></div>'
        else:
            was = old.words[i][1]
            changed = [(k, label) for k, label in TEXTS.items() if was.get(k) != w.get(k)]
            shown = pair(f'<div class="card">{old.svg(i)}</div>', picture, looks(old.svg(i)) != looks(new.svg(i)))
            if changed:
                shown += '<div class="two texts">' + "".join(
                    f'<figure><figcaption{" class=now" if x is w else ""}>{side}</figcaption><div class="words">'
                    + "".join(f'<p><b class="k">{label}</b>{wording(x[k]) if x.get(k) else "(nothing)"}</p>' for k, label in changed) + "</div></figure>"
                    for side, x in (("Before", was), ("After", w))) + "</div>"
    question = f'<div class="verdict" role="group" aria-label="Yes or no"><p>{ask}</p><button type="button" value="yes" aria-pressed="false">Yes</button><button type="button" value="no" aria-pressed="false">No</button></div>' if ask else ""
    plain = html.escape(html.unescape(re.sub(r"<[^>]+>", "", name)))
    return (f'<section id="c{n}" data-id="{i}" data-name="{plain}"><h3><i class="n">{n}</i>{name}{extra}</h3>{f"<p>{said}</p>" if said else ""}{shown}{question}'
            f'<div class="remark"><label for="t{n}">Comment</label><textarea id="t{n}" rows="1" placeholder="Leave empty if it’s fine"></textarea><small role="status"></small></div></section>')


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
    link = lambda where, name, count="", cards="": f'<a href="#{where}" data-cards="{cards}"><span>{name}<em></em></span><b>{count}</b></a>'
    number, groups, menu, approve = {}, "", [link("first", "Look at these first", len(plan["first"]))], plan.get("approve") or {}
    for k, g in enumerate(plan["groups"], 1):
        groups += f'<h2 id="g{k}">{g["title"]}</h2>' + (f'<p>{g["intro"]}</p>' if g.get("intro") else "")
        for i, note in g["cards"].items():
            number[i] = len(number) + 1
            groups += entry(number[i], i, note, old, new, approve.get(i))
        menu.append(link(f"g{k}", g["title"], len(g["cards"]), " ".join(g["cards"])))
    menu.append(link("done", "Your comments"))
    names = {i: note["title"] if isinstance(note, dict) else new.words[i][1]["term"] for g in plan["groups"] for i, note in g["cards"].items()}
    first = "".join(f'<li><a href="#c{number[i]}"><i class="n">{number[i]}</i>{names[i]}</a><br>{why}</li>' for i, why in plan["first"].items())
    out = open(os.path.join(ROOT, "templates", "compare.html"), encoding="utf-8").read()
    fill = {"css": css, "name": f"release {plan['version']}", "title": plan["title"], "first": first, "menu": "".join(menu), "groups": groups, "version": str(plan["version"])}
    return re.sub(r"@@(\w+)@@", lambda m: fill[m[1]], out)


def build(plan):
    with tempfile.TemporaryDirectory() as tmp:
        return page(plan, tmp)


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
    text = build(plan)
    os.makedirs(os.path.join(ROOT, "dist"), exist_ok=True)
    path = os.path.join(ROOT, "dist", f"compare-v{plan['version']}.html")
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"{path}: {len(text) // 1000} kB")


if __name__ == "__main__":
    sys.exit(main())
