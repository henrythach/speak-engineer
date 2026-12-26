"""The icon beside the label of each section of a word, the same in the deck and on the site.

Drawn on a 24 x 24 grid as lines in the colour of the label. A new section needs a label and an icon here.
"""
_LONG = '<circle cx="6" cy="19" r="2.5"/><path d="M9 19h8.5a3.5 3.5 0 0 0 0-7h-11a3.5 3.5 0 0 1 0-7H15"/><circle cx="18" cy="5" r="2.5"/>'
_LINES = {
    "Say it like": '<path d="M4 5h16v11h-8l-5 4v-4H4z"/>',  # speech bubble
    "The long way": _LONG,  # winding route
    "The long way, without the word": _LONG,
    "Details to give": '<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>',  # sliders
    "The catch": '<path d="M12 4 3 20h18zM12 10v5M12 17.5v.5"/>',  # warning sign
    "When to use which": '<path d="M12 21v-8M12 13 5 6M12 13l7-7M5 11V6h5M14 6h5v5"/>',  # fork in the road
    "Did you know?": '<path d="M9 17.5h6M10 21h4M8.5 14.5a6 6 0 1 1 7 0c-.6.5-.8 1.7-.8 3H9.3c0-1.3-.2-2.5-.8-3z"/>',  # light bulb
    "Where the word comes from": '<path d="M12 21v-9M12 12c0-4-3-6-7-6 0 4 3 6 7 6zM12 14c0-3 2.5-5 7-5 0 3.5-3 5-7 5z"/>',  # seedling
}
ICONS = {label: f'<svg class="ico" viewBox="0 0 24 24" aria-hidden="true">{lines}</svg>' for label, lines in _LINES.items()}
