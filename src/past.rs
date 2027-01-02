//! Replays the mistakes of the past: would the checks of today have caught them?
//!
//!     speak past                        # every mistake in past_mistakes.yaml
//!     speak past --only drift-apart     # some of them
//!     speak past --quick                # without the ones that open the website in Chrome
//!     speak past --shard 2/3            # a third of them, for one of three computers
//!     speak past --show                 # also what the checks said
//!
//! Each mistake in past_mistakes.yaml is one kind of thing that went wrong. Most have an example in past/: the card as it was, with the picture as it was
//! drawn then, so nothing of an old version has to be fetched or built. The others put the mistake back into a copy of today's files (`put_back`), or
//! into the finished website (`built`). Then the check runs, and has to say what `says` says.
//! A mistake that no script can see says why (`judgment`). It counts as missed, also when `speak reviews` makes sure that somebody looks for it (`review`).
//! So this proves two things: that a check really fails on the mistake it was made for, and that nobody weakens it later.
//! Fails when a mistake that should be caught is not, or when less than LEAST of all mistakes are caught.
use crate::browser::Browser;
use crate::check::{self, Deck, has, re};
use crate::{obj, screens};
use crate::site::{self, Options};
use crate::val::{Val, parse_yaml};
use crate::words::{Topic, read, save, topics, version};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const LEAST: f64 = 0.8;

pub struct Asked {
    pub only: Vec<String>,
    pub quick: bool,
    pub show: bool,
    pub shard: Option<(usize, usize)>,
}

fn list(v: &Val) -> Vec<&Val> {
    match v {
        Val::List(l) => l.iter().collect(),
        Val::Map(_) => vec![v],
        _ => vec![],
    }
}

/// What a check or a build stops with, when it stops.
fn stopped<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| match e.downcast::<String>() {
        Ok(why) => *why,
        Err(e) => match e.downcast::<crate::browser::Stop>() {
            Ok(why) => why.0,
            Err(e) => e.downcast::<&str>().map_or("it stopped".into(), |why| why.to_string()),
        },
    })
}

/// The cards of an example, and how their pictures were drawn.
fn example(root: &Path, id: &str) -> Option<Deck> {
    let name = format!("past/{id}.yaml");
    let text = std::fs::read_to_string(root.join(&name)).ok()?;
    let all = parse_yaml(&text, &name);
    let (mut some, mut drawn): (Vec<Topic>, HashMap<String, String>) = Default::default();
    for c in all.at("cards").list() {
        let (w, topic) = (c.at("word"), c.at("topic").s());
        for side in ["full", "plain"] {
            if let Some(svg) = c.get(side).or(c.get("full")) {
                drawn.insert(format!("{} {side}", w.at("id").s()), svg.s().into());
            }
        }
        match some.iter_mut().find(|t| t.name == topic) {
            Some(t) => t.words.push(w.clone()),
            None => some.push(Topic { file: format!("{topic}.yaml"), name: topic.into(), words: vec![w.clone()] }),
        }
    }
    let over = all.at("files").map().iter().map(|(f, t)| (f.clone(), Some(t.s().into()))).collect();
    let mut d = Deck::of(root, over, some, HashSet::new());
    (d.drawn, d.label) = (drawn, format!("past-{id}-"));
    Some(d)
}

/// Keeps some cards as they are now, with their pictures, as the example of a mistake. Do this before you repair them.
pub fn save_example(root: &Path, id: &str, some: &[String]) -> String {
    assert!(!some.is_empty(), "name the words that have the mistake");
    let d = Deck::new(root, some.iter().cloned().collect());
    let card = |c: &check::Card| obj! {"topic": c.topic, "word": c.w.clone(), "full": d.full(c), "plain": d.plain(c)};
    let all = obj! {"cards": Val::List(d.cards().iter().map(card).collect())};
    let name = format!("past/{id}.yaml");
    assert!(!root.join(&name).exists(), "{name} is already there");
    save(root.join(&name), (all.json() + "\n").as_bytes());
    format!("{name}: now add the mistake to past_mistakes.yaml, with `before`, `check`, and `says`")
}

