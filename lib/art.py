"""Illustration library for the Speak Engineer deck.

Every card's picture is a small declarative recipe (in words/*.yaml, key `art`)
that this module turns into one self-contained, animated SVG string.
Animations are CSS keyframes inside the SVG, so they work in Anki desktop,
AnkiDroid and AnkiMobile, and they stop under prefers-reduced-motion.
Every animation goes through `Ctx.loop`, and `Ctx.calm` slows down what is too quick to read beside.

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

import world

INK, MUTED, LINE, TRACK, BG = "#1c1917", "#57534e", "#c4beb8", "#dedad5", "#f5f1ea"
ACCENT, ACCENT_DARK, TINT, RED, RED_TINT, GREEN = "#2563eb", "#1d4ed8", "#dbe6fd", "#dc2626", "#fde2e2", "#15803d"
AMBER, AMBER_TINT = "#c2650a", "#fef3c7"
SCRIM, SHADOW = "#57534f", "#a8a29d"  # dark in both modes, unlike the greys next to them
BAR, CODE = "#7b899d", "#b3bfce"  # a chart bar and a line of code that are not highlighted
# Small text needs more contrast than a shape, so coloured text is drawn a shade darker than its tone.
TEXT_SHADES = {ACCENT: ACCENT_DARK, RED: "#b91c1c", GREEN: "#166534", AMBER: "#92400e"}
TONES = {"amber": AMBER, "scrim": SCRIM, "shadow": SHADOW, "ink": INK, "muted": MUTED, "line": LINE, "accent": ACCENT, "red": RED, "green": GREEN, "tint": TINT, "bar": BAR, "white": "#ffffff"}
FILLS = {"amber": AMBER_TINT, "scrim": SCRIM, "shadow": SHADOW, "ink": INK, "muted": TRACK, "accent": TINT, "red": RED_TINT, "green": "#dcfce7", "white": "#ffffff", "none": "none", "bg": BG}
W = 340


def solid(t, default="muted"):
    """The fill of a part without an outline. A color means "look here", so it is the full color and not its tint, which nobody would see.
    Gray is context and stays pale; `fill: bar` is a gray that stands out, for plain lines that the picture is about."""
    return TONES[t] if t in ("accent", "red", "green", "amber", "bar") else fill(t or default)


# Calm motion. A card is read while its picture loops beside the text, and anything quick or blinking pulls the eye away.
# `Ctx.calm` slows down every part of a loop that is quicker than this, so a recipe cannot get it wrong. `check_motion.py` measures the result.
DOT_SPEED = 45  # canvas units per second, for every traveling dot
MOVE_SPEED = 60  # the same for anything else that moves
FADE_SPEED, SCALE_SPEED, TURN_SPEED = 1.0, .6, 60  # per second: opacity, scale, and degrees
SHORTEST_LOOP = 6  # seconds; steady traffic in a `flow` has its own rhythm
SPIN = 5  # seconds for one full turn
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

    def ending(w):
        """The last word in its other forms too: "debounce" also hides debounced and debouncing, "sandboxing" hides sandbox,
        and "orchestration" hides orchestrator."""
        if len(w) > 7 and w.endswith("ion"):
            verb = w[:-5] if w.endswith("ization") else w[:-3]
            return re.escape(verb) + r"(?:ation|ion|e|ed|ing|or|er)?"
        stem = re.sub(r"(?:ing|ed|e|y|s)$", "", w)
        return re.escape(stem) + r"(?:e|y|ed|ing|er|ier|ied)?" if len(stem) > 3 or len(stem) == 3 < len(w) else re.escape(w)

    parts = [[*map(re.escape, w[:-1]), re.escape(w[-1]) if k else ending(w[-1])] for k, w in enumerate(words)] + [list(map(re.escape, re.findall(r"[A-Za-z0-9]+", str(e)))) for e in extra]
    if not parts:
        return None
    parts.sort(key=lambda w: -len(w))
    return re.compile(r"(?<![A-Za-z0-9])(?:" + "|".join(r"[\s/-]+".join(w) for w in parts) + r")(?:e?s|ies)?(?![A-Za-z0-9])", re.I)


def sides(term):
    """Each side of “X vs Y” is half of the answer: "encryption at rest vs in transit" gives both sides, and "at rest" too, because the shared word can be on one side only."""
    both = [t.split() for t in re.sub(r"\(.*?\)", "", term).split(" vs ")]
    if len(both) < 2:
        return []
    short = min(map(len, both))
    return [" ".join(t) for t in both + [both[0][-short:]] * (short > 1) + [t[:short] for t in both[1:]]]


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


def pose(css):
    """Position, scale, rotation and opacity in one keyframe; only what it mentions."""
    out = {}
    if m := re.search(r"translate(?:X)?\((-?[\d.]+)(?:px)?(?:,\s*(-?[\d.]+)(?:px)?)?\)", css):
        out["x"], out["y"] = float(m[1]), float(m[2] or 0)
    if m := re.search(r"scale([XY]?)\((-?[\d.]+)(?:,\s*(-?[\d.]+))?\)", css):
        v = float(m[2])
        out["sx"], out["sy"] = (v, 1.0) if m[1] == "X" else (1.0, v) if m[1] == "Y" else (v, float(m[3] or v))
    if m := re.search(r"rotate\((-?[\d.]+)deg\)", css):
        out["turn"] = float(m[1])
    if m := re.search(r"opacity:\s*([\d.]+)", css):
        out["opacity"] = float(m[1])
    return out


def shortest(a, b, scale=1, small=False):
    """The fewest seconds that a change from pose `a` to pose `b` may take. Nothing counts while it is invisible."""
    if max(a.get("opacity", 1), b.get("opacity", 1)) < .05:
        return 0
    far = lambda name, rest: abs(a.get(name, rest) - b.get(name, rest))
    return max(math.hypot(far("x", 0), far("y", 0)) * scale / MOVE_SPEED, max(far("sx", 1), far("sy", 1)) / SCALE_SPEED,
               far("turn", 0) / TURN_SPEED, far("opacity", 1) / (4 if small else 1) / FADE_SPEED)


class Ctx:
    """Collects CSS for one illustration; class names are prefixed per word."""

    def __init__(self, key):
        self.p = "v" + hashlib.md5(key.encode()).hexdigest()[:5]
        self.n = 0
        self.css = []
        self.loops = []  # animations that `calm` may still slow down
        self.scale = 1  # of the panel being drawn: a `split` shrinks its halves
        self.real = False  # `real_speed: true` in a recipe: the speed itself is the lesson

    def loop(self, frames, L, timing="linear", rule="", delay=0.0, small=False, fixed=False, seamless=False):
        """frames: [(percent, css declarations)]. Returns a class name. `small`: a dot, which may fade in and out quickly. `fixed`: keep its own clock.
        `seamless`: the end looks the same as the start, as in a moving pattern."""
        self.n += 1
        c = f"{self.p}{self.n}"
        self.loops.append({"c": c, "t": [p / 100 * L for p, _ in frames], "d": [d for _, d in frames], "L": L, "timing": timing, "rule": rule, "delay": delay,
                           "small": small, "fixed": fixed or self.real, "scale": self.scale, "done": False, "seamless": seamless})
        return c

    def anim(self, frames, L, timing="linear", origin="center", delay=0.0, small=False, fixed=False, seamless=False):
        return self.loop(frames, L, timing, f"transform-box:fill-box;transform-origin:{origin}", delay, small, fixed, seamless)

    def raw(self, frames, L, rest, small=False, fixed=False):
        """Keyframes in canvas coordinates (no bounding-box origin). `rest` is the pose under reduced motion."""
        return self.loop(frames, L, "linear", f"transform-origin:0 0;{rest}", 0, small, fixed)

    def calm(self):
        """Stretch the parts of each loop that are too quick. Animations that share a loop are stretched together, so they stay in step."""
        for L in sorted({a["L"] for a in self.loops if not a["fixed"]}):
            group = [a for a in self.loops if a["L"] == L and not a["fixed"] and not a["done"]]
            legs = []  # (from, to, shortest time it may take)
            glides = []  # one steady movement: it is stretched as a whole, or it would no longer be where the other parts expect it
            tail = 0
            for a in group:
                poses = [pose(d) for d in a["d"]]
                for k in range(1, len(poses)):
                    for name in ("x", "y", "sx", "sy", "turn", "opacity"):  # a property that a frame leaves out keeps its value
                        poses[k].setdefault(name, poses[k - 1].get(name, 1 if name in ("sx", "sy", "opacity") else 0))
                far = math.hypot(poses[-1]["x"] - poses[0].get("x", 0), poses[-1]["y"] - poses[0].get("y", 0)) * a["scale"]
                a["back"] = far > 12 and min(poses[-1]["opacity"], poses[0].get("opacity", 1)) > FAINT and not a["seamless"]
                tail = 1.6 if a["back"] else tail  # it ends somewhere else: time to fade out there and come back at the start, instead of jumping
                for k in range(1, len(poses)):
                    need = shortest(poses[k - 1], poses[k], a["scale"], a["small"])
                    if a["t"][k] - a["t"][k - 1] > .002 * L and need:  # a jump on purpose has no length
                        t0 = (a["t"][k - 1] + a["delay"]) % L
                        legs.append((t0, t0 + a["t"][k] - a["t"][k - 1], need))
                        if math.hypot(poses[k]["x"] - poses[k - 1].get("x", 0), poses[k]["y"] - poses[k - 1].get("y", 0)) > 12:
                            glides.append(legs[-1][:2])
            cuts = sorted({0.0, L} | {round(t % L, 4) for leg in legs for t in leg[:2]})
            slices = list(zip(cuts, cuts[1:]))
            during = lambda a, b, t0, t1: a < (t0 + t1) / 2 < b or a < (t0 + t1) / 2 + L < b
            times = {c: max([1.0] + [need / (b - a) for a, b, need in legs if during(a, b, *c)]) for c in slices}
            while True:
                even = {c: max([times[c]] + [times[d] for g in glides if during(*g, *c) for d in slices if during(*g, *d)]) for c in slices}
                if even == times:
                    break
                times = even
            size = {c[0]: (c[1] - c[0]) * times[c] for c in slices}
            new = sum(size.values())
            more = max(1.0, (SHORTEST_LOOP - tail) / new)

            def at(t):  # an old moment, as a new one
                turns, t = divmod(t, L)
                return turns * (new * more + tail) + more * sum(size[u] * max(0.0, min(1.0, (t - u) / (v - u))) for u, v in zip(cuts, cuts[1:]))

            for a in group:
                if a["back"] and a["delay"]:  # items that follow each other, each in its own time: the pause comes at the end of its own trip
                    a["t"], a["delay"] = [t / L * new * more for t in a["t"]], a["delay"] / L * (new * more + tail)
                else:
                    a["t"], a["delay"] = [at(t + a["delay"]) - at(a["delay"]) for t in a["t"]], at(a["delay"])
                    a["t"] = [min(t, new * more) for t in a["t"]] if a["back"] else a["t"]  # the time to fade out and come back is added below
                a["L"], a["done"] = new * more + tail, True
                if a["back"]:
                    last, first = (re.sub(r";?opacity:[\d.]+", "", a["d"][k]) for k in (-1, 0))
                    a["t"] += [a["t"][-1] + t for t in (.8, .801, tail)]
                    a["d"] += [last + ";opacity:.3", first + ";opacity:.3", first + ";opacity:1"]
                    a["d"][0] = first + ";opacity:1"
                    a["d"][-4] = last + ";opacity:1"
                elif a["t"][-1] < a["L"] - .01:
                    a["t"].append(a["L"])
                    a["d"].append(a["d"][-1])
        for a in self.loops:
            L, late = a["L"], a["delay"]
            wait = f";animation-delay:{late:.2f}s" + (";animation-fill-mode:backwards" if late > 0 else "") if late else ""
            rule = a["rule"] + ";" if a["rule"] else ""
            self.css.append(f'.{a["c"]}{{{rule}animation:{a["c"]} {L:.4g}s {a["timing"]} infinite{wait}}}@keyframes {a["c"]}{{'
                            + "".join(f"{100 * t / L:.2f}%{{{d}}}" for t, d in zip(a["t"], a["d"])) + "}")

    def settle(self, L, start=0.0, axis="Y", origin="bottom"):
        """Calm entrance for bars: always visible, they ease from pale and slightly short to full, then hold."""
        a, b = 100 * start / L, 100 * min(start + 1.1, L * .7) / L
        dim, full = f"opacity:.35;transform:scale{axis}(.9)", f"opacity:1;transform:scale{axis}(1)"
        return self.anim([(0, dim), (a, dim), (b, full), (85, full), (100, dim)], L, "ease-in-out", origin=origin)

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

        def place(u):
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
        fr = [(0, place(u0) + (";opacity:0" if hide and t0 else ";opacity:1"))]
        if hide and t0:
            fr.append((max(t0 - 27 / L, .1), place(u0) + ";opacity:0"))
        shares = {k / n for k in range(n + 1)}
        if not re.search("[QCS]", o["d"]) and "ease" not in o and u1 > u0:  # straight lines: it goes through every corner, instead of cutting it off
            shares |= {k for u in dist if 0 < (k := (u / total - u0) / (u1 - u0)) < 1}
        fr += [(t0 + (t1 - t0) * k, place(u0 + (u1 - u0) * ease(k)) + ";opacity:1") for k in sorted(shares)]
        gone = min(t1 + 27 / L, 99) if o.get("fixed") else 99  # traffic leaves when it arrives; anything else rests at the end of its path first
        fr += [(max(t1, gone - 27 / L), place(u1) + ";opacity:1"), (gone, place(u1) + ";opacity:0"), (100, place(u1) + ";opacity:0")] if hide else [(100, place(u1) + ";opacity:1")]
        return self.raw(fr, L, place(o.get("rest", u1)), small=True, fixed=o.get("fixed", False))

    def preset(self, name, L=2.0, delay=0.0, **o):
        """Named motion presets used by `scene` elements."""
        if name == "keys":  # own keyframes: [percent, dx, dy, opacity, scale x, scale y]
            fr = []
            for f in o["frames"]:
                pct, dx, dy, op, sx, sy = list(f) + [0, 0, 1, 1, 1][len(f) - 1:]
                fr.append((pct, f"transform:translate({dx}px,{dy}px) scale({sx},{sy});opacity:{op}"))
            return self.anim(fr, L, o.get("ease", "ease-in-out"), origin=o.get("origin", "center"), delay=delay, seamless=o.get("seamless", False))
        if name in ("pop", "pulse", "shake") and "at" in o:  # answers when something reaches it: one small, slow movement
            t, s = 100 * o["at"], 100 / L
            still, moved = {"pop": ("transform:scale(1)", ["transform:scale(1.05)"]), "pulse": ("opacity:1", ["opacity:.6"]),
                            "shake": ("transform:translate(0,0)", ["transform:translate(-2px,0)", "transform:translate(2px,0)"])}[name]
            return self.anim([(0, still), (t, still)] + [(min(99, t + .5 * s * (k + 1)), m) for k, m in enumerate(moved)]
                             + [(min(99.5, t + (.7 + .5 * len(moved)) * s), still), (100, still)], L, "ease-in-out")
        if name == "blink":
            return self.anim([(0, "opacity:.2"), (50, "opacity:1"), (100, "opacity:.2")], L, "ease-in-out", delay=delay)
        if name == "pulse":
            return self.anim([(0, "opacity:1"), (50, f"opacity:{o.get('dim', .65)}"), (100, "opacity:1")], L, "ease-in-out", delay=delay)
        if name == "shake":
            return self.anim([(0, "transform:translate(0,0)"), (8, "transform:translate(-2px,0)"), (20, "transform:translate(2px,0)"), (30, "transform:translate(-1px,0)"), (36, "transform:translate(0,0)"), (100, "transform:translate(0,0)")], L, "ease-in-out", delay=delay)
        if name == "move":
            dx, dy = o.get("dx", 0), o.get("dy", 0)
            hold = o.get("hold", 15)
            home, there, end = "transform:translate(0,0)", f"transform:translate({dx}px,{dy}px)", 100 - hold
            if math.hypot(dx, dy) < 24:  # a small step: it goes back the way it came
                return self.anim([(0, home), (end * .6, there), (100 - end * .4, there), (100, home)], L, o.get("ease", "ease-in-out"), delay=delay)
            return self.anim([(0, home), (end, there), (100, there)], L, o.get("ease", "ease-in-out"), delay=delay)
        if name == "fadein":
            t = o.get("at", 0.5)
            return self.anim([(0, "opacity:0"), (100 * t, "opacity:0"), (100 * t + o.get("fade", 5), "opacity:1"), (95, "opacity:1"), (100, "opacity:0")], L, delay=delay)
        if name == "fadeout":
            t = o.get("at", 0.5)
            return self.anim([(0, "opacity:1"), (100 * t, "opacity:1"), (100 * t + o.get("fade", 8), "opacity:0"), (95, "opacity:0"), (100, "opacity:1")], L, delay=delay)
        if name == "grow":
            return self.anim([(0, "transform:scaleX(0)"), (85, "transform:scaleX(1)"), (100, "transform:scaleX(1)")], L, "linear", origin="left", delay=delay)
        if name == "shrink":
            return self.anim([(0, "transform:scaleX(1)"), (90, "transform:scaleX(0)"), (100, "transform:scaleX(0)")], L, "linear", origin="left", delay=delay)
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
        if name == "spin" and o.get("pivot"):
            px, py = o["pivot"]
            turn = lambda a: f"transform:translate({px:g}px,{py:g}px) rotate({a}deg) translate({-px:g}px,{-py:g}px)"
            return self.raw([(0, turn(0)), (100, turn(360))], max(L, SPIN), turn(0), fixed=True)
        if name == "spin":
            return self.anim([(0, "transform:rotate(0deg)"), (100, "transform:rotate(360deg)")], max(L, SPIN), delay=delay, fixed=True)
        if name == "press":
            return self.anim([(0, "transform:scale(1)"), (10, "transform:scale(.95)"), (25, "transform:scale(1)"), (100, "transform:scale(1)")], L, delay=delay)
        if name == "ripple":
            return self.anim([(0, "transform:scale(.3);opacity:.9"), (40, "transform:scale(1.6);opacity:0"), (100, "transform:scale(1.6);opacity:0")], L, "ease-out", delay=delay)
        if name == "shimmer":
            return self.anim([(0, "opacity:1"), (50, "opacity:.65"), (100, "opacity:1")], L, "ease-in-out", delay=delay)
        if name == "flash":
            return self.anim([(0, "opacity:0"), (5, "opacity:1"), (15, "opacity:0"), (100, "opacity:0")], L, delay=delay)
        if name == "swing":
            return self.anim([(0, "transform:rotate(-12deg)"), (50, "transform:rotate(12deg)"), (100, "transform:rotate(-12deg)")], L, "ease-in-out", delay=delay)
        if name == "pull":
            dy, dx = o.get("dy", 30), o.get("dx", 0)
            return self.anim([(0, "transform:translate(0,0)"), (35, f"transform:translate({dx}px,{dy}px)"), (55, f"transform:translate({-dx * .12:.1f}px,{-dy * .12:.1f}px)"), (68, "transform:translate(0,0)"), (100, "transform:translate(0,0)")], L, "ease-out", delay=delay)
        if name == "fill":
            return self.anim([(0, "transform:scaleX(0)"), (60, "transform:scaleX(1)"), (100, "transform:scaleX(1)")], L, "linear", origin="left", delay=delay)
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


def in_cloud(u, v):
    """Whether a point is inside `cloud_path`, measured on its own grid of 62 by 42."""
    return any(math.hypot(u - a, v - b) <= r for a, b, r in ((15.9, 27.7, 12.5), (29.1, 19.1, 16.5), (43.7, 26.2, 14.2))) or 14 <= u <= 47 and 20 <= v <= 40


def wide(s, size):
    """About how wide a word is in Inter 600."""
    return size * sum(.28 if c in "iljI.,:' " else .4 if c in "tfr()-" else .9 if c in "mwMW" else .68 if c.isupper() else .59 for c in s)


def gear():
    """Eight teeth around one center."""
    p = []
    for k in range(8):
        for a, r in ((-15, 7.2), (-9, 10.2), (9, 10.2), (15, 7.2)):
            t = math.radians(45 * k + a)
            p.append(f"{12 + r * math.sin(t):.1f} {12 - r * math.cos(t):.1f}")
    return "M" + " L".join(p) + " Z"


def circle(x, y, r):
    return f"M{x - r:g} {y} A{r:g} {r:g} 0 1 1 {x + r:g} {y} A{r:g} {r:g} 0 1 1 {x - r:g} {y} Z"


# Familiar icons that go with a word in a box: `icon: card` on a node of a `flow`, or on a `box` or a `chip` in a `scene`.
# Each is drawn on a grid of 24 by 24, in lines of one width. A new one has to be so common that people name it without its word, such as the
# magnifying glass for search. FAMILIAR in check_recipe.py says which words get which icon.
ICONS = {
    "bag": "M5 8 L19 8 L20.5 21.5 L3.5 21.5 Z M8.5 11.5 L8.5 6 A3.5 3.5 0 0 1 15.5 6 L15.5 11.5",
    "bed": "M2 5 L2 20 M2 16.5 L22 16.5 M22 20 L22 13 A3 3 0 0 0 19 10 L11 10 L11 16.5 " + circle(6.5, 11.5, 2.2),
    "bell": "M5.5 17 L18.5 17 C17 15.5 17 13.5 17 10 A5 5 0 0 0 7 10 C7 13.5 7 15.5 5.5 17 Z M12 5 L12 2.8 M9.8 20 A2.3 2.3 0 0 0 14.2 20",
    "book": "M12 6 C9.5 4.3 6 4 2.5 4.6 L2.5 18.8 C6 18.2 9.5 18.6 12 20.4 C14.5 18.6 18 18.2 21.5 18.8 L21.5 4.6 C18 4 14.5 4.3 12 6 Z M12 6 L12 20.4",
    "box": "M12 2.5 L20.5 7 L20.5 17 L12 21.5 L3.5 17 L3.5 7 Z M3.5 7 L12 11.5 L20.5 7 M12 11.5 L12 21.5",
    "card": "M4 4.5 L20 4.5 A2 2 0 0 1 22 6.5 L22 17.5 A2 2 0 0 1 20 19.5 L4 19.5 A2 2 0 0 1 2 17.5 L2 6.5 A2 2 0 0 1 4 4.5 Z M2 9.6 L22 9.6 M5.8 15 L10.5 15",
    "cart": "M1.5 3 L4.8 3 L7.4 15.5 L18.8 15.5 L21.5 6.8 L5.6 6.8 " + circle(9, 20, 1.3) + " " + circle(17.3, 20, 1.3),
    "chart": "M2.5 2.5 L2.5 21.5 L22 21.5 M7.5 17.5 L7.5 12.5 M13 17.5 L13 5 M18.5 17.5 L18.5 9",
    "clock": circle(12, 12, 9.5) + " M12 6.5 L12 12 L15.8 14.2",
    "db": "M4 5.5 A8 3 0 0 1 20 5.5 A8 3 0 0 1 4 5.5 L4 18.5 A8 3 0 0 0 20 18.5 L20 5.5 M4 12 A8 3 0 0 0 20 12",
    "file": "M5 2.5 L14 2.5 L19.5 8 L19.5 21.5 L5 21.5 Z M14 2.5 L14 8 L19.5 8 M8.5 12.8 L16 12.8 M8.5 17 L13.5 17",
    "gear": gear() + " " + circle(12, 12, 3.2),
    "globe": circle(12, 12, 9.5) + " M2.5 12 L21.5 12 M12 2.5 A14.5 14.5 0 0 0 12 21.5 A14.5 14.5 0 0 0 12 2.5",
    "headset": "M3 15 L3 12 A9 9 0 0 1 21 12 L21 15 M3 13.5 L6.8 13.5 L6.8 20 L3 20 Z M21 13.5 L17.2 13.5 L17.2 20 L21 20 Z",
    "mail": "M4 4.5 L20 4.5 A2 2 0 0 1 22 6.5 L22 17.5 A2 2 0 0 1 20 19.5 L4 19.5 A2 2 0 0 1 2 17.5 L2 6.5 A2 2 0 0 1 4 4.5 Z M2.6 6 L12 13 L21.4 6",
    "person": circle(12, 5.5, 3.5) + " M12 9 L12 16 M6.5 14 L12 11 L17.5 14 M7.5 22 L12 16 L16.5 22",
    "plane": "M12 1.8 C13.2 1.8 13.8 3.4 13.8 5 L13.8 8.8 L22 14 L22 16.2 L13.8 13.8 L13.4 18.4 L16 20.4 L16 22 L12 21 L8 22 L8 20.4 L10.6 18.4 L10.2 13.8 L2 16.2 L2 14 L10.2 8.8 L10.2 5 C10.2 3.4 10.8 1.8 12 1.8 Z",
    "receipt": "M5 2.5 L19 2.5 L19 21.5 L16.7 19.4 L14.3 21.5 L12 19.4 L9.7 21.5 L7.3 19.4 L5 21.5 Z M8.8 7.5 L15.2 7.5 M8.8 12.5 L15.2 12.5",
    "return": "M8 3 L3 8 L8 13 M3 8 L15 8 A6 6 0 0 1 15 20 L7 20",
    "search": circle(9.8, 9.3, 7) + " M14.1 14.9 L19.3 21.8",
    "shield": "M12 2.2 L20.5 5.2 L20.5 11.5 C20.5 16.5 17 20 12 22 C7 20 3.5 16.5 3.5 11.5 L3.5 5.2 Z M8 11.8 L11 14.8 L16 9.2",
    "shop": "M4 11.5 L4 21.5 L20 21.5 L20 11.5 M4.5 2.5 L19.5 2.5 L22 8.5 A3.3 3.3 0 0 1 15.4 8.5 A3.4 3.4 0 0 1 8.6 8.5 A3.3 3.3 0 0 1 2 8.5 Z M9.5 21.5 L9.5 15.5 L14.5 15.5 L14.5 21.5",
    "tag": "M3 3 L12 3 L21.5 12.5 L12.5 21.5 L3 12 Z " + circle(7.7, 7.7, 1.3),
    "truck": "M1.5 5 L14 5 L14 17 L1.5 17 Z M14 9.5 L18.8 9.5 L22.5 13 L22.5 17 L14 17 " + circle(6, 19, 2) + " " + circle(18, 19, 2),
    "warehouse": "M2 21.5 L2 8.5 L12 2.8 L22 8.5 L22 21.5 Z M6.5 21.5 L6.5 12 L17.5 12 L17.5 21.5 M6.5 16.7 L17.5 16.7",
}


def iconed(name, x, y, w, h, lines, size):
    """Where an icon and its word go in a box: the icon above the word, or before it in a low box. Returns (the icon's x, y, and size, the middle of the words' x and y)."""
    assert name in ICONS, f"unknown icon {name}: lib/art.py has {', '.join(ICONS)}"
    tall, across = len(lines) * (size + 2), max(wide(t, size) for t in lines)
    if h >= 21 + tall + 8:
        k = min(26, h - tall - 11)
        top = y + (h - k - 4 - tall) / 2
        return (x + (w - k) / 2, top, k), (x + w / 2, top + k + 4 + tall / 2)
    k = min(18, h - 10)
    left = x + (w - k - 6 - across) / 2
    return (left, y + (h - k) / 2, k), (left + k + 6 + across / 2, y + h / 2)


def icon(name, x, y, k, col):
    """One of the ICONS in a square of `k`. Its lines are as wide as those of the other drawings, whatever its size."""
    f = k / 24
    d = re.sub(r"([A-Z])([^A-Z]*)", lambda m: m[1] + " ".join(scaled(m[1], [float(v) for v in m[2].split()], x, y, f)) + " ", ICONS[name]).strip()
    return f'<path d="{d}" fill="none" stroke="{col}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>'


def scaled(letter, v, x, y, f):
    n = lambda q: f"{q:.2f}".rstrip("0").rstrip(".")
    if letter == "A":  # two radii, a turn, and two flags come before the point
        return [n(v[0] * f), n(v[1] * f), *(f"{q:g}" for q in v[2:5]), n(x + v[5] * f), n(y + v[6] * f)]
    return [n((y if i % 2 else x) + q * f) for i, q in enumerate(v)]


def bubble_path(x, y, w, h, n=9):
    """Closed thought-bubble outline: bumps all the way round an oval."""
    cx_, cy_, rx, ry = x + w / 2, y + h / 2, w / 2 * .84, h / 2 * .82
    p = [(cx_ + rx * math.cos(2 * math.pi * (k + .5) / n + math.pi / 2), cy_ + ry * math.sin(2 * math.pi * (k + .5) / n + math.pi / 2)) for k in range(n)]
    d = f"M{p[0][0]:.1f} {p[0][1]:.1f}"
    for a, b in zip(p, p[1:] + p[:1]):
        r = math.hypot(b[0] - a[0], b[1] - a[1]) * .56
        d += f" A{r:.1f} {r:.1f} 0 0 1 {b[0]:.1f} {b[1]:.1f}"
    return d + " Z"


def speech_path(x, y, w, h, tail=None, r=9, base=13):
    """One closed speech-bubble outline. `tail: [x, y]` is where it points: the head of whoever is speaking."""
    r = min(r, h * .3, w * .3)
    side, at = None, 0
    if tail:
        tx, ty = tail
        out = {"bottom": ty - (y + h), "top": y - ty, "right": tx - (x + w), "left": x - tx}
        side = max(out, key=out.get)  # the tail leaves from the side that faces the speaker
        base = min(base, (w if side in ("top", "bottom") else h) - 2 * r)  # fits between the round corners
        lo, hi = (x + r, x + w - r - base) if side in ("top", "bottom") else (y + r, y + h - r - base)
        at = max(lo, min(hi, (tx if side in ("top", "bottom") else ty) - base / 2))
    spike = lambda name, a, b: f" L{a[0]:.1f} {a[1]:.1f} L{tail[0]:.1f} {tail[1]:.1f} L{b[0]:.1f} {b[1]:.1f}" if side == name else ""
    n = lambda v: f"{v:.1f}"
    return (f"M{n(x + r)} {n(y)}" + spike("top", (at, y), (at + base, y)) + f" L{n(x + w - r)} {n(y)} Q{n(x + w)} {n(y)} {n(x + w)} {n(y + r)}"
            + spike("right", (x + w, at), (x + w, at + base)) + f" L{n(x + w)} {n(y + h - r)} Q{n(x + w)} {n(y + h)} {n(x + w - r)} {n(y + h)}"
            + spike("bottom", (at + base, y + h), (at, y + h)) + f" L{n(x + r)} {n(y + h)} Q{n(x)} {n(y + h)} {n(x)} {n(y + h - r)}"
            + spike("left", (x, at + base), (x, at)) + f" L{n(x)} {n(y + r)} Q{n(x)} {n(y)} {n(x + r)} {n(y)} Z")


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
LEAD, GLOW, REST = .3, .24, 1.6  # seconds: before the line starts, for a mark to light up, and after the line has arrived


def timeline(r, cx):
    """A line sweeps over the tracks, and lights up each mark at the moment it is at the center of that mark. `L` is the length of the axis."""
    L = r.get("L", 6.0)
    tracks = r["tracks"]
    x0, x1 = 96, W - 16
    tx = lambda t: x0 + (x1 - x0) * t / L
    sweep = max(L, (x1 - x0) * cx.scale / MOVE_SPEED, SHORTEST_LOOP - LEAD - REST)
    loop = LEAD + sweep + REST

    def light(t):
        """Faint until the line is at the center of the mark, not at its edge, and full right after."""
        on = LEAD + sweep * t / L
        at = [(0, .15), (on, .15), (on + GLOW, 1), (max(on + GLOW, loop - REST), 1), (loop - REST / 2, .15), (loop, .15)]
        return cx.loop([(100 * u / loop, f"opacity:{o}") for u, o in at], loop, small=True, fixed=True)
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
            c = light(t) if r.get("animate", True) else ""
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
        at = [(0, 0, 1), (LEAD, 0, 1), (LEAD + sweep, x1 - x0, 1), (loop - REST / 2, x1 - x0, .3), (loop - REST / 2 + .001, 0, .3), (loop, 0, 1)]
        c = cx.anim([(100 * u / loop, f"transform:translateX({x}px);opacity:{o}") for u, x, o in at], loop, fixed=True)
        s.append(f'<line class="{c}" x1="{x0}" y1="10" x2="{x0}" y2="{H - 8}" stroke="{INK}" stroke-width="1.5" stroke-opacity=".35"/>')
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


def through(p, q, v):
    """Seconds a dot spends inside a box between coming in at `p` and leaving at `q`: as long as if the line ran straight on."""
    return max(math.dist(p, q), 36) / v  # 36: when it leaves where it came in, it still takes a moment to turn around


def cylinder(x, y, w, h, fl, stroke, cls=""):
    return f'<g{cls}><path d="M{x} {y + 6} L{x} {y + h - 6} A{w / 2} 6 0 0 0 {x + w} {y + h - 6} L{x + w} {y + 6}" fill="{fl}" stroke="{stroke}" stroke-width="2"/><ellipse cx="{x + w / 2}" cy="{y + 6}" rx="{w / 2}" ry="6" fill="{fl}" stroke="{stroke}" stroke-width="2"/></g>'


def carried(c, x, y, word, col):
    """`carry: B` on an edge or an arrow: a traveling dot with a letter or a short value in it, for when it matters what is sent."""
    w = max(19, 9 + 6.6 * len(str(word)))
    return (f'<g class="{c}" data-mark=""><rect x="{x - w / 2:.1f}" y="{y - 9.5:.1f}" width="{w:.1f}" height="19" rx="9.5" fill="#fff" stroke="{col}" stroke-width="2"/>'
            + text(x, y + 4, word, 11, col, 700, "middle") + "</g>")


DEVICES = ("server", "laptop", "mobile", "tablet", "browser")


def tower(x, w, h):
    """Where a server stands in its space: a tower is narrower than the space, and in the middle of it."""
    tw = min(w, h * .62)
    return x + (w - tw) / 2, tw


def together(trips):
    """Dots that leave one box, or go into one box, set off and arrive together. `trips`: {key: (start, end, from, to)}. The dot with the furthest to go
    keeps its speed, and the others travel slower. Returns when each one arrives."""
    ends = {k: t[1] for k, t in trips.items()}
    while True:
        new = {k: max(ends[j] for j, u in trips.items() if u[2] == t[2] or u[3] == t[3]) for k, t in trips.items()}
        if new == ends:
            return ends
        ends = new


def dot_trips(r, steps, ends, L, v):
    """When each dot travels: {id(edge): [(start, end, backwards, period, and in steady traffic the delay)]}, and the length of the loop."""
    edges = [e for e in r.get("edges", []) if id(e) in steps or (not steps and e.get("dots"))]
    lasts = lambda e: math.dist(*ends[id(e)]) * (.5 if e.get("blocked") else 1) / v
    out = {}
    if steps:
        landed, clock = {}, .5  # landed: the last moment and place where a dot went into each node
        for k in sorted({abs(k) for ks in steps.values() for k in ks}):
            now = [(e, j < 0) for e in edges for j in steps[id(e)] if abs(j) == k]
            plan = {}
            for i, (e, back) in enumerate(now):
                (n, m), (p, _) = ((e["to"], e["from"]), ends[id(e)][::-1]) if back else ((e["from"], e["to"]), ends[id(e)])
                t0 = max([t + through(at, p, v) for t, at in landed.get(n, [])], default=clock)
                plan[i] = (t0, t0 + lasts(e), n, m)
            stop = together({i: t for i, t in plan.items() if not now[i][0].get("blocked")})
            just = {}
            for i, (e, back) in enumerate(now):
                t0, t1 = plan[i][0], stop.get(i, plan[i][1])
                out.setdefault(id(e), []).append((t0, t1, back, 0))
                just.setdefault(plan[i][3], []).append((t1, ends[id(e)][0 if back else 1]))
            landed, clock = just, max(t for ts in just.values() for t, _ in ts) + .6
        L = max(SHORTEST_LOOP, clock + 1)
        return {e: [(a, b, back, L) for a, b, back, _ in ts] for e, ts in out.items()}, L
    if not edges:
        return {}, L
    # steady traffic: every edge keeps its own rhythm, and a dot leaves a box when one that went in would come out
    dur = {id(e): e.get("dur", L) for e in edges}
    slow = max(1, *((lasts(e) + (1.3 if e.get("packed") else .8)) / dur[id(e)] for e in edges), *((3.5 if e["dots"] == 1 else .6 * e["dots"]) / dur[id(e)] for e in edges))
    into, order = {}, edge_order(edges)
    for k in sorted({order[id(e)][0] for e in edges}):
        plan, turns = {}, set()
        now = [e for e in edges if order[id(e)][0] == k]
        for i, e in enumerate(now):
            p, _ = ends[id(e)]
            came = into.get(e["from"], [])
            start, every = max(((t + through(at, p, v), gap) for t, at, gap, *_ in came), default=(0, 0))
            gap = dur[id(e)] * slow / e["dots"]
            if came and gap > 1.4 * every:  # less traffic than comes in: take turns with the other ways out
                start += every * came[0][3][0]
                came[0][3][0] += 1
                turns.add(i)
            if any(turn for *_, turn in came):
                turns.add(i)
            plan[i] = (start, start + lasts(e), e["from"], e["to"])
        stop = together({i: t for i, t in plan.items() if i not in turns and not now[i].get("blocked")})
        for i, e in enumerate(now):
            start, t1 = plan[i][0], stop.get(i, plan[i][1])
            period = dur[id(e)] * slow
            t1 = min(t1, start + max(lasts(e), period - .8))
            gap = period / e["dots"]
            out[id(e)] = [(.5, .5 + t1 - start, False, period, (start + j * gap) % period) for j in range(e["dots"])]
            into.setdefault(e["to"], []).append((t1, ends[id(e)][1], gap, [0], i in turns))
    return out, L


OPAQUE = ("box", "pill", "db", "cloud")  # a dot slides under these; at the others it fades at the end of the line


def flow(r, cx):
    """`order: true` moves one dot at a time through the steps; `step: 2` or `step: [1, 4]` on an edge sets them by hand, and a negative step travels the arrow backwards.
    A dot also takes its time inside a box, where it can't be seen. Dots that share a box at either end arrive together."""
    nodes = {n["id"]: n for n in r["nodes"]}
    H = r.get("h", 170)
    L = r.get("L", 2.0)
    v = DOT_SPEED / cx.scale
    s = []
    steps = {id(e): e["step"] if isinstance(e["step"], list) else [e["step"]] for e in r.get("edges", []) if e.get("step")}
    steps = steps or (edge_order(r["edges"]) if r.get("order") else {})
    for n in r["nodes"]:
        n.setdefault("w", 80)
        n.setdefault("h", 40)
    def center(n):
        return n["x"] + n["w"] / 2, n["y"] + n["h"] / 2
    def edge_pt(n, tx_, ty_, at):
        """Where a line from `at`, inside a box or level with it, to (tx_, ty_) leaves the box."""
        (cx_, cy_), (px, py) = center(n), at
        dx, dy = tx_ - px, ty_ - py
        if dx == 0 and dy == 0:
            return px, py
        if n.get("shape") == "cloud":  # its outline is round, so walk from the middle until the line is out of it
            out = lambda k: not in_cloud((px + dx * k - n["x"]) * 62 / n["w"], (py + dy * k - n["y"]) * 42 / n["h"])
            k = next((k / 400 for k in range(401) if out(k / 400)), 0)
            return px + dx * k, py + dy * k
        w = tower(n["x"], n["w"], n["h"])[1] if n.get("shape") == "server" else n["w"]
        sx = (w / 2 + (cx_ - px) * math.copysign(1, dx)) / abs(dx) if dx else 1e9
        sy = (n["h"] / 2 + (cy_ - py) * math.copysign(1, dy)) / abs(dy) if dy else 1e9
        k = max(0, min(sx, sy))
        return px + dx * k, py + dy * k
    ends = {}  # where each edge leaves its first box and reaches its second
    for e in r.get("edges", []):
        a, b = nodes[e["from"]], nodes[e["to"]]
        (ax, ay), (bx, by) = center(a), center(b)
        off = e.get("offset", 0)
        if off:
            nx, ny = -(by - ay), (bx - ax)
            ln = math.hypot(nx, ny) or 1
            ax, ay, bx, by = ax + nx / ln * off, ay + ny / ln * off, bx + nx / ln * off, by + ny / ln * off
        x1, y1 = edge_pt(a, bx, by, (ax, ay))
        x2, y2 = edge_pt(b, ax, ay, (bx, by))
        ends[id(e)] = (x1, y1), (x2, y2)
    s += [prim(el, cx, L) for el in r.get("els", []) if el["p"] == "map"]  # under the lines
    trips, L = dot_trips(r, steps, ends, L, v)
    arrive = {}  # when the last dot reaches each node, for a node that answers
    for e in r.get("edges", []):
        for t0, t1, back, *_ in trips.get(id(e), []):
            n = e["from"] if back else e["to"]
            arrive[n] = max(t1, arrive.get(n, 0))
    for e in r.get("edges", []):
        (x1, y1), (x2, y2) = ends[id(e)]
        first = len(s)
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
        dcol = tone(e.get("dot_tone") or (e.get("tone") if e.get("tone") in ("red", "green", "amber") else "accent"))  # a red, green or amber line has a dot of its own colour
        mine = trips.get(id(e), [])
        if mine:
            stop = .5 if e.get("blocked") else 1
            ends_at = [p if nodes[n].get("shape", "box") in OPAQUE else None for n, p in ((e["from"], (x1, y1)), (e["to"], (x2, y2)))]
            size = 4.5 if not e.get("packed") else 4.5 * math.ceil(e["packed"] / 2) + 4

            def spot(u, spare):  # `u`: 0 is the first box, 1 the second. `spare`: how far under the edge of a box
                k = spare if under(u) else -4
                return x1 + (x2 - x1) * u * stop + (2 * u - 1) * k * math.cos(ang), y1 + (y2 - y1) * u * stop + (2 * u - 1) * k * math.sin(ang)
            under = lambda u: ends_at[u] is not None and not (u and e.get("blocked"))
            path = [spot(0, size + 2), spot(1, size + 2)]
            for lane in ([mine] if steps else [[t] for t in mine]):
                fr, period = [], lane[0][3]
                for t0, t1, back, *_ in lane:
                    a, b = (1, 0) if back else (0, 1)
                    pace = math.dist(spot(0, 0), spot(1, 0)) / (t1 - t0)  # from edge to edge
                    before, after = min(size + 2, .45 * pace) if under(a) else 0, size + 2 if under(b) else 0
                    p, q = spot(a, before), spot(b, after)
                    put = lambda pt, o: f"transform:translate({pt[0] - path[0][0]:.1f}px,{pt[1] - path[0][1]:.1f}px);opacity:{o}"
                    g0, g1, blink = 100 * (t0 - before / pace) / period, 100 * (t1 + after / pace) / period, 100 * .25 / period
                    last = 0 if e.get("blocked") or under(b) else blink  # it stops at the block and fades there; under a box nobody sees it go
                    along = lambda share: put([a + (b - a) * share for a, b in zip(p, q)], 1)
                    fr += [(g0 - .01, put(p, 0)), (g0 + blink, along(blink / (g1 - g0))), (g1 - last, along(1 - last / (g1 - g0))), (g1 + (3 * blink if e.get("blocked") else .01), put(q, 0))]
                fr = [(0, fr[0][1])] + fr + [(100, fr[0][1])]
                c = cx.anim(fr, period, small=True, delay=0 if steps else lane[0][4] - period, fixed=not steps)
                (x, y), n = path[0], e.get("packed", 1)
                if e.get("carry"):
                    s.append(carried(c, x, y, e["carry"], dcol))
                elif n > 1:  # one load with several rows in it
                    wide = 9 * math.ceil(n / 2) + 7
                    s.append(f'<g class="{c}" data-mark=""><rect x="{x - wide / 2:.1f}" y="{y - 12.5:.1f}" width="{wide}" height="25" rx="7" fill="#fff" stroke="{dcol}" stroke-width="1.8"/>'
                             + "".join(f'<circle cx="{x + 9 * (k // 2 - (math.ceil(n / 2) - 1) / 2):.1f}" cy="{y + 9 * (k % 2) - 4.5:.1f}" r="3.2" fill="{dcol}"/>' for k in range(n)) + "</g>")
                else:
                    s.append(f'<circle class="{c}" cx="{x:.1f}" cy="{y:.1f}" r="{size}" fill="{dcol}"/>')
    cx.steps = last_step(r["nodes"])
    for n in r["nodes"]:
        first = len(s)
        st = n.get("tone", "white")
        stroke = tone(n.get("stroke", "ink" if st != "red" else "red"))
        shape = n.get("shape", "box")
        cls = ""
        if n.get("anim"):
            a = n["anim"]
            if steps:  # in step with the dots: `step: 2` is when the dot of step 2 lands, and a node with an arrow answers its own dot
                when = [t1 for e in r["edges"] for (_, t1, *_), k in zip(trips.get(id(e), []), sorted(steps.get(id(e), []), key=abs)) if abs(k) == a.get("step")]
                when = when or [arrive[n["id"]]] if n["id"] in arrive else when
                a = {k: x for k, x in a.items() if k not in ("delay", "step")} | {"L": L} | ({"at": max(when) / L} if when else {})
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
        elif shape == "cloud":
            dash = ' stroke-dasharray="5 4"' if n.get("dashed") else ""
            s.append(f'<path{cls} d="{cloud_path(x, y, w, h)}" fill="{fill(st)}" stroke="{stroke}" stroke-width="2" stroke-linejoin="round"{dash}/>')
        elif shape == "none":
            pass
        elif shape == "person":  # a stick figure as high as the node, with its label below; `count` draws a small group
            k, many = h / 46, n.get("count", 1)
            col = "ink" if st == "white" else st
            for j in range(many):
                s.append(prim({"p": "person", "x": x + w / 2 + (j - (many - 1) / 2) * 21 * k, "y": y + 8 * k, "s": k, "tone": n.get("stroke", col)}, cx, L))
        elif shape in DEVICES:  # drawn as itself, with its label below
            col = n.get("stroke", "ink" if st == "white" else st)
            s.append(f'<g{cls}>{prim({"p": shape, "x": x, "y": y, "w": w, "h": h, "tone": col, "fill": st, "dashed": n.get("dashed")}, cx, L)}</g>')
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
        mx = x + w / 2
        if shape == "cloud":
            mid = y + h * .6  # the bottom of a cloud is wider than its top
        if n.get("icon"):
            at, (mx, mid) = iconed(n["icon"], x, y, w, h, lines, fs)
            s.append(icon(n["icon"], *at, tc))
        for j, ln in enumerate(lines):
            yy = mid + 4 + (j - (len(lines) - 1) / 2) * (fs + 2)
            s.append(text(mx, yy, ln, fs, tc, 600, "middle", masked=masked[j]))
        if n.get("sub"):
            s.append(text(x + w / 2, y + h + 13 + (len(lines) * (fs + 2) if below else 0), n["sub"], 9, MUTED, 500, "middle"))
        if whole:
            s.append("</g>")
        if n.get("step"):  # as in a scene: faint first, then it stays
            s[first:] = [f'<g class="{step_class("step", n["step"], cx, steps_loop(L, cx.steps))}">' + "".join(s[first:]) + "</g>"]
        if n.get("keep"):
            s[first:] = [keep_colors("".join(s[first:]))]
    for nt in r.get("notes", []):
        s.append(text(nt["x"], nt["y"], nt["text"], nt.get("size", 10), tone(nt.get("tone", "muted")), nt.get("weight", 500), nt.get("anchor", "start")))
    cx.dots = scene_dots(r.get("els", []), cx)
    s += [prim(el, cx, L) for el in r.get("els", []) if el["p"] != "map"]  # scene elements on top, such as a lock on a server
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


