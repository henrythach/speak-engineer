# Speak Engineer

A library of the words engineers need to think clearly and be understood, by AI agents and by people. It is browsable on the website and studied as an Anki deck, so the owner can ask agents, teammates and the business for exactly what they mean ("you can only ask for what you can imagine"). Every word has an animated illustration.

## Layout

| Path | What it is |
| --- | --- |
| `words/NN-category.yaml` | One file per category, built in filename order. The deck content. |
| `src/`, `Cargo.toml` | One Rust program, `speak`, does everything: it builds the website and the deck, draws every picture, and checks all of it. Everything here is written in Rust, except what runs in a browser. `cargo build --release` after a change in it, and `target/release/speak` lists the commands. The top of each file says how it works. |
| `src/art.rs`, `src/icons.rs`, `src/world.rs` | Illustration library. Turns each word's `art:` recipe into one self-contained animated SVG. `icons.rs` has the icons, and `world.rs` the map behind `{p: map}`. |
| `src/words.rs` | What the deck and the site share: reading `words/` and `notes/`, the icon and the heading of each section ("Say it like", "Did you know?"), and `RETIRED`. |
| `src/check/` | The checks of the cards, the pictures, and this repository: `speak check`. See "What checks what". `js/` has what they measure in Chrome. |
| `src/screens/` | The checks of the website in real browsers: `speak screens` and `speak app`. `visits.rs` has every screen, and what has to be right there. |
| `src/live.rs`, `src/js/live.js` | `speak serve`: the website on your own computer, which follows every file you save. `speak live` checks it. |
| `src/browser.rs` | Talks to Playwright, which starts Chrome, WebKit, and Firefox. It names the version that the checks are made for. |
| `templates/` | Card HTML (2 card types, and the notice on the retired third), `style.css`, and `compare.html`, the before-and-after page. |
| `media/` | Bundled fonts (`_inter.woff2`, `_bricolage.woff2`). |
| `src/deck.rs` | `speak deck <version>` builds `dist/speak-engineer-v<version>.apkg`. |
| `past_mistakes.yaml`, `past/` | Every kind of mistake ever made here, and the check that catches it now. `past/` has the cards as they were, as examples. `speak past` replays each one. |
| `src/compare.rs`, `compare.yaml` | The before-and-after page that the owner reviews: `speak compare`. The YAML has the categories, the notes, what to look at first, and what needs a yes; `templates/compare.html` is the template. |
| `compare/` | Screenshots that `compare.yaml` shows. Empty it for a new version. |
| `names.yaml` | The name bank: every made-up person has a name from here. `src/check/us_first_names.txt` is the Census list that the check knows a name by. |
| `reviews.yaml` | Who looked at the new and changed cards of the coming version, and what they saw. `speak check review` asks for it. |
| `check_text_ok.yaml`, `check_recipe_ok.yaml` | What breaks a rule for a good reason. An entry that is no longer needed fails too. |
| `history/`, `src/history.rs` | What changed in every released version, and the newest one in full, so that nothing has to be worked out from git. Run `speak freeze` after a release and commit the new files. Never edit them by hand. |
| `site/fonts/`, `src/fonts.rs` | The fonts with only the characters the site uses. The build stops and names a character that is missing: run `cargo run --release --features fonts -- fonts` then, which is `speak fonts`. |
| `src/sheet.rs` | `speak preview` draws all pictures of one category on a sheet, in light or dark mode, answer or question side. |
| `readme/` | README banner, wide and phone versions. `src/banner.rs` draws both SVGs from deck pictures (`cargo run --release --features fonts -- banner`, which is `speak banner`); edit it, not the SVGs. |
| `changelog.yaml` | A title and a sentence or two for every version, and dated entries for website changes. The "What's new" page and the GitHub releases are both made from it. |
| `notes/` | How the cards are made, in two texts. `notes/library.md` is the owner's personal note, and shows only in the About panel of the library. `notes/front-page-and-deck.md` is the short one, on the front page and in the description of the Anki deck. **Every word in both is the owner's**: change them only to a text that the owner approved word for word, and never reword or correct what the owner wrote. While one says `__PLACEHOLDER__`, nothing goes live. The owner can edit them on `main` at any time: the website follows, and the deck's description with the next release. So no check may fail on what a note says (`any_note` in `src/screens/visits.rs`). |
| `src/release.rs` | `speak notes` writes the text and the before and after picture of a GitHub release. `release.yml` runs it. |
| `VERSION` | Current deck version. Bumping it on `main` publishes a GitHub Release. |
| `.github/workflows/release.yml` | Builds on every push; publishes a Release when `VERSION` is new. |
| `site/` | Website (GitHub Pages): a front page and the browsable word library. `speak site` builds `site/_site/` from the deck; see `site/README.md`. |
| `site/links.yaml` | How words are linked on the site (easily confused, opposite, similar, part of). Add the pairs of a new word here; the rest of its `related` shows under "Goes with". The deck does not use it. |
| `site/phrases/` | What people type when they can't think of a word's name. Only search reads them. One file per topic, named like the one in `words/`: a new word there needs phrases and loose words, or the build fails. Rules in `site/README.md`. |
| `src/previews.rs` | `speak previews` draws the link-preview picture of every word. The Pages workflow runs it. |
| `site/first.js` | Makes the library's first screen right before anything is painted. Read "The first screen" in `site/README.md` before you change how a page starts. |
| `src/logo.rs` | The logo. After changing it, run `speak icons` and commit the icons. |
| `.github/workflows/check.yml` | Runs every check on every pull request. Each job keeps what it found out, and looks again only at what changed. |
| `site/offline.yaml` | The off switch for what the site keeps on people's devices: `site/sw.js`, or `site/sw-off.js` in its place. Read "Offline" in `site/README.md` before you change any of them. |
| `.github/workflows/mac.yml` | Runs `speak live` and `speak check` on a Mac when the program changed, because the owner runs it on one. |
| `.github/workflows/pages.yml` | Builds and deploys `site/` to GitHub Pages, bundling the newest released `.apkg`. One run per push: it waits for `release.yml` when the push has a new `VERSION`. |
| `.github/actions/speak/` | Compiles `speak` for a workflow, and keeps it until its code changes. |
| `.github/actions/site/` | Everything that goes live, built and uploaded. `pages.yml` publishes it, and `check.yml` tries it on every pull request. |
| `.github/actions/browser/` | Installs Playwright and a browser for every workflow, and keeps them between runs. |

## Who decides what