/// A copy of the project with the mistake in it. Only what changes is copied, the rest is a link.
fn copy(root: &Path, m: &Val, to: &Path) -> PathBuf {
    let root = root.canonicalize().unwrap();
    let to = to.join("project");
    let link = |from: &Path, to: &Path| {
        std::fs::create_dir_all(to).unwrap();
        for f in std::fs::read_dir(from).unwrap().map(|f| f.unwrap()) {
            let at = to.join(f.file_name());
            if at.symlink_metadata().is_err() {
                std::os::unix::fs::symlink(f.path(), at).unwrap();
            }
        }
    };
    link(&root, &to);
    // a file of its own, in folders of its own
    let write = |file: &str, text: &str| {
        let (mut from, mut at) = (root.clone(), to.clone());
        for part in Path::new(file).parent().unwrap().components() {
            (from, at) = (from.join(part), at.join(part));
            if at.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
                std::fs::remove_file(&at).unwrap();
                link(&from, &at);
            }
        }
        drop(std::fs::remove_file(to.join(file)));
        save(to.join(file), text.as_bytes());
    };
    if let Some(v) = m.get("version") {
        // as it is right after a release, or in the version that comes next, whatever is being made now
        let out = crate::history::unpack(&root, "latest.json.gz").unwrap().at("version").s().to_string();
        let log = read(&root, "changelog.yaml");
        let from = log.find(&format!("- version: \"{out}\"")).expect("changelog.yaml has no entry for the released version");
        let next = v.is("is", "next") || v.s() == "next";
        write("VERSION", if next { "99.0\n" } else { &out });
        write("changelog.yaml", &format!("{}{}", if next { "- version: \"99.0\"\n  title: A title\n  summary: A summary.\n" } else { "" }, &log[from..]));
    }
    for c in list(m.at("put_back")) {
        let file = c.at("file").s();
        let text = read(&to, file);
        let text = match (c.get("find"), c.get("add")) {
            (Some(find), _) => text.replacen(find.s(), &c.at("replace").s().repeat(c.num("times", 1).int() as usize), if c.yes("all") { usize::MAX } else { 1 }),
            (_, Some(add)) => text + add.s(),
            _ => panic!("{file}: give find and replace, or add"),
        };
        write(file, &text);
    }
    to
}

/// The website with the mistake in it.
fn build(root: &Path, m: &Val, tmp: &Path) -> PathBuf {
    let out = tmp.join("site");
    site::build(root, &Options { version: version(root), apkg: String::new(), out: out.clone() });
    for c in list(m.at("built")) {
        let (find, replace) = (re(c.at("find").s()), c.at("replace").s());
        for f in std::fs::read_dir(&out).unwrap().map(|f| f.unwrap()) {
            let name = f.file_name().into_string().unwrap();
            if has(&find, &name) {
                std::fs::copy(f.path(), out.join(&*find.replace(&name, replace))).unwrap();
            }
        }
        let page = c.at("page").s();
        let text = read(&out, page);
        assert!(has(&find, &text), "{}: {page} no longer has “{}”. Put the mistake back in another way", m.at("id"), c.at("find"));
        save(out.join(page), find.replace_all(&text, replace).as_bytes());
    }
    out
}

