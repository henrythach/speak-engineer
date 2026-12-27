"""Illustration library for the Speak Engineer deck.

Every card's picture is a small declarative recipe (in words/*.yaml, key `art`)
that this module turns into one self-contained, animated SVG string.
Animations are CSS keyframes inside the SVG, so they work in Anki desktop,
AnkiDroid and AnkiMobile, and they stop under prefers-reduced-motion.

Recipe kinds:
  timeline  events appearing on tracks as a playhead passes; shaded windows
  flow      boxes joined by arrows, with dots travelling along the arrows
  motion    objects moving along tracks with keyframes (easing, springs...)
  scene     free drawing from primitives (phone, button, row, toast, finger...)
  chart     bar series with an optional limit line
  code      abstract code: lines as bars, highlighted, in one or two panels
Any recipe can be wrapped in `panels` to show two pictures side by side.
"""
import hashlib, html, math, re

INK, MUTED, LINE, TRACK, BG = "#1c1917", "#57534e", "#c4beb8", "#dedad5", "#f5f1ea"
ACCENT, ACCENT_DARK, TINT, RED, RED_TINT, GREEN = "#2563eb", "#1d4ed8", "#dbe6fd", "#dc2626", "#fde2e2", "#15803d"
AMBER, AMBER_TINT = "#c2650a", "#fef3c7"
SCRIM, SHADOW = "#57534f", "#a8a29d"  # dark in both modes, unlike the greys next to them
BAR, CODE = "#7b899d", "#b3bfce"  # a chart bar and a line of code that are not highlighted
# Small text needs more contrast than a shape, so coloured text is drawn a shade darker than its tone.
TEXT_SHADES = {ACCENT: ACCENT_DARK, RED: "#b91c1c", GREEN: "#166534", AMBER: "#92400e"}
TONES = {"amber": AMBER, "scrim": SCRIM, "shadow": SHADOW, "ink": INK, "muted": MUTED, "line": LINE, "accent": ACCENT, "red": RED, "green": GREEN, "tint": TINT, "white": "#ffffff"}
FILLS = {"amber": AMBER_TINT, "scrim": SCRIM, "shadow": SHADOW, "ink": INK, "muted": TRACK, "accent": TINT, "red": RED_TINT, "green": "#dcfce7", "white": "#ffffff", "none": "none", "bg": BG}
W = 340
FONTS = {"Inter": "Inter, sans-serif", "heading": "Bricolage Grotesque, Inter, sans-serif"}  # the two bundled fonts
RM = "@media (prefers-reduced-motion: reduce){*{animation:none !important}}"


# The word being illustrated, so its picture can hide it on the question side of a card.
_hide = None


def hide_pattern(term, extra=()):
    """Regex for a term and its short forms: "TTL (time to live)" gives "TTL" and "time to live". `extra` words are hidden too."""
    forms = [re.sub(r"\(.*?\)", "", term)] + [f for g in re.findall(r"\((.*?)\)", term) for f in ([g] if "," not in g else re.findall(r"\w*\d\w*", g))]
    forms += [f for t in forms[:1] if "/" in t for f in t.split("/")]
    words = [re.findall(r"[A-Za-z0-9]+", f) for f in forms]
    words = [w for w in words if len("".join(w)) > 1 and re.search("[A-Za-z]", "".join(w))]
    words = sorted(words + [re.findall(r"[A-Za-z0-9]+", str(e)) for e in extra], key=lambda w: -len(w))
    if not words:
        return None
    return re.compile(r"(?<![A-Za-z0-9])(?:" + "|".join(r"[\s/-]+".join(map(re.escape, w)) for w in words) + r")(?:e?s)?(?![A-Za-z0-9])", re.I)


def blank(s, pattern=None):
    """Swap the hidden word for underscores, keeping line breaks and spacing."""
    pattern = pattern or _hide
    return pattern.sub(lambda m: re.sub(r"[A-Za-z0-9]+", lambda w: "_" * max(2, len(w[0])), m[0]), str(s)) if pattern else str(s)


def esc(s):
    return html.escape(str(s), quote=True)


def tone(t, default=INK):
    return TONES.get(t, t) if t else default


def fill(t, default="#ffffff"):
    return FILLS.get(t, t) if t else default