MOTION_SPEED, MOTION_PEAK = 70, 220  # canvas units per second: from one end of a track to the other, and in the quickest part of an easing curve. For `quick: true` only


def motion(r, cx):
    """rows: [{label, frames:[[pct, x, y?, sx?, sy?, rot?]], timing, shape, tone}]; `rest`: seconds of standing still in every loop.
    `onion: 10`: faint copies of the shape at 10 equal steps in time, so the movement can be read while it rests; `onion: turns`: only where it turns or stops.
    `quick: true`: a word about movement itself, which may go up to MOTION_PEAK so that its feel can still be seen. All others keep to MOVE_SPEED."""
    move, pause = r.get("L", 2.4), r.get("rest", 0)
    if not r.get("real_speed"):  # as a whole, so the easing keeps its shape
        far = [max(f[1] for f in row["frames"]) - min(f[1] for f in row["frames"]) for row in r["rows"]]
        busy = [sum(q[0] - p[0] for p, q in zip(row["frames"], row["frames"][1:]) if p[1] != q[1]) / 100 for row in r["rows"]]
        peak = [abs(q[1] - p[1]) / (q[0] - p[0]) for row in r["rows"] if row.get("timing") != "step-end" for p, q in zip(row["frames"], row["frames"][1:]) if q[0] > p[0]]
        move = max([move] + [100 * v * (W - 24 - r.get("x0", 96)) * cx.scale / (MOTION_PEAK if r.get("quick") else MOVE_SPEED) for v in peak] + [d * (W - 24 - r.get("x0", 96)) * cx.scale / (MOTION_SPEED if r.get("quick") else MOVE_SPEED) for d, b in zip(far, busy) if b])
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
        c = cx.anim(frs, L, row.get("timing", "linear"), origin=row.get("origin", "center"), fixed=True)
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
    if cx.steps:
        L = steps_loop(L, cx.steps)
    cx.dots = scene_dots(r["els"], cx)
    s = []
    for el in r["els"]:
        s.append(prim(el, cx, L))
    return H, "".join(s)


