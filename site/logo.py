"""The logo: a speech bubble holding a sentence, with one word lit up. The one place it is drawn.

make_icons.py turns it into favicon.svg and the home screen icons, make_previews.py puts it on the link previews.
After a change here, run make_icons.py and commit what it writes.
"""
BLUE, LINE = "#2563eb", "#a9c4ff"


def mark(word=BLUE):
    """The bubble in a 64x64 box, white. `word` is the lit-up word: give it the background's color, so it reads as cut out."""
    return (f'<path fill="#fff" d="M17 7H47A12 12 0 0 1 59 19V36A12 12 0 0 1 47 48H16.250L5 57V19A12 12 0 0 1 17 7Z"/>'
            f'<g fill="none" stroke-linecap="round"><path stroke="{LINE}" stroke-width="6" d="M18 20H46M18 35H20"/>'
            f'<path stroke="{word}" stroke-width="11" d="M33.500 35H43.500"/></g>')


def tile(size, corner):
    """Blue square with the logo. `corner` is the rounding, 0 to 1. Android may show only the middle circle, 80% wide: at .68 the tail's tip is just inside it."""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" style="display:block" width="{size}" height="{size}" viewBox="0 0 64 64">'
            f'<rect width="64" height="64" rx="{corner * 64:g}" fill="{BLUE}"/><g transform="translate(10.240 10.240) scale(.68)">{mark()}</g></svg>')


def favicon():
    """For browser tabs. Larger than on the tile, and nearly every edge sits on a multiple of 4, so it is sharp at 16 px."""
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
            f'<rect width="64" height="64" rx="16" fill="{BLUE}"/>'
            '<path fill="#fff" d="M20 12H44A8 8 0 0 1 52 20V36A8 8 0 0 1 44 44H22L12 53V20A8 8 0 0 1 20 12Z"/>'
            f'<rect x="20" y="20" width="24" height="4" rx="2" fill="{LINE}"/><rect x="20" y="30" width="4" height="4" rx="2" fill="{LINE}"/>'
            f'<rect x="28" y="28" width="16" height="8" rx="4" fill="{BLUE}"/></svg>\n')