- **The owner is the creative director**: what the project is, which words are in it, what a card says and looks like, and when it goes live.
- **You are the maintainer**: how it is built. Decide code, checks, and structure yourself, and say what you chose.

## What the owner had to say more than once

These come first, because each one was broken more than once. The check in brackets fails when you break it (`hidden` is `speak check hidden`); "eyes" means that no script can see it, so you have to look.

1. **Feedback on one card is feedback on the whole deck.** Look for the same fault in every other card and fix those too, without being asked. (eyes; then write the check that finds them all)
2. **Fix the bug and the reason it got through.** See "When something was wrong" below. (`speak past`)
3. **Nothing goes live before the owner says so**, and everything that is ready goes out together, in one release. "Looks good" is praise. (eyes)
4. **Draw the thing itself, not a box with its name in it.** (`recipe` finds pictures of only boxes; whether you recognize the drawing: eyes)
5. **Calm.** Still is the default, and what moves, moves slowly and together. (`motion`, `timing`)
6. **Nothing you need disappears or comes late.** (`hidden`)
7. **A person is a stick figure, a device looks like a device, and what someone says is in a speech bubble.** (`recipe`, `drawing`)
8. **Everything stays inside its box**, and arrows have room. (`fit`, `recipe`)
9. **The question side never gives the answer away**, also not in another form of the word. (`recipe`; a drawing that gives it away: eyes)
10. **American English, serial commas, and every abbreviation spelled out once.** (`text`, `speak deck`)
11. **The title is the name most people use**, looked up, not remembered. (eyes, `review` asks where you found it)
12. **The website never jumps, tilts, or changes by itself.** (`speak screens`)

## When something was wrong

For every bug you fix and every correction the owner makes, in this order:

1. See the fault yourself: the same card or screen, frame by frame if it moves.
2. Look for the same fault everywhere else.
3. Write the check **before** the fix, and see it fail. It has to catch the *kind* of mistake, not the one card. Extend the check that is closest. For a card, keep it as an example first: `speak past --save <mistake> <word>`.
4. Fix it, everywhere.
5. Add it to `past_mistakes.yaml`, with the version that had it or the change that puts it back. If no script can see it, write down why (`judgment`), and which question of `speak reviews` makes somebody look (`review`). Then make the rule here clear.

Never make a check weaker to get it to pass. When a picture breaks a rule for a good reason, put the word in the `_ok.yaml` file or in the list of that check, with the reason.

## What checks what

`speak check` runs the first table (two seconds), and `speak check pictures` the second one, in Chrome. Name some to run only those, and `--only debounce retry` looks at only these words. What was measured in a picture is kept in `target/`, and measured again only when the picture or the check changed.

| Check | Fails when |
| --- | --- |
| `text` | A sentence stops halfway, a British phrase, a list without its serial comma, an amount without a dollar sign, an unexplained abbreviation, a stacking context that cuts something off (that is clipping), a dash as a pause, double-escaped text, an example with commits called “oops”, or a sales line about "fewer words". Also reads the README, the website, and `changelog.yaml`. |
| `names` | A made-up person has a name that is not in the bank, a special name is on a card it is not meant for, a last name stands alone, or the bank breaks its own rules. |
| `recipe` | A picture is only boxes, a person or a device is a box, an arrow has no room, parts of a seesaw move apart, a dot has another color than its line, an empty frame travels around, letters of an equation move, a blend is built from strips, a list of numbers should be a chart, a speech bubble points at nobody, `art.rs` ignores a key, a word such as search or payments is in a plain box without its icon, a small icon is a little off the line of its neighbors, a café or a store is a box, two spans of a timeline cover each other, a score such as 0-1-0 is not explained, the picture disagrees with its card (a total that does not add up, a time without a unit, a constant with another name), one thing is said in red and another in green, the handle of a magnifying glass does not point to five o'clock, the answer shows on the question side, or a telling word of the title does: one that fewer than 20 cards use, such as “momentum” for momentum scrolling. |
| `drawing` | Words that someone says are not in a speech bubble, a server is a box, votes for A and B travel as the same dot, or a signature is a wave drawn by hand. |
| `motion` | Something moves, fades, turns, or grows too fast, a loop repeats too soon, a part jumps back, or an animation has steps after 100%, which browsers skip. |
| `updates` | An update could not be imported over an older one, a released word lost its id, two words have one name, or cards changed and `VERSION` did not. |
| `review` | A new or changed card, also when only its question side changed, has no review of the card as it is now, or the review says that something looked odd or unclear. `speak reviews` shows the questions. |
| `compare` | A new or changed card is not on the before-and-after page, the list to look at first is empty, too long, or gives no reason, or a card says that it needs a yes and is not under `approve`. |
| `repo` | A check does not run on every pull request, this file names something that does not exist, a style sheet reuses a name of another one, something here is not written in Rust, or something that is built is committed. |
| `offline` | A service worker could get stuck on the device of a visitor: it starts from another address than `sw.js`, the off switch changed or misses something that is saved, the site moves to another address, or a workflow publishes it without `speak app`. |

| In Chrome | Fails when |
| --- | --- |
| `contrast` | A word is too faint, light or dark (4.5 : 1), or a part that teaches something is (3 : 1): a colored part, the bars that a colored label is about, or everything in the picture. |
| `hidden` | A picture hides a part of itself for some of its loop. An exception that is no longer needed fails too. |
| `fit` | Something runs off the picture, words cross the border of their box or stay behind when it moves, or a check mark sticks out of its circle. |
| `timing` | A circle wobbles, a `timeline` mark lights up before the line is at its center, a dot runs over a box, or dots that should arrive together do not. |
| `page` | The before-and-after page does not work on a desktop or a phone: the menu does not count or follow, the slider is on at the start or does not cut the pictures, a comment is lost, or an empty box counts as a yes where one is needed. |

| Command | Fails when |
| --- | --- |
| `speak deck` | The YAML is broken: a value cut at a comma, `yes` turned into true, a stray backslash, raw HTML, British spelling, a color without a dark version, an unknown id. |
| `speak changelog` | A version has no entry, an entry names a card that did not change, or many pictures only move differently and the entry does not say so. |
| `speak past` | A mistake from `past_mistakes.yaml` is no longer caught. |
| `speak screens` | A screen breaks a layout rule. |
| `speak app` | The site does not work offline, in a tab or as an installed app, shows an old version, saves too much, or a faulty service worker would not go away by itself. `pages.yml` runs it before it publishes. |
| `speak live` | `speak serve` does not show a saved file by itself, loses your place, or hides a mistake. |
| `speak notes` | The before and after under `show` look the same, or the notes are longer than GitHub takes. |