class Ctx:
    """Collects CSS for one illustration; class names are prefixed per word."""

    def __init__(self, key):
        self.p = "v" + hashlib.md5(key.encode()).hexdigest()[:5]
        self.n = 0
        self.css = []

    def anim(self, frames, L, timing="linear", origin="center", extra=""):
        """frames: list of (percent, css-declarations). Returns a class name."""
        self.n += 1
        c = f"{self.p}{self.n}"
        kf = "".join(f"{p:.2f}%{{{d}}}" for p, d in frames)
        self.css.append(f".{c}{{transform-box:fill-box;transform-origin:{origin};animation:{c} {L}s {timing} infinite{extra}}}@keyframes {c}{{{kf}}}")
        return c

    def raw(self, frames, L, rest):
        """Keyframes in canvas coordinates (no bounding-box origin). `rest` is the pose under reduced motion."""
        self.n += 1
        c = f"{self.p}{self.n}"
        kf = "".join(f"{p:.2f}%{{{d}}}" for p, d in frames)
        self.css.append(f".{c}{{transform-origin:0 0;{rest};animation:{c} {L}s linear infinite}}@keyframes {c}{{{kf}}}")
        return c

    def settle(self, L, start=0.0, axis="Y", origin="bottom"):
        """Calm entrance for bars: always visible, they ease from pale and slightly short to full, then hold."""
        a, b = 100 * start / L, 100 * min(start + 1.1, L * .7) / L
        dim, full = f"opacity:.35;transform:scale{axis}(.9)", f"opacity:1;transform:scale{axis}(1)"
        return self.anim([(0, dim), (a, dim), (b, full), (88, full), (100, dim)], L, "ease-in-out", origin=origin)

    def follow(self, o, L):
        """Ride along a drawn path. The moving element is drawn around (0,0), its contact point with the path."""
        pts = sample_path(o["d"])
        dist = [0.0]
        for (ax, ay), (bx, by) in zip(pts, pts[1:]):
            dist.append(dist[-1] + math.hypot(bx - ax, by - ay))
        total = dist[-1]

        def point(s):
            s = max(0.0, min(total, s))
            k = next((j for j in range(1, len(dist)) if dist[j] >= s), len(dist) - 1)
            f = (s - dist[k - 1]) / ((dist[k] - dist[k - 1]) or 1)
            return tuple(u + (v - u) * f for u, v in zip(pts[k - 1], pts[k]))

        base = o.get("base", 0)  # half the wheelbase: tilts the element so both wheels stay on the ground
        off = o.get("offset", 0)  # distance above the path, for balls that roll on it

        def pose(u):
            s = u * total
            (ax, ay), (bx, by) = point(s - (base or 2)), point(s + (base or 2))
            ang = math.atan2(by - ay, bx - ax)
            x, y = ((ax + bx) / 2, (ay + by) / 2) if base else point(s)
            side = o.get("side", 1)
            x, y = x + off * side * math.sin(ang), y - off * side * math.cos(ang)
            return f"transform:translate({x:.1f}px,{y:.1f}px) rotate({math.degrees(ang) if base else 0:.1f}deg)"

        t0, t1 = o.get("at", [0, 85])
        u0, u1 = o.get("span", [0, 1])
        ease = {"in": lambda t: t * t, "inout": lambda t: t * t * (3 - 2 * t)}.get(o.get("ease"), lambda t: t)
        n = o.get("steps", 36)
        hide = o.get("fade", False)
        fr = [(0, pose(u0) + (";opacity:0" if hide and t0 else ";opacity:1"))]
        if hide and t0:
            fr.append((max(t0 - 4, .1), pose(u0) + ";opacity:0"))
        fr += [(t0 + (t1 - t0) * k / n, pose(u0 + (u1 - u0) * ease(k / n)) + ";opacity:1") for k in range(n + 1)]
        fr += [(95, pose(u1) + ";opacity:1"), (100, pose(u1) + ";opacity:0")] if hide else [(100, pose(u1) + ";opacity:1")]
        return self.raw(fr, L, pose(o.get("rest", u1)))

    def appear(self, t, L, until=None):
        """Faint until time t, then fully visible (until `until`, if given)."""
        fr = [(0, "opacity:.15"), (100 * t / L, "opacity:1")]
        if until is not None:
            fr.append((100 * until / L, "opacity:.15"))
        self.n += 1
        c = f"{self.p}{self.n}"
        kf = "".join(f"{p:.2f}%{{{d}}}" for p, d in fr)
        self.css.append(f".{c}{{animation:{c} {L}s step-end infinite}}@keyframes {c}{{{kf}}}")
        return c

    def preset(self, name, L=2.0, delay=0.0, **o):
        """Named motion presets used by `scene` elements."""
        d = f";animation-delay:{delay}s;animation-fill-mode:backwards" if delay else ""
        if name == "keys":  # own keyframes: [percent, dx, dy, opacity, scale x, scale y]
            fr = []
            for f in o["frames"]:
                pct, dx, dy, op, sx, sy = list(f) + [0, 0, 1, 1, 1][len(f) - 1:]
                fr.append((pct, f"transform:translate({dx}px,{dy}px) scale({sx},{sy});opacity:{op}"))
            return self.anim(fr, L, o.get("ease", "ease-in-out"), origin=o.get("origin", "center"), extra=d)
        if name == "pop" and o.get("at"):  # pops when something reaches it, instead of at the start
            t = 100 * o["at"]
            return self.anim([(0, "transform:scale(1)"), (t, "transform:scale(1)"), (t + 4, "transform:scale(1.08)"), (t + 9, "transform:scale(1)"), (100, "transform:scale(1)")], L, "ease-out", extra=d)
        if name == "pop":
            return self.anim([(0, "transform:scale(.6);opacity:.3"), (10, "transform:scale(1.15);opacity:1"), (20, "transform:scale(1)"), (100, "transform:scale(1)")], L, "ease-out", extra=d)
        if name == "blink":
            return self.anim([(0, "opacity:.2"), (50, "opacity:1"), (100, "opacity:.2")], L, "ease-in-out", extra=d)
        if name == "pulse":
            return self.anim([(0, "opacity:1"), (50, f"opacity:{o.get('dim', .4)}"), (100, "opacity:1")], L, "ease-in-out", extra=d)
        if name == "shake":
            return self.anim([(0, "transform:translate(0,0)"), (10, "transform:translate(-4px,2px)"), (20, "transform:translate(4px,-2px)"), (30, "transform:translate(-3px,1px)"), (40, "transform:translate(0,0)"), (100, "transform:translate(0,0)")], L, extra=d)
        if name == "move":
            dx, dy = o.get("dx", 0), o.get("dy", 0)
            hold = o.get("hold", 15)
            return self.anim([(0, "transform:translate(0,0)"), (100 - hold, f"transform:translate({dx}px,{dy}px)"), (100, f"transform:translate({dx}px,{dy}px)")], L, o.get("ease", "ease-in-out"), extra=d)
        if name == "fadein":
            t = o.get("at", 0.5)
            return self.anim([(0, "opacity:0"), (100 * t, "opacity:0"), (100 * t + o.get("fade", 5), "opacity:1"), (95, "opacity:1"), (100, "opacity:0")], L, extra=d)
        if name == "fadeout":
            t = o.get("at", 0.5)
            return self.anim([(0, "opacity:1"), (100 * t, "opacity:1"), (100 * t + o.get("fade", 8), "opacity:0"), (95, "opacity:0"), (100, "opacity:1")], L, extra=d)
        if name == "grow":
            return self.anim([(0, "transform:scaleX(0)"), (85, "transform:scaleX(1)"), (100, "transform:scaleX(1)")], L, "linear", origin="left", extra=d)
        if name == "shrink":
            return self.anim([(0, "transform:scaleX(1)"), (90, "transform:scaleX(0)"), (100, "transform:scaleX(0)")], L, "linear", origin="left", extra=d)
        if name == "rise":
            return self.settle(max(L, 6), delay)
        if name == "extend":  # the same calm entrance for horizontal bars
            return self.settle(max(L, 6), delay, "X", "left")
        if name == "follow":
            return self.follow(o, L)
        if name in ("swing", "tip") and o.get("pivot"):
            px, py = o["pivot"]
            deg = o.get("deg", 12)
            rot = lambda a: f"transform:translate({px}px,{py}px) rotate({a}deg) translate({-px}px,{-py}px)"
            if name == "tip":  # level, then the right side sinks with a small bounce and stays down
                poses = [(0, 0), (12, 0), (30, deg * 1.2), (40, deg * .85), (48, deg), (88, deg), (100, 0)]
                rest = deg
            else:
                poses = [(0, -deg), (15, -deg), (50, deg), (65, deg), (100, -deg)]
                rest = 0
            # ease between poses by sampling, so the group needs no bounding-box origin
            fr = []
            for (p0, a0), (p1, a1) in zip(poses, poses[1:]):
                fr += [(p0 + (p1 - p0) * k / 6, rot(round(a0 + (a1 - a0) * (k / 6) ** 2 * (3 - k / 3), 2))) for k in range(6 if a0 != a1 else 1)]
            return self.raw(fr + [(100, rot(poses[-1][1]))], L, rot(rest))
        if name == "spin":
            return self.anim([(0, "transform:rotate(0deg)"), (100, "transform:rotate(360deg)")], L, extra=d)
        if name == "press":
            return self.anim([(0, "transform:scale(1)"), (10, "transform:scale(.92)"), (25, "transform:scale(1)"), (100, "transform:scale(1)")], L, extra=d)
        if name == "ripple":
            return self.anim([(0, "transform:scale(.3);opacity:.9"), (40, "transform:scale(1.6);opacity:0"), (100, "transform:scale(1.6);opacity:0")], L, "ease-out", extra=d)
        if name == "shimmer":
            return self.anim([(0, "opacity:1"), (50, "opacity:.45"), (100, "opacity:1")], L, "ease-in-out", extra=d)
        if name == "flash":
            return self.anim([(0, "opacity:0"), (5, "opacity:1"), (15, "opacity:0"), (100, "opacity:0")], L, extra=d)
        if name == "swing":
            return self.anim([(0, "transform:rotate(-12deg)"), (50, "transform:rotate(12deg)"), (100, "transform:rotate(-12deg)")], L, "ease-in-out", extra=d)
        if name == "pull":
            dy, dx = o.get("dy", 30), o.get("dx", 0)
            return self.anim([(0, "transform:translate(0,0)"), (35, f"transform:translate({dx}px,{dy}px)"), (55, f"transform:translate({-dx * .12:.1f}px,{-dy * .12:.1f}px)"), (68, "transform:translate(0,0)"), (100, "transform:translate(0,0)")], L, "ease-out", extra=d)
        if name == "fill":
            return self.anim([(0, "transform:scaleX(0)"), (60, "transform:scaleX(1)"), (100, "transform:scaleX(1)")], L, "linear", origin="left", extra=d)
        raise ValueError(f"unknown preset {name}")


def sample_path(d, n=24):
    """Points along a path of absolute M L Q C S commands."""
    pts, cur, ctrl = [], (0, 0), None
    for cmd, args in re.findall(r"([MLQCS])([^A-Za-z]*)", d):
        v = [float(a) for a in re.findall(r"-?\d+\.?\d*", args)]
        xy = list(zip(v[::2], v[1::2]))
        step = {"M": 1, "L": 1, "Q": 2, "S": 2, "C": 3}[cmd]
        for i in range(0, len(xy), step):
            seg = xy[i:i + step]
            if cmd == "S":
                seg = [(2 * cur[0] - ctrl[0], 2 * cur[1] - ctrl[1]) if ctrl else cur] + seg
            if cmd in "ML":
                pts.append(seg[0])
            else:
                bez = [cur] + seg
                for k in range(1, n + 1):
                    b = bez
                    while len(b) > 1:
                        b = [tuple(p + (q - p) * k / n for p, q in zip(u, w)) for u, w in zip(b, b[1:])]
                    pts.append(b[0])
            ctrl = seg[-2] if cmd in "CS" else None
            cur = seg[-1]
    return pts


def cloud_path(x, y, w=62, h=42):
    """One closed cloud outline: three bumps on a flat base."""
    X, Y = lambda v: f"{x + v * w / 62:.1f}", lambda v: f"{y + v * h / 42:.1f}"
    R = lambda r: f"{r * w / 62:.1f} {r * h / 42:.1f}"
    return (f"M{X(14)} {Y(40)} A{R(12.5)} 0 0 1 {X(13)} {Y(15.5)} A{R(16.5)} 0 0 1 {X(44)} {Y(12)} "
            f"A{R(14.2)} 0 0 1 {X(47)} {Y(40)} Z")


def bubble_path(x, y, w, h, n=9):
    """Closed thought-bubble outline: bumps all the way round an oval."""
    cx_, cy_, rx, ry = x + w / 2, y + h / 2, w / 2 * .84, h / 2 * .82
    p = [(cx_ + rx * math.cos(2 * math.pi * (k + .5) / n + math.pi / 2), cy_ + ry * math.sin(2 * math.pi * (k + .5) / n + math.pi / 2)) for k in range(n)]
    d = f"M{p[0][0]:.1f} {p[0][1]:.1f}"
    for a, b in zip(p, p[1:] + p[:1]):
        r = math.hypot(b[0] - a[0], b[1] - a[1]) * .56
        d += f" A{r:.1f} {r:.1f} 0 0 1 {b[0]:.1f} {b[1]:.1f}"
    return d + " Z"


def text(x, y, s, size=11, color=MUTED, weight=500, anchor="start", cls="", masked=None, font="Inter"):
    masked = blank(s) if masked is None else masked
    if masked != str(s):  # both versions are drawn; CSS shows the blanked one on the question side only
        word, gap = (text(x, y, v, size, color, weight, anchor, f"{cls} {k}".strip(), v, font) for v, k in ((s, "ans"), (masked, "ans-gap")))
        return word + gap
    c = f' class="{cls}"' if cls else ""
    color = TEXT_SHADES.get(color, color)
    return f'<text{c} x="{x:.1f}" y="{y:.1f}" font-family="{FONTS[font]}" font-size="{size}" font-weight="{weight}" fill="{color}" text-anchor="{anchor}">{esc(s)}</text>'


