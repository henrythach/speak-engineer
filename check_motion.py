"""Finds pictures that move too fast to sit beside a text that someone is reading.

    python check_motion.py              # every word, a few seconds
    python check_motion.py adapter-pattern  # only these words

Reads the finished animation of each picture (not the recipe) and fails when something moves, fades, grows, or turns faster than
the limits in `lib/art.py`, when a loop repeats too soon, when something jumps back at the end of its loop, or when a step comes after 100% of it (browsers skip those,
so the load in `batching` never left its box). That dots take their time
inside a box is not measured here: `art.py` does that for every picture. It also slows down what is too fast by itself, so a failure here usually means a new kind of animation that
does not go through `Ctx.loop`. Where the speed itself is the lesson, set `real_speed: true` in the recipe and list the word below.
"""
import glob
import math
import re
import sys

import yaml

sys.path.insert(0, "lib")
import art  # noqa: E402

# the speed is the lesson; each of these stands still for a while in every loop
REAL_SPEED = set("""
""".split())
# words about movement itself: `quick: true` lets them move up to MOTION_PEAK, because at the usual speed a spring or a stagger can no longer be seen
QUICK = set("""
    anticipation compositor-friendly-properties damping delta-time duration ease-in ease-out easing-curve fill-mode follow-through frame-rate interruptible-animation jank
    keyframe lerp magnetism momentum-scrolling overshoot parallax ping-pong-loop render-interpolation scroll-snapping smooth-scrolling spring-physics squash-and-stretch stagger
""".split())
MARGIN = 1.05  # rounding


def loops(svg):
    """(name, seconds, timing, [(percent, css)]) of every animation in a picture."""
    frames = {m[1]: [(float(p), d) for p, d in re.findall(r"([\d.]+)%\{([^}]*)\}", m[2])] for m in re.finditer(r"@keyframes (\w+)\{((?:[^{}]*\{[^{}]*\})*)\}", svg)}
    for m in re.finditer(r"animation:(\w+) ([\d.]+)s ([\w-]+(?:\([^)]*\))?) infinite", svg):
        yield m[1], float(m[2]), m[3], frames[m[1]]


def quick(recipe):
    return bool(recipe.get("quick")) or any(quick(p) for p in recipe.get("panels", []))


def kinds(recipe):
    return {k for p in recipe.get("panels", []) for k in kinds(p)} | {recipe.get("kind")}


def seen(a):
    return a.get("opacity", 1)


def apart(a, b):
    return math.hypot(a.get("x", 0) - b.get("x", 0), a.get("y", 0) - b.get("y", 0))


def faults(word):
    recipe = word["art"]
    seamless = "'seamless': True" in str(recipe)  # a moving pattern: the end of its loop looks like the start
    svg = art.render(word["id"], recipe)
    out, moving = [], "motion" in kinds(recipe)
    panel = (art.W - 12) / 2 / art.W if recipe["kind"] == "split" else 1
    for name, L, timing, frames in loops(svg):
        dot = re.search(rf'<circle[^>]*class="{name}"[^>]* r="([\d.]+)"', svg)
        dot = bool(dot) and float(dot[1]) <= 12 or f'class="{name}" data-mark=""' in svg
        steady = dot and "flow" in kinds(recipe)
        least = 1.2 if steady else 4 if dot else art.SHORTEST_LOOP
        wheel = "rotate(360deg)" in frames[-1][1]  # it goes round and round, so nothing jumps back at the end of the loop
        if L * MARGIN < least and not moving and not wheel:
            out.append(f"repeats every {L:g} s, at least {least:g}")
        if (last := max(p for p, _ in frames)) > 100:
            out.append(f"has a step at {last:g}% of its loop: a browser skips every step after 100%, so the part stops short or jumps back")
        poses = [art.pose(d) for _, d in frames]
        for (p0, _), (p1, _), a, b in zip(frames, frames[1:], poses, poses[1:]):
            t = (p1 - p0) / 100 * L
            b.update({k: v for k, v in a.items() if k not in b})
            if p1 - p0 <= .2 or timing == "step-end":  # a cut: fine when it is faint
                if apart(a, b) * panel > 12 and min(seen(a), seen(b)) > .35 and not moving and not timing == "step-end":
                    out.append("jumps from one place to another")
                continue
            if max(seen(a), seen(b)) < .05:
                continue
            speed, most = apart(a, b) * panel / t, art.MOTION_PEAK if quick(recipe) else art.MOVE_SPEED
            if speed > most * MARGIN:
                out.append(f"moves {speed:.0f} units a second, at most {most}")
            fade = abs(seen(a) - seen(b)) / t
            if fade > art.FADE_SPEED * MARGIN * (4.5 if dot or 'data-mark="" class="' + name in svg else 1):
                out.append(f"fades in {1 / fade:.1f} s, at least {1 / art.FADE_SPEED:.1f}")
            turn = abs(a.get("turn", 0) - b.get("turn", 0)) / t
            if turn > max(art.TURN_SPEED, 360 / art.SPIN) * MARGIN and not moving:
                out.append(f"turns {turn:.0f} degrees a second, at most {art.TURN_SPEED}")
            size = max(abs(a.get(k, 1) - b.get(k, 1)) for k in ("sx", "sy")) / t
            if size > art.SCALE_SPEED * MARGIN and not moving:
                out.append(f"grows {size:.1f} times its size a second, at most {art.SCALE_SPEED}")
        if apart(poses[0], poses[-1]) * panel > 12 and min(seen(poses[0]), seen(poses[-1])) > .35 and not moving and not seamless and timing != "step-end":
            out.append("jumps back at the end of the loop")
    return sorted(set(out))


if __name__ == "__main__":
    words = [w for f in sorted(glob.glob("words/*.yaml")) for w in yaml.load(open(f, encoding="utf-8"), getattr(yaml, "CSafeLoader", yaml.SafeLoader))["words"]]
    if sys.argv[1:]:
        words = [w for w in words if w["id"] in sys.argv[1:]]
    bad = {w["id"]: f for w in words if w["id"] not in REAL_SPEED and (f := faults(w))}
    bad |= {w["id"]: ["has `real_speed`, but is not listed in check_motion.py"] for w in words if w["art"].get("real_speed") and w["id"] not in REAL_SPEED}
    bad |= {w["id"]: ["has `quick`, but is not listed in check_motion.py"] for w in words if quick(w["art"]) and w["id"] not in QUICK}
    for i, f in sorted(bad.items()):
        print(f"{i}: " + "; ".join(f[:4]))
    print(f"{len(words)} pictures, {len(bad)} too restless")
    sys.exit(bool(bad))
