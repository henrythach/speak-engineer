# Speak Engineer site

Three pages, one for addresses that don't exist (`404.html`), and one more for each word, published with GitHub Pages at [henrythach.com/speak-engineer](https://henrythach.com/speak-engineer/):

- **Front page** (`index.html`): why the words matter, then the way into the library. The Anki deck is an extra: small print at the bottom, and a link in the footer.
- **Word library** (`words/index.html`): every word on one page. `words/debounce/` opens a word and `words/#topic-security` goes to a topic, so both can be shared. Older links such as `words/#debounce` still work. "Surprise me", or the R key, opens a random word. On a phone or tablet it is also between Previous and Next under an open word, and Previous then leads back to that word. A misspelled search shows the matches for the closest word (`guess` in `search.js`); a word the library uses anywhere is never corrected. On a desktop there are two modes, as in Vim: Down or Enter goes from the search box to the cards, where the arrows, or H, J, K and L, move by position and open each one, and `/`, Escape or Up from the first row goes back (`beside` and `cardKeys` in `library.js`). Escape takes one step at a time: from the card to the search, then it clears the search, then it leaves the box. While you search, Enter opens the top result; on a desktop the only result, or the word typed in full, opens by itself. On a desktop the list slides to the open word's card when it is out of sight, also on Back and Forward (`reveal` in `library.js`). On a phone or tablet the same happens underneath the open word, so closing it shows the list at the last word you saw. Only a card you tapped leaves the list exactly where it was. On a phone, pulling a word down from its top closes it, like the X. Closing a word goes back to the list in the browser's history too, so Back never opens it again (`left` in `library.js`). A word that opens by itself during a search is one step: Back clears the search and returns to the list. A search is in the address, `words/?q=slow`, so it can be shared and survives a reload; the box on the front page uses the same link. All you type in one search is one step in the history (`ask` in `library.js`).

- **What's new** (`changes/index.html`): every version with its new words, and its redrawn pictures before and after. `changes/#v1-7` goes to a version.

The library is laid out like an app: one bar with search, no header and no footer. On a phone the toggles and Surprise me are in a second bar at the bottom. The logo leads to the front page. The library does not mention the Anki deck. The links and the personal note of the owner (`notes/library.md`, shown nowhere else) are in one panel (`#l-about`). On a phone the info button opens it, and on a wide screen the row under the topics, with the word count and the name. A click beside any panel only closes it: give a new one `closeBeside()` from `partials.html`. The X in the search box clears it, puts the list back where it was and keeps the cursor there.

| File | What it is |
| --- | --- |
| `../src/site.rs` | `speak site` builds `site/_site/` from `words/*.yaml`, drawing the illustrations with `art.rs`. It only reads deck files. Fills the `__PLACEHOLDERS__` in both pages. |
| `make_previews.py` | Draws the link-preview picture of every word. See "A page for each word" below. |
| `links.yaml` | How two words are linked: easily confused, opposite, similar or part of. See "Linked words" below. |
| `phrases/` | Other ways to say each word, which only search reads. See "Search phrases" below. |
| `changes.css`, `changes.js` | What's new. See below. |
| `partials.html` | Head and theme button of both pages, and the footer of the front page. |
| `site.css` | Colours, header, footer and the front page. The build puts all CSS into the pages themselves. |
| `first.js` | Makes the library's first screen right before it is painted. The build puts it inside the page. See "The first screen" below. |
| `library.css`, `library.js`, `search.js` | The word library: list, views, word entry, side panels you can resize, and search. |
| `check.py` | Checks the layout at phone, tablet and desktop size and photographs every screen. See below. |
| `app.js`, `sw.js` | Only for people who added the site to their home screen: works offline and stays up to date. See "Home screen app" below. |
| `logo.py` | The logo, drawn once. The icons and the link previews use it. |
| `make_icons.py`, `favicon.svg`, `icons/` | The browser tab and home screen icons, and the script that draws them from `logo.py`. |
| `check_app.py` | Checks the home screen app: offline, and never an old version. |
| `../src/publish.rs` | `speak keep` adds the files of the last few versions to the build, for pages still cached somewhere. `speak previews` copies the link previews that are still good, and lists the others. |
| `cut_fonts.py`, `fonts/` | The fonts with only the characters that the site uses. Run the script when the build says that a character is missing. |
| `og.png` | Link-preview image (1200×630) of the front page and the library. Re-shoot it if the headline or the line under it changes. |

The build also writes `words.json` (all text), `phrases.json` (search phrases), `art/<topic>.json` (illustrations, loaded only for topics on screen) and `wall.json` (the wall behind the headline).

## A page for each word

`words/debounce/index.html` is the library with that word already open. Browsers never send what comes after a `#`, so only a page of its own can give a word its own preview in Slack, and its own result in a search engine.