def arrow_head(x2, y2, ang, color, size=7):
    a1, a2 = ang + math.radians(150), ang - math.radians(150)
    return (f'<path d="M{x2 + size * math.cos(a1):.1f} {y2 + size * math.sin(a1):.1f} L{x2:.1f} {y2:.1f} '
            f'L{x2 + size * math.cos(a2):.1f} {y2 + size * math.sin(a2):.1f}" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>')


# ---------------------------------------------------------------- timeline
def timeline(r, cx):
    L = r.get("L", 6.0)
    tracks = r["tracks"]
    x0, x1 = 96, W - 16
    tx = lambda t: x0 + (x1 - x0) * t / L
    rowh = r.get("rowh", 44)
    H = 20 + rowh * len(tracks) + (16 if r.get("axis") else 0)
    s = []
    for i, tr in enumerate(tracks):
        y = 28 + i * rowh
        s.append(text(12, y + 4, tr["label"], 10.5, MUTED, 600))
        s.append(f'<line x1="{x0}" y1="{y}" x2="{x1}" y2="{y}" stroke="{LINE}" stroke-width="2"/>')
        for w in tr.get("windows", []):
            a, b = tx(w["from"]), tx(w["to"])
            s.append(f'<rect x="{a:.1f}" y="{y - 13}" width="{b - a:.1f}" height="26" rx="5" fill="{fill(w.get("tone", "accent"))}" stroke="{tone(w.get("tone", "accent"))}" stroke-width="1.2"/>')
            if w.get("label"):
                s.append(text((a + b) / 2, y - 16, w["label"], 9, tone(w.get("tone", "accent")), 600, "middle"))
        kind = tr.get("kind", "dot")
        col = tone(tr.get("tone", "ink"))
        for t in tr.get("dots", []):
            x = tx(t)
            c = cx.appear(t, L) if r.get("animate", True) else ""
            ca = f' data-mark="" class="{c}"' if c else ""  # faint at first is fine here: check_hidden.py skips it
            if kind == "check":
                s.append(f'<g{ca}><circle cx="{x:.1f}" cy="{y}" r="9" fill="{col}"/><path d="M{x - 4:.1f} {y} L{x - 1:.1f} {y + 4} L{x + 4.5:.1f} {y - 4}" fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round"/></g>')
            elif kind == "cross":
                s.append(f'<g{ca}><circle cx="{x:.1f}" cy="{y}" r="9" fill="{RED}"/><path d="M{x - 4:.1f} {y - 4} L{x + 4:.1f} {y + 4} M{x + 4:.1f} {y - 4} L{x - 4:.1f} {y + 4}" stroke="#fff" stroke-width="2.2" stroke-linecap="round"/></g>')
            elif kind == "heart":
                s.append(f'<path{ca} d="M{x:.1f} {y + 11} L{x - 11:.1f} {y} A7.5 7.5 0 0 1 {x:.1f} {y - 9} A7.5 7.5 0 0 1 {x + 11:.1f} {y} Z" fill="{RED}"/>')
            elif kind == "tick":
                s.append(f'<line{ca} x1="{x:.1f}" y1="{y - 9}" x2="{x:.1f}" y2="{y + 9}" stroke="{col}" stroke-width="3" stroke-linecap="round"/>')
            else:
                s.append(f'<circle{ca} cx="{x:.1f}" cy="{y}" r="6" fill="{col}"/>')
        for lab in tr.get("labels", []):
            s.append(text(tx(lab["t"]), y + 22, lab["text"], 9, MUTED, 500, "middle"))
    if r.get("axis"):
        s.append(text(x0, H - 4, r["axis"], 9, MUTED, 500))
    if r.get("playhead", True):
        c = cx.anim([(0, "transform:translateX(0)"), (100, f"transform:translateX({x1 - x0}px)")], L)
        s.append(f'<line class="{c}" x1="{x0}" y1="10" x2="{x0}" y2="{H - 8}" stroke="{INK}" stroke-width="1.5" opacity=".35"/>')
    return H, "".join(s)


# ---------------------------------------------------------------- flow
def edge_order(edges):
    """Step number for each dotted edge: an edge starts once every edge into its first box has finished."""
    live = [e for e in edges if e.get("dots")]
    out, state = {}, {}
    for e in live:
        out.setdefault(e["from"], []).append(e)
    back = set()

    def walk(n):
        state[n] = 1
        for e in out.get(n, []):
            if state.get(e["to"]) == 1:
                back.add(id(e))  # closes a loop
            elif e["to"] not in state:
                walk(e["to"])
        state[n] = 2

    targets = {e["to"] for e in live}
    for n in [e["from"] for e in live if e["from"] not in targets] + [e["from"] for e in live]:
        if n not in state:
            walk(n)

    def level(e):
        return 1 + max((level(p) for p in live if p["to"] == e["from"] and id(p) not in back), default=0)

    return {id(e): [level(e)] for e in live}


def cylinder(x, y, w, h, fl, stroke, cls=""):
    return f'<g{cls}><path d="M{x} {y + 6} L{x} {y + h - 6} A{w / 2} 6 0 0 0 {x + w} {y + h - 6} L{x + w} {y + 6}" fill="{fl}" stroke="{stroke}" stroke-width="2"/><ellipse cx="{x + w / 2}" cy="{y + 6}" rx="{w / 2}" ry="6" fill="{fl}" stroke="{stroke}" stroke-width="2"/></g>'


DEVICES = ("server", "laptop", "mobile", "tablet", "browser")


def tower(x, w, h):
    """Where a server stands in its space: a tower is narrower than the space, and in the middle of it."""
    tw = min(w, h * .62)
    return x + (w - tw) / 2, tw