def keep_colors(svg):
    """Writes colours as rgb(), which the dark mode selectors in style.css do not match."""
    return re.sub(r'"#([0-9a-f]{3}|[0-9a-f]{6})"', lambda m: '"rgb({},{},{})"'.format(*(int(x, 16) for x in re.findall("..", m[1] if len(m[1]) == 6 else "".join(c * 2 for c in m[1])))), svg)


FAINT = .4  # what is still to come, or already thrown away: pale, but readable


def steps_loop(L, n):
    """Long enough for every step to be read: 1.6 seconds each, and half of that when there are many."""
    return max(L, 1.6 * min(n, 6) + .8 * max(0, n - 6) + 4)


def last_step(els):
    return max((max(e.get("step", 0), e.get("drop", 0), last_step(e.get("els", []))) for e in els), default=0)


def in_steps(el, cx, L):
    """`step: 2` starts an element faint and fills it in at step 2. `drop: 2` fades a full one at step 2, for what is ruled out."""
    kind = "step" if el.get("step") else "drop"
    rest = f' opacity="{FAINT}"' if kind == "drop" else ""  # with reduced motion the finished picture shows
    return f'<g class="{step_class(kind, el[kind], cx, L)}"{rest}>{prim({k: v for k, v in el.items() if k != kind}, cx, L)}</g>'


