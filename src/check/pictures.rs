//! The checks that look at a picture while it moves, in Chrome. They measure what is really drawn, so they see what no recipe shows.
//!
//! contrast  every word, and every part that matters, stands out on light and on dark cards
//! hidden    no picture hides a part of itself for a while, so that the learner has to wait for it
//! fit       every word and mark stays inside its box, on the canvas, and clear of the others
//! timing    parts that belong together move together
//!
//! What was measured is kept in target/measured/, by a fingerprint of the picture, of everything around it, and of the script that measures it.
//! So only pictures that changed are measured again. The lists of exceptions are applied afterwards, each time.
use super::*;
use crate::browser::{Browser, Page, attempt, v};
use crate::obj;
use sha2::Digest;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One picture on one kind of page.
struct Job {
    page: usize,
    id: String,
    svg: String,
    arg: Val,
    key: String,
}
/// A kind of page: the check it is for, its size, its HTML, and the script that measures a picture there.
struct Stand {
    size: (i64, i64),
    html: String,
    js: &'static str,
}

/// Measures every job, and gives what the script says, in the same order. `name` is the file that keeps it.
fn measured(d: &Deck, name: &str, stands: &[Stand], mut jobs: Vec<Job>) -> Vec<(String, usize, Val)> {
    let browser = Browser::launch("chromium", &["--font-render-hinting=none"]); // without this setting, letters are up to 1 px wider or narrower on another computer
    let base: Vec<sha2::Sha256> = stands
        .iter()
        .map(|s| {
            let mut h = sha2::Sha256::new();
            for part in [&s.html, s.js, &browser.version(), &format!("{:?}", s.size)] {
                h.update(part);
                h.update([0]);
            }
            for f in ["_inter.woff2", "_bricolage.woff2"] {
                h.update(std::fs::read(d.root.join("media").join(f)).unwrap());
            }
            h
        })
        .collect();
    for j in &mut jobs {
        let mut h = base[j.page].clone();
        h.update(j.arg.json());
        h.update(&j.svg);
        j.key = text::hex(&h.finalize()[..16]);
    }
    let file = d.root.join("target/measured").join(format!("{}{name}.json", d.label));
    let kept: HashMap<String, Val> = match std::fs::read_to_string(&file).ok().map(|s| crate::val::parse_json(&s)) {
        Some(Val::Map(m)) => m.into_iter().collect(),
        _ => HashMap::new(),
    };
    let todo: Vec<&Job> = jobs.iter().filter(|j| !kept.contains_key(&j.key)).collect();
    const ONCE: usize = 12; // pictures that go to a page together
    let (next, fresh) = (AtomicUsize::new(0), Mutex::new(HashMap::<String, Val>::new()));
    let folder = std::env::temp_dir().join(format!("speak-{}{name}-{}", d.label, std::process::id()));
    for (k, s) in stands.iter().enumerate().filter(|_| !todo.is_empty()) {
        crate::words::save(folder.join(format!("{k}.html")), s.html.as_bytes());
    }
    let packs: Vec<Vec<&Job>> = (0..stands.len()).flat_map(|p| todo.iter().filter(|j| j.page == p).copied().collect::<Vec<_>>().chunks(ONCE).map(<[_]>::to_vec).collect::<Vec<_>>()).collect();
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(packs.len());
    let lost: Vec<String> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..workers)
            .map(|k| {
                let (next, fresh, packs, folder, browser) = (&next, &fresh, &packs, &folder, &browser);
                scope.spawn(move || {
                    attempt(|| {
                        let own = if k == 0 { browser.clone() } else { Browser::launch("chromium", &["--font-render-hinting=none"]) };
                        let mut pages: HashMap<usize, Page> = HashMap::new();
                        while let Some(pack) = packs.get(next.fetch_add(1, Ordering::Relaxed)) {
                            let at = pack[0].page;
                            let page = pages.entry(at).or_insert_with(|| {
                                let p = own.page(obj! {"viewport": obj! {"width": stands[at].size.0, "height": stands[at].size.1}, "colorScheme": "light"});
                                p.goto(&format!("file://{}/{at}.html", folder.display()));
                                p.until("document.fonts.status === 'loaded'");
                                p
                            });
                            let some: Vec<Val> = pack.iter().map(|j| v(vec![v(&j.svg), j.arg.clone()])).collect();
                            let js = format!("(jobs) => {{ const measure = {}; return jobs.map(j => measure(...j)); }}", stands[at].js.trim_start_matches(|c| c != '(').trim_end());
                            let said = page.with(&js, some);
                            fresh.lock().unwrap().extend(pack.iter().zip(said.list()).map(|(j, s)| (j.key.clone(), s.clone())));
                        }
                        if k > 0 {
                            own.close();
                        }
                    })
                })
            })
            .collect();
        all.into_iter().filter_map(|t| t.join().unwrap().err()).collect()
    });
    browser.close();
    drop(std::fs::remove_dir_all(&folder));
    assert!(lost.is_empty(), "{name}: {}", lost.join("\n"));
    let fresh = fresh.into_inner().unwrap();
    if !todo.is_empty() || kept.len() > jobs.len() && d.only.is_empty() {
        let now: HashSet<&String> = jobs.iter().map(|j| &j.key).collect();
        let mut all: Vec<(String, Val)> = kept.iter().chain(&fresh).filter(|(k, _)| !d.only.is_empty() || now.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        crate::words::save(file, Val::Map(all).json().as_bytes());
    }
    jobs.into_iter().map(|j| (j.id, j.page, kept.get(&j.key).or_else(|| fresh.get(&j.key)).unwrap().clone())).collect()
}