def flow(r, cx):
    """`order: true` moves one dot at a time through the steps; `step: 2` or `step: [1, 4]` on an edge sets them by hand, and a negative step travels the arrow backwards."""
    nodes = {n["id"]: n for n in r["nodes"]}
    H = r.get("h", 170)
    L = r.get("L", 2.0)
    s = []
    steps = {id(e): e["step"] if isinstance(e["step"], list) else [e["step"]] for e in r.get("edges", []) if e.get("step")}
    steps = steps or (edge_order(r["edges"]) if r.get("order") else {})
    if steps:  # each step gets its own slot, then a short rest before the loop restarts
        pace = r.get("pace", 0.9)
        L = pace * max(abs(k) for v in steps.values() for k in v) + 1.2
    for n in r["nodes"]:
        n.setdefault("w", 80)
        n.setdefault("h", 40)
    def center(n):
        return n["x"] + n["w"] / 2, n["y"] + n["h"] / 2
    def edge_pt(n, tx_, ty_):
        cx_, cy_ = center(n)
        dx, dy = tx_ - cx_, ty_ - cy_
        if dx == 0 and dy == 0:
            return cx_, cy_
        w = tower(n["x"], n["w"], n["h"])[1] if n.get("shape") == "server" else n["w"]
        sx = (w / 2) / abs(dx) if dx else 1e9
        sy = (n["h"] / 2) / abs(dy) if dy else 1e9
        k = min(sx, sy)
        return cx_ + dx * k, cy_ + dy * k
    for e in r.get("edges", []):
        a, b = nodes[e["from"]], nodes[e["to"]]
        (ax, ay), (bx, by) = center(a), center(b)
        off = e.get("offset", 0)
        first = len(s)
        if off:
            nx, ny = -(by - ay), (bx - ax)
            ln = math.hypot(nx, ny) or 1
            ax, ay, bx, by = ax + nx / ln * off, ay + ny / ln * off, bx + nx / ln * off, by + ny / ln * off
        x1, y1 = edge_pt(a, bx, by) if not off else (ax, ay)
        x2, y2 = edge_pt(b, ax, ay) if not off else (bx, by)
        if off:  # clip offset lines to boxes roughly
            x1, y1 = edge_pt(a, bx, by)[0] if False else x1, y1
        col = tone(e.get("tone", "ink"))
        dash = ' stroke-dasharray="5 4"' if e.get("dashed") else ""
        ang = math.atan2(y2 - y1, x2 - x1)
        gap = 4
        x2g, y2g = x2 - gap * math.cos(ang), y2 - gap * math.sin(ang)
        x1g, y1g = x1 + gap * math.cos(ang), y1 + gap * math.sin(ang)
        if e.get("blocked"):
            s.append(f'<line x1="{x1g:.1f}" y1="{y1g:.1f}" x2="{x2g:.1f}" y2="{y2g:.1f}" stroke="{col}" stroke-width="2"{dash}/>')
            mx, my = (x1g + x2g) / 2, (y1g + y2g) / 2
            s.append(f'<path d="M{mx - 6:.1f} {my - 6:.1f} L{mx + 6:.1f} {my + 6:.1f} M{mx + 6:.1f} {my - 6:.1f} L{mx - 6:.1f} {my + 6:.1f}" stroke="{RED}" stroke-width="3" stroke-linecap="round"/>')
        else:
            s.append(f'<line x1="{x1g:.1f}" y1="{y1g:.1f}" x2="{x2g:.1f}" y2="{y2g:.1f}" stroke="{col}" stroke-width="2"{dash}/>')
            if not e.get("nohead"):
                s.append(arrow_head(x2g, y2g, ang, col))
            if e.get("both"):
                s.append(arrow_head(x1g, y1g, ang + math.pi, col))
        if e.get("label"):
            mx, my = (x1g + x2g) / 2, (y1g + y2g) / 2
            lx, ly = e.get("lx", 0), e.get("ly", -7)
            s.append(text(mx + lx, my + ly, e["label"], 9, tone(e.get("label_tone", "muted")), 600, "middle"))
        if e.get("anim"):  # the line, its head and its label; not the dots
            a = e["anim"]
            c = cx.preset(a["preset"], a.get("L", L), a.get("delay", 0), **{k: v for k, v in a.items() if k not in ("preset", "L", "delay")})
            s[first:] = [f'<g class="{c}">' + "".join(s[first:]) + "</g>"]
        nd = e.get("dots", 0)
        dcol = tone(e.get("dot_tone") or (e.get("tone") if e.get("tone") in ("red", "green", "amber") else "accent"))  # a red, green or amber line has a dot of its own colour
        if id(e) in steps:
            stop = 0.5 if e.get("blocked") else 1.0
            home, there = "transform:translate(0,0)", f"transform:translate({(x2g - x1g) * stop:.1f}px,{(y2g - y1g) * stop:.1f}px)"
            fr = [(0, home + ";opacity:0")]
            for k in sorted(steps[id(e)], key=abs):
                a, b = 100 * (abs(k) - 1) * pace / L, 100 * abs(k) * pace / L
                go, end = (home, there) if k > 0 else (there, home)
                fr += [(a + .05, go + ";opacity:0"), (a + 1, go + ";opacity:1"), (b - 2, end + ";opacity:1"), (b, end + ";opacity:0")]
            c = cx.anim(fr + [(100, home + ";opacity:0")], L)
            s.append(f'<circle class="{c}" cx="{x1g:.1f}" cy="{y1g:.1f}" r="4.5" fill="{dcol}"/>')
        elif nd:
            dur = e.get("dur", L)
            stop = 0.5 if e.get("blocked") else 1.0
            for k in range(nd):
                c = cx.anim([(0, f"transform:translate(0,0);opacity:1"), (80, f"transform:translate({(x2g - x1g) * stop:.1f}px,{(y2g - y1g) * stop:.1f}px);opacity:1"), (100, f"transform:translate({(x2g - x1g) * stop:.1f}px,{(y2g - y1g) * stop:.1f}px);opacity:0")],
                            dur, "linear", extra=f";animation-delay:{k * dur / nd:.2f}s")
                s.append(f'<circle class="{c}" cx="{x1g:.1f}" cy="{y1g:.1f}" r="4.5" fill="{dcol}"/>')
    for n in r["nodes"]:
        first = len(s)
        st = n.get("tone", "white")
        stroke = tone(n.get("stroke", "ink" if st != "red" else "red"))
        shape = n.get("shape", "box")
        cls = ""
        if n.get("anim"):
            a = n["anim"]
            if steps and a["preset"] == "pop":
                arrive = [max(map(abs, steps[id(e)])) for e in r["edges"] if e["to"] == n["id"] and id(e) in steps]
                a = {**a, "L": L, "at": max(arrive) * pace / L} if arrive else a
            cls = f' class="{cx.preset(a["preset"], a.get("L", L), a.get("delay", 0), **{k: v for k, v in a.items() if k not in ("preset", "L", "delay")})}"'
        # a box that moves, pops or fades takes its text along; the pulsing presets only dim the box, so text stays readable
        whole = cls and n["anim"]["preset"] not in ("pulse", "blink", "shimmer")
        if whole:
            s.append(f"<g{cls}>")
            cls = ""
        x, y, w, h = n["x"], n["y"], n["w"], n["h"]
        if shape == "db":
            s.append(cylinder(x, y, w, h, fill(st), stroke, cls))
        elif shape == "circle":
            s.append(f'<circle{cls} cx="{x + w / 2}" cy="{y + h / 2}" r="{min(w, h) / 2}" fill="{fill(st)}" stroke="{stroke}" stroke-width="2"/>')
        elif shape == "pill":
            s.append(f'<rect{cls} x="{x}" y="{y}" width="{w}" height="{h}" rx="{h / 2}" fill="{fill(st)}" stroke="{stroke}" stroke-width="2"/>')
        elif shape == "none":
            pass
        elif shape == "person":  # a stick figure as high as the node, with its label below; `count` draws a small group
            k, many = h / 46, n.get("count", 1)
            col = "ink" if st == "white" else st
            for j in range(many):
                s.append(prim({"p": "person", "x": x + w / 2 + (j - (many - 1) / 2) * 21 * k, "y": y + 8 * k, "s": k, "tone": n.get("stroke", col)}, cx, L))
        elif shape in DEVICES:  # drawn as itself, with its label below
            col = n.get("stroke", "ink" if st == "white" else st)
            s.append(f'<g{cls}>{prim({"p": shape, "x": x, "y": y, "w": w, "h": h, "tone": col, "fill": st}, cx, L)}</g>')
        else:
            dash = ' stroke-dasharray="5 4"' if n.get("dashed") else ""
            s.append(f'<rect{cls} x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{fill(st)}" stroke="{stroke}" stroke-width="2"{dash}/>')
        lines = str(n.get("label", "")).replace("\\n", "\n").split("\n")
        tc = "#ffffff" if st == "ink" else INK
        fs = n.get("size", 11)
        masked = blank("\n".join(lines)).split("\n")
        mid = y + h / 2 + (6 if shape == "db" and len(lines) > 1 else 0)  # below a database's lid
        below = shape == "person" or shape in DEVICES
        if below:
            tc, mid = tone(col), y + h + fs - 1 + (len(lines) - 1) / 2 * (fs + 2)
            if n.get("label_at") == "top":  # when an arrow leaves from the bottom
                mid = y - 10 - (len(lines) - 1) / 2 * (fs + 2)
        for j, ln in enumerate(lines):
            yy = mid + 4 + (j - (len(lines) - 1) / 2) * (fs + 2)
            s.append(text(x + w / 2, yy, ln, fs, tc, 600, "middle", masked=masked[j]))
        if n.get("sub"):
            s.append(text(x + w / 2, y + h + 13 + (len(lines) * (fs + 2) if below else 0), n["sub"], 9, MUTED, 500, "middle"))
        if whole:
            s.append("</g>")
        if n.get("keep"):
            s[first:] = [keep_colors("".join(s[first:]))]
    for nt in r.get("notes", []):
        s.append(text(nt["x"], nt["y"], nt["text"], nt.get("size", 10), tone(nt.get("tone", "muted")), nt.get("weight", 500), nt.get("anchor", "start")))
    s += [prim(el, cx, L) for el in r.get("els", [])]  # scene elements on top, such as a lock on a server
    return H, "".join(s)


# ---------------------------------------------------------------- motion
ONION = .16  # the faint copies of `onion`; where they overlap they add up, so slow parts look denser
CURVES = {"linear": (0, 0, 1, 1), "ease": (.25, .1, .25, 1), "ease-in": (.42, 0, 1, 1), "ease-out": (0, 0, .58, 1), "ease-in-out": (.42, 0, .58, 1)}


def eased(timing, t):
    """How far along (0 to 1) a CSS timing function is after the part `t` of its time."""
    if timing == "step-end":
        return float(t >= 1)
    m = re.fullmatch(r"steps\((\d+)\)", timing)
    if m:
        return math.floor(t * int(m[1]) + 1e-6) / int(m[1])
    x1, y1, x2, y2 = CURVES.get(timing) or map(float, re.findall(r"-?[\d.]+", timing))
    lo, hi = 0.0, 1.0
    for _ in range(30):
        u = (lo + hi) / 2
        lo, hi = (u, hi) if 3 * (1 - u) ** 2 * u * x1 + 3 * (1 - u) * u * u * x2 + u ** 3 < t else (lo, u)
    return 3 * (1 - u) ** 2 * u * y1 + 3 * (1 - u) * u * u * y2 + u ** 3


def trail(frames, timing, times):
    """Where a row is at each of these moments (percent): [(x, y, rotation)], without the ones that repeat."""
    out = []
    fr = [list(f) + [0, 0, 1, 1, 0][len(f) - 1:] for f in frames]
    for t in times:
        a, b = next(((p, q) for p, q in zip(fr, fr[1:]) if p[0] <= t <= q[0]), (fr[-1], fr[-1]))
        e = eased(timing, (t - a[0]) / (b[0] - a[0])) if b[0] > a[0] else 0
        p = tuple(a[k] + (b[k] - a[k]) * e for k in (1, 2, 5))
        if p not in out:
            out.append(p)
    return out


