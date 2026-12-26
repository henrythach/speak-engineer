"""Draw the README banner: readme/banner.svg (wide) and readme/banner-phone.svg (tall, for narrow screens).

    pip install -r requirements.txt fonttools brotli uharfbuzz
    python readme/make_banner.py

GitHub shows a README picture as a plain image, so it can't load web fonts or run scripts. All text is therefore
turned into outlines, and all motion is CSS inside the SVG. The pictures come from the deck, drawn by lib/art.py.
"""
import html, os, re, sys

import uharfbuzz as hb
import yaml
from fontTools.ttLib import TTFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))
import art  # noqa: E402

# (file, word id, the long way to say it). Each word is on screen for SLOT seconds.
WORDS = [
    ("01-interaction-feel", "debounce", "Wait until they stop typing, then run the search just once."),
    ("10-correctness-concurrency", "race-condition", "Two things ran at once and one wrote over the other."),
    ("02-perceived-performance", "skeleton-screen", "Show gray shapes where the posts will go while they load."),
    ("09-resilience", "circuit-breaker", "If it keeps failing, stop calling it for a while, then test it once."),
]
SLOT = 6  # matches the 6 s loop of the timeline pictures, so each one starts from its beginning
BLUE, WHITE, CARD = "#1d4ed8", "#ffffff", "#fffaf3"


def load_font(name):
    f = TTFont(os.path.join(ROOT, "media", name))
    f.flavor = None
    tmp = os.path.join(HERE, name + ".tmp")
    f.save(tmp)
    with open(tmp, "rb") as fh:
        data = fh.read()
    os.remove(tmp)
    return hb.Face(data)


FACES = {"head": load_font("_bricolage.woff2"), "body": load_font("_inter.woff2")}


def outline(s, size, weight=500, face="body", track=0.0):
    """Returns (path data starting at 0,0 on the baseline, width)."""
    font = hb.Font(FACES[face])
    font.set_variations({"wght": weight})
    buf = hb.Buffer()
    buf.add_str(s)
    buf.guess_segment_properties()
    hb.shape(font, buf)
    k, x, d = size / FACES[face].upem, 0.0, []
    for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
        assert info.codepoint, f"the font has no glyph for a character in {s!r}"
        ox = x + pos.x_offset * k

        def pt(*v, ox=ox):
            return " ".join(f"{ox + a * k:.1f} {-b * k:.1f}" for a, b in zip(v[::2], v[1::2]))

        funcs = hb.DrawFuncs()
        funcs.set_move_to_func(lambda a, b, _: d.append("M" + pt(a, b)))
        funcs.set_line_to_func(lambda a, b, _: d.append("L" + pt(a, b)))
        funcs.set_quadratic_to_func(lambda a, b, c, e, _: d.append("Q" + pt(a, b, c, e)))
        funcs.set_cubic_to_func(lambda a, b, c, e, f, g, _: d.append("C" + pt(a, b, c, e, f, g)))
        funcs.set_close_path_func(lambda _: d.append("Z"))
        font.draw_glyph(info.codepoint, funcs)
        x += pos.x_advance * k + track * size
    return "".join(d), x


def text(x, y, s, size, color, weight=500, face="body", track=0.0, extra=""):
    d, _ = outline(s, size, weight, face, track)
    return f'<path transform="translate({x:g} {y:g})" fill="{color}" d="{d}"{extra}/>'


def wrap(s, size, width, weight):
    lines = [""]
    for w in s.split():
        t = f"{lines[-1]} {w}".strip()
        if outline(t, size, weight)[1] > width:
            lines.append(w)
        else:
            lines[-1] = t
    return lines


def picture(key, recipe, x, y, w, h):
    """One deck illustration in a frame, with its <text> turned into outlines."""
    svg = art.render("banner:" + key, recipe)

    def swap(m):
        a = dict(re.findall(r'([\w-]+)="([^"]*)"', m[1]))
        size = float(a["font-size"])
        d, width = outline(html.unescape(m[2]), size, float(a["font-weight"]))
        dx = {"middle": width / 2, "end": width}.get(a.get("text-anchor"), 0)
        cls = f' class="{a["class"]}"' if a.get("class") else ""
        # The class sits on a wrapper: its CSS transform would replace the translate.
        return f'<g{cls}><path transform="translate({float(a["x"]) - dx:.1f} {a["y"]})" fill="{a["fill"]}" d="{d}"/></g>'

    svg = re.sub(r"<text([^>]*)>([^<]*)</text>", swap, svg)
    assert "<text" not in svg
    svg = re.sub(r'<svg class="art" role="img" aria-label="[^"]*"', f'<svg x="{x}" y="{y}" width="{w}" height="{h}"', svg, count=1)
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="16" fill="{art.BG}"/>{svg}'