def step_class(kind, n, cx, L):
    slot = min(62 / cx.steps, 20)  # the finished picture then stays for at least a third of the loop
    before, after = (FAINT, 1) if kind == "step" else (1, FAINT)
    t = 6 + (n - 1) * slot
    return cx.anim([(0, f"opacity:{before}"), (t, f"opacity:{before}"), (t + min(10, slot * .8), f"opacity:{after}"), (91, f"opacity:{after}"), (100, f"opacity:{before}")], L)


def strokes(el):
    """The path of each stroke of an arrow, a line or a path."""
    return [d.strip() for d in re.findall(r"M[^M]*", el.get("d") or f'M{el["x"]} {el["y"]} L{el["x2"]} {el["y2"]}')]


def flat(els):
    for e in els:
        yield e
        yield from flat(e.get("els", []))


def further(p, q, far):
    """The point `far` past `q`, on the line from `p`."""
    k = math.dist(p, q) or 1
    return tuple(b + (b - a) / k * far for a, b in zip(p, q))


def scene_dots(els, cx):
    """When the dot on each stroke of a scene travels: {path: (start, end)}, and the loop they share. As in a `flow`, a dot that goes into a box comes out
    of it when it would have crossed it, and dots that leave one box, or go into one box, arrive together."""
    v = DOT_SPEED / cx.scale
    els = list(flat(els))
    lines = [d for e in els if e.get("dot") for d in strokes(e)]
    path = {d: sample_path(d) for d in lines}
    solid = [(e["x"], e["y"], e["w"], e["h"]) for e in els if e["p"] in SOLID and "w" in e and "h" in e and e.get("fill") != "none" and not e.get("side")]

    def beyond(p, q):
        """The box that a line from `p` to `q` would run into if it went on, and the point where it would: [box, point]."""
        inside = lambda b, u: b[0] <= u[0] <= b[0] + b[2] and b[1] <= u[1] <= b[1] + b[3]
        for far in range(1, 21):
            on = further(p, q, far)
            for b in solid:
                if inside(b, on) and not inside(b, q):
                    return b, on
        return None, q

    cx.behind = {}
    for d, q in path.items():
        (first, a), (last, b) = beyond(q[1], q[0]), beyond(q[-2], q[-1])
        path[d] = [a] * bool(first) + q + [b] * bool(last)
        cx.behind[d] = first, last
    cx.path = path
    lasts = {d: sum(map(math.dist, q, q[1:])) / v for d, q in path.items()}
    boxes = []
    for e in els:
        if e["p"] == "person":
            k = e.get("s", 1)
            boxes.append((e["x"] - 12 * k, e["y"] - 9 * k, e["x"] + 12 * k, e["y"] + 40 * k))
        elif e["p"] in ("dot", "ring"):
            r = e.get("r", 6)
            boxes.append((e["x"] - r, e["y"] - r, e["x"] + r, e["y"] + r))
        elif "w" in e and "x" in e and e["p"] not in ("bars", "gradient") and e.get("w") < 200:
            boxes.append((e["x"], e["y"], e["x"] + e["w"], e["y"] + e.get("h", 20)))
    gap = lambda b, q: math.hypot(max(b[0] - q[0], 0, q[0] - b[2]), max(b[1] - q[1], 0, q[1] - b[3]))
    near = lambda b, q: b[0] - 24 <= q[0] <= b[2] + 24 and b[1] - 24 <= q[1] <= b[3] + 24
    joined = lambda c, d: math.dist(path[c][-1], path[d][0]) < 12 or any(near(b, path[c][-1]) and near(b, path[d][0]) for b in boxes)

    def place(q):
        """The box at this end of a stroke: the nearest one."""
        b = min(boxes, key=lambda b: gap(b, q), default=None)
        return b if b and gap(b, q) <= 24 else tuple(round(c / 12) for c in q)

    came, turn = {}, {}

    def leads(d, c, seen=()):
        """Whether the dot of `d` goes on, over other lines, to the one of `c`."""
        return any(e == c or leads(e, c, (*seen, d)) for e in path if e != d and e not in seen and joined(d, e))

    def order(d, seen):
        """1 for a dot that nothing comes before, 2 for the next one in the chain."""
        if d not in turn:
            rank = list(path).index
            came[d] = [c for c in path if c != d and c not in seen and joined(c, d) and not (rank(c) > rank(d) and leads(d, c))]  # a round trip starts with the line that is listed first
            turn[d] = 1 + max((order(c, seen + [d]) for c in came[d]), default=0)
        return turn[d]

    out = {}
    for k in range(1, max((order(d, [d]) for d in path), default=0) + 1):
        plan = {}
        for d in (d for d in path if turn[d] == k):
            t0 = max((out[c][1] + through(path[c][-1], path[d][0], v) for c in came[d] if c in out), default=.9)  # .9: time to come out from behind its first box
            plan[d] = (t0, t0 + lasts[d], place(path[d][0]), place(path[d][-1]))
        for d, t1 in together(plan).items():
            out[d] = (plan[d][0], t1)
    return out, max([SHORTEST_LOOP - 1] + [t + 1.2 for _, t in out.values()])