def motion(r, cx):
    """rows: [{label, frames:[[pct, x, y?, sx?, sy?, rot?]], timing, shape, tone}]; `rest`: seconds of standing still in every loop.
    `onion: 10`: faint copies of the shape at 10 equal steps in time, so the movement can be read while it rests; `onion: turns`: only where it turns or stops."""
    move, pause = r.get("L", 2.4), r.get("rest", 0)
    L, lead = move + pause, min(.5, pause)  # a short wait at the start, the rest at the end
    rows = r["rows"]
    rowh = r.get("rowh", 50)
    x0, x1 = r.get("x0", 96), W - 24
    H = r.get("h", 16 + rowh * len(rows))
    s = []
    for i, row in enumerate(rows):
        y = 30 + i * rowh + row.get("dy", 0)
        if row.get("label"):
            s.append(text(12, y + 4, row["label"], 10.5, MUTED, 600))
        if row.get("track", True):
            s.append(f'<line x1="{x0}" y1="{y + 12}" x2="{x1}" y2="{y + 12}" stroke="{LINE}" stroke-width="2"/>')
        for m in row.get("marks", []):
            mx = x0 + (x1 - x0) * m["at"]
            s.append(f'<line x1="{mx:.1f}" y1="{y - 14}" x2="{mx:.1f}" y2="{y + 14}" stroke="{tone(m.get("tone", "muted"))}" stroke-width="1.5" stroke-dasharray="3 3"/>')
            if m.get("label"):
                s.append(text(mx, y - 17, m["label"], 9, MUTED, 600, "middle"))
        span = x1 - x0
        frs = []
        for f in row["frames"]:
            pct, x = f[0], f[1]
            yy = f[2] if len(f) > 2 else 0
            sx = f[3] if len(f) > 3 else 1
            sy = f[4] if len(f) > 4 else 1
            rot = f[5] if len(f) > 5 else 0
            frs.append((pct, f"transform:translate({x * span:.1f}px,{yy}px) scale({sx},{sy}) rotate({rot}deg)"))
        if pause:
            frs = [(0, frs[0][1])] + [(100 * (lead + pct / 100 * move) / L, d) for pct, d in frs] + [(100, frs[-1][1])]
        c = cx.anim(frs, L, row.get("timing", "linear"), origin=row.get("origin", "center"))
        col = tone(row.get("tone", "accent"))
        shp = row.get("shape", "ball")
        if r.get("onion"):
            still = lambda fs: next(f[0] for f, g in zip(reversed(fs), [*reversed(fs[:-1]), None]) if not g or f[1:] != g[1:])  # when a row stops moving
            end = max(still(q["frames"]) for q in rows)
            times = [f[0] for f in row["frames"]] if r["onion"] == "turns" else [end * k / r["onion"] for k in range(r["onion"] + 1)]
            for x, yy, rot in trail(row["frames"], row.get("timing", "linear"), times):
                cxx, cyy = x0 + x * span, y + yy
                s.append(f'<rect x="{cxx - 10:.1f}" y="{cyy - 10:.1f}" width="20" height="20" rx="4" fill="{col}" opacity="{ONION}" transform="rotate({rot:.0f} {cxx:.1f} {cyy:.1f})"/>' if shp == "box"
                         else f'<circle cx="{cxx:.1f}" cy="{cyy:.1f}" r="10" fill="{col}" opacity="{ONION}"/>')
        if shp == "box":
            s.append(f'<rect class="{c}" x="{x0 - 10}" y="{y - 10}" width="20" height="20" rx="4" fill="{col}"/>')
        elif shp == "bar":
            s.append(f'<rect class="{c}" x="{x0 - 3}" y="{y - 14}" width="6" height="26" rx="3" fill="{col}"/>')
        else:
            s.append(f'<circle class="{c}" cx="{x0}" cy="{y}" r="10" fill="{col}"/>')
        if row.get("note"):
            s.append(text(x1, y + row.get("note_dy", 28), row["note"], 9, MUTED, 500, "end"))
    return H, "".join(s)


# ---------------------------------------------------------------- scene primitives
def scene(r, cx):
    H = r.get("h", 180)
    L = r.get("L", 2.4)
    cx.steps = r.get("steps") or last_step(r["els"])
    s = []
    for el in r["els"]:
        s.append(prim(el, cx, L))
    return H, "".join(s)


def keep_colors(svg):
    """Writes colours as rgb(), which the dark mode selectors in style.css do not match."""
    return re.sub(r'"#([0-9a-f]{3}|[0-9a-f]{6})"', lambda m: '"rgb({},{},{})"'.format(*(int(x, 16) for x in re.findall("..", m[1] if len(m[1]) == 6 else "".join(c * 2 for c in m[1])))), svg)


FAINT = .4  # what is still to come, or already thrown away: pale, but readable


def last_step(els):
    return max((max(e.get("step", 0), e.get("drop", 0), last_step(e.get("els", []))) for e in els), default=0)


def in_steps(el, cx, L):
    """`step: 2` starts an element faint and fills it in at step 2. `drop: 2` fades a full one at step 2, for what is ruled out."""
    slot = min(62 / cx.steps, 20)  # the finished picture then stays for at least a third of the loop
    kind = "step" if el.get("step") else "drop"
    before, after = (FAINT, 1) if kind == "step" else (1, FAINT)
    t = 6 + (el[kind] - 1) * slot
    c = cx.anim([(0, f"opacity:{before}"), (t, f"opacity:{before}"), (t + 3, f"opacity:{after}"), (96, f"opacity:{after}"), (100, f"opacity:{before}")], L)
    rest = f' opacity="{FAINT}"' if kind == "drop" else ""  # with reduced motion the finished picture shows
    return f'<g class="{c}"{rest}>{prim({k: v for k, v in el.items() if k != kind}, cx, L)}</g>'


def runner(el, cx, L, col):
    """`dot: true` on an arrow, a line or a path: a small dot travels along each stroke, to show the direction."""
    out = ""
    for d in re.findall(r"M[^M]*", el.get("d") or f'M{el["x"]} {el["y"]} L{el["x2"]} {el["y2"]}'):
        c = cx.preset("follow", el.get("dot_L", L), d=d.strip(), fade=True, at=[5, 85], steps=24 if el.get("d") else 1)
        out += f'<circle data-mark="" class="{c}" cx="0" cy="0" r="{el.get("dot_r", 4)}" fill="{col}"/>'
    return out


