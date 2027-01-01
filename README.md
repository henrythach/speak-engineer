# Speak Engineer

<a href="https://henrythach.com/speak-engineer/">
  <picture>
    <source media="(max-width: 600px)" srcset="readme/banner-phone.svg">
    <img src="readme/banner.svg" width="100%" alt="Speak Engineer: you can only ask for what you can imagine. A long description turns into one illustrated word, such as debounce or race condition.">
  </picture>
</a>

The words engineers need to think clearly and be understood, by AI agents and by people. Each one is illustrated and explained in plain language.

Learning the right word lets you say exactly what you're picturing. That helps when you:

- **Prompt an AI agent.** "Debounce the search input by 300 ms" leaves nothing to guess.
- **Talk to teammates.** "That's a check-then-act race" is a whole review comment.
- **Talk to the business.** "The export has the higher cost of delay" explains your priorities without explaining the code.

## Browse

See every word on one page at [henrythach.com/speak-engineer/words](https://henrythach.com/speak-engineer/words/). [What's new](https://henrythach.com/speak-engineer/changes/) lists the new words and redrawn pictures of every version.

## Study with Anki

The same words come as an Anki deck. Get the newest `.apkg` from [Releases](https://github.com/henrythach/speak-engineer/releases/latest) and open it with Anki. Importing a newer release **updates your cards in place**: no duplicates, and your review history is kept. Anki replaces everything else on an updated note, so copy out anything you typed in `MyNotes` and any tags you added before importing.

## How the deck works

Each word makes two cards:

| Card | Front | Back |
| --- | --- | --- |
| Name it | Illustration + situation | The word, definition, how to say it |
| Explain it | The word | Meaning, the long way you'd say it without the word |

Up to v1.4 there was a third card, "Tell them apart". After importing a newer release over an older one, those cards say they are retired. To remove them, open Anki on a computer and choose **Tools**, then **Empty Cards**. Your other cards and their history stay.

## Build it yourself

```bash
cargo build --release         # once, and after a change in src/
target/release/speak deck 0.1 # writes dist/speak-engineer-v0.1.apkg
target/release/speak serve    # the website at http://localhost:8000. Save a file, and the page shows it by itself
target/release/speak check    # every check that needs no browser
target/release/speak preview words/01-interaction-feel.yaml dark   # contact sheet of illustrations (light or dark)
```

- `words/*.yaml` – one file per category. Every word has a permanent `id`.
- `src/art.rs` – the illustration library. Each word's `art:` is a short recipe (timeline, flow, motion, scene, chart, code, frames).
- `templates/` – card HTML and CSS.
- `changelog.yaml` – what is new in every version. The website and the release notes are made from it.
- `readme/` – the banner above. `src/banner.rs` draws it.
- `site/` – the website. See [site/README.md](site/README.md).

## Update-safety rules

1. Never change or reuse a word's `id`.
2. Never change `MODEL_ID`, `DECK_ID`, the field list, or the card template names in `src/deck.rs`.
3. Wording, illustration, and style fixes are always safe.

## Releasing

Packages are built by GitHub Actions, never committed. To publish a new release, change the number in `VERSION` (for example `1.0` to `1.1`), say what is better in `changelog.yaml`, and push to `main`. The workflow builds `speak-engineer-v1.1.apkg`, tags the commit `v1.1`, and publishes a GitHub Release with the package attached. Pushes that don't change `VERSION` only check that the deck still builds.

## License

| What | License |
| --- | --- |
| Code (everything not listed below) | [MIT](LICENSE) |
| Words and pictures: `words/`, the illustrations, the deck, and the text and images of the website and this README | [CC BY 4.0](LICENSE-CONTENT) |
| Fonts in `media/`: Inter and Bricolage Grotesque, by their own authors | [SIL Open Font License 1.1](LICENSE-FONTS) |

You may use, change, and share the words and pictures, also at work, as long as you give credit. For example: "From [Speak Engineer](https://henrythach.com/speak-engineer/) by Henry Thach, CC BY 4.0."

Directed and curated by Henry Thach, made with Claude. The licenses cover whatever rights exist in work made this way. The photo of Henry (`site/henry.jpg`) is not licensed for reuse.