fn css(d: &Deck) -> String {
    d.read("templates/style.css").unwrap().replace("url(\"_", &format!("url(\"file://{}/media/_", d.root.canonicalize().unwrap().display()))
}
/// Both fonts are asked for before the first picture, or that one would be drawn without them.
const FONTS: &str = r#"<b style="font:500 9px Inter">a</b><b style="font:800 9px Inter">a</b><b style="font:500 9px 'Bricolage Grotesque'">a</b><b style="font:800 9px 'Bricolage Grotesque'">a</b>"#;
/// The exceptions that are not found anymore: an exception that nobody needs hides the next mistake.
fn stale(d: &Deck, file: &str, allowed: &[(&str, &str)], seen: &HashSet<(String, String)>) -> Vec<String> {
    if !d.only.is_empty() {
        return vec![];
    }
    let all = allowed.iter().flat_map(|(rule, ids)| ids.split_whitespace().map(move |i| (rule.to_string(), i.to_string())));
    all.filter(|k| !seen.contains(k)).map(|(rule, i)| format!("{file}: {rule}, {i} is no longer found, so take it out of the list")).collect()
}
fn listed(allowed: &[(&str, &str)], rule: &str, id: &str) -> bool {
    allowed.iter().any(|a| a.0 == rule && a.1.split_whitespace().any(|w| w == id))
}

pub mod contrast {
    //! Each word is compared with what is really drawn behind it, at several moments of the animation. It has to reach
    //! 4.5 : 1 (WCAG AA for small text) at one of them at least.
    //!
    //! A drawing has to reach 3 : 1 (WCAG 1.4.11, for graphics you need to understand) when it is what the picture teaches. Three signs of that:
    //!   color   blue, red, green, and amber mean "look here". So the fill or the outline of a colored part stands out, or something on it does
    //!   label   a colored word next to plain bars, such as a red "1.0", is about those bars. So they stand out, also when they are gray
    //!   all     a picture where no drawing stands out at all has nothing to look at
    //! Other gray parts are context, and may be pale. Whether a gray part is really only context needs a person to look: see `speak preview`.
    use super::*;
    /// Words that are hard to read on purpose, because that is the lesson.
    const MEANT: &[(&str, &str)] = &[("contrast-ratio", "Helper text"), ("dark-pattern", "cancel anyway")];
    /// Parts that are hard to see for a good reason. In focal-point, a ring spreads and fades around a dot that stands out. In the other, the blur is the lesson.
    pub const MEANT_PARTS: &[(&str, &str)] = &[("color", "focal-point progressive-image-loading")];