def prim(el, cx, L):
    if el.get("side"):  # shown only on the answer side, or only on the question side, of a card
        return f'<g class="{ {"answer": "ans", "question": "ans-gap"}[el["side"]] }">{prim({**el, "side": None}, cx, L)}</g>'
    if el.get("step") or el.get("drop"):
        return in_steps(el, cx, L)
    if el.get("onion"):  # a faint copy of something that moves, where it was a moment ago
        return f'<g opacity="{ONION * 1.4:.2f}">{prim({**el, "onion": False}, cx, L)}</g>'
    if el.get("keep"):  # the exact colour is the lesson: the same in light and dark mode
        return keep_colors(prim({**el, "keep": False}, cx, L))
    p = el["p"]
    if p == "group":  # several elements that move as one; `clip: [x, y, w, h]` hides what leaves that window
        body = "".join(prim(e, cx, L) for e in el["els"])
        if el.get("anim"):
            a = el["anim"]
            c = cx.preset(a["preset"], a.get("L", L), a.get("delay", 0), **{k: v for k, v in a.items() if k not in ("preset", "L", "delay")})
            body = f'<g class="{c}">{body}</g>'
        if el.get("clip"):
            cx.n += 1
            i, (a, b, c, d) = f"{cx.p}{cx.n}", el["clip"]
            body = f'<clipPath id="{i}"><rect x="{a}" y="{b}" width="{c}" height="{d}" rx="{el.get("rx", 0)}"/></clipPath><g clip-path="url(#{i})">{body}</g>'
        return body
    x, y = el.get("x", 0), el.get("y", 0)
    w, h = el.get("w", 40), el.get("h", 20)
    cls = ""
    if el.get("anim"):
        a = el["anim"]
        if a["preset"] == "pulse" and (p == "text" or el.get("label")):
            a = {"dim": .85, **a}  # words stay readable while they pulse
        cls = cx.preset(a["preset"], a.get("L", L), a.get("delay", 0), **{k: v for k, v in a.items() if k not in ("preset", "L", "delay")})
    ca = f' class="{cls}"' if cls else ""
    label_cls = cls
    col = tone(el.get("tone", "ink"))
    fl = fill(el.get("fill", "white"))
    lab = el.get("label", "")
    out = ""
    if p == "phone":
        out = (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="16" fill="#fff" stroke="{INK}" stroke-width="2.5"/>'
               f'<rect x="{x + w / 2 - 14}" y="{y + 7}" width="28" height="5" rx="2.5" fill="{INK}"/>')
    elif p == "window":
        out = (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="#fff" stroke="{INK}" stroke-width="2"/>'
               f'<line x1="{x}" y1="{y + 16}" x2="{x + w}" y2="{y + 16}" stroke="{INK}" stroke-width="1.5"/>'
               + "".join(f'<circle cx="{x + 9 + 8 * k}" cy="{y + 8}" r="2.5" fill="{LINE}"/>' for k in range(3))
               + (text(x + w / 2, y + 11.5, lab, 8.5, MUTED, 600, "middle") if lab else ""))
        lab = ""
    elif p in ("box", "button", "field", "chip"):
        rx = min({"box": 8, "button": 8, "field": 5, "chip": h / 2}[p], w / 2, h / 2)  # more would turn a thin bar into a lens
        if p == "button" and el.get("fill") is None:
            fl = ACCENT
        dash = ' stroke-dasharray="5 4"' if el.get("dashed") else ""
        sw = 0 if (p == "button" and el.get("fill") is None) else 1.8
        out = f'<rect{ca} x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fl}" stroke="{tone(el.get("stroke", "line" if p == "field" else "ink"))}" stroke-width="{sw}"{dash}/>'
        if lab:
            tc = "#ffffff" if (p == "button" and el.get("fill") is None) or el.get("fill") == "ink" else INK
            al = "start" if p == "field" else "middle"
            tx_ = x + 8 if p == "field" else x + w / 2
            out += text(tx_, y + h / 2 + el.get("size", 11) * .364, lab, el.get("size", 11), tone(el.get("text_tone"), tc) if el.get("text_tone") else tc, 600, al)
        lab = ""
        if cls:
            out = f'<g class="{cls}">{out.replace(ca, "", 1)}</g>'
            cls = ""
    elif p == "row":  # list row: avatar + two bars
        out = (f'<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="{fl}"/>'
               f'<circle cx="{x + 14}" cy="{y + h / 2}" r="{min(9, h / 2 - 3)}" fill="{fill(el.get("avatar", "muted"))}"/>'
               f'<rect x="{x + 30}" y="{y + h / 2 - 7}" width="{w * .5}" height="5" rx="2.5" fill="{LINE}"/>'
               f'<rect x="{x + 30}" y="{y + h / 2 + 2}" width="{w * .32}" height="5" rx="2.5" fill="{TRACK}"/></g>')
        cls = ""
    elif p == "bars":  # stacked placeholder lines
        n = el.get("n", 3)
        out = f'<g{ca}>' + "".join(f'<rect x="{x}" y="{y + k * (h / n)}" width="{w * (1 - .18 * (k % 3))}" height="{max(3, h / n - 5)}" rx="2.5" fill="{fill(el.get("fill", "muted"))}"/>' for k in range(n)) + "</g>"
        cls = ""
    elif p == "text":
        out = text(x, y, lab, el.get("size", 11), tone(el.get("tone", "muted")), el.get("weight", 600), el.get("anchor", "start"), cls, font=el.get("font", "Inter"))
        lab = ""
        cls = ""
    elif p == "line":
        dash = ' stroke-dasharray="5 4"' if el.get("dashed") else ""
        out = f'<line{ca} x1="{x}" y1="{y}" x2="{el["x2"]}" y2="{el["y2"]}" stroke="{col}" stroke-width="{el.get("sw", 2)}"{dash} stroke-linecap="round"/>'
        cls = ""
    elif p == "arrow":
        x2, y2 = el["x2"], el["y2"]
        ang = math.atan2(y2 - y, x2 - x)
        dash = ' stroke-dasharray="5 4"' if el.get("dashed") else ""
        out = f'<g{ca}><line x1="{x}" y1="{y}" x2="{x2}" y2="{y2}" stroke="{col}" stroke-width="2"{dash}/>{arrow_head(x2, y2, ang, col)}</g>'
        cls = ""
    elif p == "path":
        out = f'<path d="{el["d"]}" fill="{fill(el.get("fill", "none"))}" stroke="{col}" stroke-width="{el.get("sw", 2)}" stroke-linecap="round" stroke-linejoin="round"{" stroke-dasharray=\"5 4\"" if el.get("dashed") else ""}/>'
        if el.get("head"):  # arrowhead at the end of each stroke in the path
            for sub in re.findall(r"M[^M]*", el["d"]):
                sp = sample_path(sub)
                (bx, by) = sp[-1]
                near = len(sp) > 1 and math.dist(sp[-2], sp[-1]) >= 8  # a straight last leg: aim along it, not across its corner
                ax, ay = sp[-2] if near else sp[max(-4, -len(sp))]
                out += arrow_head(bx, by, math.atan2(by - ay, bx - ax), col, el.get("head_size", 8))
        if cls:
            out = f'<g{ca}>{out}</g>'
        cls = ""
    elif p == "morph":  # `from` and `to` are lists of polygons with matching corners; drawn as a short flipbook
        n, pts = 16, lambda t: "".join("M" + " L".join(f"{a + (c - a) * t:.1f} {b + (d - b) * t:.1f}" for (a, b), (c, d) in zip(f, g)) + " Z" for f, g in zip(el["from"], el["to"]))
        for k in range(n + 1):
            t = k / n
            on, off_, back = 30 + 20 * t, 30 + 20 * (k + 1) / n, 80 + 20 * (1 - t) - 20 / n
            if k == 0:
                fr = [(0, "opacity:1"), (30 + 20 / n, "opacity:0"), (100 - 20 / n, "opacity:1")]
            elif k == n:
                fr = [(0, "opacity:0"), (on, "opacity:1"), (80, "opacity:0")]
            else:
                fr = [(0, "opacity:0"), (on, "opacity:1"), (off_, "opacity:0"), (back, "opacity:1"), (back + 20 / n, "opacity:0")]
            cx.n += 1
            c = f"{cx.p}{cx.n}"
            cx.css.append(f".{c}{{opacity:{int(k == n)};animation:{c} {L}s step-end infinite}}@keyframes {c}{{" + "".join(f"{q:.2f}%{{{d}}}" for q, d in fr) + "}")
            out += f'<path class="{c}" d="{pts(t * t * (3 - 2 * t))}" fill="{col}" stroke="{col}" stroke-width="1" stroke-linejoin="round"/>'
        cls = ""
    elif p == "gradient":  # a smooth blend; `stops` are [percent, color] or [percent, color, opacity], `dir: y` runs downwards. Same in both modes.
        cx.n += 1
        i, (x2, y2) = f"{cx.p}{cx.n}", (0, 1) if el.get("dir") == "y" else (1, 0)
        out = (f'<linearGradient id="{i}" x1="0" y1="0" x2="{x2}" y2="{y2}">'
               + "".join(f'<stop offset="{st[0]}%" stop-color="{st[1]}" stop-opacity="{st[2] if len(st) > 2 else 1}"/>' for st in el["stops"])
               + f'</linearGradient><rect{ca} x="{x}" y="{y}" width="{w}" height="{h}" rx="{el.get("rx", 0)}" fill="url(#{i})"/>')
        cls = ""
    elif p == "loop":  # circular arrow, clockwise from `start` degrees (0 = right, 90 = down) through `sweep`
        r, a0, sw = el.get("r", 30), el.get("start", -60), el.get("sweep", 290)
        pt = lambda a: (x + r * math.cos(math.radians(a)), y + r * math.sin(math.radians(a)))
        (ax, ay), (bx, by) = pt(a0), pt(a0 + sw)
        size = el.get("head_size", 9)
        ang = math.radians(a0 + sw + 90) - size / (2 * r)
        out = (f'<g{ca}><path d="M{ax:.1f} {ay:.1f} A{r} {r} 0 {int(sw > 180)} 1 {bx:.1f} {by:.1f}" fill="none" stroke="{col}" stroke-width="{el.get("sw", 2.5)}" stroke-linecap="round"/>'
               f'{arrow_head(bx, by, ang, col, size)}</g>')
        cls = ""
    elif p == "dot":
        out = f'<circle{ca} cx="{x}" cy="{y}" r="{el.get("r", 6)}" fill="{col}"/>'
        cls = ""
    elif p == "ring":
        out = f'<circle{ca} cx="{x}" cy="{y}" r="{el.get("r", 12)}" fill="none" stroke="{col}" stroke-width="{el.get("sw", 2)}"{" stroke-dasharray=\"4 3\"" if el.get("dashed") else ""}/>'
        cls = ""
    elif p in ("check", "cross"):  # the mark grows with its circle, and shrinks when it would run off a small one
        k = el.get("r", 10) / 10
        k = k if k < .8 else max(1, k)
        strokes = [[(-4.5, 0), (-1, 4.5), (5, -4.5)]] if p == "check" else [[(-4, -4), (4, 4)], [(4, -4), (-4, 4)]]
        d = " ".join("M" + " L".join(f"{x + a * k:g} {y + b * k:g}" for a, b in pts) for pts in strokes)
        c = tone(el.get("tone", "accent")) if p == "check" else RED
        out = f'<g{ca}><circle cx="{x}" cy="{y}" r="{el.get("r", 10)}" fill="{c}"/><path d="{d}" fill="none" stroke="#fff" stroke-width="{2.4 * k:g}" stroke-linecap="round"/></g>'
        cls = ""
    elif p == "finger":  # simple fingertip marker
        out = f'<g{ca}><circle cx="{x}" cy="{y}" r="11" fill="{INK}" opacity=".12"/><circle cx="{x}" cy="{y}" r="6" fill="{INK}" opacity=".55"/></g>'
        cls = ""
    elif p == "cursor":
        out = f'<path{ca} d="M{x} {y} L{x} {y + 16} L{x + 4.5} {y + 12} L{x + 8} {y + 19} L{x + 10.5} {y + 18} L{x + 7} {y + 11} L{x + 12} {y + 11} Z" fill="{INK}" stroke="#fff" stroke-width="1"/>'
        cls = ""
    elif p == "person":  # (x, y) is the centre of the head. `s` is the size; `pose: sit` bends the knees, `pose: desk` leaves the legs out; `reach: [x, y]` puts a hand there
        k = el.get("s", 1)
        n = lambda v: f"{v:.1f}".rstrip("0").rstrip(".")
        X, Y = (lambda d: n(x + d * k)), (lambda d: n(y + d * k))
        legs = {"desk": "",
                "sit": f" M{X(-8)} {Y(42)} L{X(-8)} {Y(29)} L{X(0)} {Y(26)} L{X(8)} {Y(29)} L{X(8)} {Y(42)}",
                }.get(el.get("pose"), f" M{X(0)} {Y(26)} L{X(-7)} {Y(38)} M{X(0)} {Y(26)} L{X(7)} {Y(38)}")
        sw = n(el.get("sw", max(1.3, 2 * k ** .5)))
        hands = [(x - 9 * k, y + 20 * k), (x + 9 * k, y + 20 * k)]
        if el.get("reach"):  # the hand on that side goes to this point
            hands[el["reach"][0] > x] = el["reach"]
        out = (f'<g{ca}><circle cx="{n(x)}" cy="{n(y)}" r="{n(7 * k)}" fill="none" stroke="{col}" stroke-width="{sw}"/>'
               f'<path d="M{X(0)} {Y(7)} L{X(0)} {Y(26)} M{X(0)} {Y(13)} L{n(hands[0][0])} {n(hands[0][1])} M{X(0)} {Y(13)} L{n(hands[1][0])} {n(hands[1][1])}{legs}" stroke="{col}" stroke-width="{sw}" fill="none" stroke-linecap="round" stroke-linejoin="round"/></g>')
        cls = ""
    elif p == "server":  # a tower: two drive slots, a light, and air vents
        x, w = tower(x, w, h)
        sw, lit = max(1.3, min(2.4, h * .037)), col if el.get("tone") in ("red", "muted") else ACCENT
        out = (f'<g{ca}><rect x="{x:.1f}" y="{y}" width="{w:.1f}" height="{h}" rx="{h * .065:.1f}" fill="{fl}" stroke="{col}" stroke-width="2"/>'
               + "".join(f'<rect x="{x + w * .18:.1f}" y="{y + h * k:.1f}" width="{w * .64:.1f}" height="{h * .13:.1f}" rx="1" fill="{fl}" stroke="{col}" stroke-width="{sw:.1f}"/>' for k in (.12, .31))
               + f'<circle cx="{x + w / 2:.1f}" cy="{y + h * .58:.1f}" r="{max(2, h * .06):.1f}" fill="{lit}"/>'
               + "".join(f'<line x1="{x + w * .24:.1f}" y1="{y + h * k:.1f}" x2="{x + w * .76:.1f}" y2="{y + h * k:.1f}" stroke="{col}" stroke-width="{sw:.1f}" stroke-linecap="round"/>' for k in (.74, .82, .9)) + "</g>")
        cls = ""
    elif p == "laptop":  # the screen, and a wider base under it; (x, y, w, h) holds both
        b, i = max(4, h * .13), w * .11
        out = (f'<g{ca}><rect x="{x + i:.1f}" y="{y}" width="{w - 2 * i:.1f}" height="{h - b:.1f}" rx="4" fill="{fl}" stroke="{col}" stroke-width="2"/>'
               f'<path d="M{x} {y + h - b:.1f} L{x + w} {y + h - b:.1f} L{x + w - b:.1f} {y + h} L{x + b:.1f} {y + h} Z" fill="{col}" stroke="{col}" stroke-width="2" stroke-linejoin="round"/></g>')
        cls = ""
    elif p in ("mobile", "tablet"):  # small devices; `phone` is the big one that holds a screen design
        out = (f'<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{min(w, h) * .16:.1f}" fill="{fl}" stroke="{col}" stroke-width="2"/>'
               + (f'<line x1="{x + w * .36:.1f}" y1="{y + h - 5:.1f}" x2="{x + w * .64:.1f}" y2="{y + h - 5:.1f}" stroke="{col}" stroke-width="2" stroke-linecap="round"/>' if p == "mobile" else
                  f'<circle cx="{x + w / 2}" cy="{y + h - 5:.1f}" r="1.8" fill="{col}"/>') + "</g>")
        cls = ""
    elif p == "browser":  # a small browser window, for a browser as a thing; `window` is the big one with a page in it
        out = (f'<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="5" fill="{fl}" stroke="{col}" stroke-width="2"/>'
               f'<line x1="{x}" y1="{y + 11}" x2="{x + w}" y2="{y + 11}" stroke="{col}" stroke-width="1.5"/>'
               + "".join(f'<circle cx="{x + 7 + 6 * k}" cy="{y + 5.8}" r="1.8" fill="{LINE}"/>' for k in range(3))
               + "".join(f'<line x1="{x + 8}" y1="{y + 19 + 7 * k}" x2="{x + w * f:.1f}" y2="{y + 19 + 7 * k}" stroke="{LINE}" stroke-width="2.5" stroke-linecap="round"/>' for k, f in enumerate((.8, .55)[:max(0, int((h - 14) / 8))])) + "</g>")
        cls = ""
    elif p == "db":  # a database, with its label inside
        out = cylinder(x, y, w, h, fl, col, ca) + (text(x + w / 2, y + h / 2 + 7, lab, el.get("size", 11), INK, 600, "middle") if lab else "")
        lab = cls = ""
    elif p == "cloud":
        out = f'<path{ca} d="{cloud_path(x, y, el.get("w", 62), el.get("h", 42))}" fill="#fff" stroke="{col}" stroke-width="2" stroke-linejoin="round"/>'
        cls = ""
    elif p == "thought":  # thought bubble; `tail: [x, y]` is where the small bubbles lead (the thinker's head)
        w, h = el.get("w", 84), el.get("h", 54)
        out = f'<path d="{bubble_path(x, y, w, h)}" fill="#fff" stroke="{col}" stroke-width="2" stroke-linejoin="round"/>'
        if el.get("tail"):
            (sx, sy), (ex, ey) = (x + w / 2, y + h), el["tail"]
            out += "".join(f'<circle cx="{sx + (ex - sx) * f:.1f}" cy="{sy + (ey - sy) * f:.1f}" r="{r}" fill="#fff" stroke="{col}" stroke-width="2"/>' for f, r in ((.35, 4), (.85, 2.5)))
        out = f'<g{ca}>{out}</g>'
        cls = ""
    elif p == "heart":
        out = f'<path{ca} d="M{x} {y + 12} L{x - 11} {y + 1} A7.5 7.5 0 0 1 {x} {y - 8} A7.5 7.5 0 0 1 {x + 11} {y + 1} Z" fill="{tone(el.get("tone", "red"))}"/>'
        cls = ""
    elif p == "toast":
        out = (f'<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{INK}"/>'
               + text(x + 10, y + h / 2 + 4, lab, 10.5, "#fff", 500)
               + (text(x + w - 10, y + h / 2 + 4, el["action"], 10.5, "#93b4f8", 700, "end") if el.get("action") else "") + "</g>")
        lab = ""
        cls = ""
    elif p == "spinner":
        c = cx.preset("spin", 1.0)
        out = f'<g class="{c}"><circle cx="{x}" cy="{y}" r="{el.get("r", 10)}" fill="none" stroke="{LINE}" stroke-width="3"/><path d="M{x} {y - el.get("r", 10)} A{el.get("r", 10)} {el.get("r", 10)} 0 0 1 {x + el.get("r", 10)} {y}" fill="none" stroke="{ACCENT}" stroke-width="3" stroke-linecap="round"/></g>'
    elif p == "toggle":
        on = el.get("on", True)
        out = f'<g{ca}><rect x="{x}" y="{y}" width="36" height="20" rx="10" fill="{ACCENT if on else LINE}"/><circle cx="{x + (26 if on else 10)}" cy="{y + 10}" r="7" fill="#fff"/></g>'
        cls = ""
    elif p == "lock":
        out = f'<g{ca}><rect x="{x - 9}" y="{y}" width="18" height="14" rx="3" fill="{col}"/><path d="M{x - 5} {y} L{x - 5} {y - 5} A5 5 0 0 1 {x + 5} {y - 5} L{x + 5} {y}" fill="none" stroke="{col}" stroke-width="2.2"/></g>'
        cls = ""
    elif p == "key":
        out = f'<g{ca}><circle cx="{x}" cy="{y}" r="6" fill="none" stroke="{col}" stroke-width="2.2"/><path d="M{x + 6} {y} L{x + 20} {y} M{x + 16} {y} L{x + 16} {y + 5} M{x + 20} {y} L{x + 20} {y + 5}" stroke="{col}" stroke-width="2.2" stroke-linecap="round"/></g>'
        cls = ""
    elif p == "doc":
        out = (f'<g{ca}><path d="M{x} {y} L{x + w - 10} {y} L{x + w} {y + 10} L{x + w} {y + h} L{x} {y + h} Z" fill="#fff" stroke="{col}" stroke-width="2"/>'
               + "".join(f'<line x1="{x + 6}" y1="{y + 14 + k * 8}" x2="{x + w - 8 - (k % 2) * 8}" y2="{y + 14 + k * 8}" stroke="{LINE}" stroke-width="2"/>' for k in range(int((h - 18) / 8))) + "</g>")
        cls = ""
    else:
        raise ValueError(f"unknown primitive {p}")
    if el.get("dot") and p in ("arrow", "line", "path"):
        out += runner(el, cx, L, col)
    if cls:
        out = f'<g class="{cls}">{out}</g>'
    if lab:
        out += text(x + w / 2, y + h + 14, lab, 9.5, MUTED, 600, "middle", label_cls)
    return out