`check.yml` runs them all.

## Commands

```bash
cargo build --release                                 # once, and after a change in src/: about a minute the first time, then half a minute
npm install -g playwright@1.63.0 && npx playwright install   # once, for everything that needs a browser. CHROMIUM_PATH uses another Chrome
target/release/speak                                  # lists every command
target/release/speak deck 1.0                         # -> dist/speak-engineer-v1.0.apkg
target/release/speak site                             # -> site/_site/
target/release/speak serve                            # the site at http://localhost:8000. Save a file, and the page shows it by itself, or says what is wrong
target/release/speak check                            # texts, recipes, updates, reviews, and this file: two seconds
target/release/speak check pictures                   # what Chrome sees: a minute and a half the first time, and then only what changed
target/release/speak preview words/06-accessibility.yaml light 1500           # answer side, 1.5 s in -> /tmp/prev_06-accessibility_light_1500.png
target/release/speak preview words/06-accessibility.yaml dark-question 3000   # modes: light, dark, question, dark-question
target/release/speak compare                          # -> dist/compare-v1.13.html, the before-and-after page for the owner
target/release/speak reviews                          # which cards still need a review, and the questions
target/release/speak past                             # puts every past mistake back, about a minute; --only <id> for one, --quick without the website
target/release/speak changelog                        # what changed in every version; fails when an entry is missing
target/release/speak notes                            # -> dist/notes-v1.7.md and dist/changes-v1.7.png
target/release/speak screens --against origin/main    # layout check of the site, see site/README.md
```

Before you ask the owner to look at a change to `site/`, run `speak screens --against origin/main` (add `--browsers chromium` if WebKit and Firefox are not installed, and `--only "A word"` for one screen). Look at every changed screen in `site/_check/report.png`, fix or explain any you did not mean to change, and give the owner that picture. They are on a phone or a desktop, rarely both, so the picture has to show both. When a layout bug gets through, add the rule or screen that would have caught it, and prove it by putting the bug back.

## Sign-off and releases

- Merging to `main` is going live: site and deck changes reach the website at once, and a new `VERSION` publishes a deck. Merge only when the owner says to ship that change ("ship it", "merge it", "go live"). "Looks good" is praise, not a go-ahead: ask. v1.1.1 went out too early this way.
- Deck content or card design changed: bump `VERSION`, a patch for fixes, a minor for new words or a big round of fixes. Only the website or tooling changed: no bump.
- Every new `VERSION` needs an entry in `changelog.yaml`, in the same pull request; the build fails without one. Write what is better for the reader, not what you did. Don't list words or count pictures: the page does that. For redrawn pictures, pick up to three under `show` whose before and after differ at a glance. A meaning that was wrong goes under `corrections`.
- A website change that a visitor notices gets a `site:` entry with its date, or a line in the newest one. Checks, scripts and refactors get none.
- Show the owner the "What's new" page and the release notes with the rest. On a pull request with a new version, the notes are in the `release-notes` artifact.
- Before asking for sign-off, try the change in a browser and show before and after pictures. Say what you did not test, such as real Safari or importing into Anki.
- The owner often describes a bug by how it feels ("looks off", "flashing"). Reproduce it frame by frame first, then look for the same fault in every other card or screen and fix those too.
- Before the owner sees new or rewritten cards, independent AI reviewers check them: agents that did not write them and have not seen the writer's reasons. They check that each title is the most common name (from sources, not from memory), that lines about people read as advice, and the wording, facts, and pictures. Fix what they find first, let them look again at what you fixed, and put their notes in `reviews.yaml` (`speak check review` fails without). Then say what they checked and changed.
- Bring the owner everything to review on one page, in one go: the before-and-after page. Every such page is made from the same template, never by hand. Write `compare.yaml`, and `speak compare` builds it from `templates/compare.html`: before on the left, after on the right, categories that mean something to the owner, a number per card, and a light and dark switch that stays on the screen.
  - The page starts with "Look at these first": a category of its own with the cards that need the owner's judgment most. The whole cards stand there, each with one line on why, and not a second time in their own category. It is never a list of links: on a phone the owner had to scroll up and down between the list and the cards. A card keeps its number when it moves there. Put there what you are least sure of, where a reviewer and the writer disagreed, and everything that a rule says they must approve.
  - The menu on the left has every category with its number of cards, follows the page, and says how many cards are left. On a phone and a tablet it is behind a button. It takes the place of a table of contents.
  - The floating switch has light, dark, and a slider that lays the old and the new picture on top of each other. The slider is off when the page opens: side by side stays the normal view. A card whose picture did not change says so, and has no slider.
  - The rest is optional to read. Every card has a comment box, and an empty box means that the card is fine: no checkboxes. That does not hold for what they must approve, such as a `catch` on a word about people: that needs a yes. Put it under `approve` in `compare.yaml`, and the card asks for a yes or a no. An empty box is no go-ahead for the release either.
  - The comments are saved with the page, so the owner only has to say "done". Before you publish the page, let the artifact declare `db` with the rule `{path: "releases", read: "admin", write: "admin"}`: only the owner reads and writes them. After publishing, write one test comment and remove it. Then read `releases/<version>/comments`: one document per card, with `number`, `comment`, and `answer`. Without a database the page keeps them in the browser, and has a button that copies them all.
  - A page they already have keeps its link and its numbers: add new cards at the end.

How to release: bump the number in `VERSION`, add its entry to `changelog.yaml` and push to `main`. The workflow sees there's no Release for that version yet, tags the commit and publishes the Release with the `.apkg`. Don't push tags or create releases by hand. Never commit `.apkg` files; `dist/` is ignored.

## Update-safety rules (do not break)

People import new releases over old ones. Anki matches notes by GUID and refuses updates when the note type changes.

1. Never change or reuse a word's `id`. GUID = `genanki.guid_for("speak-engineer", id)`.
2. Never change `MODEL_ID`, `DECK_ID`, `GUID_NS`, the 16-field list, field order, or the three template names in `src/deck.rs`. `Spare1` holds `story` and `Spare2` holds `details`, `catch`, and `choose`, with their labels; `aka` is the last line of `Definition`; no spare field is left. `Level` and `Contrast` are retired: keep them in the list, always empty. So is the template "3 Tell them apart": filling `Contrast` would bring its cards back (tested with Anki 26.11).
3. `MyNotes` is the user's own field; the build always writes it empty. Importing an update over an older copy of a note wipes it, along with any tags the user added (tested with Anki 26.11), so never promise that it is kept.
4. Wording, illustrations, CSS and template HTML changes are safe.
5. A word that the owner takes out goes in `RETIRED` in `src/words.rs`, with the word that takes its place, so its old address on the site leads there. Its name goes in `aka` of that word, and its phrases move along. Anki keeps the old cards until the learner deletes them.

