"""The owner's own note on how the cards are made. The words in note.md are the owner's: written by hand, or approved word for word.

    python lib/note.py     # fails while the note is not written yet: nothing goes live before it is

The About panel of the library, the download on the front page, and the description of the Anki deck show it.
An empty line starts a new paragraph, **this** is bold, and [this](https://example.com) is a link.
HTML works too, so write &lt; for a literal <. The website opens the links in a new tab.
"""
import os
import re
import sys

FILE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "note.md")
PLACEHOLDER = "__PLACEHOLDER__"


def raw():
    with open(FILE, encoding="utf-8") as f:
        return f.read().strip()


def owner_note():
    """The note as HTML."""
    text = re.sub(r'\[([^\]]+)\]\((https?://[^)\s"]+)\)', r'<a href="\2" rel="noopener">\1</a>', raw())
    text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
    return "\n".join("<p>" + " ".join(p.split()) + "</p>" for p in re.split(r"\n\s*\n", text))


if __name__ == "__main__":
    if not raw() or PLACEHOLDER in raw():
        sys.exit(f"note.md still says {PLACEHOLDER}. Put in the text that the owner wrote or approved. Nothing goes live before that.")
    print("The note is written.")
