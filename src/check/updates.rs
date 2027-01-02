//! Makes sure that a new version can be imported over every version that people already have.
//!
//! Anki finds a note by its hidden id (GUID) and refuses an update when the note type changed. So this compares the deck of today, note by note, with
//! what history/ keeps of the released versions, and fails when:
//!   - a released word is gone or got another id (list it in RETIRED in src/words.rs only when the owner retired it)
//!   - a retired word is still there, or the word that took its place is not
//!   - the note type changed: its number, its 16 fields and their order, or the names of its card templates
//!   - a retired field is filled again, or MyNotes, which belongs to the learner
//!   - a released topic has another name now, and site/first.js does not lead its old link to the new one
//!   - two words have the same name, so nobody can answer the card
//!   - what is in the deck changed, and VERSION did not
use super::*;
use crate::history::unpack;
use crate::words::{RETIRED, version};
use crate::deck;
use crate::text::slug;

// What people have in their Anki. These lines never change: the point is that src/deck.rs can't drift away from them.
const MODEL_ID: i64 = 1734567101;
const DECK_ID: i64 = 1734567102;
const FIELDS: [&str; 16] =
    ["ID", "Term", "Category", "Level", "Definition", "Scenario", "LongWay", "Prompt", "Contrast", "Related", "Illustration", "IllustrationBack", "Source", "Spare1", "Spare2", "MyNotes"];
const TEMPLATES: [&str; 3] = ["1 Name it", "2 Explain it", "3 Tell them apart"];
const EMPTY: [&str; 3] = ["Level", "Contrast", "MyNotes"];
/// The GUIDs of three words in the first release, as genanki made them.
const GUIDS: [(&str, &str); 3] = [("debounce", "jQQjD|_kd&"), ("idempotent", "Gg{L/G*68-"), ("throttle", "m261@DP%V@")];

/// {id: the first version that is known to have had it}. What a version took out is in its own file, and the rest is still in the newest one.
fn released(d: &Deck, newest: &Val) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = newest.at("words").map().iter().map(|(i, _)| (i.clone(), format!("v{}", newest.at("version").s()))).collect();
    for f in crate::words::names(&d.root.join("history"), ".json.gz").iter().filter(|f| f.starts_with('v')) {
        let was = unpack(&d.root, f).unwrap();
        out.extend(was.at("retired").list().iter().map(|r| (r.list()[0].s().to_string(), format!("before {}", f.trim_end_matches(".json.gz")))));
    }
    out
}

/// The names of all topics that a released version had, as far as a word was ever in them.
fn topics_before(d: &Deck, newest: &Val) -> std::collections::BTreeSet<String> {
    let mut out: std::collections::BTreeSet<String> = newest.at("words").map().iter().map(|(_, w)| w.at("topic").s().to_string()).collect();
    for f in crate::words::names(&d.root.join("history"), ".json.gz").iter().filter(|f| f.starts_with('v')) {
        out.extend(unpack(&d.root, f).unwrap().at("moved").list().iter().map(|m| m.list()[1].s().to_string()));
    }
    out
}

pub fn check(d: &Deck) -> Said {
    let mut bad: Vec<String> = vec![];
    if (deck::MODEL_ID, deck::DECK_ID) != (MODEL_ID, DECK_ID) {
        bad.push("MODEL_ID or DECK_ID changed: every learner would get a second copy of the deck".into());
    }
    if deck::FIELDS != FIELDS {
        bad.push(format!("the fields changed: Anki then refuses the update. They have to be {FIELDS:?}"));
    }
    if deck::templates() != TEMPLATES {
        bad.push(format!("the card templates changed: they have to be {TEMPLATES:?}"));
    }
    let notes = deck::notes(&d.root, &d.topics);
    let (mut now, mut terms): (HashSet<&str>, HashMap<String, &str>) = Default::default();
    for (guid, _, f) in &notes {
        now.insert(&f[0]);
        if GUIDS.iter().any(|(i, g)| *i == f[0] && g != guid) {
            bad.push(format!("{}: its GUID is not made from its id", f[0]));
        }
        bad.extend(FIELDS.iter().zip(f).filter(|(n, v)| EMPTY.contains(n) && !v.is_empty()).map(|(n, _)| format!("{}: {n} has to stay empty", f[0])));
        if let Some(other) = terms.insert(f[1].to_lowercase(), &f[0]) {
            bad.push(format!("{} and {other} have the same name, {}", f[0], f[1]));
        }
    }
    let frozen = unpack(&d.root, "latest.json.gz").expect("history/latest.json.gz is missing");
    let before = released(d, &frozen);
    let mut gone: Vec<&String> = before.keys().filter(|i| !now.contains(i.as_str()) && !RETIRED.iter().any(|r| r.0 == *i)).collect();
    gone.sort();
    bad.extend(gone.iter().map(|i| format!("{i}: people have this word since {}, and now it is gone. Its id never changes, also when its title does", before[*i])));
    for (i, instead) in RETIRED {
        if now.contains(i) {
            bad.push(format!("{i} is in RETIRED: take it out of words/, or out of that list"));
        } else if let Some(w) = instead.filter(|w| !now.contains(w)) {
            bad.push(format!("{i} is in RETIRED: {w}, which should take its place, does not exist"));
        }
    }
    let here: HashSet<String> = d.topics.iter().map(|t| slug(&t.name)).collect();
    let first = d.read("site/first.js").unwrap_or_default();
    for name in topics_before(d, &frozen) {
        let was = slug(&name);
        if !here.contains(&was) && !first.contains(&format!("\"#topic-{was}\"")) {
            bad.push(format!("the topic {name} is gone or has another name: lead words/#topic-{was} to the new one in site/first.js"));
        }
    }
    let v = d.read("VERSION").map_or_else(|| version(&d.root), |v| v.trim().into());
    if frozen.at("version").s() != v {
        // the workflows have no tags on disk, so ask for this one
        let here = git(&d.root, &["tag"]);
        let tags = if here.is_empty() { git(&d.root, &["ls-remote", "--tags", "origin", &format!("v{v}")]) } else { here };
        if tags.lines().any(|t| t == format!("v{v}") || t.ends_with(&format!("refs/tags/v{v}"))) {
            bad.push(format!("history/ does not have version {v} yet: speak freeze, and commit the new files"));
        }
    } else if frozen.at("deck").s() != deck::print_of(&d.root, &notes) {
        bad.push(format!("version {v} is already released, and the deck changed since. Raise VERSION and add its entry to changelog.yaml"));
    }
    let sum = if bad.is_empty() { "the deck can be imported over every released version" } else { "an update would go wrong" };
    Said { wrong: once(bad), sum: sum.into() }
}
