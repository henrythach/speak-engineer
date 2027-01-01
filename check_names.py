"""Checks that every made-up person has a name from the bank, names.yaml: common in the US, and nothing else than a name.

A name is recognized by lib/us_first_names.txt, the 53,000 first names of the 2020 Census. So a name that is not in the bank fails, and never slips through
because nobody thought of it. Real people in stories and sources keep their own names.

    python check_names.py            # every card, the website, the README, and changelog.yaml
    python check_names.py --bank     # the bank, to pick a name from
"""
import collections
import os
import re
import sys
import unicodedata

import yaml

from check_text import labels, pages, plain, prose  # also puts lib/ on the path
from speak import load_words

ROOT = os.path.dirname(os.path.abspath(__file__))
TOP_FIRST, TOP_SHORT, TOP_LAST = 300, 100, 100
NAME = re.compile(r"(?<![\w-])[^\W\d_a-z][^\W\d_A-Z]+(?!\w)|(?<=[A-Za-z]-)[A-Z][a-z]+(?!\w)")
EMAIL = re.compile(r"\b([a-z]+)(?:\.[a-z]+)?@[a-z]")
STARTS = tuple(".!?:;=/|→…“”‘(\"'\n")  # after one of these, a word has a capital anyway


PAGES = [(f, t) for f, t in pages() if "_site" not in f]  # site/_site is built from the rest


def bare(name):
    return unicodedata.normalize("NFD", name).encode("ascii", "ignore").decode()


def load():
    bank = yaml.safe_load(open(os.path.join(ROOT, "names.yaml"), encoding="utf-8"))
    known = [n for line in open(os.path.join(ROOT, "lib", "us_first_names.txt"), encoding="utf-8") if line[0] != "#" for n in line.split()]
    return bank, {n: i for i, n in reversed(list(enumerate(known, 1)))}


def bank_faults(bank, rank):
    """What is in the bank and does not pass its own tests."""
    every = bank["everyday"]
    for group in ("short", "medium", "long"):
        for n, r in every[group].items():
            if abs(rank.get(n, 10 ** 6) - r) > 2 or r > TOP_FIRST:
                yield f"{n} is number {rank.get(n)} in the Census, not {r}, or is not in the first {TOP_FIRST}"
    for n, full in every["short_for"].items():
        if rank.get(full, 10 ** 6) > TOP_SHORT:
            yield f"{n} is short for {full}, which is not in the first {TOP_SHORT}"
    yield from (f"{n} is number {r} of the last names, not in the first {TOP_LAST}" for n, r in every["last"].items() if r > TOP_LAST)
    first = {n for g in ("short", "medium", "long", "short_for") for n in every[g]}
    yield from (f"{n} is in the lineup, and not in the bank" for n in every["lineup"] if n not in first)


def odd_names(text, where, in_picture, ok, last, rank, usual):
    """The names in a text that are not in the bank."""
    text = plain(text)
    for m in NAME.finditer(text):
        name, before = m[0], text[:m.start()].rstrip(" ")
        if bare(name) not in rank or name in ok or name in ok.get(where, ()):
            continue
        if name.lower() in usual and (in_picture or not before or before.endswith(STARTS)):
            continue  # the first word of a sentence, or a label: "Save", "Mark as read"
        yield name
    # a user name in a picture, such as "chi" in a table. Only a rare word: the deck writes “rose” and “chase” in sentences too
    word = text.strip(" \"'“”")
    if in_picture and re.fullmatch(r"[a-z]{2,}", word) and rank.get(word.title(), 10 ** 6) <= 8000 and word.title() not in ok and word not in ok and usual[word] <= 3 and word not in ok.get(where, ()):
        yield word
    # a last name needs a first name or an initial in front of it: “Ana Lee”, “A. Lee”, never “Lee says”
    yield from (f"{m[0]}, without a first name," for m in NAME.finditer(text) if m[0] in last and m[0] not in ok.get(where, ()) and not re.search(r"(?:[A-Z][a-z]+|\b[A-Z]\.) $", text[:m.start()]))
    yield from (m[0] for m in EMAIL.finditer(text) if m[1].title() in rank and m[1].title() not in ok and m[1] not in usual)


def main():
    bank, rank = load()
    if "--bank" in sys.argv:
        for group, names in bank["everyday"].items():
            print(f"{group}: {', '.join(names)}")
        print("special, only on a card where the name is the lesson:", *(f"  {s['name']}: {s['shows']}" for s in bank["special"]), sep="\n")
        return
    if sys.argv[1:]:
        sys.exit(f"unknown: {' '.join(sys.argv[1:])}")
    cards = [w for c in load_words() for w in c["words"]]
    texts = [(w["id"], False, t) for w in cards for k, t in prose(w) if k != "story"] + [(w["id"], False, w["term"]) for w in cards] + [(w["id"], True, t) for w in cards for t in labels(w["art"])]
    usual = collections.Counter(x for _, in_picture, t in texts if not in_picture for x in re.findall(r"(?<![\w’'@.])[a-z]+(?![@\w])", plain(t)))
    ok = {n: () for g in ("short", "medium", "long", "short_for", "last") for n in bank["everyday"][g]}
    ok |= {n: () for names in bank["not_made_up"].values() for n in names}
    last = set(bank["everyday"]["last"]) - {n for g in ("short", "medium", "long", "short_for") for n in bank["everyday"][g]}
    ids = {w["id"] for w in cards}
    faults = [("names.yaml", f) for f in bank_faults(bank, rank)]
    for s in bank["special"]:
        for card in s.get("cards", []):
            ok[card] = (*ok.get(card, ()), *re.findall(r"[^\W\d_]+", s["name"]))
            if card not in ids:
                faults.append(("names.yaml", f"{s['name']} is for {card}, which is not a card"))
    for name, on in bank["not_made_up_on"].items():
        for card in on:
            ok[card] = (*ok.get(card, ()), name)
            if not any(where == card and re.search(rf"(?<!\w){name}(?!\w)", plain(t)) for where, _, t in texts):
                faults.append(("names.yaml", f"{name} is allowed on {card}, which does not use it"))
    seen = {n for _, _, t in texts for n in NAME.findall(plain(t))} | {n for _, t in PAGES for n in NAME.findall(plain(t))}
    faults += [("names.yaml", f"{n} stands under not_made_up, and is used nowhere") for names in bank["not_made_up"].values() for n in names if n not in seen and n[0].isupper()]
    for where, in_picture, t in texts + [(f, True, line) for f, t in PAGES for line in t.split("\n")]:
        faults += [(where, f"{n} is not in the name bank. A made-up person: take one from names.yaml (--bank shows them). Something else: put it under not_made_up there") for n in odd_names(t, where, in_picture, ok, last, rank, usual)]
    for card in ids:
        words = {n.title() for where, _, t in texts if where == card for n in re.findall(r"[^\W\d_]+", plain(t))}
        faults += [(card, f"{' and '.join(both)} are easy to mix up on one card") for alike in bank["everyday"]["alike"] if len(both := [n for n in alike if n in words and n not in ok.get(card, ())]) > 1]
    for f in dict.fromkeys(faults):
        print(": ".join(f))
    print(f"{len(cards)} cards and the pages, {len(set(faults))} names that are not from the bank")
    sys.exit(bool(faults))


if __name__ == "__main__":
    main()
