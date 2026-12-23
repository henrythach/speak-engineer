"""Draws the home screen icons in site/icons/. Run it again only when the logo changes, and commit the PNGs.

    pip install -r site/check-requirements.txt && playwright install chromium
    python site/make_icons.py

Phones cut the corners themselves, so `apple` and `maskable` are full squares. `icon` has round corners of its own, for places that don't.
"""
import base64, os

from playwright.sync_api import sync_playwright

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "icons")
ICONS = {"apple-180.png": (180, 0), "icon-192.png": (192, .22), "icon-512.png": (512, .22), "maskable-512.png": (512, 0)}  # size, corner

with open(os.path.join(HERE, "..", "media", "_bricolage.woff2"), "rb") as f:
    FONT = base64.b64encode(f.read()).decode()

os.makedirs(OUT, exist_ok=True)
with sync_playwright() as p:
    browser = p.chromium.launch()
    for name, (size, corner) in ICONS.items():
        page = browser.new_page(viewport={"width": size, "height": size})
        # Two thirds of the width at most: Android may show only a circle of 80% of the picture.
        page.set_content(f"""<style>@font-face{{font-family:B;src:url(data:font/woff2;base64,{FONT})}}body{{margin:0;background:none}}</style>
          <svg style="display:block" width="{size}" height="{size}" viewBox="0 0 100 100"><rect width="100" height="100" rx="{corner * 100}" fill="#2563eb"/>
          <text x="50" y="68" text-anchor="middle" font-family="B" font-weight="800" font-size="56" letter-spacing="-1" fill="#fff">Se</text></svg>""")
        page.evaluate("document.fonts.ready")
        page.screenshot(path=os.path.join(OUT, name), omit_background=True)
        page.close()
    browser.close()
