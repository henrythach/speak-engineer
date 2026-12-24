"""Draw link-preview pictures (1200x630) for words: what Slack, iMessage and others show when a word is shared.

    pip install -r requirements.txt -r site/check-requirements.txt && playwright install chromium
    python site/make_previews.py debounce circuit-breaker   # -> site/_previews/<id>.png
    python site/make_previews.py                            # every word

A preview is a still picture, so it shows the illustration as people with reduced motion see it.
Chats shrink it to about 360 px wide. That is why the drawing gets nearly all the room and the definition
is left out: chats print it as text above or below the picture.
"""
import argparse, base64, html, os, re, sys

from playwright.sync_api import sync_playwright

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import make_site  # noqa: E402  (also puts lib/ on the path)
import art  # noqa: E402

W, H = 1200, 630


def font(name):
    return base64.b64encode(make_site.read(make_site.ROOT, "media", name)).decode()


def css():
    return f"""
@font-face{{font-family:Inter;src:url(data:font/woff2;base64,{font("_inter.woff2")});font-weight:100 900}}
@font-face{{font-family:Bricolage;src:url(data:font/woff2;base64,{font("_bricolage.woff2")});font-weight:800}}
*{{box-sizing:border-box;margin:0}}
body{{width:{W}px;height:{H}px;padding:32px;display:flex;flex-direction:column;gap:24px;background:#1d4ed8;color:#fff;font-family:Inter}}
.pic{{flex:1;min-height:0;border-radius:24px;overflow:hidden;background:{art.BG}}}
.pic svg{{display:block;width:100%;height:100%}}
.word{{display:flex;align-items:center;gap:32px;padding:0 12px 4px}}
.word div{{flex:1}}
h1{{font:800 88px/1 Bricolage;letter-spacing:-.015em;text-wrap:balance}}
h1.long{{font-size:58px}}
p{{font-weight:500;font-size:34px;line-height:1.2;margin-top:4px;color:#dbe6fd}}
.logo{{flex:none;width:84px;height:84px;border-radius:20px;background:#fff;color:#1d4ed8;font:800 44px/84px Bricolage;text-align:center}}"""


def body(word):
    # "BATNA (best alternative to ...)": the part in brackets goes on a smaller line of its own.
    term, extra = re.fullmatch(r"(.*?)(?: \((.*)\))?", word["term"]).groups()
    long = ' class="long"' if len(term) > 24 else ""
    return (f'<div class="pic">{word["svg"]}</div><div class="word"><div><h1{long}>{html.escape(term)}</h1>'
            f'{f"<p>{html.escape(extra)}</p>" if extra else ""}</div><span class="logo">Se</span></div>')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("ids", nargs="*", help="word ids (default: all)")
    ap.add_argument("--out", default=os.path.join(HERE, "_previews"))
    a = ap.parse_args()
    words = {w["id"]: w for w in make_site.load()[1]}
    unknown = set(a.ids) - set(words)
    assert not unknown, f"not in the deck: {sorted(unknown)}"
    os.makedirs(a.out, exist_ok=True)
    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": W, "height": H}, reduced_motion="reduce")
        page.set_content(f"<style>{css()}</style>")
        for i in a.ids or words:
            page.evaluate("html => { document.body.innerHTML = html; return document.fonts.ready.then(() => 0) }", body(words[i]))
            over = page.evaluate(f"document.documentElement.scrollHeight > {H} || [...document.querySelectorAll('h1,p')].some(e => e.scrollWidth > e.clientWidth)")
            assert not over, f"{i}: the word does not fit"
            page.screenshot(path=os.path.join(a.out, f"{i}.png"))
        browser.close()
    print(f"{a.out}: {len(a.ids or words)} previews")


if __name__ == "__main__":
    main()