- **It is one app.** Going from word to word changes the address without loading a page. The address bar and the `canonical` link, which an iPhone's Share button uses, always hold the link of the open word.
- **The word is in the page itself**, so it shows before any script and search engines can read it. `entry` and `word_page` in `site.rs` and `entry` and `open` in `library.js` write the same HTML: change them together. `check.py` fails when they differ.
- **`sitemap.xml`** lists every page.
- **The pictures** (`previews/debounce.png`) are drawn when the site is deployed, not by `site.rs`. They show the illustration without motion. When that puts words on top of each other, the script picks a clearer moment by itself; `AT` in `make_previews.py` sets the moment by hand. After adding or changing words, draw theirs and look at them:

```bash
python site/make_previews.py debounce throttle   # -> site/_previews/, every word takes about half a minute, and with --cache <folder> only the changed ones are drawn
```

Chats keep a preview for a while after they first see a link, so a changed picture shows up later there.

## Linked words

Under a word are the words it is linked to, by kind: Easily confused with, Opposite, Similar, Part of, Goes with. A kind without words is left out.

- **`links.yaml` names the first four.** One pair per line: `debounce = throttle` shows on both words, `hunk > diff` (a hunk is part of a diff) only on the part. The build refuses unknown words and a pair that is listed twice.
- **"Goes with" is the rest** of a word's `related` in `words/*.yaml`, so a new word needs nothing here to work.
- **The deck does not use this file.** Its cards show `related` as before.
- **`contrast` is not shown anywhere** ("vs throttle: ..."). The site links the look-alike instead of explaining it; only search reads the text. When you write a contrast with a word in the library, link the two here.

## Search phrases

`phrases/<topic>.yaml` lists what people type when they can't think of a word's name: `debounce: double click sends the form twice; only the last event counts | typing pause burst spam`. The site and the deck never show them.

- **Every word of a topic needs them**: 3 to 8 phrases with semicolons in between, then a `|` and 5 to 20 loose words, such as looks, feelings, places you see it, and neighboring ideas. The loose words matter most, because people type two or three words that only roughly fit. The build refuses a word or a topic without them, so a new word gets its phrases in the same change.
- **Mix plain and technical words**, for people new to a topic and for working engineers. Keep them short and specific: people type two or three loose words. American English. Two words may share a phrase when it fits both.
- **A name always wins.** Words whose title holds what was typed come before words that only match a phrase (`named` in `search.js`). `check.py` tests it.
- **Never write a phrase to pass a test search.** Test with searches written by someone who has not seen the phrases, or the result says nothing.
- **They load last**, in a file of their own (`phrases.json`), after the page is ready, or at once when you go to the search box. Until then, and when loading fails, search works without them. The link of a search waits for them, so its results show once, in their final order.

## What's new

`change` in `site.rs` writes the page from `changelog.yaml` (the words around it) and `lib/changelog.py` (the facts, from the git tags, which `lib/freeze.py` keeps in `history/`). After a release, run `python lib/freeze.py` and commit what it writes.

- **It needs the tags of all versions.** In a shallow clone, run `git fetch --tags --unshallow` first. The workflows check out the whole history.
- **Old pictures are drawn by the `art.rs` or `lib/art.py` of their own version**, so "before" is what people really saw.
- **The page works without a script.** Every word is a link to the library. `changes.js` opens it in place instead, and gets the pictures of that version (`changes/v1.7.json`) on the first tap.
- **The installed app saves the page but not those files.** Without a connection, a word opens in the library.

## The first screen

A page appears once, finished, and then nothing on it changes by itself. No font swap, no empty panel that fills up, nothing that moves.

- **Everything on the first screen is in the page**: the CSS, one topic with its pictures, the list of topics, the open word, and the logo. `library.js` draws the same HTML again later, so change `topic_index`, `first_topic`, `entry` and `word_page` in `site.rs` together with `index`, `section`, `entry` and `open` in `library.js`.
- **The page waits for its two fonts.** `partials.html` hides it (`hold`) until both are there and the page calls `drawn()`, which it does where its first screen ends. After one second it appears anyway, with a system font, and keeps that font until the next page. A new page has to call `drawn()`.
- **The fonts hold only the characters the site uses** (`cut_fonts.py`), about two thirds of the size. The build fails when one is missing. A new OpenType feature in the CSS, as `font-variant-numeric` is, has to be added there too.
- **Your own choices count from the start.** `first.js` is inside the library page. Before anything is painted it sets your view and panel widths, and puts the word of the address in its place.
- **Gray bars only when there is no other way**: for the results of a search, a link to a topic, and an old link to a word, because only the word list has those. What you press or type before the list is there happens as soon as it is.
- **Two things may come later, with a fade**: the wall behind the headline, because it would hold up the headline, and on the page of a word the small pictures in the list, because they would double the size of the site.

`check.py` guards this (the screens that start with "First screen"): it compares the page before any script with the page when all is done, delays the fonts, and in Chrome fails on any layout shift.

## Speed

Both pages score 100 in Lighthouse on phone and desktop. What keeps them there:

- **The first screen needs the page and its two fonts**, and nothing else. See above.
- **No long pauses.** The other topics, the search index and the wall are built in small steps while the browser is idle. Anything that needs the whole list first, such as a jump to a topic, calls `finish()`.
- **Pictures wait to move** until the list is complete. The comment above `start` in `library.js` says why.

