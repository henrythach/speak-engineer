//! "What's new": what changed in every version. For a released one that was worked out once and is kept in history/ (lib/freeze.py);
//! the version in VERSION is compared with the last released one here, as lib/changelog.py does.
use crate::art;
use crate::val::{Val, parse_json, parse_yaml};
use crate::words::{Topic, read, version};
use flate2::read::GzDecoder;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

pub type Groups = Vec<(String, Vec<String>)>;

/// A word as a version had it: what the page shows of it.
pub struct Was {
    pub term: String,
    pub def: String,
    pub topic: String,
}

#[derive(Default)]
pub struct Facts {
    pub new_topics: Groups,
    pub added: Groups,
    pub redrawn: Groups,
    pub text: Vec<[String; 4]>,
    pub renamed: Vec<[String; 3]>,
    pub moved: Vec<[String; 3]>,
    pub retired: Vec<[String; 2]>,
    pub words: HashMap<String, Was>,
    pub now: HashMap<String, String>,
    pub before: HashMap<String, String>,
    pub date: String,
}

pub struct Entry {
    pub said: Val, // the entry in changelog.yaml
    pub version: Option<String>,
    pub facts: Facts,
}
impl Entry {
    /// The ids of all new words, those of new topics first.
    pub fn new_words(&self) -> Vec<&String> {
        ids(&self.facts.new_topics).chain(ids(&self.facts.added)).collect()
    }
}

pub fn ids(g: &Groups) -> impl Iterator<Item = &String> {
    g.iter().flat_map(|t| &t.1)
}

fn unpack(root: &Path, name: &str) -> Option<Val> {
    let file = std::fs::File::open(root.join("history").join(name)).ok()?;
    let mut s = String::new();
    GzDecoder::new(file).read_to_string(&mut s).unwrap_or_else(|e| panic!("history/{name}: {e}"));
    Some(parse_json(&s))
}

fn kept(v: Val) -> Facts {
    let mut f = Facts::default();
    fn texts<const N: usize>(v: Val) -> Vec<[String; N]> {
        let one = |l: &Val| std::array::from_fn(|i| l.list()[i].s().into());
        v.list().iter().map(one).collect()
    }
    fn groups(v: Val) -> Groups {
        v.list().iter().map(|g| (g.list()[0].s().into(), g.list()[1].list().iter().map(|i| i.s().into()).collect())).collect()
    }
    fn svgs(v: Val) -> HashMap<String, String> {
        let Val::Map(m) = v else { panic!("pictures by id") };
        m.into_iter().map(|(k, v)| if let Val::Str(s) = v { (k, s) } else { panic!("no picture for {k}") }).collect()
    }
    let Val::Map(all) = v else { panic!("history/ holds something else") };
    for (k, v) in all {
        match k.as_str() {
            "date" => f.date = v.s().into(),
            "new_topics" => f.new_topics = groups(v),
            "added" => f.added = groups(v),
            "redrawn" => f.redrawn = groups(v),
            "text" => f.text = texts(v),
            "renamed" => f.renamed = texts(v),
            "moved" => f.moved = texts(v),
            "retired" => f.retired = texts(v),
            "words" => f.words = v.map().iter().map(|(i, w)| (i.clone(), Was { term: w.at("term").s().into(), def: w.at("def").s().into(), topic: w.at("topic").s().into() })).collect(),
            "now" => f.now = svgs(v),
            "before" => f.before = svgs(v),
            k => panic!("history/: what is {k}?"),
        }
    }
    f
}