## Word entry schema

```yaml
- id: debounce                 # permanent, kebab-case, unique across ALL files
  term: debounce
  def: One sentence, plain words.
  scenario: A concrete situation the card shows (front of "Name it").
  long: How you'd say it WITHOUT the word (the long way).
  prompt: '"Debounce the search input by 300 ms."'   # how you'd ask an agent
  contrast: "<b>vs throttle:</b> ..."   # optional; not shown on cards or the site, only site search reads it
  details: ["<b>When to act:</b> ..."]   # optional, "Details to give": what to decide before you ask, only what `prompt` does not already say
  catch: "..."                 # optional, "The catch": one sentence on what it costs you, or when it works best
  aka: [other name]            # optional, "Also called": other names people really use, each confirmed by a source
  choose: "<b>Debounce</b> when ... <b>Throttle</b> when ..."   # optional, X vs Y cards you pick between: when to use which, both names in bold
  story:                       # optional: one short origin or "did you know", fact-checked by reviewers who did not write it
    kind: origin               # origin or fact
    text: "..."                # at most about 50 words; myths, and what historians dispute, may only appear as such
    source: "Author, title, year"
    url: https://...           # a page that proves the text
  related: [throttle]          # ids; must exist somewhere in words/
  source: optional citation
  alt: optional illustration description
  art: {kind: ..., ...}        # REQUIRED; every card is illustrated
```

## Illustration recipes (`art:`)

Kinds: `timeline` (tracks, dots, windows, playhead), `flow` (nodes + edges with traveling dots; `"\n"` breaks node labels), `motion` (rows of keyframes `[pct, x0..1, y, sx, sy, rot]`), `scene` (primitives: phone, window, box, button, field, chip, row, bars, text, line, arrow, path, dot, ring, check, cross, finger, cursor, person, signature (handwriting, always this one; `x, y` is the left end of its line), server, laptop, mobile, tablet, browser, db, cloud, heart, toast, spinner, toggle, lock, key, doc, thought (bubble; `tail: [x, y]`), speech (what someone says; `tail: [x, y]`, and `"\n"` breaks the label), loop (circular arrow; `start`, `sweep` in degrees), map (the world, or with `view: [west, south, east, north]` in degrees a part of it; draw it first), group (elements that move as one; optional `clip: [x, y, w, h]`)), `chart` (bars, optional `limit`, `limit_at: start`), `code` (abstract code bars), `frames` (animation frame strip), `split` (two sub-recipes side by side; content is scaled to about half, so use larger sizes inside).

Scene elements take `anim: {preset: ...}`: blink, pulse, shake, move, fadein, fadeout, grow, shrink, rise, spin, press, ripple, shimmer, flash, swing, tip, pull, fill, extend, follow, keys.

- Things that move together go in one `group` with one `anim`. Separate `anim`s each turn around their own center and drift apart.
- Seesaws: `swing` (both ways) or `tip` (right side sinks) with `pivot: [x, y]` and `deg`.
- `follow: {d: "M...", at: [start%, end%], span: [0, 1], base, offset, ease, fade, rest}` rides along a drawn path. Draw the element around (0,0), its contact point. `base` is half the wheelbase, `offset` lifts a ball off the line, `rest` is where it sits under reduced motion.
- Order in `flow`: `order: true` sends one dot at a time from the first arrow to the last. By hand, `step: 2`, `step: [1, 4]` (used twice) or `step: [1, -2]` (there and back) on an edge. Use it when the order is the lesson; leave steady traffic (queues, load balancers) flowing. `art.rs` works out the timing from the length of the arrows, so there is nothing to set. A node that lights up does so when its dot lands: give it an `anim`, and `step: 2` when it is not the first dot that reaches it. `packed: 6` on an edge draws one load with six rows instead of a dot (`batching`). `carry: B` on an edge, or on an arrow with `dot: true`, puts a letter or a short value in the dot, for when it matters what is sent (`build-artifact`).
- A dot has the color of its line when that is red, green or amber (`art.rs` does this in a `flow`). On a black, gray or blue line it is blue. Set `dot_tone` only for something bad or good that travels along a neutral line (`supply-chain-attack`).
- An edge can take its own `anim`, for lines that come and go with their node. Leave at least 22 px between boxes so the arrow shows.
- `keys: {frames: [[pct, dx, dy, opacity, sx, sy], ...]}` moves an element by hand; `fadein` / `fadeout` take `fade` (percent) for a slow blend; `morph` turns `from` polygons into `to` polygons with the same number of corners.
- The question side blanks out the card's own word in the picture and the scenario, also when its last word has another form, such as “preload” for preloading (`hide_pattern` in `art.rs`). On an “X vs Y” card it blanks each side too (`sides`). `show_term: true` in a recipe turns that off for one card. `hide: ["apex", "subdomain"]` blanks more words. Use it when the labels are parts of the answer, as on most "X vs Y" cards. The same words become “blank” in the `alt` text, which a screen reader reads out, and blanks in the scenario. One telling word of a longer title is half of the answer: hide it (`hide: [momentum]` on `momentum-scrolling`), with every other form that the picture uses. `speak check recipe` finds the ones that few cards use. It also finds a hidden word inside a longer one (“indirect” for `direct-manipulation`), which has to be in `hide` too. When nobody could understand the picture without the word, put the card under `word` in `check_recipe_ok.yaml`, with the reason. A drawing can give the answer away too. When the thing itself belongs in the picture, draw it with `side: answer` and put a dashed "?" there with `side: question` (`rubber-duck-debugging`), instead of drawing something else.
- `dot: true` on an `arrow`, `line` or `path` sends a small dot along it. Use it to show a direction, never a blinking arrow. Leave it off a pointer from a label to the thing it names: it adds nothing there. Leave it off in the Diagrams topic too: a real diagram is read standing still, so its picture is still (only `sequence-diagram` fills in, because time runs down the page). A typed field gets a blinking text cursor instead (`combobox`).
- Curved arrows: add `head: true` to a `path`. Write such a path with `M L Q C S` only; `H`, `V` and `Z` are ignored when the arrowhead is aimed.
- Text in a `scene` is Inter. `font: heading` draws it in Bricolage Grotesque, for cards about type.
- `{p: gradient, stops: [[0, "#000000"], [100, "#ffffff", 0.5]], dir: y}` is a smooth blend (percent, color, opacity). Don't build one from strips: the seams show.
- Everything needed to understand the picture is on screen for the whole loop. Motion may point, highlight or move something along; it never hides or reveals content. When the order is the lesson, show it with opacity (next points), never with a frame that moves around: the owner found those frames distracting. Test: stop the loop at any moment, and nothing is missing.
  - Two things to compare, or a before and an after, sit side by side: never swap one for the other in place (`stable-sort` once did), and never bring the second one in late.
  - Nothing that a label talks about fades away: cross it out or gray it.
  - Steps start faint and fill in one by one, then all stay (`step: 1`, `step: 2` on scene elements; `given-when-then`, `arcs`). Faint is readable (`FAINT` in `art.rs`), so nothing is missing. Marks on a `timeline` work the same way.
  - What gets ruled out starts full and goes faint (`drop: 2`; `binary-search`, `brute-force`). Mix both in one picture when a step decides and the next one discards. `steps: 4` on both halves of a `split` keeps them in time.
  - Only for steps in time. Two things to compare, and single labels, stay full.
  - Words that name a movement (crossfade, screen shake, haptic feedback) may play that movement. When it starts from a different look, keep that look still beside it (`accordion`, `toast`, `drawer`).
  - When removal is the lesson (`git-reset`, `orphaned-record`, `undo-window`), the part may fade, but a faded or dashed outline of it stays behind. Draw the outline under it, in `muted`.
