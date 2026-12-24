"""Render every illustration of one category file into a contact sheet PNG (for checking)."""
import sys, os, yaml, subprocess
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "lib"))
import art
ROOT = os.path.dirname(os.path.abspath(__file__))
path = sys.argv[1]
mode = sys.argv[2] if len(sys.argv) > 2 else "final"   # "final" = animations at end state is not possible; we pause at t
t_ms = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
d = yaml.safe_load(open(path))
cells = []
for w in d["words"]:
    svgs = art.render(w["id"], w["art"])
    if w.get("back_art"):
        svgs += art.render(w["id"] + ":back", w["back_art"])
    cells.append(f'<div class="c"><p>{w["term"]}</p>{svgs}</div>')
page = f'''<!doctype html><html><head><style>
@font-face{{font-family:Inter;src:url("{ROOT}/media/_inter.woff2");font-weight:100 900}}
@font-face{{font-family:"Bricolage Grotesque";src:url("{ROOT}/media/_bricolage.woff2");font-weight:800}}
body{{margin:0;background:#fffaf3;font-family:Inter}}.g{{display:grid;grid-template-columns:repeat(5,340px);gap:14px;padding:14px}}
.c p{{margin:0 0 4px;font:600 13px Inter}}.c svg{{width:340px;display:block;margin-bottom:6px}}</style></head>
<body><div class="g">{"".join(cells)}</div><script>
for (const a of document.getAnimations()) {{ a.pause(); a.currentTime = {t_ms}; }}
</script></body></html>'''
name = os.path.splitext(os.path.basename(path))[0]
html_p = f"/tmp/prev_{name}.html"; open(html_p, "w").write(page)
rows = (len(cells) + 4) // 5
out = f"/tmp/prev_{name}_{t_ms}.png"
subprocess.run(["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", f"--window-size={5*354+14},{rows*330}",
                "--virtual-time-budget=3000", f"--screenshot={out}", f"file://{html_p}"], capture_output=True, timeout=120)
print(out)
