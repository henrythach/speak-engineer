"""Render every illustration of one category file into a contact sheet PNG (for checking).

    python preview.py words/06-accessibility.yaml light 1500            # answer side, 1.5 s into the animation
    python preview.py words/06-accessibility.yaml dark-question 3000    # dark mode, with the card's own word blanked out

Modes: light, dark, question (light), dark-question.
"""
import sys, os, yaml, subprocess
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "lib"))
import art
ROOT = os.path.dirname(os.path.abspath(__file__))
path = sys.argv[1]
mode = sys.argv[2] if len(sys.argv) > 2 else "light"
assert mode in ("light", "dark", "question", "dark-question"), f"unknown mode {mode}: use light, dark, question or dark-question"
t_ms = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
d = yaml.safe_load(open(path))
cells = []
for w in d["words"]:
    svgs = art.render(w["id"], w["art"], term=w["term"])
    if w.get("back_art") and "question" not in mode:
        svgs += art.render(w["id"] + ":back", w["back_art"])
    cells.append(f'<div class="c"><p>{w["term"]}</p>{svgs}</div>')
css = open(os.path.join(ROOT, "templates", "style.css")).read().replace('url("_', f'url("file://{ROOT}/media/_')
page = f'''<!doctype html><html><head><meta charset="utf-8"><style>{css}
body.card{{margin:0;padding:0;background:var(--surf)}}.g{{display:grid;grid-template-columns:repeat(5,340px);gap:14px;padding:14px}}
.c p{{margin:0 0 4px;font:600 13px Inter}}.c svg{{width:340px;display:block;margin-bottom:6px}}</style></head>
<body class="card{" nightMode" if "dark" in mode else ""}"><div class="g{" ask-art" if "question" in mode else ""}">{"".join(cells)}</div><script>
for (const a of document.getAnimations()) {{ a.pause(); a.currentTime = {t_ms}; }}
</script></body></html>'''
name = os.path.splitext(os.path.basename(path))[0]
html_p = f"/tmp/prev_{name}.html"; open(html_p, "w").write(page)
rows = (len(cells) + 4) // 5
out = f"/tmp/prev_{name}_{mode}_{t_ms}.png"
subprocess.run(["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", f"--window-size={5*354+14},{rows*330}",
                "--virtual-time-budget=3000", f"--screenshot={out}", f"file://{html_p}"], capture_output=True, timeout=120)
print(out)
