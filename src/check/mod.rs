//! Every check of the cards, the pictures, and the website: `speak check` runs them, `speak check text names` only these, and `--only debounce retry` only these words.
//!
//! Each check is a function from the deck to what it found. They share one copy of the deck, and every picture is drawn once.
use crate::val::{Val, parse_yaml};
use crate::words::{Topic, read, topics};
use crate::{art, text};
use fancy_regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub mod arrive;
pub mod drawing;
pub mod motion;
pub mod names;
pub mod offline;
pub mod page;
pub mod pictures;
pub mod recipe;
pub mod repo;
pub mod review;
pub mod texts;
pub mod updates;

/// What a check found: on which card or page, which rule, and what.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Found {
    pub at: String,
    pub rule: &'static str,
    pub what: String,
}
pub fn found(at: &str, rule: &'static str, what: impl Into<String>) -> Found {
    Found { at: at.into(), rule, what: what.into() }
}

/// What a check says: a line for each thing that is wrong, and one that sums it up.
pub struct Said {
    pub wrong: Vec<String>,
    pub sum: String,
}

/// The project as a check sees it. A replay of a past mistake (past.rs) puts some files of its own over it.
pub struct Deck {
    pub root: PathBuf,
    pub over: HashMap<String, Option<String>>,
    pub topics: Vec<Topic>,
    pub only: HashSet<String>,
    /// Pictures as an older version drew them, by the name that draw() uses.
    pub drawn: HashMap<String, String>,
    /// Keeps what was measured for a past mistake apart from that of the deck of today.
    pub label: String,
    pictures: Vec<OnceLock<(String, String)>>,
}

pub struct Card<'a> {
    pub w: &'a Val,
    pub id: &'a str,
    pub term: &'a str,
    pub topic: &'a str,
    n: usize,
}

impl Deck {
    pub fn new(root: &Path, only: HashSet<String>) -> Deck {
        let topics = topics(root);
        let ids: HashSet<&str> = topics.iter().flat_map(|t| &t.words).map(|w| w.at("id").s()).collect();
        for w in &only {
            assert!(ids.contains(w.as_str()), "there is no word {w}");
        }
        Deck::of(root, HashMap::new(), topics, only)
    }
    pub fn of(root: &Path, over: HashMap<String, Option<String>>, topics: Vec<Topic>, only: HashSet<String>) -> Deck {
        let n = topics.iter().map(|t| t.words.len()).sum();
        Deck { root: root.into(), over, topics, only, drawn: HashMap::new(), label: String::new(), pictures: (0..n).map(|_| OnceLock::new()).collect() }
    }
    /// Every card, also when only some words are asked for.
    pub fn all(&self) -> Vec<Card<'_>> {
        self.topics.iter().flat_map(|t| t.words.iter().map(move |w| (t, w))).enumerate().map(|(n, (t, w))| Card { w, id: w.at("id").s(), term: w.at("term").s(), topic: &t.name, n }).collect()
    }
    pub fn cards(&self) -> Vec<Card<'_>> {
        self.all().into_iter().filter(|c| self.wants(c.id)).collect()
    }
    pub fn wants(&self, id: &str) -> bool {
        self.only.is_empty() || self.only.contains(id)
    }
    /// A file, or None when it is not there.
    pub fn read(&self, path: &str) -> Option<String> {
        match self.over.get(path) {
            Some(text) => text.clone(),
            None => std::fs::read_to_string(self.root.join(path)).ok(),
        }
    }
    pub fn yaml(&self, path: &str) -> Val {
        parse_yaml(&self.read(path).unwrap_or_else(|| panic!("{path} is not there")), path)
    }
    /// The picture as the card has it, with both sides, and with the description that a screen reader reads out.
    pub fn full(&self, c: &Card) -> &str {
        &self.both(c).0
    }
    /// The picture without a question side.
    pub fn plain(&self, c: &Card) -> &str {
        &self.both(c).1
    }
    fn both(&self, c: &Card) -> &(String, String) {
        self.pictures[c.n].get_or_init(|| {
            let old = |kind: &str| self.drawn.get(&format!("{} {kind}", c.id)).cloned();
            let (recipe, alt) = (c.w.at("art"), c.w.some("alt").map_or("", Val::s));
            (old("full").unwrap_or_else(|| art::render(c.id, recipe, alt, Some(c.term))), old("plain").unwrap_or_else(|| art::render(c.id, recipe, "", None)))
        })
    }
}

pub fn git(root: &Path, args: &[&str]) -> String {
    let done = std::process::Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
    assert!(done.status.success(), "git {}: {}", args.join(" "), String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).into_owned()
}

/// A text as it is read: without tags and codes.
pub fn plain(t: &str) -> String {
    let t = text::unescape(t);
    if !t.contains('<') {
        return t;
    }
    t.replace("<b>", "").replace("</b>", "").replace("<i>", "").replace("</i>", "")
}

