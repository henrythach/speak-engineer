"""Cuts the two bundled fonts down to the characters that the site uses, for the Rust build: site/fonts/.

    python site/cut_fonts.py

The site needs this only when a text uses a character for the first time. The build stops and says so.
characters.json says which characters the full fonts have, and which ones are in the site's copy.
"""
import glob, html, json, os

import make_site

ROOT, OUT = make_site.ROOT, os.path.join(make_site.HERE, "fonts")


def used():
    """Every character that a page may show, as make_site.py looks for them."""
    files = [p for g in ("site/*.html", "site/*/*.html", "site/*.js", "words/*.yaml", "lib/*.py", "changelog.yaml") for p in glob.glob(os.path.join(ROOT, g))]
    return set(map(chr, range(32, 127))) | set("—") | set("".join(html.unescape(make_site.read(p).decode()) for p in files))


def main():
    os.makedirs(OUT, exist_ok=True)
    chars, known = used(), {}
    for name in ("inter", "bricolage"):
        data, kept = make_site.font(f"{name}.woff2", chars)
        make_site.write(os.path.join(OUT, f"{name}.woff2"), data)
        known[name] = {"has": "".join(sorted(make_site.has(f"{name}.woff2"))), "kept": "".join(sorted(kept))}
        print(f"{name}: {len(kept)} characters, {len(data) / 1024:.0f} KB")
    make_site.write(os.path.join(OUT, "characters.json"), json.dumps(known, ensure_ascii=False, indent=1) + "\n")


if __name__ == "__main__":
    main()
