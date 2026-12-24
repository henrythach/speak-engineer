"""Draws favicon.svg and the home screen icons in site/icons/ from logo.py. Run it again only when the logo changes, and commit the files.

    pip install -r site/check-requirements.txt && playwright install chromium
    python site/make_icons.py

Phones cut the corners themselves, so `apple` and `maskable` are full squares. `icon` has round corners of its own, for places that don't.
"""
import os

from playwright.sync_api import sync_playwright

import logo

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "icons")
ICONS = {"apple-180.png": (180, 0), "icon-192.png": (192, .22), "icon-512.png": (512, .22), "maskable-512.png": (512, 0)}  # size, corner

os.makedirs(OUT, exist_ok=True)
with open(os.path.join(HERE, "favicon.svg"), "w") as f:
    f.write(logo.favicon())
with sync_playwright() as p:
    browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM_PATH"))
    for name, (size, corner) in ICONS.items():
        page = browser.new_page(viewport={"width": size, "height": size})
        page.set_content(f"<style>body{{margin:0;background:none}}</style>{logo.tile(size, corner)}")
        page.screenshot(path=os.path.join(OUT, name), omit_background=True)
        page.close()
    browser.close()
