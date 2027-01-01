"""The two notes on how the cards are made, in notes/. Every word in them is the owner's: written by hand, or approved word for word.

    notes/library.md               the personal note of the owner, in the About panel of the library and nowhere else
    notes/front-page-and-deck.md   the short one, beside the download on the front page and in the description of the Anki deck

    python lib/note.py     # fails while one of them is not written yet: nothing goes live before it is

An empty line starts a new paragraph, **this** is bold, and [this](https://example.com) is a link.
HTML works too, so write &lt; for a literal <. The website opens the links in a new tab.
"""
import os
import re
import sys

FOLDER = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "notes")
NAMES = "library", "front-page-and-deck"
PLACEHOLDER = "__PLACEHOLDER__"


def raw(name):
    with open(os.path.join(FOLDER, name + ".md"), encoding="utf-8") as f:
        return f.read().strip()


def as_html(name):
    text = re.sub(r'\[([^\]]+)\]\((https?://[^)\s"]+)\)', r'<a href="\2" rel="noopener">\1</a>', raw(name))
    text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
    return "\n".join("<p>" + " ".join(p.split()) + "</p>" for p in re.split(r"\n\s*\n", text))


if __name__ == "__main__":
    for name in NAMES:
        if not raw(name) or PLACEHOLDER in raw(name):
            sys.exit(f"notes/{name}.md is empty or still says {PLACEHOLDER}. Put in the text that the owner wrote or approved. Nothing goes live before that.")
    print("Both notes are written.")
