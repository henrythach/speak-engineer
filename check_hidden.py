"""Finds pictures that hide a part of themselves for a while, so the learner has to wait for it.

    python check_hidden.py              # every word
    python check_hidden.py stable-sort  # only these words

Plays each picture's loop in Chrome and fails when a word or a shape is nearly invisible for part of it. Faint steps
(`step`, `drop`) can still be read, so they pass. Travelling dots, other small dots and the marks on a timeline may come and
go. A picture where something may fade for a good reason goes in one of the lists below.
"""
import glob
import sys
from concurrent.futures import ProcessPoolExecutor

import yaml
from playwright.sync_api import sync_playwright

sys.path.insert(0, "lib")
import art  # noqa: E402

# the movement is the word
MOVEMENT = """
    active-state choreography cooldown crossfade enter-and-exit-transitions haptic-feedback juice microinteraction rubber-banding screen-shake secondary-action shape-morphing shared-element-transition
"""
# only a highlight, a ripple or a marker comes and goes; the content stays
MARKER = """
    arrow-code atomic-operation beachhead binary-search-tree blast-radius breadth-first-search code-review code-smell continuity counterexample decision-fatigue diff duplicated-code error-budget focal-point
    focus-trap instrumentation keyboard-navigation peter-principle pit-of-success repeated-switch reward-hacking snapshot-test
    todo-marker touch-target trie working-memory
"""
# removal is the lesson: the part fades, and an outline of it stays
OUTLINE = """
    blue-green-deployment bus-factor cattle-not-pets compaction container-orchestration crypto-shredding force-push git-reset
    hedging immutable-infrastructure orphaned-record price-elasticity soft-delete undo-window write-skew
"""
ALLOWED = set((MOVEMENT + MARKER + OUTLINE).split())
FAINT, LONG = .3, .04  # opacity below which a part counts as hidden, and the share of the loop it may be

JS = """([FAINT, LONG]) => {
  const svg = document.querySelector("svg"), anims = document.getAnimations(), steps = 50;
  anims.forEach(a => a.pause());
  const loop = Math.max(0, ...anims.map(a => a.effect.getTiming().duration));
  const parts = [...svg.querySelectorAll("text, rect, circle, path, line, ellipse")].filter(e =>
    !e.closest("clipPath, defs, [data-mark]") && !(e.tagName === "circle" && +e.getAttribute("r") <= 6)).slice(1);
  const seen = parts.map(() => []);
  for (let k = 0; k < steps; k++) {
    anims.forEach(a => a.currentTime = loop * k / steps);
    parts.forEach((e, i) => {
      let opacity = 1;
      for (let x = e; x !== svg; x = x.parentElement) opacity *= +getComputedStyle(x).opacity;
      seen[i].push(opacity);
    });
  }
  return parts.map((e, i) => [e.textContent || e.tagName, seen[i].filter(o => o < FAINT).length / steps, Math.max(...seen[i])])
    .filter(([, hidden, most]) => most >= FAINT && hidden > LONG).map(([name, hidden]) => [name, hidden]);
}"""


def hidden_parts(words):
    found = []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page()
        for w in words:
            page.set_content(art.render(w["id"], w["art"]))
            parts = page.evaluate(JS, [FAINT, LONG])
            if parts:
                found.append((w["id"], parts))
        browser.close()
    return found


if __name__ == "__main__":
    words = [w for f in sorted(glob.glob("words/*.yaml")) for w in yaml.load(open(f, encoding="utf-8"), getattr(yaml, "CSafeLoader", yaml.SafeLoader))["words"]]
    if sys.argv[1:]:
        words = [w for w in words if w["id"] in sys.argv[1:]]
    with ProcessPoolExecutor(4) as pool:
        found = [x for part in pool.map(hidden_parts, [words[k::4] for k in range(4)]) for x in part]
    bad = [(i, parts) for i, parts in found if i not in ALLOWED]
    for i, parts in sorted(bad):
        print(f"{i}: " + ", ".join(f'"{name[:30]}" hidden {share:.0%} of the loop' for name, share in parts[:4]))
    print(f"{len(words)} pictures, {len(bad)} hide a part")
    sys.exit(bool(bad))
