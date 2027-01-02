//! "What's new": what changed in every version. For a released one that was worked out once and is kept in history/ (`speak freeze`);
//! the version in VERSION is compared with the last released one here, word by word. So nobody lists new words or redrawn pictures by hand.
//! A picture counts as redrawn when its recipe (`art:`) changed. A serial comma that came or went is no change, and in a version with `timing: true`,
//! another speed or movement is none either: before and after look the same side by side.
use crate::art;
use crate::val::{Val, parse_json, parse_yaml};
use crate::rx;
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

pub fn unpack(root: &Path, name: &str) -> Option<Val> {
    let file = std::fs::File::open(root.join("history").join(name)).ok()?;
    let mut s = String::new();
    GzDecoder::new(file).read_to_string(&mut s).unwrap_or_else(|e| panic!("history/{name}: {e}"));
    Some(parse_json(&s))
}

pub fn kept(v: Val) -> Facts {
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
        // unlike the texts of the cards, these are plain text: an escaped sign would show as it is written
        if let Some(code) = rx!(r"&(?:[a-z]+|#\d+);").find(&e.json()).unwrap() {
            panic!("{name}: shows “{}” to the reader. Write the sign itself", code.as_str());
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

/// A recipe without what only the question side shows, and without what it hides there.
fn answer_side(v: &Val) -> Val {
    match v {
        Val::Map(m) => Val::Map(m.iter().filter(|(k, v)| k != "hide" && !(k == "side" && v.s() == "answer")).map(|(k, v)| (k.clone(), answer_side(v))).collect()),
        Val::List(l) => Val::List(l.iter().filter(|e| !(matches!(e, Val::Map(_)) && e.is("side", "question"))).map(answer_side).collect()),
        v => v.clone(),
    }
}

/// Whether two recipes give the very same picture on the answer side. An old one may ask for something that is no longer drawn: then they do not.
pub fn same_picture(a: &Val, b: &Val) -> bool {
    std::panic::catch_unwind(|| art::render("x", &answer_side(a), "", None) == art::render("x", &answer_side(b), "", None)).unwrap_or(false)
}

/// Whether the question sides of two versions of a word show the same: the picture, its description, and the scenario.
pub fn same_question(a: &Val, b: &Val) -> bool {
    std::panic::catch_unwind(|| question_side("x", a) == question_side("x", b)).unwrap_or(false)
}
/// The picture of a word with both sides in it, and the scenario with its blanks.
pub fn question_side(key: &str, w: &Val) -> (String, String) {
    let (term, recipe) = (w.at("term").s(), w.at("art"));
    (art::render(key, recipe, w.text("alt", ""), Some(term)), art::scenario_on_question(term, recipe, w.text("scenario", "")))
}

struct Word<'a> {
    id: &'a str,
    topic: &'a str,
    v: &'a Val,
}

/// What changed between the last released version and the files as they are now.
pub fn compare(root: &Path, name: &str, before: &str, topics: &[Topic], timing: Option<bool>) -> Facts {
    let old = unpack(root, "latest.json.gz").expect("history/latest.json.gz is missing. Run: speak freeze");
    assert!(old.at("version").s() == before, "history/latest.json.gz is version {}, and {name} comes after {before}. Run: git fetch --tags && speak freeze", old.at("version"));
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
            !x.same(y) && (if timing == Some(true) { differ(&still(&answer_side(x)), &still(&answer_side(y))) } else { differ(x, y) }) && !same_picture(x, y)
        })
        .map(|p| p.1)
        .collect();
    std::panic::set_hook(quiet);
    if timing.is_none() {
        let slower: Vec<&str> = redrawn.iter().filter(|w| !differ(&still(&answer_side(was[w.id].0.v.at("art"))), &still(&answer_side(w.v.at("art"))))).map(|w| w.id).collect();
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
                assert!(k == 0, "history/v{name}.json.gz is missing. Run: git fetch --tags && speak freeze");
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

/// A line per version and website change.
pub fn show(root: &Path) {
    for e in load(root, &crate::words::topics(root)) {
        let title = e.said.at("title");
        let Some(v) = &e.version else {
            println!("{}  website:  {title}", day(e.said.at("site").s()));
            continue;
        };
        let f = &e.facts;
        let n = |g: &Groups| ids(g).count();
        let all = [
            (n(&f.new_topics), "in new topics"),
            (n(&f.added), "new"),
            (n(&f.redrawn), "redrawn"),
            (f.text.len(), "texts changed"),
            (f.renamed.len(), "renamed"),
            (f.moved.len(), "moved"),
            (f.retired.len(), "retired"),
        ];
        println!("{}  v{v}:  {title}{}", day(&f.date), all.iter().filter(|a| a.0 > 0).map(|a| format!("  {} {}", a.0, a.1)).collect::<String>());
    }
}

fn pack(v: &Val) -> Vec<u8> {
    let mut z = flate2::GzBuilder::new().mtime(0).write(vec![], flate2::Compression::best()); // no time inside: the same facts give the same file
    std::io::Write::write_all(&mut z, v.json().as_bytes()).unwrap();
    z.finish().unwrap()
}

/// Writes what changed in the newest released version to history/, and every word of it to latest.json.gz, because the next version is compared with that.
/// A released version never changes, so no build has to work it out again. Run it after a release, and commit the new files.
pub fn freeze(root: &Path) -> String {
    let name = version(root);
    let tag = format!("v{name}");
    let git = |args: &[&str]| crate::check::git(root, args);
    assert!(git(&["tag"]).lines().any(|t| t == tag), "version {name} is not released yet, or its tag is not here: git fetch --tags");
    let was = std::env::temp_dir().join(format!("speak-freeze-{}", std::process::id()));
    std::fs::create_dir_all(&was).unwrap();
    for f in git(&["ls-tree", "-r", "--name-only", &tag, "--", "words", "templates", "media"]).lines() {
        let data = std::process::Command::new("git").arg("-C").arg(root).args(["show", &format!("{tag}:{f}")]).output().unwrap().stdout;
        crate::words::save(was.join(f), &data);
    }
    let topics = crate::words::topics(&was);
    let date = git(&["log", "-1", "--format=%cI", &tag])[..10].to_string();
    let t = |s: &str| Val::Str(s.into());
    let map = |m: Vec<(&str, Val)>| Val::Map(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    let file = format!("v{name}.json.gz");
    if !root.join("history").join(&file).exists() {
        let all = entries(root);
        let listed: Vec<&Entry> = all.iter().filter(|e| e.version.is_some()).collect();
        let f = compare(root, &name, listed[1].version.as_deref().unwrap(), &topics, listed[0].said.get("timing").map(Val::truthy));
        let groups = |g: &Groups| Val::List(g.iter().map(|(n, i)| Val::List(vec![t(n), Val::List(i.iter().map(|i| t(i)).collect())])).collect());
        fn rows<const N: usize>(all: &[[String; N]]) -> Val {
            Val::List(all.iter().map(|r| Val::List(r.iter().map(|s| Val::Str(s.clone())).collect())).collect())
        }
        let mut named: HashSet<&str> = ids(&f.new_topics).chain(ids(&f.added)).chain(ids(&f.redrawn)).map(String::as_str).collect();
        named.extend(listed[0].said.at("corrections").map().iter().map(|c| c.0.as_str()));
        named.extend(f.text.iter().map(|r| r[0].as_str()).chain(f.renamed.iter().map(|r| r[0].as_str())).chain(f.moved.iter().map(|r| r[0].as_str())));
        named.extend(f.retired.iter().filter_map(|r| crate::words::RETIRED.iter().find(|x| x.0 == r[0])?.1));
        let order: Vec<&str> = topics.iter().flat_map(|t| &t.words).map(|w| w.at("id").s()).filter(|i| named.contains(i)).collect();
        let words = order.iter().map(|i| (*i, &f.words[*i])).map(|(i, w)| (i, map(vec![("term", t(&w.term)), ("def", t(&w.def)), ("topic", t(&w.topic))]))).collect();
        let svgs = |all: &HashMap<String, String>| map(order.iter().filter_map(|i| Some((*i, t(all.get(*i)?)))).collect());
        let kept = map(vec![
            ("date", t(&date)),
            ("new_topics", groups(&f.new_topics)),
            ("added", groups(&f.added)),
            ("redrawn", groups(&f.redrawn)),
            ("text", rows(&f.text)),
            ("renamed", rows(&f.renamed)),
            ("moved", rows(&f.moved)),
            ("retired", rows(&f.retired)),
            ("words", map(words)),
            ("now", svgs(&f.now)),
            ("before", svgs(&f.before)),
        ]);
        crate::words::save(root.join("history").join(&file), &pack(&kept));
    }
    let words = topics.iter().flat_map(|topic| topic.words.iter().map(move |w| (topic, w)));
    let words = words.map(|(topic, w)| {
        let (id, term) = (w.at("id").s(), w.at("term").s());
        (id, map(vec![("topic", t(&topic.name)), ("svg", Val::Str(art::render(&format!("{id}@{name}"), w.at("art"), w.text("alt", term), None))), ("word", w.clone())]))
    });
    let print = crate::deck::print_of(&was, &crate::deck::notes(&was, &topics));
    let latest = map(vec![("version", t(&name)), ("deck", t(&print)), ("words", map(words.collect()))]);
    crate::words::save(root.join("history/latest.json.gz"), &pack(&latest));
    std::fs::remove_dir_all(&was).unwrap();
    format!("history/{file} and history/latest.json.gz: commit both.")
}