- **Every picture should look like it belongs with the others.** The house style is simple line art: clean outlines of one even width. Use color sparingly, where it helps the reader recognize or understand something. When a drawing looks out of place next to the others, or the style is a judgment call, show the owner two or three versions and let them pick.
- **Draw the thing itself, not a box with its name in it.** Rectangles with words, joined by arrows, are the last resort. Before you write a recipe, answer these:
  - *Is there a familiar thing or logo?* Draw it, with its name below: a phone that talks for a screen reader, a microphone for voice control (`assistive-technology`), a fridge and a barn (`analogy`).
  - *Would you know the place without its label?* Give it what makes it that place: a lake house has a shore, trees, and a dock. A house on a wavy line is only a symbol (`lakehouse`).
  - *Is the idea abstract?* Find its counterpart in the real world: a travel plug for `adapter-pattern`, a taped pipe that leaks again for `anti-pattern`, a door or a tool for a choice (`one-way-vs-two-way-door`, `golden-hammer`). When the word is named after a thing (bulkhead, hammer, door), that thing is in the picture and is recognizable without its label. When the name is only a label, and the thing would not explain the idea, draw what people do instead: `spike` was a triangle that looked like a chart, and now shows a question, a short experiment, the answer that is kept, and the code in the trash.
  - *Is it about real life, or about what goes on in people?* Then show the real thing, not a diagram of it: working memory is a brain that holds a name and a door code, not a box with the letters a to d (`working-memory`). A rule for software can borrow a scene that everybody knows, such as traffic lights that are never both green (`safety-property`).
  - *Is it about something people say or do?* Then the picture does it. In `active-listening` the second person really repeats the first one's point in other words.
  - *Is it about a change?* Then the change is visible: v1 is crossed out because v2 has come (`cache-invalidation`), the card really grows (`choreography`).
  - A plain box is right for software that has no looks of its own (a service, a function), and in the Diagrams topic.