SOLID = ("box", "button", "chip", "field", "window", "phone", "db")  # a dot on a line that ends beside one of these slides behind it


def runner(el, cx, L, col):
    """`dot: true` on an arrow, a line or a path: a small dot travels along each stroke, to show the direction. It goes behind the box at the end."""
    out = ""
    trips, period = cx.dots
    col = ACCENT if col == LINE else col  # it would not stand out on a pale line
    r = el.get("dot_r", 4)
    for d in strokes(el):
        t0, t1 = trips[d]
        pts, (first, last) = cx.path[d], cx.behind[d]
        speed = sum(map(math.dist, pts, pts[1:])) / (t1 - t0)
        before, after = min(r + 2, (t0 - .35) * speed) if first else 0, r + 2 if last else 0
        spot = lambda q: f"{q[0]:.1f} {q[1]:.1f}"
        way = d
        if first:
            way = f"M{spot(further(pts[1], pts[0], before))} L" + way.lstrip()[1:]
        if last:
            way += f" L{spot(further(pts[-2], pts[-1], after))}"
        at = [100 * (t0 - before / speed) / period, 100 * (t1 + after / speed) / period]
        c = cx.preset("follow", period, d=way, fade=True, at=at, steps=24 if el.get("d") else 1, fixed=True)
        dot = carried(c, 0, 0, el["carry"], col) if el.get("carry") else f'<circle data-mark="" class="{c}" cx="0" cy="0" r="{r}" fill="{col}"/>'
        if first or last:
            cx.n += 1
            holes = "".join(f"M{x} {y}h{w}v{h}h{-w}Z" for x, y, w, h in sorted({b for b in (first, last) if b}))
            dot = f'<clipPath id="{cx.p}{cx.n}"><path clip-rule="evenodd" d="M-40 -40H{W + 40}V600H-40Z{holes}"/></clipPath><g clip-path="url(#{cx.p}{cx.n})">{dot}</g>'
        out += dot
    return out