# ---------------------------------------------------------------- chart
def chart(r, cx):
    vals = r["values"]
    H = r.get("h", 140)
    L = max(r.get("L", 0), 6)  # slow loop: the bars settle in, then hold still for most of it
    x0, x1, base, top = 24, W - 14, H - 24, 22
    n = len(vals)
    step = min(r.get("stagger", 0), 1.8 / max(n - 1, 1))  # left to right, all in place within about 3 s
    bw = (x1 - x0) / n
    vmax = r.get("max", max(vals) * 1.1 or 1)
    s = [f'<line x1="{x0}" y1="{base}" x2="{x1}" y2="{base}" stroke="{LINE}" stroke-width="1.5"/>']
    if r.get("limit") is not None:
        ly = base - (base - top) * r["limit"] / vmax
        s.append(f'<line x1="{x0}" y1="{ly:.1f}" x2="{x1}" y2="{ly:.1f}" stroke="{RED}" stroke-width="1.5" stroke-dasharray="4 4"/>')
        if r.get("limit_at") == "start":
            s.append(text(x0, ly - 5, r.get("limit_label", "limit"), 9, RED, 600))
        else:
            s.append(text(x1, ly - 5, r.get("limit_label", "limit"), 9, RED, 600, "end"))
    hl = set(r.get("highlight", []))
    for i, v in enumerate(vals):
        hgt = (base - top) * v / vmax
        col = ACCENT if (i in hl or r.get("tone") == "accent") else BAR
        c = cx.settle(L, i * step) if r.get("animate", True) else ""
        ca = f' class="{c}"' if c else ""
        s.append(f'<rect{ca} x="{x0 + i * bw + bw * .15:.1f}" y="{base - hgt:.1f}" width="{bw * .7:.1f}" height="{max(hgt, 1):.1f}" rx="2" fill="{col}"/>')
    if r.get("xlabel"):
        s.append(text(x0, H - 8, r["xlabel"], 9, MUTED, 500))
    for lb in r.get("labels", []):
        s.append(text(x0 + (lb["i"] + .5) * bw, H - 8, lb["text"], 9, MUTED, 600, "middle"))
    return H, "".join(s)