- **A picture explains itself to somebody who has never heard the word.** No scores, codes, or abbreviations that the card does not explain (`css-specificity`, `mean-time-to-recovery`).
- **A surprise needs a clearer picture, not a longer caption.** When a picture makes you stop, draw the before and the after under each other. In `consensus`, two servers beat three, and nothing showed why. Now one row disagrees, and the next row agrees.
- **The picture shows what the word means, and nothing else.** A bad thing stands there alone, never beside the good answer in green: the reader can't tell which of the two is the word (`toxic-positivity`). Leave out the fix, the advice, and arrows that repeat a label: `buried-lede` is a memo with the news in the middle, without an arrow that says where it should go.
- **Icons line up.** Locks, check marks, and other small icons in one column share a middle, and an icon beside a row or a line of words sits at the middle of its height. The `y` of a `check` or `cross` is its middle, but that of a `lock` is the top of its body: its middle is 1.5 lower. `speak check recipe` finds what is a little off (`row-level-lock` had its lock 5 to the left of the check marks); an icon on the corner of a box is far enough off to be meant that way.
- **A magnifying glass has its handle at about five o'clock**, down and to the right (`hasty-generalization`). `speak check recipe` finds the others.
- **One connection is one shape.** When the lesson is that messages go both ways over one connection, draw one line or one wide arrow with a head at both ends, never two arrows (`websocket`).
- **Labels in a set are all inside or all outside.** If one does not fit in its shape, move all of them (`sixty-thirty-ten-rule`).
- **A label sits at the line it is about**, closer to it than to any other line. In `attention-mechanism`, "only a little" floated outside both arcs, and the owner asked what it meant.
- **The words in a picture match the drawing.** If a caption says "the blue button", there is a blue button (`captions`).
- **A word about places in the world is drawn on a map** (`{p: map}`). When the lesson is that users, servers, or data are far apart or in different regions, put them on different continents (`cdn`, `dns-propagation`, `data-residency`). `target/release/speak place 4.9 52.4` turns a longitude and a latitude into a spot in the picture (add `--view west,south,east,north` when the map shows a part of it, and `--box x,y,w` when it does not fill the picture). In a `flow`, the map goes in `els` and is drawn under everything. No map when the distance is not the lesson: `time-zone-vs-utc-offset` is about a change during the year, `follow-the-sun` about the handoff, and `availability-zone` about buildings in one city.
- **A person is always a stick figure** (`person`), never a dot, a circle, a bust or a chip that says "you". This holds for one person, a team, users in a table and faces in a meeting. Test: does it have to be a person, because a label or the meaning says so (user, attacker, team lead, customer)? Then draw one. If it could just as well be a thing, use a plain shape: a game character that is hit (`knockback`), a marker for where you are (`signposting`), a thread, an attack, a value on a scale (`mean-vs-median`). The same goes for a tally, where the number or the size is the lesson and nobody does anything: dots are easier to count (`framing`, `counterexample`, `network-effect`). `s` sets the size (`s: 0.5` for a crowd), `pose: sit` bends the knees, `pose: desk` leaves the legs out behind a desk, `reach: [x, y]` puts a hand on something (never add an extra arm). In a `flow`, use a node with `shape: person` (`w: 34, h: 46`; its label goes underneath, `count: 3` draws a group). Not people, so left as they are: teams in a chart, names in a data table, a profile picture inside a drawn app, and a picture whose lesson is the icon or photo itself (`outline-vs-filled-icons`, `duotone`).
- **What someone says is in a speech bubble** (`speech`), never in a box, a chip, or a loose quote. Its tail ends just above or beside the head of the speaker, so draw the speaker too. No quotation marks inside: the bubble says it already. This also holds for a chat message, a review comment (the tail points at the line it is about), and a screen reader. Give the bubbles the color of the mood when that is the lesson (`compassion-fatigue`: green, amber, red). Not speech: text on a screen or in data, a question on a whiteboard, and a caption under half of a picture. A thought gets `thought`. The `drawing` check finds most misses, and `src/check/drawing.rs` holds the list of exceptions.
- **A number that grows is a chart.** When the lesson is how fast something grows, draw bars or a line in true proportion, with both axes named, instead of a list of numbers (`combinatorial-explosion`).
- **Two things that are equal stand above each other, still.** Show both in full (a + b = same, b + a = same) and let the reader compare. Never move the parts of an equation (`commutative`, `associative`).
- **When something sets it off, show that too** (`webhook`: first the customer pays).
- **A change shows why you would want it.** Play the steps in order: how it was, what is added, the switch, and what is left. Let traffic follow the switch, and leave a dashed outline of what is no longer used (`blue-green-deployment`).
- **A word that people know by an icon gets that icon.** The word stays, because an icon alone is a guess: `icon: card` on a node of a `flow`, or on a `box` in a `scene`, puts it above the word, or before it in a low box. The internet and a network are a cloud with the word in it (`shape: cloud`, or `p: cloud` with a `text` on it), and a database or storage is a `db`. `ICONS` in `art.rs` has the drawings, and `FAMILIAR` in `src/check/recipe.rs` says which word gets which one, so that payments looks the same on every card. The script suggests, and you decide:
  - *Yes:* the box is a service, a system, or a thing, and people name the icon without its word (`microservices`, `saga`).
  - *All or none.* Boxes that are equal all have an icon, or none do: one icon alone looks more important. When one of them has no familiar icon, leave them all plain (`observability`: logs, metrics, and traces).
  - *No:* the word is a class, a file, a field, a page, or a task (`law-of-demeter`), it means something else here (checkout in `build-pipeline` is a git checkout), the box is too small (`dry`), or the word is an idea without a picture of its own, such as a broker or a sidecar. Never invent an icon that people have to learn. The Diagrams topic keeps its boxes.
  - Keep a plain box? Put the word under `icon` in `check_recipe_ok.yaml`, with the others that have the same reason.
