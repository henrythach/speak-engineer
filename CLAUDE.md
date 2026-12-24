# Speak Engineer

A library of the words engineers need to think clearly and be understood, by AI agents and by people. It is browsable on the website and studied as an Anki deck, so the owner can ask agents, teammates and the business for exactly what they mean ("you can only ask for what you can imagine"). Every word has an animated illustration.

## Layout

| Path | What it is |
| --- | --- |
| `words/NN-category.yaml` | One file per category, built in filename order. The deck content. |
| `lib/art.py` | Illustration library. Turns each word's `art:` recipe into one self-contained animated SVG. |
| `templates/` | Card HTML (3 card types) and `style.css`. |
| `media/` | Bundled fonts (`_inter.woff2`, `_bricolage.woff2`). |
| `build.py` | Builds `dist/speak-engineer-v<version>.apkg`. |
| `check_art.py` | Measures the contrast of every word in every illustration, light and dark. `.github/workflows/art-check.yml` runs it on pull requests. |
| `preview.py` | Renders a contact sheet PNG of one category's illustrations for visual checking. |
| `readme/` | README banner, wide and phone versions. `make_banner.py` draws both SVGs from deck pictures; edit it, not the SVGs. |
| `VERSION` | Current deck version. Bumping it on `main` publishes a GitHub Release. |
| `.github/workflows/release.yml` | Builds on every push; publishes a Release when `VERSION` is new. |
| `site/` | Website (GitHub Pages): a front page and the browsable word library. `python site/make_site.py` builds `site/_site/` from the deck; see `site/README.md`. |
| `site/check.py` | Layout check for the site at phone, tablet and desktop size, with before and after pictures. `.github/workflows/site-check.yml` runs it on pull requests. |
| `site/check_app.py` | Checks the home screen app: works offline, never shows an old version. Run it after changing `site/app.js`, `site/sw.js` or how files are named. `site-check.yml` runs it too. |
| `.github/workflows/pages.yml` | Builds and deploys `site/` to GitHub Pages, bundling the newest released `.apkg`. |

## Commands

```bash
pip install -r requirements.txt
python build.py 1.0                                   # -> dist/speak-engineer-v1.0.apkg
python preview.py words/06-accessibility.yaml final 1500   # -> /tmp/prev_06-accessibility_1500.png (needs google-chrome)
python check_art.py                                   # every word in every picture is readable, light and dark
python site/check.py --against origin/main            # layout check of the site, see site/README.md
```

Before you ask the owner to look at a change to `site/`, run `site/check.py --against origin/main` (add `--browsers chromium` if WebKit is not installed). Look at every changed screen in `site/_check/report.png`, fix or explain any you did not mean to change, and give the owner that picture. They are on a phone or a desktop, rarely both, so the picture has to show both. When a layout bug gets through, add the rule or screen that would have caught it, and prove it by putting the bug back.

Release: bump the number in `VERSION` and push to `main`. The workflow sees there's no Release for that version yet, tags the commit and publishes the Release with the `.apkg`. Don't push tags or create releases by hand. Never commit `.apkg` files; `dist/` is ignored.

## Update-safety rules (do not break)

People import new releases over old ones. Anki matches notes by GUID and refuses updates when the note type changes.

1. Never change or reuse a word's `id`. GUID = `genanki.guid_for("speak-engineer", id)`.
2. Never change `MODEL_ID`, `DECK_ID`, `GUID_NS`, the 16-field list, field order, or the three template names in `build.py`. Need a new field? Use `Spare1` / `Spare2`. `Level` is retired: keep it in the list, always empty.
3. `MyNotes` is the user's own field; the build always writes it empty. Importing an update over an older copy of a note wipes it, along with any tags the user added (tested with Anki 26.11), so never promise that it is kept.
4. Wording, illustrations, CSS and template HTML changes are safe.

## Word entry schema

```yaml
- id: debounce                 # permanent, kebab-case, unique across ALL files
  term: debounce
  def: One sentence, plain words.
  scenario: A concrete situation the card shows (front of "Name it").
  long: How you'd say it WITHOUT the word (the long way).
  prompt: '"Debounce the search input by 300 ms."'   # how you'd ask an agent
  contrast: "<b>vs throttle:</b> ..."   # optional; creates the "Tell them apart" card
  related: [throttle]          # ids; must exist somewhere in words/
  source: optional citation
  alt: optional illustration description
  art: {kind: ..., ...}        # REQUIRED; every card is illustrated
```

## Illustration recipes (`art:`)

Kinds: `timeline` (tracks, dots, windows, playhead), `flow` (nodes + edges with travelling dots; `"\n"` breaks node labels), `motion` (rows of keyframes `[pct, x0..1, y, sx, sy, rot]`), `scene` (primitives: phone, window, box, button, field, chip, row, bars, text, line, arrow, path, dot, ring, check, cross, finger, cursor, person, server, cloud, heart, toast, spinner, toggle, lock, key, doc, thought (bubble; `tail: [x, y]`), loop (circular arrow; `start`, `sweep` in degrees), group (elements that move as one; optional `clip: [x, y, w, h]`)), `chart` (bars, optional `limit`, `limit_at: start`), `code` (abstract code bars), `frames` (animation frame strip), `split` (two sub-recipes side by side; content is scaled to about half, so use larger sizes inside).