# ---------------------------------------------------------------- code
def code(r, cx):
    panels = r["panels"]
    L = r.get("L", 2.4)
    n = len(panels)
    gap = 12
    pw = (W - 16 - gap * (n - 1)) / n
    maxl = max(len(p["lines"]) for p in panels)
    H = 40 + maxl * 14 + 12
    s = []
    for k, pnl in enumerate(panels):
        x = 8 + k * (pw + gap)
        s.append(f'<rect x="{x:.1f}" y="22" width="{pw:.1f}" height="{H - 26}" rx="8" fill="#fff" stroke="{LINE}" stroke-width="1.5"/>')
        if pnl.get("title"):
            s.append(text(x + 2, 14, pnl["title"], 10, tone(pnl.get("title_tone", "muted")), 700))
        for i, ln in enumerate(pnl["lines"]):
            if isinstance(ln, (int, float)):
                ln = {"w": ln}
            ind = ln.get("i", 0) * 12
            yy = 34 + i * 14
            if ln.get("gap"):
                continue
            col = {"accent": ACCENT, "red": RED, "green": GREEN, "ink": INK, "muted": CODE}.get(ln.get("tone", "muted"))
            ww = (pw - 22 - ind) * ln.get("w", .7)
            cls = ""
            if ln.get("anim"):
                a = ln["anim"]
                cls = f' class="{cx.preset(a["preset"], a.get("L", L), a.get("delay", 0), **{q: v for q, v in a.items() if q not in ("preset", "L", "delay")})}"'
            if ln.get("hl"):
                s.append(f'<rect{cls} x="{x + 4:.1f}" y="{yy - 4}" width="{pw - 8:.1f}" height="13" rx="3" fill="{fill(ln["hl"])}"/>')
                cls = ""
            s.append(f'<rect{cls} x="{x + 11 + ind:.1f}" y="{yy}" width="{max(ww, 8):.1f}" height="6" rx="3" fill="{col}"/>')
            if ln.get("label"):
                s.append(text(x + 14 + ind + max(ww, 8), yy + 6, ln["label"], 8.5, tone(ln.get("label_tone", "muted")), 600))
    return H, "".join(s)


# ---------------------------------------------------------------- frames (animation frame strip)
def frames(r, cx):
    angles = r.get("angles", [-70, -45, -20, 5, 30, 55, 75, 85])
    n = len(angles)
    L = r.get("L", 3.2)
    frozen, flash = set(r.get("frozen", [])), set(r.get("flash", []))
    bw, gap, x0, y0, h = 34, 6, 12, 26, 60
    s = []
    for i, a in enumerate(angles):
        x = x0 + i * (bw + gap)
        fz, fl = i in frozen, i in flash
        bg = INK if fl else (TINT if fz else "#fff")
        st = INK if fl else (ACCENT if fz else LINE)
        s.append(f'<rect x="{x}" y="{y0}" width="{bw}" height="{h}" rx="5" fill="{bg}" stroke="{st}" stroke-width="1.8"/>')
        cx_, cy_ = x + bw / 2, y0 + h - 12
        rr = math.radians(a - 90)
        ln = min(26, (bw / 2 - 4) / max(abs(math.cos(rr)), .01))  # stays inside its own frame
        col = "#fff" if fl else (ACCENT if fz else INK)
        s.append(f'<line x1="{cx_}" y1="{cy_}" x2="{cx_ + ln * math.cos(rr):.1f}" y2="{cy_ + ln * math.sin(rr):.1f}" stroke="{col}" stroke-width="3" stroke-linecap="round"/>')
        s.append(text(cx_, y0 + h + 14, str(i + 1), 9, MUTED, 600, "middle"))
    if frozen:
        a, b = min(frozen), max(frozen)
        s.append(text(x0 + (a + b + 1) * (bw + gap) / 2 - gap / 2, y0 - 8, r.get("frozen_label", "same frame, held"), 9.5, ACCENT_DARK, 700, "middle"))
    if flash:
        i = min(flash)
        s.append(text(x0 + i * (bw + gap) + bw / 2, y0 - 8, r.get("flash_label", "flash"), 9.5, INK, 700, "middle"))
    steps = "".join(f"{100 * i / n:.2f}%{{transform:translateX({i * (bw + gap)}px)}}" for i in range(n))
    cx.n += 1
    c = f"{cx.p}{cx.n}"
    cx.css.append(f".{c}{{animation:{c} {L}s step-end infinite}}@keyframes {c}{{{steps}}}")
    s.append(f'<rect class="{c}" x="{x0 - 3}" y="{y0 - 3}" width="{bw + 6}" height="{h + 6}" rx="7" fill="none" stroke="{INK}" stroke-width="2"/>')
    return y0 + h + 24, "".join(s)


KINDS = {"timeline": timeline, "flow": flow, "motion": motion, "scene": scene, "chart": chart, "code": code, "frames": frames}


def render_inner(r, cx):
    if "panels" in r and r.get("kind") == "split":
        # two sub-recipes side by side, each scaled to half width
        parts, H = [], 0
        subs = []
        for k, sub in enumerate(r["panels"]):
            h, body = KINDS[sub["kind"]](sub, cx)
            subs.append((h, body, sub.get("title")))
            H = max(H, h)
        sc = (W - 12) / 2 / W
        for k, (h, body, title) in enumerate(subs):
            ox = k * (W / 2 + 6)
            parts.append(f'<g transform="translate({ox:.1f} 18) scale({sc:.3f})">{body}</g>')
            if title:
                parts.append(text(ox + 4, 12, title, 10, tone(r.get("title_tones", ["muted", "accent"])[k]), 700))
        if r.get("divider", True):
            parts.append(f'<line x1="{W / 2:.1f}" y1="4" x2="{W / 2:.1f}" y2="{H * sc + 18:.1f}" stroke="{LINE}" stroke-width="1.5"/>')
        return H * sc + 22, "".join(parts)
    return KINDS[r["kind"]](r, cx)


def render(key, recipe, label="", term=None):
    """Return a complete <svg> string for one recipe. With `term`, the word can be blanked out by the card's CSS."""
    global _hide
    _hide = hide_pattern(term, recipe.get("hide", ())) if term and not recipe.get("show_term") else None
    cx = Ctx(key)
    try:
        H, body = render_inner(recipe, cx)
    finally:
        _hide = None
    css = "".join(cx.css) + (".ans-gap{display:none}" if "ans-gap" in body else "") + RM
    return (f'<svg class="art" role="img" aria-label="{esc(html.unescape(label))}" viewBox="0 0 {W} {H:.0f}" xmlns="http://www.w3.org/2000/svg">'
            f'<style>{css}</style><rect width="{W}" height="{H:.0f}" rx="10" fill="{BG}"/>{body}</svg>')