- **A device is drawn as itself**, not as a box with its name in it: `server` (a tower: at most 0.62 as wide as it is high, in the middle of its `w`), `laptop`, `mobile`, `tablet`, `browser`, and `db`. The same test as for a person: does it have to be that device, because a label or the meaning says so (server, node, leader, replica, staging, prod, client's laptop, phone)? If a program or a service could stand there instead, use a plain box: an app, a worker, a service, a load balancer, a proxy. Also a plain box: a crowd of the same device, where how many there are is the lesson (`thundering-herd`: six small laptops were too busy), the Diagrams topic, because real diagrams use boxes, and a server seen from the inside (`noisy-neighbor`). In a `flow`, use a node with one of these as its `shape` (about `w: 56, h: 44`; a phone `w: 27, h: 44`); its label goes underneath, or above with `label_at: top` when an arrow leaves from the bottom. A `flow` also takes `els`, scene elements drawn on top, such as a lock on a server. `dashed: true` on a server draws only its outline, for one that is gone or not there yet. `phone` and `window` are the large ones, with a screen design inside.
- **Motion is calm, because people read beside it.** Anything that blinks, or moves so fast that you can't help noticing it, pulls the eye away from the text. The owner's words: "I don't like any animations going so quickly."
  - *Still is the default.* Something moves only when it moves, flows, or happens in order in real life. A definition, a list of parts, or a comparison stays still (`acid`).
  - *Slow.* A dot crosses 45 units a second and other parts at most 60 (the picture is 340 wide). A fade takes at least a second, a spinner turns once in 5 seconds, and a loop lasts at least 6 seconds. `art.rs` slows down what is quicker, and `speak check motion` fails on what it missed. When the speed itself is the lesson, set `real_speed: true` and list the word in `src/check/motion.rs`. Words about movement itself (spring, stagger, easing) take `quick: true` instead, and are listed there too: they may go faster for a moment, and then rest.
  - *One dot, one trip.* A dot that goes into a box takes as long inside as it would to cross it, and then comes out on the other side. It never vanishes and starts again somewhere else. `art.rs` does this in a `flow`, and in a `scene` when the arrows on both sides end near the box (within 24 units). Check it with `speak preview` at a few moments.
  - *It goes behind the box.* A dot slides behind a box and comes out on the other side, never over it. Give the line `dot: true`; `art.rs` lets the dot go behind the box where the line ends. Don't draw a traveling dot by hand (`follow`, `move`, `keys`): it runs over the box (`begging-the-question`).
  - *Together.* Dots that go into one box, or leave one box, set off and arrive at the same moment. The longest line sets the pace, and the dots on shorter lines go slower. `art.rs` does this for a `flow` and for `dot: true`. The exception is a line that gets only a part of what comes in, such as a load balancer with three servers: there the dots take turns, because that is the lesson.
  - *Own line.* Two spans on a `timeline` that cover each other look like a mistake: give each its own track (`graceful-shutdown`).
  - *In step.* A mark on a `timeline` lights up when the line is at its center, not when it touches the edge. A shaded window is wide and stays full the whole time: it is there to compare the marks with. When you change the speed of one part, change everything that goes with it: slowing down only the fades once put 102 timelines out of step.
  - *One center.* Something that turns, turns around the middle of what it goes around (`analysis-paralysis`). `spin` uses the center of a `loop` or `ring`; for anything else give `pivot: [x, y]`. The middle of a `person` is 15.5 below its `y` (times `s`).
  - *No popping.* `pop` is retired. A shake is small (`check-constraint`). Things that belong together appear together or step by step (`step`), never in a quick burst (`component`).
  - *No jump back.* A part that ends somewhere else fades out there and in again at the start. `art.rs` does this too; `seamless: true` turns it off for a pattern whose end looks like its start (`marquee`).
- Match proportions to the numbers on the labels.
- `fadein`, `blink` and `flash` hide things, so keep them for rings, ripples and other markers. `speak check hidden` fails on a picture that hides a part; the few allowed ones are listed in `src/check/pictures.rs`.
- Bars never grow from zero. `chart`, `rise` (vertical) and `extend` (horizontal) ease from pale to full, then hold. Keep `grow` / `fill` for real progress.

Canvas is 340 wide. Animations are CSS keyframes inside the SVG and stop under `prefers-reduced-motion`.

## Checking pictures

The scripts know the faults of the past. They can't tell whether a picture is recognizable, whether it shows the right thing, or whether its numbers are true. Look at every new or changed picture yourself with `speak preview`:

- **All four modes:** `light`, `dark`, `question` and `dark-question`. The question side must not give the answer away, in words or in the drawing.
- **At least three moments**, such as 500, 1500 and 3000 ms. Most animation bugs (a part left behind, a dot off its path, something that never moves) do not show in a single frame.
- **As a learner:** does the picture show what this word means, and do the numbers, clock hands and counts in it agree with the labels?
- **As a picky designer:**
  - Text stays inside its box with room to spare, also at its widest.
  - One object is one outline. The iceberg was drawn in two parts that did not meet at the waterline.
  - Round parts share one center (a knob and its tick marks).
  - Labels do not decide the shape. If one does not fit, put it beside the drawing, as on the conversion funnel.
- **Is the motion calm?** It loops for as long as the card is open. Nothing flashes, nothing shoots back and forth every few seconds (`knockback` moves once in 7 s, rests, and returns by a fade, not a slide), a fast loop gets a pause (`rest: 3` in a `motion` recipe adds 3 seconds of standing still, without slowing the movement), with `onion: 10` beside it: faint copies at equal steps in time, so the movement can be read while it rests (`onion: turns` for a shape that swings back; `onion: true` on a scene element, as in `knockback`), large areas such as an overlay stay still, and results do not jump in. If motion adds nothing to the lesson, leave the picture still.

A new or changed picture is also the word's link preview, as a still. Draw it with `speak previews <id>` and look at it. If it stops at a bad moment, set a better one in `AT` in `src/previews.rs`.

## Site design rules

- `site.css` is loaded by both pages, `library.css` only by the library. Scope front page styles to their section, and search both files before you name a class or a variable. A front page `.sheet` rule once tilted the library's word screen on phones, and a reused `--head` broke its heading font.
- Design and check light and dark, on phone and on desktop. A new screen gets a dark version in `SCREENS` too.
- Work the way other sites and apps do (Jakob's law): Back undoes the last step, Escape clears the search, `/` goes to it. Before you design a control, look up what people expect from it, and tell the owner when an idea goes against that.
- A new feature must not noticeably slow the site. Load what is extra last, in its own file, and measure before and after on a simulated slow phone (`site/README.md`, "Speed"). Give the owner both numbers.
- The library page does not mention the Anki deck. On the front page it is small print at the bottom (`speak screens`, "Library, quiet").
- The promise is precision, not brevity: the exact word for what you picture. Don't sell fewer words or less typing, on the site, in the README, or on a card.
- A page appears once, finished: the first thing you see never changes by itself while the rest loads. How that works, and the only exceptions, are in `site/README.md`, "The first screen".
- Nothing jumps: content that changes (search results, a carousel) must not push the rest of the page around.
- Effects the user triggers often stay small: about a quarter of a second, one movement, no wobble, no movement on hover. Desktop is calmer than phone. Respect `prefers-reduced-motion`.

## YAML gotchas

Inside a `'...'` value, write `"` as is and `'` as `''`. A backslash is not an escape there and shows on the card (`speak deck` refuses `\"` and `\'`).

Quote any value containing `: `, `?`, `#`, or starting with a quote, inside both block fields and `{...}` flow maps. Validate with:

```bash
target/release/speak check text
```

## Content and style rules

- Ideas from any field are welcome when they help an engineer communicate with coding agents, other engineers or people in other roles. Every example should still make sense to an engineer. Nothing tied to one company, product or country, except where that is simply the established name of a general idea (Jevons paradox, IKEA effect).
- A word earns a card only if people at work really say it. Textbook terms stay out, however interesting: "conditional probability" went, because at work people ask "how many of those bought?". If the reason to keep a word is weak, leave it out. The owner having used it is a strong reason ("independent events").
- Spell out every abbreviation once on the card that uses it, also when it is the word itself. If the title doesn't do it ("CDN (content delivery network)"), the last sentence of `def` does: "Short for Common Vulnerabilities and Exposures." Don't lengthen a title for this: the term stays short. Inside a prompt or scenario, write "call to action (CTA)". Everyday ones need nothing (API, UI, HTML, CSS, SQL, URL, HTTP, JSON, ID, IP, AI, CPU, CI, PR), and neither do names (SHA-256, IKEA) or a card whose lesson is the unexplained one (`jargon`).
- One card or two for "X vs Y"? Two only if both words pass all three tests: people say it without the other one, you can explain it without the other one, and it would be worth a card even if the other one did not exist. If the difference is the lesson (continuous delivery vs continuous deployment) or the choice is the idea (build vs buy), keep one card. Two cards you choose between carry the same `choose` line and link to each other (`kanban`, `scrum`). A pair that is already released keeps its old id on the first word, and only the second word gets a new id (`message-queue-vs-event-stream` is now "message queue"), so learners keep their progress.
- Two cards that ask for the same thing become one: a problem and its fix (`primitive-obsession`), or a card that another one already explains in full (`concurrency-vs-parallelism`). A concept and its practice are not the same thing, so they keep a card each, with a different example, and point to each other (`law-of-demeter`, the rule, and `message-chain`, the code that breaks it). Ask the owner before you join any.
- The title is always the name most people know. Look it up when in doubt. Any other name goes in `aka` ("impostor syndrome", also called impostor phenomenon). The name of a fix is not another name: say it in `def`, in bold (`data-clumps`: “the fix is called <b>introduce parameter object</b>”). Changing a title never changes the `id`.
- **Calculate every number in a text again**, and check that it agrees with the picture. "Retries 3 times" is 4 tries, so three layers make 64 calls, not 27 (`retry-storm`). `amdahls-law` said that 64 cores "barely help" above a chart that nearly doubled. Sizes and prices also go out of date: 20 TB does fit on one disk now.
- **Read every card as an expert who wants to catch it out.** An expert reader called the deck "riddled with mistakes", and one card in 40 was wrong or left out something that matters. Ask of each card:
  - *Is one kind sold as the whole?* Serverless is more than functions, and a service mesh can do without sidecars.
  - *Does it promise too much?* "Never" and "every time" are true of an invariant, not of a cache (`write-through-cache`) or an election (`leader-election`).
  - *Does the advice do what the catch warns about?* (`health-check`)
  - *Is the picture right, and not only neat?* In the old `consensus` the majority won, and that is not how it works.
  - *Is the example about this word, and not about its neighbor?* (`closure`)
- **Try every direction in a text**: up or down, over or under, more or less. Turning lightness down does not make a blue paler (`hue-saturation-lightness`), and in “AV” the V moves over the foot of the A, not under it (`kerning`).
- `details` never repeats what the `prompt` sentence already says.
- A `catch` may be opinionated. On a word about people, write it as advice on when the idea works ("It works best when ..."), not as criticism, and let the owner approve each one before it goes live.
- **A word borrowed from somewhere else gets its origin as a `story`.** People wonder where above the fold (newspapers) or andon cord (Toyota) comes from. When you write or review such a card, look the origin up. No good source, no story: say so to the owner instead of guessing.
- **Made-up people have a name from the bank, `names.yaml`** (`speak names`). An everyday name is one of the 300 most common first names in the 2020 Census, or short for one of the top 100, and can only be a name: not Mark, April, or Austin. People in a row are Ana, Ben, Chris, Dan, and Emma. A special name (José García, Mary-Kate Smith-Jones, Amy Null) is only for a card where the name is the lesson: add the card under `cards`. Real people in stories and sources keep their names. Before you add a name to the bank, look up its rank, and don't stretch the limit for one name.
- An example shows the ordinary use. Don't put a neutral word in a bad light: squash merge combines commits, it is not there to hide mistakes.
- Be selective: leave out words that are too basic (bandwidth, ROI). Keep a term's established name (boy scout rule), and use neutral wording in the text around it.
- Write American English everywhere a reader looks: cards, `alt` texts, words in pictures, the website, and `changelog.yaml`. That covers more than spelling (gray, behavior, canceled, license, practice):
  - Words: check a box (not tick), package (parcel), vacation (holiday), elevator (lift), line (a queue of people), store (shop), ZIP code (postcode), fall (autumn), schedule (timetable).
  - Phrases: right away (not straight away), the other way around (round), show up (turn up), keep going (carry on), figure out (work out), every other Friday (every second), all at once (in one go), agree on a plan (agree a plan), anymore as one word.
  - Examples: money has a dollar sign ($40,000); miles, feet, sales tax; a week starts on Sunday. Another country's format is fine when it is the lesson (`localization`).
  - Leave quotes, names, and source titles as they are, and code as it is written (`animation-fill-mode: forwards`). `speak deck` refuses the most common British spellings, and `speak check text` the phrases above. Neither knows examples, so read for those.
- Put a comma before the last item of a list of three or more (the serial comma): "logs, metrics, and traces". This goes for every text a reader sees: cards, `alt` texts, words in pictures, the website, and `changelog.yaml`. Leave titles, quotes, and names as their source writes them, and leave out the comma before `&`. No comma between two things ("fast and calm"). `speak check text` finds most misses, not all.
- Look: cream background, Cobalt accent `#2563eb` (dark `#1d4ed8`, tint `#dbe6fd`), Bricolage Grotesque 800 headings, Inter body. No monospace, comic or handwritten fonts.
- Card design is "Open page": no frame on phones, a hairline card at 700 px and wider.
- Dark mode is "Midnight Cobalt". It turns on with Anki's night mode (`.nightMode` / `.night_mode`) or the system dark theme. All colors in `style.css` are variables. Illustrations are recolored by attribute selectors at the bottom of `style.css`, so a new color in `art.rs` or a recipe needs a matching dark entry there (`speak deck` refuses one without).
- **What the picture teaches stands out**: at least 3 : 1 against what is behind it, in light and in dark mode (4.5 : 1 for words). That is the thing the word is about, everything you have to compare with it, and anything a label names. In `line-height` that is both groups of lines, not only the blue one. The owner's words: the 1.5 was "hard to read".
  - A tint (`dbe6fd`) is a background for words, never the lesson by itself: it has about 1.2 : 1. Give a tinted box an outline in its color, or use the full color. `bars`, `row` and `avatar` do this for you (`solid` in `art.rs`).
  - Gray is for context, and may be pale. When gray lines are what you look at or compare, use `fill: bar` (or `tone: bar`), a gray that stands out.
  - `speak check contrast` finds colored parts, bars next to a colored label, and pictures without anything that stands out. It can't know that a gray part without such a label is the lesson: look for that yourself (`speak check review` asks). A part that is faint because that is the lesson goes in `MEANT_PARTS`, with the reason.
- Colors have jobs: red = wrong, green = right, amber = warning, accent = the thing to look at, grays = context. When the exact color is the lesson (a black video, a dark theme, a tint scale), set `keep: true` on the scene element or flow node: it then looks the same in both modes, so give it a stroke that shows on cream and on navy. Labels must not say "dark" or "pale" about a color that dark mode flips.
- Never tell two things apart by red and green alone: use `cross` for the odd one out, or a label. Use the tones (`red`, `green`, `amber`, `accent`) for text; `art.rs` draws it a shade darker so small words reach 4.5 : 1.
- In `{...}` maps, a plain value with a comma is silently cut at the comma (`speak deck` refuses these in `art:`), and a bare `on:` key becomes boolean true. Quote both. Quote labels such as "yes", "no", "on" and "off" too, or they turn into true/false (`speak deck` refuses these).
- Prose fields are HTML inside Anki. Write `&lt;` `&gt;` `&amp;` for literal brackets; only `<b>` and `<i>` tags are allowed. `speak deck` refuses raw tags and unknown `related` ids.
- Before shipping a category: validate YAML, check every `related` id exists and no id repeats, run every check in "What checks what", then go through "Checking pictures" above.