    pub fn find(d: &Deck) -> Vec<(String, &'static str, String, f64, String)> {
        let html = |night: &str| format!(r#"<!doctype html><meta charset="utf-8"><style>{}#pic{{width:340px}}</style><body class="card{night}"><div id="pic">{FONTS}</div>"#, css(d));
        let stands: Vec<Stand> = [include_str!("js/contrast.js"), include_str!("js/parts.js")].iter().flat_map(|js| ["", " nightMode"].map(|n| Stand { size: (400, 700), html: html(n), js })).collect();
        let mut jobs = vec![];
        for c in d.cards() {
            let mut svgs = vec![d.plain(&c).to_string()];
            if let Some(back) = c.w.some("back_art") {
                svgs.push(art::render(&format!("{}:back", c.id), back, "", None));
            }
            jobs.extend(svgs.iter().flat_map(|s| (0..4).map(|page| Job { page, id: c.id.into(), svg: s.clone(), arg: Val::Null, key: String::new() })));
        }
        measured(d, "contrast", &stands, jobs)
            .iter()
            .flat_map(|(id, page, said)| {
                said.list().iter().map(move |r| {
                    let r = r.list();
                    let mode = ["light", "dark"][page % 2];
                    if *page < 2 { (id.clone(), "word", r[0].s().into(), r[1].f(), format!("{mode}, on {}", r[2])) } else { (id.clone(), crate::check::pictures::contrast::rule(r[0].s()), r[2].s().into(), r[1].f(), mode.into()) }
                })
            })
            .collect()
    }
    fn rule(r: &str) -> &'static str {
        ["color", "label", "all"].into_iter().find(|k| *k == r).unwrap()
    }
    pub fn check(d: &Deck) -> Said {
        let all = find(d);
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut wrong: Vec<(String, String)> = vec![];
        let mut by: HashMap<(String, &str), Vec<(f64, String, String)>> = HashMap::new();
        for (id, rule, what, c, how) in all {
            if rule == "word" {
                if !MEANT.contains(&(id.as_str(), what.as_str())) {
                    wrong.push((id.clone(), format!("{id}, {how}: “{what}” has contrast {c:.1} : 1, needs 4.5 : 1")));
                }
                continue;
            }
            seen.insert((rule.into(), id.clone()));
            if !listed(MEANT_PARTS, rule, &id) {
                by.entry((id, rule)).or_default().push((c, how, what));
            }
        }
        for ((id, rule), mut same) in by {
            same.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (c, mode, what) = &same[0];
            let more = if same.len() > 1 { format!(", and {} more", same.len() - 1) } else { String::new() };
            wrong.push((id.clone(), format!("{id}, {rule}: {what} has contrast {c:.1} : 1 ({mode}), needs 3 : 1{more}")));
        }
        wrong.sort();
        let n = wrong.iter().map(|w| &w.0).collect::<HashSet<_>>().len();
        let mut wrong: Vec<String> = once(wrong.into_iter().map(|w| w.1).collect());
        wrong.extend(stale(d, "pictures.rs, MEANT_PARTS", MEANT_PARTS, &seen));
        Said { sum: format!("{} pictures, light and dark, {n} with something that is hard to see", d.cards().len()), wrong }
    }
    pub fn raw(d: &Deck) -> Vec<Found> {
        find(d).into_iter().map(|(id, rule, what, c, how)| found(&id, rule, format!("{what} {c:.1} {how}"))).collect()
    }
}

