"""Write the text and the picture of a GitHub release, from changelog.yaml and the git tags.

    pip install -r requirements.txt -r site/check-requirements.txt && playwright install chromium
    python release_notes.py          # the version in VERSION -> dist/notes-v1.7.md and dist/changes-v1.7.png
    python release_notes.py 1.4      # an older one

release.yml runs this. On a pull request with a new version, both files are in the "release-notes" artifact of the run.
GitHub can't play the pictures side by side, so the notes show a still and link to the "What's new" page of the site.
"""
import base64, html, io, os, re, sys

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ROOT, "lib"))
import changelog  # noqa: E402

REPO_URL = "https://github.com/henrythach/speak-engineer"
SITE_URL = "https://henrythach.com/speak-engineer/"
DIFFER = .25  # how much of a picture has to change, as a share of what is drawn in it, before a reader sees it at a glance
MOMENT = 2600  # where before and after are stopped, in ms: old pictures often had something missing half way


def plain(s):
    """Text that Markdown leaves alone."""
    return re.sub(r"([\\`*_\[\]<>~|])", r"\\\1", s)


def prose(s):
    """The same for text from words/, which may hold <b> and <i>."""
    return re.sub(r"([\\`*_\[\]~|])", r"\\\1", s)


def featured(e):
    """The new words in the picture: up to nine, spread over the new topics."""
    groups = [some for _, some in e["new_topics"] or e["added"]]
    rounds = [some[k] for k in range(9) for some in groups if k < len(some)]
    return sorted(rounds[:9], key=e["new"].index)


def notes(e, todos, brief=False):
    """The text of the release. `brief` only names the words whose text changed; the "What's new" page shows how."""
    v, name = e["v"], f"v{e['version']}"
    link = lambda i: f"[{plain(v.words[i][1]['term'])}]({SITE_URL}words/{i}/)"
    links = lambda some: ", ".join(map(link, some))
    image = lambda alt: f'<img src="{REPO_URL}/releases/download/{name}/changes-{name}.png" alt="{html.escape(alt)}" width="100%">'
    terms = lambda some: ", ".join(v.words[i][1]["term"] for i in some)
    out = [f"**{plain(e['title'])}.** {plain(e['summary'])}"]
    if "todo" in e:
        out.append(f"> [!IMPORTANT]\n> {plain(e['todo'])}")
    if e["corrections"]:
        out += ["## Corrections", "\n".join(f"- **{link(i)}:** if you learned this before {name}, it was wrong. {plain(t)}" for i, t in e["corrections"].items())]
    if e["new"]:
        out += [f"## {len(e['new'])} new word{'s' * (len(e['new']) > 1)}"] + ([] if e["show"] else [image("Some of the new words, drawn: " + terms(featured(e)))])
        out += [f"**{plain(t)}** (new topic, {len(some)}): {links(some)}" for t, some in e["new_topics"]]
        if e["added"]:
            out += ["**Added to topics that were already there**"] * bool(e["new_topics"]) + ["\n".join(f"- **{plain(t)}:** {links(some)}" for t, some in e["added"])]
    redrawn = changelog.ids(e["redrawn"])
    if redrawn:
        out.append(f"## {len(redrawn)} picture{'s' * (len(redrawn) > 1)} redrawn")
        if e["show"]:
            out += [image("Before and now: " + terms(e["show"])), "\n".join(f"- **{link(i)}:** {plain(t)}" for i, t in e["show"].items())]
        every = "\n".join(f"- **{plain(t)}** ({len(some)}): {links(some)}" for t, some in e["redrawn"])
        out.append(f"<details>\n<summary>All redrawn pictures, by topic</summary>\n\n{every}\n\n</details>")
    if e["text"] and brief:
        some = list(dict.fromkeys(i for i, *_ in e["text"]))
        out += ["## Changed text", f"{len(some)} words read differently. [See each one before and after]({SITE_URL}changes/#{name.replace('.', '-')}).",
                f"<details>\n<summary>All words with changed text</summary>\n\n{links(some)}\n\n</details>"]
    elif e["text"]:
        out += ["## Changed text", "\n".join(f"- **{link(i)}**, {part.lower()}: <del>{prose(was)}</del> {prose(now)}" for i, part, was, now in e["text"])]
    other = [f"- **Renamed:** {plain(was)} is now {link(i)}" for i, was, _ in e["renamed"]] + [f"- **Moved:** {link(i)}, from {plain(a)} to {plain(b)}" for i, a, b in e["moved"]]
    other += [f"- **Retired:** {plain(was)}{f', now part of {link(changelog.RETIRED[i])}' if changelog.RETIRED.get(i) else ''}. Anki keeps its cards until you delete the note." for i, was in e["retired"]]
    if other:
        out += ["## Other words", "\n".join(other)]
    if "thanks" in e:
        out.append(plain(e["thanks"]))
    compare = f" · [Everything that changed in the code]({REPO_URL}/compare/v{e['old'].name}...{name})" if e["old"] else ""
    out += ["## Install or update",
            "Download the `.apkg` file below and open it with Anki. Coming from an older version? Your cards are updated in place: no duplicates, and your review history is kept.",
            "Anki replaces everything else on an updated note, so first copy out anything you typed in MyNotes and any tags you added.", *map(plain, todos),
            f"{len(v.words):,} words in {len({t for t, _ in v.words.values()})} topics. [See this update with moving pictures]({SITE_URL}changes/#{name.replace('.', '-')}){compare}"]
    text = "\n\n".join(out) + "\n"
    if len(text) >= 125_000 and not brief:
        return notes(e, todos, brief=True)
    assert len(text) < 125_000, f"GitHub takes at most 125,000 characters, and these notes have {len(text):,}"
    return text


