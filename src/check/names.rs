//! Checks that every made-up person has a name from the bank, names.yaml: common in the US, and nothing else than a name.
//!
//! A name is recognized by src/check/us_first_names.txt, the 53,000 first names of the 2020 Census. So a name that is not in the bank fails, and never slips through
//! because nobody thought of it. Real people in stories and sources keep their own names. `speak names` shows the bank.
use super::texts::{labels, pages, prose};
use super::*;
use crate::rx;
use rayon::prelude::*;

const TOP_FIRST: i64 = 300;
const TOP_SHORT: i64 = 100;
const TOP_LAST: i64 = 100;
const NONE: i64 = 1_000_000;
const NAME: &str = r"(?<![\w-])[^\W\d_a-z][^\W\d_A-Z]+(?!\w)|(?<=[A-Za-z]-)[A-Z][a-z]+(?!\w)";
const STARTS: &[char] = &['.', '!', '?', ':', ';', '=', '/', '|', '→', '…', '“', '”', '‘', '(', '"', '\'', '\n']; // after one of these, a word has a capital anyway

/// A name without the marks on its letters, as far as the letters that the Census writes go.
fn bare(name: &str) -> String {
    const MARKS: &[(&str, char)] = &[("àáâãäå", 'a'), ("ç", 'c'), ("èéêëễ", 'e'), ("ìíîï", 'i'), ("ñ", 'n'), ("òóôõö", 'o'), ("ùúûü", 'u'), ("ýÿ", 'y'), ("ăắ", 'a'), ("š", 's'), ("ž", 'z'), ("č", 'c')];
    let one = |c: char| {
        let low = c.to_lowercase().next().unwrap();
        let b = MARKS.iter().find(|m| m.0.contains(low)).map(|m| m.1).or(c.is_ascii().then_some(low))?;
        Some(if c.is_uppercase() { b.to_ascii_uppercase() } else { b })
    };
    name.chars().filter_map(one).collect()
}
fn title(w: &str) -> String {
    let mut c = w.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase())
}

struct Bank {
    rank: HashMap<String, i64>,
    ok: HashSet<String>,
    /// Allowed on one card only.
    on: HashMap<String, Vec<String>>,
    last: HashSet<String>,
    usual: HashMap<String, usize>,
}
impl Bank {
    fn rank(&self, n: &str) -> i64 {
        self.rank.get(n).copied().unwrap_or(NONE)
    }
    fn fine(&self, n: &str, at: &str) -> bool {
        self.ok.contains(n) || self.on.get(at).is_some_and(|l| l.iter().any(|x| x == n))
    }

    /// The names in a text that are not in the bank.
    fn odd(&self, text: &str, at: &str, picture: bool) -> Vec<String> {
        let (text, mut out) = (plain(text), vec![]);
        let names: Vec<_> = rx!(NAME).find_iter(&text).map(|m| m.unwrap()).collect();
        for m in &names {
            let (name, before) = (m.as_str(), text[..m.start()].trim_end_matches(' '));
            if !self.rank.contains_key(&bare(name)) || self.fine(name, at) {
                continue;
            }
            if self.usual.contains_key(&name.to_lowercase()) && (picture || before.is_empty() || before.ends_with(STARTS)) {
                continue; // the first word of a sentence, or a label: "Save", "Mark as read"
            }
            out.push(name.to_string());
        }
        // a user name in a picture, such as "chi" in a table. Only a rare word: the deck writes “rose” and “chase” in sentences too
        let word = text.trim_matches([' ', '"', '\'', '“', '”']);
        if picture && word.len() > 1 && word.bytes().all(|c| c.is_ascii_lowercase()) {
            let t = title(word);
            if self.rank(&t) <= 8000 && !self.ok.contains(&t) && !self.fine(word, at) && self.usual.get(word).copied().unwrap_or(0) <= 3 {
                out.push(word.into());
            }
        }
        // a last name needs a first name or an initial in front of it: “Ana Lee”, “A. Lee”, never “Lee says”
        for m in &names {
            if self.last.contains(m.as_str()) && !self.on.get(at).is_some_and(|l| l.iter().any(|x| x == m.as_str())) && !has(rx!(r"(?:[A-Z][a-z]+|\b[A-Z]\.) $"), &text[..m.start()]) {
                out.push(format!("{}, without a first name,", m.as_str()));
            }
        }
        if text.contains('@') {
            for m in rx!(r"\b([a-z]+)(?:\.[a-z]+)?@[a-z]").captures_iter(&text) {
                let m = m.unwrap();
                if self.rank.contains_key(&title(&m[1])) && !self.ok.contains(&title(&m[1])) && !self.usual.contains_key(&m[1]) {
                    out.push(m[0].into());
                }
            }
        }
        out
    }
}

