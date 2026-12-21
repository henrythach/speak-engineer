# Speak Engineer site

The marketing page for the deck, published with GitHub Pages.

- `index.html`, `site.css`, `site.js` – the page. `index.html` has `__PLACEHOLDERS__` that `make_site.py` fills in.
- `make_site.py` – builds `site/_site/` from `words/*.yaml`, rendering real illustrations with `lib/art.py`. It only reads deck files.
- `og.png` – link-preview image (1200×630). Re-shoot it if the hero changes.
- `.github/workflows/pages.yml` – builds and deploys on pushes to `main` that touch the site or deck content, after every deck release, or by hand. It downloads the newest released `.apkg` into the site so visitors can download it without access to the repo.

```bash
python site/make_site.py                      # -> site/_site/ (download button links to Releases)
cd site/_site && python -m http.server 8000   # open http://localhost:8000
```

Words shown inline on the page (hero, examples) are listed in `FEATURED` in `make_site.py`; the build fails if one of those ids disappears from the deck. Everything else loads from `words.json` when you scroll to "Browse".

## Prototypes

`prototypes/` holds five design directions for turning the site into a browsable word library. They are for review and are not deployed. `python site/prototypes/build.py` builds them into `site/prototypes/_out/`.

`prototypes/library.html` is the chosen direction: the glossary and the picture wall as one page, with the one-at-a-time cards as the self-test.

`prototypes/landing.html` holds three landing pages that lead into the library: one scroll, front door and living wall.