/// changelog.yaml, checked: newest first, and nothing misspelled or left out.
fn entries(root: &Path) -> Vec<Entry> {
    let Val::List(all) = parse_yaml(&read(root, "changelog.yaml"), "changelog.yaml") else { panic!("changelog.yaml is a list") };
    let mut out = vec![];
    for e in all {
        let is = if e.has("version") { "version" } else { "site" };
        let name = format!("changelog.yaml, {}", e.at(is));
        let (known, need): (&[&str], &[&str]) = if is == "version" {
            (&["version", "title", "summary", "show", "todo", "corrections", "thanks", "timing"], &["title", "summary"])
        } else {
            (&["site", "title", "changes"], &["site", "title", "changes"])
        };
        for (k, _) in e.map() {
            assert!(known.contains(&k.as_str()), "{name}: unknown {k}");
        }
        for k in need {
            assert!(e.has(k), "{name}: write {k}");
        }
        assert!(matches!(e.at(is), Val::Str(s) if is == "version" || s.len() == 10), r#"{name}: write version: "1.7" with quotes, and site: 2026-12-24 without"#);
        out.push(Entry { version: e.get("version").map(|v| v.s().into()), said: e, facts: Facts::default() });
    }
    let now = version(root);
    let listed: Vec<&str> = out.iter().filter_map(|e| e.version.as_deref()).collect();
    assert!(listed[0] == now, "changelog.yaml starts with version {}, but VERSION says {now}. Every version needs an entry: a title and a sentence or two.", listed[0]);
    let parts = |v: &str| -> Vec<u32> { v.split('.').map(|n| n.parse().unwrap()).collect() };
    assert!(listed.windows(2).all(|w| parts(w[0]) > parts(w[1])), "changelog.yaml: versions must be newest first, each once");
    out
}

/// "2026-12-24" is December 24, 2026.
pub fn day(date: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let p: Vec<usize> = date.split('-').map(|n| n.parse().unwrap()).collect();
    format!("{} {}, {}", MONTHS[p[1] - 1], p[2], p[0])
}
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 / 86400;
    let z = days + 719_468; // civil_from_days, by Howard Hinnant
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}", yoe + era * 400 + (m <= 2) as i64, doy - (153 * mp + 2) / 5 + 1)
}

/// The JSON of a value without the comma before the last "and" or "or" of a list.
fn no_serial_comma(v: &Val) -> String {
    v.json().replace(", and ", " and ").replace(", or ", " or ")
}
fn differ(a: &Val, b: &Val) -> bool {
    !a.same(b) && no_serial_comma(a) != no_serial_comma(b)
}

/// A recipe without its movement.
fn still(v: &Val) -> Val {
    const MOTION: [&str; 14] = ["anim", "L", "pace", "rest", "dur", "frames", "quick", "real_speed", "seamless", "dots", "dot", "order", "step", "steps"];
    match v {
        Val::Map(m) => Val::Map(m.iter().filter(|(k, _)| !MOTION.contains(&k.as_str())).map(|(k, v)| (k.clone(), still(v))).collect()),
        Val::List(l) => Val::List(l.iter().map(still).collect()),
        v => v.clone(),
    }
}

/// Whether two recipes give the very same picture. An old one may ask for something that is no longer drawn: then they do not.
fn same_picture(a: &Val, b: &Val) -> bool {
    std::panic::catch_unwind(|| art::render("x", a, "", None) == art::render("x", b, "", None)).unwrap_or(false)
}

struct Word<'a> {
    id: &'a str,
    topic: &'a str,
    v: &'a Val,
}