def banner(W, H, head, head_xy, head_size, logo_xy, col, say_size, pic_h, word_size):
    """`col` is (x, y, width) of the bubbles."""
    total = SLOT * len(WORDS)
    pct = lambda t: f"{100 * t / total:.2f}%"
    css = [f".s{{opacity:0;animation:s {total}s linear infinite}}.s0{{opacity:1}}"
           f".w{{animation:w {SLOT}s cubic-bezier(.2,.8,.3,1) infinite}}.b{{opacity:0;animation:b {SLOT}s linear infinite}}",
           # A slide fades out before the next fades in, so two texts never overlap. The first is the still picture under reduced motion.
           f"@keyframes s{{0%{{opacity:0}}{pct(.3)},{pct(SLOT - .25)}{{opacity:1}}{pct(SLOT)},100%{{opacity:0}}}}",
           # The word is a blank first, then lands.
           "@keyframes w{0%,24%{opacity:0;transform:translateY(14px)}32%,100%{opacity:1;transform:none}}",
           "@keyframes b{0%,24%{opacity:1}30%,100%{opacity:0}}"]
    x, y, w = col
    pad = 28
    longs = [wrap(l, say_size, w - 2 * pad, 500) for _, _, l in WORDS]
    n = max(map(len, longs))
    lead = say_size * 1.36
    say_h = round(n * lead + 40)
    cy = y + say_h + 34
    inner = w - 2 * 16
    card_h = 16 + pic_h + round(word_size * 1.75)
    out = [f'<rect width="{W}" height="{H}" rx="28" fill="{BLUE}"/>',
           text(*logo_xy, "Speak Engineer", 32, WHITE, 800, "head")]
    for i, line in enumerate(head):
        out.append(text(head_xy[0], head_xy[1] + i * head_size * .98, line, head_size, WHITE, 800, "head", -.015))
    # Two speech bubbles: the long way (outline), then the word (solid).
    out.append(f'<path d="M{x + 20} {y}h{w - 40}a20 20 0 0 1 20 20v{say_h - 40}a20 20 0 0 1 -20 20H{x + 62}l-26 20v-20h-16a20 20 0 0 1 -20 -20V{y + 20}a20 20 0 0 1 20 -20z" '
               f'fill="none" stroke="#a9c2ff" stroke-width="2.5" stroke-linejoin="round"/>')
    out.append(f'<path d="M{x + 24} {cy}h{w - 48}a24 24 0 0 1 24 24v{card_h - 48}a24 24 0 0 1 -24 24h-14v26l-34 -26H{x + 24}a24 24 0 0 1 -24 -24V{cy + 24}a24 24 0 0 1 24 -24z" fill="{CARD}"/>')
    base = cy + 16 + pic_h + word_size * 1.12
    for i, ((f, wid, _), lines) in enumerate(zip(WORDS, longs)):
        entry = next(e for e in yaml.safe_load(open(os.path.join(ROOT, "words", f + ".yaml")))["words"] if e["id"] == wid)
        top = y + 20 + (n - len(lines)) * lead / 2 + say_size * 1.02
        width = outline(entry["term"], word_size, 800, "head", -.01)[1]
        g = [text(x + pad, top + k * lead, l, say_size, WHITE) for k, l in enumerate(lines)]
        g.append(picture(wid, entry["art"], x + 16, cy + 16, inner, pic_h))
        g.append(f'<rect class="b" x="{x + pad}" y="{base - 4:g}" width="{width:.0f}" height="5" rx="2.5" fill="{art.ACCENT}"/>')
        g.append(f'<g class="w">{text(x + pad, base, entry["term"], word_size, art.INK, 800, "head", -.01)}</g>')
        delay = f' style="animation-delay:{i * SLOT}s"' if i else ""
        out.append(f'<g class="s{" s0" if not i else ""}"{delay}>{"".join(g)}</g>')
    print(f"{W}x{H}: bubbles end at y={cy + card_h + 26}")
    label = "Speak Engineer. You can only ask for what you can imagine."
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img" aria-label="{label}">'
            f'<style>{"".join(css)}{art.RM}</style>{"".join(out)}</svg>\n')


if __name__ == "__main__":
    pages = {
        "banner.svg": banner(1280, 640, ["You can", "only ask for", "what you", "can imagine."], (60, 254), 96, (60, 92),
                             (708, 44, 520), 27, 285, 54),
        "banner-phone.svg": banner(720, 1080, ["You can only", "ask for what you", "can imagine."], (40, 178), 78, (40, 76),
                                   (40, 382, 640), 34, 330, 66),
    }
    for name, svg in pages.items():
        with open(os.path.join(HERE, name), "w") as fh:
            fh.write(svg)
        print(name, f"{len(svg) / 1024:.0f} KB")
