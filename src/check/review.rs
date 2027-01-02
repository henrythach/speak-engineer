//! Makes sure that every new or changed card was reviewed, as it is now, by somebody who did not make it.
//!
//!     speak reviews    # what still needs a review, with the questions and the fingerprint to write down
//!
//! Some mistakes no script can see: a title that few people use, a wrong fact, a picture that nobody recognizes. A reviewer sees them, so this makes the
//! review a step that can't be forgotten. It compares the deck with the newest released version, and looks in reviews.yaml for each word that changed.
//! The fingerprint there belongs to the card as the reviewer saw it. Change the card afterwards, and it needs another look.
//! It can only see that a review was written down, not that it was a good one.
use super::*;
use crate::history::{same_picture, same_question, unpack};
use crate::rx;
use rayon::prelude::*;

/// What to write down, and what the reviewer answers there.
const QUESTIONS: &[(&str, &str)] = &[
    ("title", "New word or title: is it the name most people use, and do people at work say it? Give the page that shows it"),
    (
        "text",
        "New or changed text: is every fact right, and according to which source? Is every name under “Also called” another name for the same thing, and not the name of a fix for it? Calculate every number again: what do you get? Does every direction (up or down, over or under, more or less) agree with the picture and with the result it names? Do lines about people read as advice? Does the example do what the word says, and show the ordinary use, and not make a neutral word look bad? Is it one word, not two? Does it promise more than the thing can do, such as “never” or “every time”? Does the example or the advice break the definition, or do what the catch warns about? Is the definition wide or narrow enough: one kind is not the whole, and one case is not the rule? Is another name for it really the same thing? For a story: do historians or newer studies dispute it, also when the page it links to does not say so? In what country’s money is an amount? What would an expert in this field add or correct?",
    ),
    (
        "picture",
        "New or changed picture: what do you see, written down before you read the card? Then compare: does it show this word, all of it, also what sets it off, and nothing else? Is what it teaches true, also to an expert? Would somebody who has never heard the word understand it? Did anything look odd, also for a moment? Then say so, and ask for a clearer picture: a caption does not repair it. Does the part that teaches it stand out at a glance, also when it is gray? Do numbers and labels agree with each other and with the example? Do the parts line up? Does it look like the pictures around it? On the question side, does a word or a drawing give the answer away, and is enough left to guess it? Look at light, dark, and the question side, at three moments, and at the link preview",
    ),
];
pub fn asks(part: &str) -> bool {
    QUESTIONS.iter().any(|q| q.0 == part)
}

/// As Python writes JSON with its keys in order, so that the fingerprints in reviews.yaml stay the same.
fn sorted_json(v: &Val) -> String {
    match v {
        Val::Map(m) => {
            let mut m: Vec<&(String, Val)> = m.iter().collect();
            m.sort_by(|a, b| a.0.cmp(&b.0));
            format!("{{{}}}", m.iter().map(|(k, v)| format!("{}: {}", crate::val::quoted(k), sorted_json(v))).collect::<Vec<_>>().join(", "))
        }
        Val::List(l) => format!("[{}]", l.iter().map(sorted_json).collect::<Vec<_>>().join(", ")),
        v => v.json(),
    }
}
fn fingerprint(w: &Val) -> String {
    text::fingerprint(sorted_json(w).as_bytes())[..8].into()
}

/// Every card that is not in the newest released version as it is now, and what about it needs a review.
pub fn changed(d: &Deck) -> Vec<(String, String, Vec<&'static str>)> {
    let old = unpack(&d.root, "latest.json.gz").expect("history/latest.json.gz is missing");
    let was: HashMap<&str, &Val> = old.at("words").map().iter().map(|(i, w)| (i.as_str(), w.at("word"))).collect();
    let words = |w: &Val| Val::Map(w.map().iter().filter(|(k, _)| !["art", "back_art", "alt", "back_alt", "related", "term"].contains(&k.as_str())).cloned().collect());
    d.cards()
        .par_iter()
        .filter_map(|c| {
            let before = was.get(c.id).copied();
            if before.is_some_and(|b| b.same(c.w)) {
                return None;
            }
            let empty = Val::Map(vec![]);
            let b = before.unwrap_or(&empty);
            let mut need = vec![];
            if !b.is("term", c.term) {
                need.push("title");
            }
            if !words(b).same(&words(c.w)) {
                need.push("text");
            }
            if ["art", "back_art"].iter().any(|k| !b.at(k).same(c.w.at(k)) && !(b.yes(k) && c.w.yes(k) && same_picture(b.at(k), c.w.at(k)))) || before.is_some_and(|b| !b.at("art").same(c.w.at("art")) && !same_question(b, c.w)) {
                need.push("picture");
            }
            (!need.is_empty()).then(|| (c.id.to_string(), fingerprint(c.w), need))
        })
        .collect()
}

// what a reviewer writes when a card is right, and still not clear
const PUZZLED: &str = r"(?i)\b(?:looks? odd|(?:is|are|looks?) (?:confusing|unclear)|(?:is|are)(?:n't| not) clear|confused me|puzzled|puzzling|had to think|hard to (?:see|read|tell|follow|understand))\b";

fn reviewed(d: &Deck, ask: bool) -> Said {
    let (done, need, mut wrong) = (d.yaml("reviews.yaml"), changed(d), vec![]);
    for (id, print, parts) in &need {
        let entry = done.at(id);
        let lost: Vec<&str> = parts.iter().filter(|p| entry.at(p).to_string().chars().count() < 15).copied().collect();
        let (parts, what) = if !entry.is("card", print) {
            (parts, format!("{id}: changed after its review, or was never reviewed. Its fingerprint is {print}"))
        } else if !lost.is_empty() {
            (&lost, format!("{id}: the review says nothing about: {}", lost.join(", ")))
        } else {
            continue;
        };
        let asked: String = QUESTIONS.iter().filter(|q| ask && parts.contains(&q.0)).map(|q| format!("\n    {}: {}", q.0, q.1)).collect();
        wrong.push(what + &asked);
    }
    for (id, entry) in done.map() {
        let all = entry.map().iter().map(|(_, v)| v.to_string()).collect::<Vec<_>>().join(" ");
        if let Some(m) = rx!(PUZZLED).find(&all).unwrap() {
            wrong.push(format!("{id}: a reviewer was puzzled ({}). The owner will be too, and has no note that explains it: make the card clearer, and let them look again", m.as_str()));
        }
    }
    Said { sum: format!("{} cards are new or changed since the last release, {} of them without a review", need.len(), wrong.len()), wrong }
}
pub fn check(d: &Deck) -> Said {
    reviewed(d, false)
}
pub fn list(root: &Path) {
    let s = reviewed(&Deck::new(root, HashSet::new()), true);
    s.wrong.iter().for_each(|w| println!("{w}"));
    println!("{}", s.sum);
}