pub mod hidden {
    //! Plays the loop of each picture and finds a word or a shape that is nearly invisible for part of it. Faint steps (`step`, `drop`) can still be read,
    //! so they pass. Traveling dots, other small dots, and the marks on a timeline may come and go.
    use super::*;
    pub const ALLOWED: &[(&str, &str)] = &[
        // the movement is the word
        ("MOVEMENT", "active-state choreography crossfade enter-and-exit-transitions haptic-feedback juice microinteraction secondary-action shape-morphing shared-element-transition"),
        // only a highlight, a ripple, or a marker comes and goes; the content stays
        (
            "MARKER",
            "arrow-code atomic-operation binary-search-tree blast-radius breadth-first-search code-review code-smell continuity counterexample diff duplicated-code focal-point
             focus-trap instrumentation keyboard-navigation peter-principle pit-of-success repeated-switch reward-hacking snapshot-test
             todo-marker touch-target trie",
        ),
        // removal is the lesson: the part fades, and an outline of it stays
        (
            "OUTLINE",
            "blue-green-deployment bus-factor cattle-not-pets compaction container-orchestration crypto-shredding force-push git-reset
             hedging immutable-infrastructure orphaned-record price-elasticity soft-delete undo-window write-skew",
        ),
    ];
    pub fn find(d: &Deck) -> Vec<Found> {
        let stands = [Stand { size: (1280, 720), html: format!(r#"<!doctype html><meta charset="utf-8"><div id="pic">{FONTS}</div>"#), js: include_str!("js/hidden.js") }];
        let jobs = d.cards().iter().map(|c| Job { page: 0, id: c.id.into(), svg: d.plain(c).into(), arg: Val::Null, key: String::new() }).collect();
        let all = measured(d, "hidden", &stands, jobs);
        all.iter().flat_map(|(id, _, said)| said.list().iter().map(|p| found(id, "hidden", format!("“{}” is hidden for {:.0}% of the loop", start(p.list()[0].s(), 30), p.list()[1].f() * 100.0)))).collect()
    }
    pub fn check(d: &Deck) -> Said {
        let all = find(d);
        let bad: Vec<Found> = all.iter().filter(|f| !ALLOWED.iter().any(|a| listed(ALLOWED, a.0, &f.at))).cloned().collect();
        let seen = all.iter().flat_map(|f| ALLOWED.iter().map(|a| (a.0.to_string(), f.at.clone()))).collect();
        let mut wrong = grouped(&bad, 4);
        let n = wrong.len();
        wrong.extend(stale(d, "pictures.rs, hidden", ALLOWED, &seen));
        Said { sum: format!("{} pictures, {n} hide a part", d.cards().len()), wrong }
    }
}

pub mod fit {
    //! Looks at several moments, on the answer side and on the question side, where the word itself is a blank.
    //!   canvas   a word that runs off the picture
    //!   box      a word that crosses the border of the box it belongs to, or a box that moves away while its word stays behind
    //!   words    two words that touch, or lie on top of each other
    //!   mark     a check or a cross that sticks out of its own circle
    //! What is tight on purpose is in ALLOWED. Whether a label is well placed still needs a person to look: see `speak preview`.
    use super::*;
    pub const ALLOWED: &[(&str, &str)] = &[
        // the part travels, and passes over something on its way; or the box is meant to be too small, or to run through its words
        ("box", "accordion card-sorting cooldown in-place-algorithm lateral-move move-function moving-the-goalposts overflow parking-lot polyfill scrollspy slack span throwaway-prototype"),
        // one word takes the place of another, or both are the same slot; in text-expansion the crowding is the lesson.
        // Or the pieces are parts of one word or number, so there is no space between them
        ("words", "hash-map polyfill text-expansion toast cve dirty-state floating-point-error kerning letter-spacing path-traversal tabular-figures typeahead x-height"),
    ];
    pub fn find(d: &Deck) -> Vec<Found> {
        let html = format!(r#"<!doctype html><meta charset="utf-8"><style>{}#pic{{width:340px}}#pic svg{{width:340px;height:auto;display:block}}</style><body class="card"><div id="pic">{FONTS}</div>"#, css(d));
        let stands = [Stand { size: (400, 700), html, js: include_str!("js/fit.js") }];
        let mut jobs = vec![];
        for c in d.cards() {
            let svg = art::render(c.id, c.w.at("art"), "", Some(c.term));
            let svg = d.drawn.get(&format!("{} full", c.id)).cloned().unwrap_or(svg);
            let sides: &[&str] = if svg.contains("ans-gap") { &["", "ask-art"] } else { &[""] };
            jobs.extend(sides.iter().map(|s| Job { page: 0, id: c.id.into(), svg: svg.clone(), arg: v(*s), key: String::new() }));
        }
        let rule = |r: &str| ["canvas", "box", "words", "mark"].into_iter().find(|k| *k == r).unwrap();
        once(measured(d, "fit", &stands, jobs).iter().flat_map(|(id, _, said)| said.list().iter().map(|f| found(id, rule(f.list()[0].s()), f.list()[1].s()))).collect())
    }
    pub fn check(d: &Deck) -> Said {
        let all = find(d);
        let mut bad: Vec<Found> = all.iter().filter(|f| !listed(ALLOWED, f.rule, &f.at)).cloned().collect();
        bad.sort_by(|a, b| (&a.at, a.rule).cmp(&(&b.at, b.rule)));
        let mut wrong = grouped(&bad, 3);
        let n = wrong.len();
        wrong.extend(stale(d, "pictures.rs, fit", ALLOWED, &all.iter().map(|f| (f.rule.to_string(), f.at.clone())).collect()));
        Said { sum: format!("{} pictures, {n} where something does not fit", d.cards().len()), wrong }
    }
}

pub mod timing {
    //! `motion` measures how fast one part moves. This one compares the parts with each other, four rules in all:
    //!   wobble   something that turns all the way around keeps its center in one place, and that is the center of what it goes around
    //!   line     on a `timeline`, a mark is faint until the line is at its center, not at its edge, and full right after
    //!   over     a dot goes behind a box, never over it, unless the line it follows is drawn on top of that box
    //!   arrive   dots that leave one box, or go into one box, arrive at the same moment (arrive.rs)
    use super::*;
    /// Here the dot is the reader: it goes from item to item on purpose.
    pub const ALLOWED: &[(&str, &str)] = &[("over", "cache-locality")];
    const LATE: f64 = 0.3; // seconds that a mark may take to light up once the line is at its center
    pub fn find(d: &Deck) -> Vec<Found> {
        use rayon::prelude::*;
        let html = format!(r#"<!doctype html><meta charset="utf-8"><style>*{{margin:0}} svg{{display:block;width:340px}} .ans-gap{{display:none}}</style><div id="pic">{FONTS}</div>"#);
        let stands = [Stand { size: (340, 700), html, js: include_str!("js/timing.js") }];
        let cards = d.cards();
        let jobs = cards.iter().filter(|c| d.plain(c).contains("animation:")).map(|c| Job { page: 0, id: c.id.into(), svg: d.plain(c).into(), arg: v(c.w.at("art").is("kind", "timeline")), key: String::new() }).collect();
        let mut out = vec![];
        for (id, _, said) in measured(d, "timing", &stands, jobs) {
            let mut late: Vec<f64> = vec![];
            for f in said.list() {
                match f.list()[0].s() {
                    "line" => late.push(f.list()[1].f()),
                    r => out.push(found(&id, if r == "over" { "over" } else { "wobble" }, f.list()[1].s())),
                }
            }
            late.retain(|t| *t < 0.0 || *t > LATE);
            if let Some(worst) = late.iter().copied().reduce(|a, b| if b.abs() > a.abs() { b } else { a }) {
                out.push(found(&id, "line", format!("{} marks light up at the wrong moment, up to {:.1} s too {}", late.len(), worst.abs(), if worst > 0.0 { "late" } else { "early" })));
            }
        }
        out.extend(cards.par_iter().filter_map(|c| arrive::late(d, c)).collect::<Vec<_>>());
        out
    }
    pub fn check(d: &Deck) -> Said {
        let all = find(d);
        let bad: Vec<Found> = all.iter().filter(|f| !listed(ALLOWED, f.rule, &f.at)).cloned().collect();
        let mut wrong = grouped(&bad, 4);
        let n = wrong.len();
        wrong.extend(stale(d, "pictures.rs, timing", ALLOWED, &all.iter().map(|f| (f.rule.to_string(), f.at.clone())).collect()));
        Said { sum: format!("{} pictures, {n} with parts that do not move together", d.cards().len()), wrong }
    }
}