Scene elements take `anim: {preset: ...}`: pop, blink, pulse, shake, move, fadein, fadeout, grow, shrink, rise, spin, press, ripple, shimmer, flash, swing, tip, pull, fill, extend, follow, keys.

- Things that move together go in one `group` with one `anim`. Separate `anim`s each turn around their own centre and drift apart.
- Seesaws: `swing` (both ways) or `tip` (right side sinks) with `pivot: [x, y]` and `deg`.
- `follow: {d: "M...", at: [start%, end%], span: [0, 1], base, offset, ease, fade, rest}` rides along a drawn path. Draw the element around (0,0), its contact point. `base` is half the wheelbase, `offset` lifts a ball off the line, `rest` is where it sits under reduced motion.
- Order in `flow`: `order: true` sends one dot at a time from the first arrow to the last. By hand, `step: 2`, `step: [1, 4]` (used twice) or `step: [1, -2]` (there and back) on an edge. `pace` is seconds per step. Use it when the order is the lesson; leave steady traffic (queues, load balancers) flowing. A node that lights up should do so when its dot lands: `at` = step x pace / (pace x steps + 1.2).
- An edge can take its own `anim`, for lines that come and go with their node. Leave at least 22 px between boxes so the arrow shows.
- `keys: {frames: [[pct, dx, dy, opacity, sx, sy], ...]}` moves an element by hand; `fadein` / `fadeout` take `fade` (percent) for a slow blend; `morph` turns `from` polygons into `to` polygons with the same number of corners.
- The question side blanks out the card's own word in the picture and the scenario (`hide_pattern` in `art.py`). `show_term: true` in a recipe turns that off for one card. `hide: ["apex", "subdomain"]` blanks more words. Use it when the labels are parts of the answer, as on most "X vs Y" cards. A drawing can give the answer away too: no runway on the "runway" card.
- Curved arrows: add `head: true` to a `path`. Write such a path with `M L Q C S` only; `H`, `V` and `Z` are ignored when the arrowhead is aimed.
- Text in a `scene` is Inter. `font: heading` draws it in Bricolage Grotesque, for cards about type.
- `{p: gradient, stops: [[0, "#000000"], [100, "#ffffff", 0.5]], dir: y}` is a smooth blend (percent, color, opacity). Don't build one from strips: the seams show.
- Motion has to teach something. `pop` starts small and pale on every loop, which distracts on a number or a button: leave those still. Match proportions to the numbers on the labels.
- Bars never grow from zero. `chart`, `rise` (vertical) and `extend` (horizontal) ease from pale to full, then hold. Keep `grow` / `fill` for real progress.

Canvas is 340 wide. Animations are CSS keyframes inside the SVG and stop under `prefers-reduced-motion`.

## YAML gotchas

Inside a `'...'` value, write `"` as is and `'` as `''`. A backslash is not an escape there and shows on the card (`build.py` refuses `\"` and `\'`).

Quote any value containing `: `, `?`, `#`, or starting with a quote, inside both block fields and `{...}` flow maps. Validate with:

```bash
python -c "import yaml,glob;[yaml.safe_load(open(f)) for f in glob.glob('words/*.yaml')]"
```

## Content and style rules

- Ideas from any field are welcome when they help an engineer communicate with coding agents, other engineers or people in other roles. Every example should still make sense to an engineer. Nothing tied to one company, product or country, except where that is simply the established name of a general idea (Jevons paradox, IKEA effect).
- Look: cream background, Cobalt accent `#2563eb` (dark `#1d4ed8`, tint `#dbe6fd`), Bricolage Grotesque 800 headings, Inter body. No monospace, comic or handwritten fonts.
- Card design is "Open page": no frame on phones, a hairline card at 700 px and wider.
- Dark mode is "Midnight Cobalt". It turns on with Anki's night mode (`.nightMode` / `.night_mode`) or the system dark theme. All colours in `style.css` are variables. Illustrations are recoloured by attribute selectors at the bottom of `style.css`, so a new colour in `art.py` or a recipe needs a matching dark entry there (`build.py` refuses one without).
- Colours have jobs: red = wrong, green = right, amber = warning, accent = the thing to look at, greys = context. When the exact colour is the lesson (a black video, a dark theme, a tint scale), set `keep: true` on the scene element or flow node: it then looks the same in both modes, so give it a stroke that shows on cream and on navy. Labels must not say "dark" or "pale" about a colour that dark mode flips.
- Never tell two things apart by red and green alone: use `cross` for the odd one out, or a label. Use the tones (`red`, `green`, `amber`, `accent`) for text; `art.py` draws it a shade darker so small words reach 4.5 : 1.
- In `{...}` maps, a plain value with a comma is silently cut at the comma (`build.py` refuses these in `art:`), and a bare `on:` key becomes boolean true. Quote both. Quote labels such as "yes", "no", "on" and "off" too, or they turn into true/false (`build.py` refuses these).
- Prose fields are HTML inside Anki. Write `&lt;` `&gt;` `&amp;` for literal brackets; only `<b>` and `<i>` tags are allowed. `build.py` refuses raw tags and unknown `related` ids.
- Before shipping a category: validate YAML, check every `related` id exists and no id repeats, run `check_art.py`, then run `preview.py` and look at the sheet for clipped or overlapping text.
