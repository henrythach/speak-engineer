# Does the right word help a coding agent?

**One word worked as well as the full explanation. A vague request worked almost as well too.**

24 small coding tasks, each asked in three ways, four times each: 288 answers. 25 December 2026, Claude Sonnet.

| How it was asked | Example | Words on average | Right |
| --- | --- | --- | --- |
| Vague | "This list is really slow. Can you make it fast?" | 14 | 94 of 96 |
| The long way | "Don't create every row of a huge list; only build the ones in view (plus a few extra) and swap their contents as the user scrolls." | 24 | 96 of 96 |
| The word | "Virtualize the list." | 5 | 96 of 96 |

So the word saves typing. This test does **not** show that it gets better results than a vague request.

## How it worked

- **Round 1** has 12 small bugs. Every answer was right, however it was asked.
- **Round 2** was made after that, with 12 requests that have several good answers. "Right" there means that the person got the one they had in mind, so a miss can still be good work.
- **The long way** is the text from this library, word for word. The vague requests and the one-word requests were written for the test.
- **The agents:** 12 fresh ones per round. Each got all 12 tasks of the round in a shuffled order, four in each way of asking, and did not see the checks.
- **The checks** run the code, in a browser for the web pages. They were written before the answers, and tried on the untouched file (must fail) and on a good solution (must pass).

## Four scores were corrected

The checks wrongly failed four good answers in round 2. They were found by reading all six failed answers, and the checks were then fixed. Passed answers were not read one by one.

| Answer | Asked | Why it was right after all |
| --- | --- | --- |
| Run 3, `mail` | long | Undo works. The check tripped over a hidden Undo button. |
| Run 12, `orders` | long | It has placeholder shapes, named `bone` instead of `skeleton`. |
| Run 11, `orders` | vague | The same. |
| Run 7, `dialog` | vague | Tab can't reach the page behind, by another technique. |

Before that, the totals were vague 92, long 94 and word 96. Every answer keeps its `first_score` in the data.

## What this does not tell you

- The files are tiny, each with one problem that is easy to spot. A real codebase is harder.
- It is one model, and the tasks and checks were written by Claude, which also helped make this library.
- The agents may have seen this project's notes for Claude. If so, that was the same for every way of asking.
- Nearly everything passed, so a small difference between the ways would not show.

## Run it yourself

`python evals/score.py` checks all 288 answers again, in about a minute. It needs Node and [Playwright](https://playwright.dev) with Chromium, and it runs code written by an AI agent.

| File | What it is |
| --- | --- |
| `round-1.json`, `round-2.json` | The tasks, the three ways of asking, and every answer |
| `check-round-1.js`, `check-round-2.js` | The checks |
| `score.py` | Runs them and adds up |
