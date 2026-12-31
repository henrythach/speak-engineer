"""Makes sure that every new or changed card was reviewed, as it is now, by somebody who did not make it.

    python check_review.py           # needs the version tags: git fetch --tags --unshallow
    python check_review.py --list    # what still needs a review, with the questions and the fingerprint to write down

Some mistakes no script can see: a title that few people use, a wrong fact, a picture that nobody recognizes. A reviewer sees them, so this makes the
review a step that can't be forgotten. It compares the deck with the newest released version, and looks in reviews.yaml for each word that changed.
The fingerprint there belongs to the card as the reviewer saw it. Change the card afterwards, and it needs another look.
It can only see that a review was written down, not that it was a good one.
"""
import hashlib
import json
import os
import re
import sys

import yaml

ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ROOT, "lib"))
import art  # noqa: E402
import changelog  # noqa: E402

QUESTIONS = {  # {what to write down: what the reviewer answers there}
    "title": "New word or title: is it the name most people use, and do people at work say it? Give the page that shows it",
    "text": "New or changed text: is every fact right, and according to which source? Calculate every number again: what do you get? Does every direction (up or down, over or under, more or less) agree with the picture and with the result it names? Do lines about people read as advice? Does the example do what the word says, and show the ordinary use, and not make a neutral word look bad? Is it one word, not two? Does it promise more than the thing can do, such as “never” or “every time”? Does the example or the advice break the definition, or do what the catch warns about? Is the definition wide or narrow enough: one kind is not the whole, and one case is not the rule? Is another name for it really the same thing? What would an expert in this field add or correct?",
    "picture": "New or changed picture: what do you see, written down before you read the card? Then compare: does it show this word, all of it, also what sets it off, and nothing else? Is what it teaches true, also to an expert? Would somebody who has never heard the word understand it? Did anything look odd, also for a moment? Then say so, and ask for a clearer picture: a caption does not repair it. "
               "Does the part that teaches it stand out at a glance, also when it is gray? Do numbers and labels agree with each other and with the example? Do the parts line up? Does it look like the pictures around it? Look at light, dark, and the question side, at three moments, and at the link preview",
}


def fingerprint(w):
    return hashlib.sha256(json.dumps(w, sort_keys=True, ensure_ascii=False).encode()).hexdigest()[:8]


def changed():
    """{id: (the word, what about it needs a review)} for everything that is not in the newest released version as it is now."""
    tags = [t for t in changelog.git("tag", text=True).split() if re.fullmatch(r"v[\d.]+", t)]
    assert tags, "there are no version tags to compare with: git fetch --tags --unshallow"
    newest, before = max(tags, key=lambda t: [int(n) for n in t[1:].split(".")]), {}
    files = changelog.git("ls-tree", "--name-only", newest, "words/", text=True).split()
    now = changelog.changed_since(newest, "words")
    for f in set(files) & set(now):  # only the files that changed
        before |= {w["id"]: w for w in yaml.load(changelog.git("show", f"{newest}:{f}"), changelog.Loader)["words"]}
    out = {}
    for f in now:
        if not os.path.exists(os.path.join(ROOT, f)):
            continue
        for w in yaml.load(open(os.path.join(ROOT, f), encoding="utf-8"), changelog.Loader)["words"]:
            was = before.get(w["id"], {})
            words = lambda x: {k: v for k, v in x.items() if k not in ("art", "back_art", "alt", "back_alt", "related", "term")}
            need = [part for part, differs in (("title", w["term"] != was.get("term")), ("text", words(w) != words(was)), ("picture", any(w.get(k) != was.get(k) and not (was.get(k) and w.get(k) and changelog.same_picture(art, was[k], w[k])) for k in ("art", "back_art")))) if differs]
            if need:
                out[w["id"]] = w, need
    return out


# what a reviewer writes when a card is right, and still not clear
PUZZLED = re.compile(r"(?i)\b(?:looks? odd|(?:is|are|looks?) (?:confusing|unclear)|(?:is|are)(?:n't| not) clear|confused me|puzzled|puzzling|had to think|hard to (?:see|read|tell|follow|understand))\b")


def main():
    path = os.path.join(ROOT, "reviews.yaml")
    done = yaml.safe_load(open(path, encoding="utf-8")) or {}
    need, bad = changed(), []
    for i, (w, parts) in need.items():
        entry = done.get(i, {})
        lost = [p for p in parts if len(str(entry.get(p, ""))) < 15]
        if entry.get("card") != fingerprint(w):
            bad.append((i, parts, f"changed after its review, or was never reviewed. Its fingerprint is {fingerprint(w)}"))
        elif lost:
            bad.append((i, lost, f"the review says nothing about: {', '.join(lost)}"))
    bad += [(i, [], f"a reviewer was puzzled ({m[0]}). The owner will be too, and has no note that explains it: make the card clearer, and let them look again")
            for i, entry in done.items() if (m := PUZZLED.search(" ".join(str(v) for v in entry.values())))]
    for i, parts, what in bad:
        print(f"{i}: {what}" + "".join(f"\n    {p}: {QUESTIONS[p]}" for p in parts if "--list" in sys.argv))
    print(f"{len(need)} cards are new or changed since the last release, {len(bad)} of them without a review")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
