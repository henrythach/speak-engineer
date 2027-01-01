"""Cuts the two bundled fonts down to the characters that the site uses, for the website: site/fonts/.

    python site/cut_fonts.py

The site needs this only when a text uses a character for the first time. The build stops and says so.
characters.json says which characters the full fonts have, and which ones are in the site's copy.
"""
import glob, html, io, json, os

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT, OUT = os.path.dirname(HERE), os.path.join(HERE, "fonts")


def full(name):
    return TTFont(os.path.join(ROOT, "media", f"_{name}.woff2"), recalcTimestamp=False)  # the same font has to give the same file every time


def cut(name, chars):
    """A bundled font with only the characters the site uses. Half the size, and the first screen waits for it."""
    f, keep, out = full(name), subset.Options(), io.BytesIO()
    keep.layout_features += ["tnum"]  # digits of one width (font-variant-numeric in library.css)
    cutter = subset.Subsetter(keep)
    cutter.populate(text="".join(chars))
    cutter.subset(f)
    f.save(out)
    return out.getvalue(), set(map(chr, f.getBestCmap()))


def used():
    """Every character that a page may show, with more than enough (and the build says when one is missing)."""
    files = [p for g in ("site/*.html", "site/*/*.html", "site/*.js", "words/*.yaml", "changelog.yaml") for p in glob.glob(os.path.join(ROOT, g))]
    return set(map(chr, range(32, 127))) | set("—") | set("".join(html.unescape(open(p, encoding="utf-8").read()) for p in files))


def main():
    os.makedirs(OUT, exist_ok=True)
    chars, known = used(), {}
    for name in ("inter", "bricolage"):
        data, kept = cut(name, chars)
        with open(os.path.join(OUT, f"{name}.woff2"), "wb") as f:
            f.write(data)
        known[name] = {"has": "".join(sorted(map(chr, full(name).getBestCmap()))), "kept": "".join(sorted(kept))}
        print(f"{name}: {len(kept)} characters, {len(data) / 1024:.0f} KB")
    with open(os.path.join(OUT, "characters.json"), "w", encoding="utf-8") as f:
        f.write(json.dumps(known, ensure_ascii=False, indent=1) + "\n")


if __name__ == "__main__":
    main()