def alike(e, page):
    """The words under `show` whose before and after look the same: a reader would search for a difference that is hardly there."""
    def drawn(v, i, at):
        page.set_content(f"<style>*{{margin:0}}svg{{display:block;width:340px}}</style>{v.svg(i)}")
        page.evaluate("at => document.getAnimations().forEach(a => { a.pause(); a.currentTime = at; })", at)
        return Image.open(io.BytesIO(page.locator("svg").screenshot())).convert("L")

    def share(i, at):
        was, now = (drawn(v, i, at) for v in (e["old"], e["v"]))
        size = max(was.width, now.width), max(was.height, now.height)
        paper = now.getpixel((now.width // 2, 2))
        was, now, blank = (Image.new("L", size, paper) if x is None else x.crop((0, 0, *size)) for x in (was, now, None))
        marks = lambda a, b: sum(ImageChops.difference(a, b).histogram()[40:])
        return marks(was, now) / max(1, marks(now, blank))
    return [i for i in e["show"] if min(share(i, at) for at in (MOMENT, 5000)) < DIFFER]


def picture(e, path):
    """The before and after pictures of `show`, or else some of the new words. Returns whether there is anything to show."""
    v, label = e["v"], lambda i: html.escape(e["v"].words[i][1]["term"])
    if e["show"]:
        cells = "".join(f"<div><p>{label(i)}, before</p>{e['old'].svg(i)}</div><div><p class='now'>now</p>{v.svg(i)}</div>" for i in e["show"])
    elif e["new"]:
        cells = "".join(f"<div>{v.svg(i)}<p>{label(i)}</p></div>" for i in featured(e))
    else:
        return False
    font = base64.b64encode(open(os.path.join(ROOT, "media", "_inter.woff2"), "rb").read()).decode()
    css = (f"@font-face{{font-family:Inter;src:url(data:font/woff2;base64,{font});font-weight:100 900}}*{{box-sizing:border-box;margin:0}}"
           f"body{{display:grid;grid-template-columns:repeat({2 if e['show'] else 3},1fr);gap:20px;padding:24px;background:#fffaf3;color:#1c1917;font:600 17px/1.3 Inter}}"
           "svg{display:block;width:100%}p{margin:6px 0}.now{color:#1d4ed8}")
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH"))
        page = browser.new_page(viewport={"width": 1000, "height": 300}, device_scale_factor=2, reduced_motion="no-preference" if e["show"] else "reduce")
        page.set_content(f"<style>{css}</style>{cells}")
        page.evaluate("""at => document.fonts.ready.then(() => document.getAnimations().forEach(a => { a.pause(); a.currentTime = at; }))""", MOMENT)
        page.screenshot(path=path, full_page=True)
        same = alike(e, browser.new_page(viewport={"width": 340, "height": 260})) if e["show"] else []
        browser.close()
    assert not same, f"changelog.yaml, {e['version']}: before and after look nearly the same for {', '.join(same)}. Show words that differ at a glance"
    return True


def main():
    version = sys.argv[1].removeprefix("v") if len(sys.argv) > 1 else open(os.path.join(ROOT, "VERSION")).read().strip()
    every = [e for e in changelog.entries() if "version" in e]
    older = every[[e["version"] for e in every].index(version) + 1:] if version in [e["version"] for e in every] else []
    e = changelog.load(version)[0]
    out = os.path.join(ROOT, "dist")
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, f"notes-v{version}.md"), "w") as f:
        f.write(notes(e, [x["todo"] for x in older if "todo" in x]))  # for people who skipped a version
    drawn = picture(e, os.path.join(out, f"changes-v{version}.png"))
    print(f"dist/notes-v{version}.md" + (f" and dist/changes-v{version}.png" if drawn else ""))


if __name__ == "__main__":
    main()