/// What is in the bank and does not pass its own tests.
fn bank_faults(every: &Val, rank: &HashMap<String, i64>) -> Vec<String> {
    let (mut out, at) = (vec![], |n: &str| rank.get(n).copied().unwrap_or(NONE));
    for group in ["short", "medium", "long"] {
        for (n, r) in every.at(group).map() {
            let r = r.n().int();
            if (at(n) - r).abs() > 2 || r > TOP_FIRST {
                out.push(format!("{n} is number {} in the Census, not {r}, or is not in the first {TOP_FIRST}", at(n)));
            }
        }
    }
    out.extend(every.at("short_for").map().iter().filter(|(_, full)| at(full.s()) > TOP_SHORT).map(|(n, full)| format!("{n} is short for {full}, which is not in the first {TOP_SHORT}")));
    out.extend(every.at("last").map().iter().filter(|(_, r)| r.n().int() > TOP_LAST).map(|(n, r)| format!("{n} is number {r} of the last names, not in the first {TOP_LAST}")));
    let first = |n: &str| ["short", "medium", "long", "short_for"].iter().any(|g| every.at(g).has(n));
    out.extend(every.strs("lineup").into_iter().filter(|n| !first(n)).map(|n| format!("{n} is in the lineup, and not in the bank")));
    out
}

pub fn show(root: &Path) {
    let bank = parse_yaml(&read(root, "names.yaml"), "names.yaml");
    for (group, names) in bank.at("everyday").map() {
        let some: Vec<String> = if let Val::Map(m) = names { m.iter().map(|(k, _)| k.clone()).collect() } else { names.list().iter().map(Val::to_string).collect() };
        println!("{group}: {}", some.join(", "));
    }
    println!("special, only on a card where the name is the lesson:");
    bank.at("special").list().iter().for_each(|s| println!("  {}: {}", s.at("name"), s.at("shows")));
}