def middle(el):
    """The point that a turning element goes around. A circular arrow is open on one side, so the middle of its outline is not the middle of its circle."""
    if el["p"] in ("loop", "ring", "dot"):
        return [el["x"], el["y"]]
    return next((middle(e) for e in el.get("els", []) if e["p"] in ("loop", "ring")), None)


def prim(el, cx, L):
    if (el.get("anim") or {}).get("preset") == "spin" and "pivot" not in el["anim"]:
        el = {**el, "anim": {**el["anim"], "pivot": middle(el)}}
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
            ty_ = y + h / 2
            if el.get("icon"):
                at, (tx_, ty_) = iconed(el["icon"], x, y, w, h, [lab], el.get("size", 11))
                out += icon(el["icon"], *at, tc)
            out += text(tx_, ty_ + el.get("size", 11) * .364, lab, el.get("size", 11), tone(el.get("text_tone"), tc) if el.get("text_tone") else tc, 600, al)
        lab = ""
        if cls:
            out = f'<g class="{cls}">{out.replace(ca, "", 1)}</g>'
            cls = ""
    elif p == "row":  # list row: avatar + two bars
        edge = f' stroke="{tone(el["fill"])}" stroke-width="1.8"' if el.get("fill") in ("accent", "red", "green", "amber") else ""  # a tint alone is too pale to see
        out = (f'<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="{fl}"{edge}/>'
               f'<circle cx="{x + 14}" cy="{y + h / 2}" r="{min(9, h / 2 - 3)}" fill="{solid(el.get("avatar"))}"/>'
               f'<rect x="{x + 30}" y="{y + h / 2 - 7}" width="{w * .5}" height="5" rx="2.5" fill="{LINE}"/>'
               f'<rect x="{x + 30}" y="{y + h / 2 + 2}" width="{w * .32}" height="5" rx="2.5" fill="{TRACK}"/></g>')
        cls = ""
    elif p == "bars":  # stacked placeholder lines
        n = el.get("n", 3)
        out = f'<g{ca}>' + "".join(f'<rect x="{x}" y="{y + k * (h / n)}" width="{w * (1 - .18 * (k % 3))}" height="{max(3, h / n - 5)}" rx="2.5" fill="{solid(el.get("fill"))}"/>' for k in range(n)) + "</g>"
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
            c = cx.loop(fr, max(L, 9), "step-end", f"opacity:{int(k == n)}", fixed=True)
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
        if el.get("dashed"):  # only its outline: a server that is gone, or not there yet
            return f'<rect{ca} x="{x:.1f}" y="{y}" width="{w:.1f}" height="{h}" rx="{h * .065:.1f}" fill="none" stroke="{col}" stroke-width="2" stroke-dasharray="5 4"/>'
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
    elif p == "speech":  # what someone says; `tail: [x, y]` points at the speaker's head, and the label may have several lines
        size, lines = el.get("size", 11), str(lab).split("\n")
        masked = blank(lab).split("\n")
        out = f'<path d="{speech_path(x, y, w, h, el.get("tail"), max(9, size * .75), max(13, size * 1.1))}" fill="{fl}" stroke="{col}" stroke-width="1.8" stroke-linejoin="round"/>'
        out += "".join(text(x + w / 2, y + h / 2 + size * .364 + (j - (len(lines) - 1) / 2) * size * 1.35, ln, size, tone(el.get("text_tone", "ink")), 600, "middle", masked=masked[j]) for j, ln in enumerate(lines) if ln)
        out = f'<g{ca}>{out}</g>'
        lab = cls = ""
    elif p == "map":  # the world, behind everything else; `view: [west, south, east, north]` in degrees shows a part of it. Its height follows from its width
        cx.n += 1
        i, view = f"{cx.p}{cx.n}", el.get("view", world.WORLD)
        w, h = el.get("w", W), world.height(view, el.get("w", W))
        out = (f'<clipPath id="{i}"><rect x="{x}" y="{y}" width="{w}" height="{h:.1f}" rx="{el.get("rx", 10)}"/></clipPath>'
               f'<path clip-path="url(#{i})" d="{world.outline(view, x, y, w)}" fill="{fill(el.get("fill", "white"))}" fill-rule="evenodd" stroke="{TRACK}" stroke-width="1.5" stroke-linejoin="round"/>')
    elif p == "signature":  # handwriting that nobody has to read; (x, y) is the left end of the line that it stands on, `s` the size
        k = el.get("s", 1)
        strokes = ("M10 -17 C4 -15 2 -10 6 -10 C12 -10 18 -18 15 -20 C12 -21 10 -8 7 0 C6 3 3 3 3 0 C4 -4 14 -5 19 -7 C16 -2 18 0 20 -1 C23 -3 25 -14 25 -17 C24 -19 22 -10 23 -2 C24 1 27 -5 29 -7 "
                   "C28 -3 28 0 30 -1 C32 -2 33 -7 35 -7 C36 -6 34 -1 36 -1 C39 -1 40 -6 42 -7 C44 -6 41 -1 44 -1 C49 -1 54 -6 64 -5")
        pairs = re.sub(r"(-?\d+) (-?\d+)", lambda m: f"{x + int(m[1]) * k:g} {y + int(m[2]) * k:g}", strokes)
        out = f'<path{ca} d="{pairs}" fill="none" stroke="{tone(el.get("tone", "ink"))}" stroke-width="{el.get("sw", 1.6)}" stroke-linecap="round" stroke-linejoin="round"/>'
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
        c = cx.preset("spin", SPIN)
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
FRAME = .9  # seconds on each frame of the strip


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
    c = cx.loop([(100 * i / n, f"transform:translateX({i * (bw + gap)}px)") for i in range(n)], max(L, n * FRAME), "step-end", fixed=True)
    s.append(f'<rect class="{c}" x="{x0 - 3}" y="{y0 - 3}" width="{bw + 6}" height="{h + 6}" rx="7" fill="none" stroke="{INK}" stroke-width="2"/>')
    return y0 + h + 24, "".join(s)


