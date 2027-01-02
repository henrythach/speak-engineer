//! The before-and-after page that the owner reviews: everything of the coming version on one page, from compare.yaml and templates/compare.html.
//!
//!     speak compare          # -> dist/compare-v1.13.html, one file with everything in it
//!     speak check compare    # is every new or changed card on the page, and does the list to look at first make sense?
//!     speak check page       # does the page work on a desktop and on a phone? (check/page.rs)
//!
//! Before is on the left and after on the right, by category, with a number per card. The menu on the left counts the cards and follows the page, and a
//! switch for light and dark, and for a slider over the two pictures, stays on the screen. Every card has a comment box, and an empty one means that the
//! card is fine. Only a card under `approve` needs a yes or a no. In a published page that declares `db`, the comments are saved with it, under
//! releases/<version>/comments (see "The before-and-after page" in CLAUDE.md). The old pictures and texts are those of the newest released version, as
//! history/latest.json.gz keeps them, so compare.yaml only holds the categories and the notes.
use crate::check::{Deck, Said, review};
use crate::history::{question_side, same_picture, unpack};
use crate::screens::base64;
use crate::text::{esc, unescape};
use crate::val::{Val, parse_yaml};
use crate::words::{Topic, names, read, save, topics, version};
use crate::{art, rx};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const TEXTS: [(&str, &str); 11] = [
    ("term", "Title"),
    ("def", "Meaning"),
    ("scenario", "Example"),
    ("long", "The long way"),
    ("prompt", "Say it like"),
    ("details", "Details to give"),
    ("catch", "The catch"),
    ("choose", "Which one"),
    ("aka", "Also called"),
    ("story", "Story"),
    ("source", "Source"),
];
const MOST: usize = 10; // a longer list to look at first asks for as much attention as the whole page

/// A word as one of the two versions has it, and its picture.
#[derive(Clone)]
pub struct Side {
    pub word: Val,
    pub svg: String,
}
pub type Words = HashMap<String, Side>;

fn cards(g: &Val) -> &[(String, Val)] {
    g.at("cards").map()
}

/// What is wrong with compare.yaml. `need`: the new and changed cards.
fn faults(d: &Deck, plan: &Val, need: &HashSet<String>) -> Vec<String> {
    if need.is_empty() {
        return vec![]; // nothing is staged: the file still holds the version that went out
    }
    let (v, mut out) = (d.read("VERSION").unwrap(), vec![]);
    if !plan.is("version", v.trim()) {
        return vec![format!("compare.yaml is about version {}, and the coming one is {}: write a new one", plan.at("version"), v.trim())];
    }
    let (first, approve) = (plan.at("first"), plan.at("approve"));
    let listed: Vec<&(String, Val)> = plan.at("groups").list().iter().flat_map(cards).collect();
    let on: HashSet<&str> = listed.iter().map(|c| c.0.as_str()).collect();
    let mut missing: Vec<&String> = need.iter().filter(|i| !on.contains(i.as_str())).collect();
    missing.sort();
    out.extend(missing.iter().map(|i| format!("{i} is new or changed, and not on the page")));
    out.extend(listed.iter().filter(|(i, c)| !need.contains(i) && !matches!(c, Val::Map(_))).map(|(i, _)| format!("{i} is on the page, and did not change")));
    let mut seen = HashSet::new();
    out.extend(listed.iter().filter(|(i, _)| !seen.insert(i)).map(|(i, _)| format!("{i} is on the page twice")));
    out.extend(first.map().iter().filter(|(i, _)| !on.contains(i.as_str())).map(|(i, _)| format!("{i} is under `first`, and not in a category")));
    out.extend(first.map().iter().filter(|(_, why)| why.to_string().chars().count() < 15).map(|(i, _)| format!("{i} is under `first` without a reason")));
    out.extend(approve.map().iter().filter(|(i, _)| !first.has(i)).map(|(i, _)| format!("{i} is under `approve`, and not under `first`")));
    let asks = |why: &Val| rx!(r"(?i)\byour (?:yes|approval)\b").is_match(&why.to_string()).unwrap();
    out.extend(first.map().iter().filter(|(i, why)| asks(why) && !approve.has(i)).map(|(i, _)| format!("{i} says that it needs a yes, and is not under `approve`: an empty comment box would count as one")));
    if !(1..=MOST).contains(&first.map().len()) {
        out.push(format!("`first` has {} cards: pick 1 to {MOST}", first.map().len()));
    }
    out
}
pub fn check(d: &Deck) -> Said {
    let need: HashSet<String> = review::changed(d).into_iter().map(|c| c.0).collect();
    let wrong = faults(d, &d.yaml("compare.yaml"), &need);
    Said { sum: if wrong.is_empty() { format!("{} new and changed cards, all on the before-and-after page", need.len()) } else { "the before-and-after page is not complete".into() }, wrong }
}