pub fn re(r: &str) -> Regex {
    Regex::new(r).unwrap_or_else(|e| panic!("{r}: {e}"))
}
/// Every place where it matches, without overlap.
pub fn all<'a>(r: &Regex, s: &'a str) -> Vec<&'a str> {
    r.find_iter(s).map(|m| m.unwrap().as_str()).collect()
}
pub fn has(r: &Regex, s: &str) -> bool {
    r.is_match(s).unwrap()
}
/// A regex that is made once.
#[macro_export]
macro_rules! rx {
    ($r:expr) => {{
        static R: std::sync::LazyLock<fancy_regex::Regex> = std::sync::LazyLock::new(|| $crate::check::re($r));
        &*R
    }};
}

/// The first characters of a text.
pub fn start(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}
/// The last characters of a text.
pub fn end(s: &str, n: usize) -> &str {
    s.char_indices().rev().nth(n - 1).map_or(s, |(i, _)| &s[i..])
}
/// Keeps the first of each, in order.
pub fn once<T: Clone + Eq + std::hash::Hash>(all: Vec<T>) -> Vec<T> {
    let mut seen = HashSet::new();
    all.into_iter().filter(|x| seen.insert(x.clone())).collect()
}
/// A card and a rule on one line, with everything that was found there.
pub fn grouped(all: &[Found], most: usize) -> Vec<String> {
    let mut order: Vec<(&str, &str)> = vec![];
    let mut by: HashMap<(&str, &str), Vec<&str>> = HashMap::new();
    for f in all {
        let k = (f.at.as_str(), f.rule);
        by.entry(k).or_insert_with(|| {
            order.push(k);
            vec![]
        });
        if !by[&k].contains(&f.what.as_str()) {
            by.get_mut(&k).unwrap().push(&f.what);
        }
    }
    order.iter().map(|k| format!("{}, {}: {}", k.0, k.1, by[k].iter().take(most).copied().collect::<Vec<_>>().join("; "))).collect()
}

/// The name of a check, what it does, and everything that it finds, also what is right for a reason (`--raw`).
type Check = (&'static str, fn(&Deck) -> Said, Option<fn(&Deck) -> Vec<Found>>);
pub const QUICK: &[Check] = &[("text", texts::check, Some(texts::find)), ("names", names::check, None), ("recipe", recipe::check, Some(recipe::find)), ("drawing", drawing::check, Some(drawing::find)), ("motion", motion::check, Some(motion::find)),
    ("updates", updates::check, None), ("review", review::check, None),
    ("compare", crate::compare::check, None),
    ("repo", repo::check, None),
    ("offline", offline::check, None),
];

/// The ones that need Chrome. `speak check pictures` runs them all.
pub const PICTURES: &[Check] = &[
    ("contrast", pictures::contrast::check, Some(pictures::contrast::raw)),
    ("hidden", pictures::hidden::check, Some(pictures::hidden::find)),
    ("fit", pictures::fit::check, Some(pictures::fit::find)),
    ("timing", pictures::timing::check, Some(pictures::timing::find)),
    ("page", page::check, None),
];

/// What one check says about a deck.
pub fn one(name: &str, d: &Deck) -> Option<Said> {
    QUICK.iter().chain(PICTURES).find(|c| c.0 == name).map(|c| (c.1)(d))
}

/// Runs the checks that are asked for. False when one of them found something.
pub fn run(root: &Path, which: &[String], only: HashSet<String>, raw: bool) -> bool {
    use rayon::prelude::*;
    let mut some: Vec<&Check> = vec![];
    for w in which {
        match w.as_str() {
            "pictures" => some.extend(PICTURES),
            w => some.push(QUICK.iter().chain(PICTURES).find(|q| q.0 == w).unwrap_or_else(|| {
                panic!("there is no check {w}. There are: {}, and pictures for the last {}", QUICK.iter().chain(PICTURES).map(|q| q.0).collect::<Vec<_>>().join(", "), PICTURES.len())
            })),
        }
    }
    if which.is_empty() {
        some.extend(QUICK);
    }
    let deck = Deck::new(root, only);
    if raw {
        for f in some.iter().filter_map(|q| q.2).flat_map(|f| f(&deck)) {
            println!("{}\t{}\t{}", f.at, f.rule, f.what.replace('\n', " "));
        }
        return true;
    }
    let one = |(name, f, _): &&Check| {
        let t = std::time::Instant::now();
        let s = f(&deck);
        (*name, s, t.elapsed().as_millis())
    };
    // a check that uses Chrome keeps every processor core busy by itself
    let (slow, quick): (Vec<&Check>, Vec<&Check>) = some.iter().partition(|c| PICTURES.iter().any(|p| p.0 == c.0));
    let mut said: Vec<(&str, Said, u128)> = quick.par_iter().map(one).collect();
    said.extend(slow.iter().map(one));
    for (name, s, ms) in &said {
        for w in &s.wrong {
            println!("{w}");
        }
        println!("{} {name}: {} ({ms} ms)", if s.wrong.is_empty() { "ok  " } else { "FAIL" }, s.sum);
    }
    said.iter().all(|s| s.1.wrong.is_empty())
}