/// What changed between the last released version and the files as they are now.
fn compare(root: &Path, name: &str, before: &str, topics: &[Topic], timing: Option<bool>) -> Facts {
    let old = unpack(root, "latest.json.gz").expect("history/latest.json.gz is missing. Run: python lib/freeze.py");
    assert!(old.at("version").s() == before, "history/latest.json.gz is version {}, and {name} comes after {before}. Run: git fetch --tags && python lib/freeze.py", old.at("version"));
    let a: Vec<(Word, &str)> = old.at("words").map().iter().map(|(id, w)| (Word { id, topic: w.at("topic").s(), v: w.at("word") }, w.at("svg").s())).collect();
    let was: HashMap<&str, &(Word, &str)> = a.iter().map(|w| (w.0.id, w)).collect();
    let b: Vec<Word> = topics.iter().flat_map(|t| t.words.iter().map(|v| Word { id: v.at("id").s(), topic: &t.name, v })).collect();
    let now: HashMap<&str, &Word> = b.iter().map(|w| (w.id, w)).collect();
    let group = |some: Vec<&Word>| -> Groups {
        let mut some = some;
        some.sort_by_cached_key(|w| w.v.at("term").s().to_lowercase());
        let mut out: Groups = vec![];
        for w in some {
            match out.iter_mut().find(|t| t.0 == w.topic) {
                Some(t) => t.1.push(w.id.into()),
                None => out.push((w.topic.into(), vec![w.id.into()])),
            }
        }
        out.sort_by_cached_key(|t| t.0.to_lowercase());
        out
    };
    let known: HashSet<&str> = a.iter().map(|w| w.0.topic).collect();
    let (added, new_topics): (Groups, Groups) = group(b.iter().filter(|w| !was.contains_key(w.id)).collect()).into_iter().partition(|t| known.contains(t.0.as_str()));
    let both: Vec<(&Word, &Word)> = b.iter().filter_map(|w| was.get(w.id).map(|o| (&o.0, w))).collect();
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let redrawn: Vec<&Word> = both
        .par_iter()
        .filter(|(o, w)| {
            let (x, y) = (o.v.at("art"), w.v.at("art"));
            !x.same(y) && (if timing == Some(true) { differ(&still(x), &still(y)) } else { differ(x, y) }) && !same_picture(x, y)
        })
        .map(|p| p.1)
        .collect();
    std::panic::set_hook(quiet);
    if timing.is_none() {
        let slower: Vec<&str> = redrawn.iter().filter(|w| !differ(&still(was[w.id].0.v.at("art")), &still(w.v.at("art")))).map(|w| w.id).collect();
        assert!(
            slower.len() < 20,
            "changelog.yaml, {name}: {} pictures only move differently, such as {}. Add timing: true, or readers look for a difference that is not there",
            slower.len(),
            slower[0]
        );
    }
    let s = |v: &Val| v.to_string();
    let mut f = Facts { new_topics, added, redrawn: group(redrawn), date: today(), ..Facts::default() };
    for (o, w) in &both {
        for (k, part) in [("def", "Meaning"), ("scenario", "Example"), ("long", "The long way"), ("prompt", "Say it like")] {
            if differ(o.v.at(k), w.v.at(k)) {
                f.text.push([w.id.into(), part.into(), s(o.v.at(k)), s(w.v.at(k))]);
            }
        }
        if differ(o.v.at("term"), w.v.at("term")) {
            f.renamed.push([w.id.into(), s(o.v.at("term")), s(w.v.at("term"))]);
        }
        if o.topic != w.topic {
            f.moved.push([w.id.into(), o.topic.into(), w.topic.into()]);
        }
    }
    f.retired = a.iter().filter(|o| !now.contains_key(o.0.id)).map(|o| [o.0.id.into(), s(o.0.v.at("term"))]).collect();
    let pictures: Vec<String> = ids(&f.new_topics).chain(ids(&f.added)).chain(ids(&f.redrawn)).cloned().collect();
    f.now = pictures
        .par_iter()
        .map(|i| {
            let w = now[i.as_str()].v;
            (i.clone(), art::render(&format!("{i}@{name}"), w.at("art"), w.text("alt", w.at("term").s()), None))
        })
        .collect();
    f.before = pictures.iter().filter_map(|i| was.get(i.as_str()).map(|o| (i.clone(), o.1.to_string()))).collect();
    f.words = b.iter().map(|w| (w.id.to_string(), Was { term: s(w.v.at("term")), def: s(w.v.at("def")), topic: w.topic.into() })).collect();
    f
}

/// changelog.yaml with the facts filled in, newest first.
pub fn load(root: &Path, topics: &[Topic]) -> Vec<Entry> {
    let mut out = entries(root);
    let listed: Vec<String> = out.iter().filter_map(|e| e.version.clone()).collect();
    out.par_iter_mut().for_each(|e| {
        let Some(name) = &e.version else { return };
        let k = listed.iter().position(|v| v == name).unwrap();
        e.facts = match unpack(root, &format!("v{name}.json.gz")) {
            Some(v) => kept(v),
            None => {
                assert!(k == 0, "history/v{name}.json.gz is missing. Run: git fetch --tags && python lib/freeze.py");
                compare(root, name, &listed[1], topics, e.said.get("timing").map(Val::truthy))
            }
        };
        for (i, _) in e.said.at("show").map() {
            assert!(ids(&e.facts.redrawn).any(|r| r == i), "changelog.yaml, {name}: show names {i}, whose picture did not change in this version");
        }
        for (i, _) in e.said.at("corrections").map() {
            assert!(e.facts.words.contains_key(i), "changelog.yaml, {name}: corrections names {i}, which is not in the deck");
        }
    });
    out
}