KINDS = {"timeline": timeline, "flow": flow, "motion": motion, "scene": scene, "chart": chart, "code": code, "frames": frames}


def render_inner(r, cx):
    if "panels" in r and r.get("kind") == "split":
        # two sub-recipes side by side, each scaled to half width
        parts, H = [], 0
        sc = cx.scale = (W - 12) / 2 / W
        subs = []
        for k, sub in enumerate(r["panels"]):
            h, body = KINDS[sub["kind"]](sub, cx)
            subs.append((h, body, sub.get("title")))
            H = max(H, h)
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
    _hide = hide_pattern(term, [*recipe.get("hide", ()), *sides(term)]) if term and not recipe.get("show_term") else None
    cx = Ctx(key)
    cx.real = recipe.get("real_speed", False)
    try:
        H, body = render_inner(recipe, cx)
        cx.calm()
        said = _hide.sub("blank", html.unescape(label)) if _hide else html.unescape(label)  # a screen reader reads it out on the question side
    finally:
        _hide = None
    css = "".join(cx.css) + (".ans-gap{display:none}" if "ans-gap" in body else "") + RM
    return (f'<svg class="art" role="img" aria-label="{esc(said)}" viewBox="0 0 {W} {H:.0f}" xmlns="http://www.w3.org/2000/svg">'
            f'<style>{css}</style><rect width="{W}" height="{H:.0f}" rx="10" fill="{BG}"/>{body}</svg>')
