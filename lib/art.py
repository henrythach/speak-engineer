"""The pictures, for the checks that are written in Python. src/art.rs draws them: change that, and not this.

This asks it for a picture, and has the sums that the checks do with one.
"""
import re

from speak import ask

_limits = ask(limits=True)
W, BG, INK, ACCENT, RM, TONES = (_limits[k] for k in ("W", "BG", "INK", "ACCENT", "RM", "TONES"))
MOVE_SPEED, FADE_SPEED, SCALE_SPEED, TURN_SPEED, MOTION_PEAK = (_limits[k] for k in ("MOVE_SPEED", "FADE_SPEED", "SCALE_SPEED", "TURN_SPEED", "MOTION_PEAK"))  # units, shares, and degrees a second
SHORTEST_LOOP, SPIN = _limits["SHORTEST_LOOP"], _limits["SPIN"]  # seconds


def render(key, recipe, label="", term=None):
    """A complete <svg> for one recipe. With `term`, the card's own word is blank on the question side."""
    return ask(draw=recipe, key=key, label=label, term=term)["svg"]


def draw(key, recipe, label="", term=None):
    """The same, and which keys it read: [[the number that a part has under PART, key], ...]"""
    said = ask(draw=recipe, key=key, label=label, term=term)
    return said["svg"], said["read"]


PART = "\1part"


def hide_word(s, term):
    """The scenario is only shown on the question side, so the word itself becomes a blank."""
    return ask(hide=s, term=term)["text"]


def sides(term):
    """Each side of “X vs Y” is half of the answer."""
    return ask(sides=term)["sides"]


def tone(t):
    return TONES.get(t, t)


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


def tower(x, w, h):
    """Where a server stands in its space: a tower is narrower than the space, and in the middle of it."""
    tw = min(w, h * .62)
    return x + (w - tw) / 2, tw


def strokes(el):
    """The path of each stroke of an arrow, a line or a path."""
    return [d.strip() for d in re.findall(r"M[^M]*", el.get("d") or f'M{el["x"]} {el["y"]} L{el["x2"]} {el["y2"]}')]


def flat(els):
    for e in els:
        yield e
        yield from flat(e.get("els", []))