/// What the check says about one mistake. Nothing when it found nothing.
fn said(root: &Path, m: &Val, browser: Option<&Browser>, tmp: &Path) -> Result<String, String> {
    let (id, check) = (m.at("id").s(), m.at("check").s());
    let (what, rest) = check.split_once(' ').unwrap_or((check, ""));
    let mut deck = example(root, id);
    let own = if deck.is_none() { copy(root, m, tmp) } else { root.into() };
    stopped(|| match what {
        "screens" => {
            let site = build(&own, m, tmp);
            screens::finds(browser.unwrap(), rest, &site, &own, |said| caught(m, said))
        }
        "app" => {
            let lines = Mutex::new(vec![]);
            screens::app::look(&own, &["chromium".into()], "", None, rest, tmp, &|l| lines.lock().unwrap().push(l));
            lines.into_inner().unwrap().into_iter().filter(|l| l.starts_with("FAIL")).map(|l| l + "\n").collect()
        }
        "deck" => {
            let some = deck.take().map_or_else(|| topics(&own), |d| d.topics);
            crate::deck::notes(&own, &some);
            String::new()
        }
        "changelog" => {
            crate::history::load(&own, &topics(&own));
            String::new()
        }
        "notes" if !rest.is_empty() => {
            let all = crate::history::load(&own, &topics(&own));
            crate::release::compared(all.iter().find(|e| e.version.as_deref() == Some(rest)).unwrap(), browser.unwrap());
            String::new()
        }
        "notes" => {
            let t = topics(&own);
            crate::release::text(&crate::history::load(&own, &t), &t);
            String::new()
        }
        "speak" => {
            // the program itself has to refuse this command
            let done = std::process::Command::new(std::env::current_exe().unwrap()).args(rest.split(' ')).current_dir(&own).output().unwrap();
            if done.status.success() { String::new() } else { String::from_utf8_lossy(&done.stderr).into_owned() + &String::from_utf8_lossy(&done.stdout) }
        }
        _ => {
            let d = deck.take().unwrap_or_else(|| Deck::new(&own, rest.split_whitespace().map(String::from).collect()));
            let s = check::one(what, &d).unwrap_or_else(|| panic!("{id}: there is no check {what}"));
            // an exception for another card is not needed here, and that says nothing about this mistake
            s.wrong.iter().filter(|w| !w.contains(" is no longer found")).map(|w| format!("{w}\n")).collect()
        }
    })
    .or_else(|why| if ["deck", "changelog", "notes"].contains(&what) { Ok(why) } else { Err(why) })
}

/// Whether the check says what the mistake is: every text in `says`.
fn caught(m: &Val, out: &str) -> bool {
    m.strs("says").iter().all(|s| has(&re(&format!("(?m){s}")), out))
}

/// What does not fit in past_mistakes.yaml itself.
fn faults(root: &Path, every: &[Val]) -> Vec<String> {
    let (mut out, mut ids) = (vec![], HashSet::new());
    for m in every {
        let id = m.at("id").s();
        if !ids.insert(id) {
            out.push(format!("two mistakes are called {id}"));
        }
        if ["check", "judgment", "design"].iter().filter(|k| m.yes(k)).count() != 1 {
            out.push(format!("{id}: give one of check, judgment, and design"));
        }
        if m.yes("review") && !check::review::asks(m.at("review").s()) {
            out.push(format!("{id}: speak reviews does not ask about {}", m.at("review")));
        }
        let saved = root.join(format!("past/{id}.yaml")).exists();
        if saved != m.yes("before") {
            out.push(format!("{id}: `before` says which version the example in past/{id}.yaml is from. Give both, or neither"));
        }
        if m.yes("check") && (m.strs("says").is_empty() || ["speak ", "notes "].iter().all(|c| !m.at("check").s().starts_with(c)) && [saved, m.has("put_back") || m.has("built")].iter().filter(|x| **x).count() != 1) {
            out.push(format!("{id}: give `says`, and an example, `put_back`, or `built`"));
        }
        for c in list(m.at("put_back")) {
            if let Some(f) = c.get("find").filter(|f| !m.yes("version") && !std::fs::read_to_string(root.join(c.at("file").s())).unwrap_or_default().contains(f.s())) {
                out.push(format!("{id}: {} no longer has “{}”. Put the mistake back in another way", c.at("file"), check::start(f.s(), 60)));
            }
        }
    }
    for f in crate::words::names(&root.join("past"), ".yaml") {
        if !ids.contains(f.trim_end_matches(".yaml")) {
            out.push(format!("past/{f} belongs to no mistake"));
        }
    }
    let can = every.iter().filter(|m| m.yes("check") || m.yes("design")).count() as f64 / every.len() as f64;
    if can < LEAST {
        out.push(format!("only {:.0}% of all kinds have a check, at least {:.0}% is the goal: find what a script can see about the new ones", 100.0 * can, 100.0 * LEAST));
    }
    out
}

