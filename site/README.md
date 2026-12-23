# Speak Engineer site

Two pages, published with GitHub Pages at [henrythach.com/speak-engineer](https://henrythach.com/speak-engineer/):

- **Front page** (`index.html`): why the words matter, then the way into the library and the Anki deck.
- **Word library** (`words/index.html`): every word on one page. `words/#debounce` opens a word and `words/#topic-security` goes to a topic, so both can be shared. "Surprise me", or the R key, opens a random word.

| File | What it is |
| --- | --- |
| `make_site.py` | Builds `site/_site/` from `words/*.yaml`, drawing the illustrations with `lib/art.py`. It only reads deck files. Fills the `__PLACEHOLDERS__` in both pages. |
| `partials.html` | Head, theme button and footer shared by both pages. |
| `site.css` | Colours, header, footer and the front page. |
| `library.css`, `library.js`, `search.js` | The word library: list, views, word entry, side panels you can resize, and search. |
| `og.png` | Link-preview image (1200×630). Re-shoot it if the headline or the line under it changes. |

The build also writes `words.json` (all text) and `art/<topic>.json` (illustrations, loaded only for topics on screen).

`make_site.py` lists the words shown on the front page (`SWAP`, `STRIP`) and in the faint wall behind the headline (`WALL`), and the build fails if one of them disappears. The library lists topics alphabetically, so a new topic needs no setup.

`.github/workflows/pages.yml` builds and deploys on pushes to `main` that touch the site or deck content, after every deck release, or by hand. It puts the newest released `.apkg` into the site so visitors can download it directly.

```bash
python site/make_site.py                      # -> site/_site/ (download button links to Releases)
cd site/_site && python -m http.server 8000   # open http://localhost:8000
```