pub fn check(d: &Deck) -> Said {
    let bank = d.yaml("names.yaml");
    let every = bank.at("everyday");
    let known = d.read("src/check/us_first_names.txt").expect("src/check/us_first_names.txt is not there");
    let mut rank = HashMap::new();
    for (i, n) in known.lines().filter(|l| !l.starts_with('#')).flat_map(str::split_whitespace).enumerate() {
        rank.entry(n.to_string()).or_insert(i as i64 + 1);
    }
    let (cards, pages) = (d.cards(), pages(d));
    let mut texts: Vec<(&str, bool, String)> = vec![];
    for c in &cards {
        texts.extend(prose(c.w).into_iter().filter(|(k, _)| *k != "story").map(|(_, t)| (c.id, false, t.to_string())));
        texts.push((c.id, false, c.term.into()));
        texts.extend(labels(c.w.at("art")).into_iter().map(|t| (c.id, true, t)));
    }
    let mut usual: HashMap<String, usize> = HashMap::new();
    for (_, _, t) in texts.iter().filter(|t| !t.1) {
        all(rx!(r"(?<![\w’'@.])[a-z]+(?![@\w])"), &plain(t)).into_iter().for_each(|x| *usual.entry(x.into()).or_default() += 1);
    }
    let keys = |g: &str| every.at(g).map().iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
    let first: HashSet<String> = ["short", "medium", "long", "short_for"].iter().flat_map(|g| keys(g)).collect();
    let not_made_up: Vec<String> = bank.at("not_made_up").map().iter().flat_map(|(_, l)| l.list().iter().map(Val::to_string)).collect();
    let mut ok = first.clone();
    ok.extend(keys("last"));
    ok.extend(not_made_up.iter().cloned());
    let mut b = Bank { rank, ok, on: HashMap::new(), last: keys("last").into_iter().filter(|n| !first.contains(n)).collect(), usual };
    let mut faults: Vec<(String, String)> = bank_faults(every, &b.rank).into_iter().map(|f| ("names.yaml".into(), f)).collect();
    let ids: HashSet<&str> = cards.iter().map(|c| c.id).collect();
    let whole = d.only.is_empty();
    for s in bank.at("special").list() {
        for card in s.strs("cards") {
            b.on.entry(card.into()).or_default().extend(all(rx!(r"[^\W\d_]+"), s.at("name").s()).into_iter().map(String::from));
            if whole && !ids.contains(card) {
                faults.push(("names.yaml".into(), format!("{} is for {card}, which is not a card", s.at("name"))));
            }
        }
    }
    for (name, on) in bank.at("not_made_up_on").map() {
        let r = re(&format!(r"(?<!\w){name}(?!\w)"));
        for card in on.list().iter().map(Val::s) {
            b.on.entry(card.into()).or_default().push(name.clone());
            if whole && !texts.iter().any(|(at, _, t)| *at == card && has(&r, &plain(t))) {
                faults.push(("names.yaml".into(), format!("{name} is allowed on {card}, which does not use it")));
            }
        }
    }
    if whole {
        let seen: HashSet<String> = texts.iter().map(|t| &t.2).chain(pages.iter().map(|p| &p.1)).flat_map(|t| all(rx!(NAME), &plain(t)).into_iter().map(String::from).collect::<Vec<_>>()).collect();
        faults.extend(not_made_up.iter().filter(|n| !seen.contains(*n) && n.starts_with(char::is_uppercase)).map(|n| ("names.yaml".into(), format!("{n} stands under not_made_up, and is used nowhere"))));
        texts.extend(pages.iter().flat_map(|(f, t)| t.split('\n').map(move |l| (f.as_str(), true, l.to_string()))));
    }
    faults.extend(
        texts
            .par_iter()
            .flat_map_iter(|(at, picture, t)| {
                b.odd(t, at, *picture).into_iter().map(|n| (at.to_string(), format!("{n} is not in the name bank. A made-up person: take one from names.yaml (speak names shows them). Something else: put it under not_made_up there"))).collect::<Vec<_>>()
            })
            .collect::<Vec<_>>(),
    );
    let mut by: HashMap<&str, HashSet<String>> = HashMap::new();
    for (at, _, t) in texts.iter().filter(|t| ids.contains(t.0)) {
        by.entry(at).or_default().extend(all(rx!(r"[^\W\d_]+"), &plain(t)).into_iter().map(title));
    }
    for c in &cards {
        for alike in every.at("alike").list() {
            let both: Vec<&str> = alike.list().iter().map(Val::s).filter(|n| by[c.id].contains(*n) && !b.on.get(c.id).is_some_and(|l| l.iter().any(|x| x == n))).collect();
            if both.len() > 1 {
                faults.push((c.id.into(), format!("{} are easy to mix up on one card", both.join(" and "))));
            }
        }
    }
    let wrong: Vec<String> = once(faults).into_iter().map(|(a, b)| format!("{a}: {b}")).collect();
    Said { sum: format!("{} cards and the pages, {} names that are not from the bank", cards.len(), wrong.len()), wrong }
}