pub fn run(root: &Path, a: &Asked) -> bool {
    let Val::List(every) = parse_yaml(&read(root, "past_mistakes.yaml"), "past_mistakes.yaml") else { panic!("past_mistakes.yaml is a list") };
    for id in &a.only {
        assert!(every.iter().any(|m| m.is("id", id)), "there is no mistake {id}");
    }
    let wrong = faults(root, &every);
    wrong.iter().for_each(|w| println!("{w}"));
    let web = |m: &Val| ["screens", "app", "notes "].iter().any(|c| m.at("check").s().starts_with(c));
    let some: Vec<&Val> = every.iter().filter(|m| m.yes("check") && (a.only.is_empty() || a.only.iter().any(|i| m.is("id", i))) && !(a.quick && web(m))).collect();
    let (part, parts) = a.shard.unwrap_or((1, 1));
    assert!((1..=parts).contains(&part), "there is no part {part} of {parts}");
    let some: Vec<&Val> = some.into_iter().skip(part - 1).step_by(parts).collect();
    let tmp = std::env::temp_dir().join(format!("speak-past-{}", std::process::id()));
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {})); // a check that stops is what we want to see here
    let one = |m: &Val, b: Option<&Browser>| {
        let own = tmp.join(m.at("id").s());
        std::fs::create_dir_all(&own).unwrap();
        let r = said(root, m, b, &own).unwrap_or_else(|why| format!("(the check stopped: {why})"));
        drop(std::fs::remove_dir_all(&own));
        r
    };
    let drawn = |m: &&Val| ["contrast", "hidden", "fit", "timing"].iter().any(|c| m.at("check").s().starts_with(c));
    let (pictures, rest): (Vec<&Val>, Vec<&Val>) = some.iter().partition(|m| drawn(m));
    let (pages, texts): (Vec<&Val>, Vec<&Val>) = rest.iter().partition(|m| web(m));
    let mut out: HashMap<&str, String> = texts.par_iter().map(|m| (m.at("id").s(), one(m, None))).collect();
    out.extend(pictures.iter().map(|m| (m.at("id").s(), one(m, None)))); // these use every processor core by themselves
    let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..pages.len().min(2 * std::thread::available_parallelism().map_or(4, |n| n.get())) {
            s.spawn(|| {
                let browser = Browser::launch("chromium", &[]);
                while let Some(m) = pages.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let said = one(m, Some(&browser));
                    done.lock().unwrap().push((m.at("id").s(), said));
                }
                browser.close();
            });
        }
    });
    out.extend(done.into_inner().unwrap());
    std::panic::set_hook(quiet);
    drop(std::fs::remove_dir_all(&tmp));
    let mut n = 0;
    for m in &some {
        let (said, id) = (&out[m.at("id").s()], m.at("id"));
        let ok = caught(m, said);
        n += ok as usize;
        println!("{}  {id}: {}", if ok { "caught" } else { "MISSED" }, m.at("what"));
        if a.show || !ok {
            said.trim().lines().take(6).for_each(|l| println!("        {}", check::start(l, 300)));
        }
    }
    let good = n == some.len() && wrong.is_empty();
    if !a.only.is_empty() || a.quick || a.shard.is_some() {
        println!("{n} of {} caught", some.len());
        return good;
    }
    for m in every.iter().filter(|m| !m.yes("check")) {
        let (kind, why) = if m.yes("design") { ("design", "design") } else if m.yes("review") { ("review", "judgment") } else { ("rule  ", "judgment") };
        println!("{kind}  {}: {}. {}", m.at("id"), m.at("what"), m.at(why));
    }
    let count = |k: &str| every.iter().filter(|m| m.yes(k)).count();
    println!("{n} of {} kinds of past mistakes are caught by a check, and {} can no longer be made: {:.0}% together", every.len(), count("design"), 100.0 * (n + count("design")) as f64 / every.len() as f64);
    println!("{} more need eyes, and speak reviews asks for them on every new or changed card. {} have only a rule", count("review"), count("judgment") - count("review"));
    good
}