Measure with `npx lighthouse <address> --view`, and add `--preset=desktop` for a desktop. Serve the site compressed, as GitHub Pages does, or the score comes out too low.

Lighthouse simulates a slow phone unless you pick a preset. For a new feature, run it on `main` and on your branch, and compare the time to the first content and the total download. For a change to search, also compare the time one search takes.

## Caching

GitHub Pages lets browsers and its CDN keep every file for 10 minutes, and that can't be changed. So the build puts a fingerprint of the content in each file name (`words.json` becomes `words.b944dc22ca.json`): a changed file has a new name, and any fresh copy of the page picks it up at once.

- Write plain names in the source (`library.js`, `words.json`). `site.rs` swaps in the fingerprinted ones. A new file has to be added there.
- Don't use `words.json?v=2` instead. The CDN ignores everything after the `?` and can answer with the old file.
- The HTML pages, `og.png`, `sitemap.xml`, `previews/`, `manifest.webmanifest` and `sw.js` keep their names, so they can still be up to 10 minutes old.

`site.rs` lists the words shown on the front page (`SWAP`, `STRIP`) and in the faint wall behind the headline (`WALL`), and the build fails if one of them disappears. The library lists topics alphabetically, and the words inside each topic too, so a new topic or word needs no setup. The deck keeps the order of the files.

`.github/workflows/pages.yml` builds and deploys on pushes to `main` that touch the site or deck content, or by hand. It puts the newest released `.apkg` into the site so visitors can download it directly. When a push releases a new deck, the same run waits for `release.yml` to publish it, so one push is one deploy.

```bash
cargo build --release                         # once, and after a change in src/
target/release/speak site                     # -> site/_site/ (download button links to Releases)
cd site/_site && python -m http.server 8000   # open http://localhost:8000
```

## Home screen app

The site can be added to a phone's home screen (iPhone: Share, then Add to Home Screen. Android: the browser menu). It then opens on the library, full screen, with its own icon. The build writes `manifest.webmanifest`, which tells phones how.

- **A normal browser tab gets none of this.** `app.js`, and the offline copy it starts (`sw.js`), only load when the page was opened from the home screen.
- **Never an old page while there is a connection.** Pages always come from the internet, and the saved copy is used only when that fails. An app left open checks for a new version when you come back to it after a minute.
- **Saved as a whole.** Each build has its own copy of everything, about 1 MB to download, and replaces the last one only when it is complete.
- **The pages of single words are not saved.** Without a connection, such an address opens the word in the saved library.
- **Don't delete `sw.js` to turn this off.** Installed apps would keep the last one. Publish one that deletes the `se-` caches and unregisters itself.
- **Never change `id` in `manifest()`** in `site.rs`. It is how phones know the app.

```bash
python site/check_app.py   # publishes a new version and cuts the connection, in Chrome and WebKit
```

## Checking the layout

`check.py` opens every screen at phone, tablet and desktop size, so you can judge all of them from whichever device you have.

```bash
pip install -r requirements.txt -r site/check-requirements.txt && playwright install chromium webkit firefox
python site/check.py --against origin/main                       # about a minute per browser
python site/check.py --against origin/main --browsers chromium   # when WebKit is not installed
python site/check.py --browsers chromium --only "A word"          # one screen
```

- **Rules** fail the check: something is tilted, runs off the screen, scrolls sideways or lies on top of a button, an open word does not fill the screen, the toolbar jumps during a search, a file is missing, or a script breaks.
- **Pictures** never fail it. `site/_check/report.html` shows each screen that looks different, before and after, with a red box around the change. `report.png` is the same as one picture. If a screen is listed that you did not mean to change, that is the bug.

`.github/workflows/site-check.yml` runs this on every pull request that touches the site or the deck, in Chrome and in WebKit, the engine inside Safari, and the screens about keys in Firefox too. The report is attached to the run, under `report`. It is not a real iPhone: Safari's own address bar, swipes from the screen edge and the keyboard are not covered.

The workflow is built to answer in under two minutes:

- **Several computers each open a part of the screens** (`--shard 2/8`), and one more puts the results together (`--merge`). It fails when a screen was never opened. WebKit needs the most computers: it keeps the processor busy all the time. When the check gets slow, add a part in the workflow. The log shows the seconds of every screen, and `cost` in `check.py` is what divides them.
- **What stays the same is kept between runs**: the browsers, the pictures of the site as it is on `main` (`--keep`), and the link previews. The workflow also runs on `main` after a merge, to have them ready. Anything missing is made on the spot, so a first run takes about a minute longer and gives the same answer.

When a fault got through, add the rule or the screen that sees it, and an entry in `past_mistakes.yaml` that puts the fault back. `check_past.py` then proves on every pull request that it is still caught.

**Before a dialog opens over the library, the cursor leaves the search box** (`box.blur()`). A dialog that closes gives the focus back to what had it, and in the search box that brings up the keyboard of a phone. Chrome hides this fault, because there a tap on a link already leaves the box, so the screen “Closed, without the keyboard” clicks by script.

A new screen goes in `SCREENS`. If an element is tilted or scrolls sideways on purpose, add it to the exceptions in `RULES`.