fn data(path: &Path) -> String {
    let kind = match path.extension().and_then(|e| e.to_str()) {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        _ => "font/woff2",
    };
    format!("data:{kind};base64,{}", base64(&std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))))
}
fn wording(v: &Val) -> String {
    match v {
        Val::Map(_) => v.at("text").to_string(), // a story
        Val::List(l) => l.iter().map(Val::to_string).collect::<Vec<_>>().join("<br>"),
        v => v.to_string(),
    }
}
/// A screenshot of the website: one path, or one for each mode.
fn shot(root: &Path, paths: &Val, alt: &str) -> String {
    match paths {
        Val::Str(p) => format!(r#"<img src="{}" alt="{alt}">"#, data(&root.join(p))),
        _ => ["light", "dark"].iter().map(|m| format!(r#"<img class="{m}" src="{}" alt="{alt}">"#, data(&root.join(paths.at(m).s())))).collect(),
    }
}
/// A picture without what nobody sees: its description, and the names of its movements, which are new every time.
fn looks(svg: &str) -> String {
    let svg = rx!(r#" aria-label="[^"]*""#).replace_all(svg, "").into_owned();
    let mut names: HashMap<String, usize> = HashMap::new();
    rx!(r"\bv[0-9a-f]{5,}\b")
        .replace_all(&svg, |m: &fancy_regex::Captures| {
            let n = names.len();
            format!("v{}", names.entry(m[0].to_string()).or_insert(n))
        })
        .into_owned()
}
/// The two pictures. `differ`: they are not the same, so the slider has something to show.
fn pair(left: &str, right: &str, differ: bool) -> String {
    let (on, same, grip) = if differ {
        (" differ", "", r#"<div class="grip" role="slider" tabindex="0" aria-label="How much of the old picture you see" aria-valuemin="0" aria-valuemax="100" aria-valuenow="50"></div>"#)
    } else {
        ("", r#" <span class="same">(the same picture)</span>"#, "")
    };
    format!(
        r#"<div class="two pics{on}"><figure class="was"><figcaption>Before</figcaption><div class="pic">{left}</div></figure><figure class="is"><figcaption class="now">After{same}</figcaption><div class="pic">{right}</div></figure>{grip}</div>"#
    )
}

/// One card. `why`: the reason to look at it first. `ask`: the question that needs a yes or a no. Most cards have neither.
#[allow(clippy::too_many_arguments)]
fn entry(n: usize, id: &str, note: &Val, old: &Words, new: &Words, why: Option<&Val>, ask: Option<&Val>, root: &Path) -> String {
    let (name, said, mut extra, mut shown);
    if let Val::Map(_) = note {
        // something else than a card, such as a screen of the website
        (name, said, extra) = (esc(note.at("title").s()), note.at("note").to_string(), "");
        shown = pair(&shot(root, note.at("before"), "Before"), &shot(root, note.at("after"), "After"), true);
    } else {
        let is = new.get(id).unwrap_or_else(|| panic!("compare.yaml: {id} is not in the deck"));
        let w = &is.word;
        (name, said, extra) = (w.at("term").to_string(), if matches!(note, Val::Null) { String::new() } else { note.to_string() }, "");
        let picture = format!(r#"<div class="card">{}</div>"#, is.svg);
        if let Some(was) = old.get(id) {
            // what changed is the question side: then that is what there is to look at
            let (a, b) = (question_side(&format!("{id}@was"), &was.word), question_side(&format!("{id}@is"), w));
            let side = looks(&a.0) != looks(&b.0);
            shown = if !was.word.at("art").same(w.at("art")) && side && same_picture(was.word.at("art"), w.at("art")) {
                extra = " <em>question side</em>";
                let card = |svg: &str| format!(r#"<div class="card ask-art">{svg}</div>"#);
                pair(&card(&a.0), &card(&b.0), true)
            } else {
                pair(&format!(r#"<div class="card">{}</div>"#, was.svg), &picture, looks(&was.svg) != looks(&is.svg))
            };
            if a.1 != b.1 && was.word.at("scenario").same(w.at("scenario")) {
                let one = |name: &str, class: &str, t: &str| format!(r#"<figure><figcaption{class}>{name}</figcaption><div class="words"><p><b class="k">Example</b>{t}</p></div></figure>"#);
                shown += &format!(r#"<div class="two texts">{}{}</div>"#, one("Before", "", &a.1), one("After", " class=now", &b.1));
            }
            let changed: Vec<_> = TEXTS.iter().filter(|(k, _)| !was.word.at(k).same(w.at(k))).collect();
            if !changed.is_empty() {
                let side = |name: &str, class: &str, x: &Val| {
                    let all: String = changed.iter().map(|(k, label)| format!(r#"<p><b class="k">{label}</b>{}</p>"#, if x.yes(k) { wording(x.at(k)) } else { "(nothing)".into() })).collect();
                    format!(r#"<figure><figcaption{class}>{name}</figcaption><div class="words">{all}</div></figure>"#)
                };
                shown += &format!(r#"<div class="two texts">{}{}</div>"#, side("Before", "", &was.word), side("After", " class=now", w));
            }
        } else {
            extra = " <em>new card</em>";
            let texts: String = TEXTS[1..].iter().filter(|(k, _)| w.yes(k)).map(|(k, label)| format!(r#"<p><b class="k">{label}</b>{}</p>"#, wording(w.at(k)))).collect();
            shown = format!(r#"<div class="two">{picture}<div class="words" style="margin:0">{texts}</div></div>"#);
        }
    }
    let question = ask.map_or(String::new(), |ask| {
        format!(r#"<div class="verdict" role="group" aria-label="Yes or no"><p>{ask}</p><button type="button" value="yes" aria-pressed="false">Yes</button><button type="button" value="no" aria-pressed="false">No</button></div>"#)
    });
    let plain = esc(&unescape(&rx!(r"<[^>]+>").replace_all(&name, "")));
    let said = if said.is_empty() { said } else { format!("<p>{said}</p>") };
    let why = why.map_or(String::new(), |why| format!(r#"<p class="why"><b>Why this one</b>{why}</p>"#));
    format!(
        r#"<section id="c{n}" data-id="{id}" data-name="{plain}"><h3><i class="n">{n}</i>{name}{extra}</h3>{why}{said}{shown}{question}<div class="remark"><label for="t{n}">Comment</label><textarea id="t{n}" rows="1" placeholder="Leave empty if it’s fine"></textarea><small role="status"></small></div></section>"#
    )
}

pub fn page(root: &Path, plan: &Val, old: &Words, new: &Words) -> String {
    let css = read(root, "templates/style.css");
    let mut css = rx!(r"prefers-color-scheme:\s*dark").replace_all(&css, "max-width:0").into_owned(); // the switch decides, not the device
    for f in names(&root.join("media"), ".woff2") {
        css = css.replace(&format!(r#"url("{f}")"#), &format!(r#"url("{}")"#, data(&root.join("media").join(&f))));
    }
    let link = |at: &str, name: &str, count: &str, cards: &str| format!(r##"<a href="#{at}" data-cards="{cards}"><span>{name}<em></em></span><b>{count}</b></a>"##);
    let ids = |all: &[&(String, Val)]| all.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(" ");
    let (first, approve) = (plan.at("first"), plan.at("approve"));
    // The number of a card is its place in compare.yaml, also when it is one to look at first. So moving it to the top changes no number
    let (mut n, mut tops, mut groups, mut menu, mut k) = (0, HashMap::new(), String::new(), String::new(), 0);
    for g in plan.at("groups").list() {
        let (title, mut rest, mut html) = (g.at("title").s(), vec![], String::new());
        for card in cards(g) {
            n += 1;
            let made = entry(n, &card.0, &card.1, old, new, first.get(&card.0), approve.get(&card.0), root);
            if first.has(&card.0) {
                tops.insert(card.0.as_str(), made);
            } else {
                rest.push(card);
                html += &made;
            }
        }
        if rest.is_empty() {
            continue; // all of it is at the top
        }
        k += 1;
        groups += &format!(r#"<h2 id="g{k}">{title}</h2>"#);
        if let Some(intro) = g.some("intro") {
            groups += &format!("<p>{intro}</p>");
        }
        groups += &html;
        menu += &link(&format!("g{k}"), title, &rest.len().to_string(), &ids(&rest));
    }
    let top: Vec<&(String, Val)> = first.map().iter().collect();
    menu = link("first", "Look at these first", &top.len().to_string(), &ids(&top)) + &menu;
    menu += &link("done", "Your comments", "", "");
    let first: String = top.iter().map(|c| tops[c.0.as_str()].as_str()).collect();
    let (version, title) = (plan.at("version").to_string(), plan.at("title").to_string());
    let fill = |name: &str| match name {
        "css" => css.clone(),
        "name" => format!("release {version}"),
        "title" => title.clone(),
        "first" => first.clone(),
        "menu" => menu.clone(),
        "groups" => groups.clone(),
        "version" => version.clone(),
        k => panic!("templates/compare.html: what is {k}?"),
    };
    rx!(r"@@(\w+)@@").replace_all(&read(root, "templates/compare.html"), |m: &fancy_regex::Captures| fill(&m[1])).into_owned()
}

/// The words as they are now. A picture has a name of its own here: before and after are on one page.
pub fn now(all: &[Topic], version: &str, some: impl Fn(&str) -> bool) -> Words {
    let words = all.iter().flat_map(|t| &t.words).filter(|w| some(w.at("id").s()));
    words.map(|w| (w.at("id").to_string(), Side { word: w.clone(), svg: art::render(&format!("{}@{version}", w.at("id")), w.at("art"), w.text("alt", w.at("term").s()), None) })).collect()
}

pub fn build(root: &Path) -> String {
    let all = topics(root);
    let d = Deck::of(root, HashMap::new(), all, HashSet::new());
    let s = check(&d);
    assert!(s.wrong.is_empty(), "compare.yaml:\n{}", s.wrong.join("\n"));
    let plan = parse_yaml(&read(root, "compare.yaml"), "compare.yaml");
    let (v, frozen) = (version(root), unpack(root, "latest.json.gz").expect("history/latest.json.gz is missing"));
    if !plan.is("version", &v) || frozen.is("version", &v) {
        return "Nothing is staged: no card is new or changed since the last release, so there is no page to make.".into();
    }
    let on: HashSet<&str> = plan.at("groups").list().iter().flat_map(cards).map(|c| c.0.as_str()).collect();
    let old: Words = frozen.at("words").map().iter().filter(|w| on.contains(w.0.as_str())).map(|(i, w)| (i.clone(), Side { word: w.at("word").clone(), svg: w.at("svg").s().into() })).collect();
    let text = page(root, &plan, &old, &now(&d.topics, &v, |i| on.contains(i)));
    save(root.join(format!("dist/compare-v{v}.html")), text.as_bytes());
    format!("dist/compare-v{v}.html: {} kB", text.len() / 1000)
}
