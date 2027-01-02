//! Builds the website into site/_site/: a front page, the library, a page per word, and "What's new". Up to version 1.15,
//! site/make_site.py did this. Where a reason is not written here, it may be there: `git show v1.15:site/make_site.py`.
use crate::history::{self, Entry, day, ids};
use crate::text::{esc, fingerprint, slug, unescape};
use crate::val::{Val, parse_json, parse_yaml, quote, quoted};
use crate::words::{self, PLACEHOLDER, RETIRED, SECTIONS, Topic, read, save, section_icon, story_heading};
use crate::{art, map};
use rayon::prelude::*;
use regex::{Captures, Regex};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const REPO_URL: &str = "https://github.com/henrythach/speak-engineer";
const SITE_URL: &str = "https://henrythach.com/speak-engineer/";
const BASE: &str = "/speak-engineer/"; // the path of SITE_URL

const SWAP: &[&str] = &["debounce", "layout-shift", "race-condition", "skeleton-screen", "blast-radius"];
const STRIP: &[&str] = &["throttle", "optimistic-ui", "props", "coupling", "derived-data", "n-plus-one-query", "circuit-breaker", "feature-flag", "test-double", "yak-shaving"];
const WALL: &[&[&str]] = &[
    &["graph", "ethos-pathos-logos", "tail-latency", "build-measure-learn", "spaghetti-code", "stateless-service", "moat", "grid-system"],
    &["pit-of-success", "single-source-of-truth", "market-segment", "monotonic", "leader-election", "focus-trap", "feature-branch", "distribution"],
    &["grounding", "economies-of-scale", "first-principles", "red-method", "simpsons-paradox", "gossip-protocol", "commanders-intent", "data-residency"],
];
const KINDS: [(&str, &str); 5] = [("confused", "Easily confused with"), ("opposite", "Opposite"), ("similar", "Similar"), ("part", "Part of"), ("with", "Goes with")];
const WITH: usize = 4;

pub struct Options {
    pub version: String,
    pub apkg: String,
    pub out: PathBuf,
}

struct Cat {
    slug: String,
    name: String,
    n: usize,
    art: String,
}
struct Word {
    id: String,
    term: String,
    c: String, // the slug of its topic
    v: Val,
    rel: Vec<(&'static str, Vec<String>)>,
    ar: String,
    svg: String,
}
impl Word {
    fn s(&self, k: &str) -> &str {
        self.v.at(k).s()
    }
}
type ById<'a> = HashMap<&'a str, &'a Word>;

fn re(r: &str) -> Regex {
    Regex::new(r).unwrap()
}

/// For every word, which words are listed under it, by heading. site/links.yaml says how two words are linked.
fn links(root: &Path, words: &[&Val]) -> HashMap<String, Vec<(&'static str, Vec<String>)>> {
    let order: Vec<&str> = words.iter().map(|w| w.at("id").s()).collect();
    let terms: HashMap<&str, &str> = words.iter().map(|w| (w.at("id").s(), w.at("term").s())).collect();
    let named = parse_yaml(&read(root, "site/links.yaml"), "site/links.yaml");
    let mut keys: Vec<&str> = named.map().iter().map(|(k, _)| k.as_str()).collect();
    keys.sort();
    assert!(keys == ["confused", "opposite", "part", "similar"], "links.yaml: the keys must be confused, opposite, similar, part");
    let (mut kind, mut pairs, mut seen): (HashMap<(&str, &str), usize>, Vec<(&str, &str)>, HashSet<(&str, &str)>) = Default::default();
    for (k, some) in named.map() {
        let at = KINDS.iter().position(|q| q.0 == k).unwrap();
        for pair in some.list() {
            let pair = pair.s();
            let (a, b) = pair.split_once(if k == "part" { " > " } else { " = " }).unwrap_or_else(|| panic!("links.yaml, {k}: two words, please: {pair}"));
            assert!(terms.contains_key(a) && terms.contains_key(b) && a != b, "links.yaml, {k}: no such words: {pair}");
            assert!(seen.insert((a.min(b), a.max(b))), "links.yaml, {k}: these two are already linked: {pair}");
            for (x, y) in [(a, b), (b, a)].into_iter().take(if k == "part" { 1 } else { 2 }) {
                kind.insert((x, y), at);
                pairs.push((x, y));
            }
        }
    }
    let mut out: HashMap<&str, [Vec<String>; 5]> = order.iter().map(|&i| (i, Default::default())).collect();
    for w in words {
        let i = w.at("id").s();
        for r in w.at("related").list().iter().map(Val::s).filter(|r| terms.contains_key(r)) {
            out.get_mut(i).unwrap()[kind.get(&(i, r)).copied().unwrap_or(WITH)].push(r.into());
        }
    }
    pairs.sort_by_cached_key(|p| terms[p.1].to_lowercase());
    for (a, b) in pairs {
        let list = &mut out.get_mut(a).unwrap()[kind[&(a, b)]];
        if !list.iter().any(|x| x == b) {
            list.push(b.into());
        }
    }
    out.into_iter().map(|(i, ks)| (i.to_string(), ks.into_iter().enumerate().filter(|(_, l)| !l.is_empty()).map(|(k, l)| (KINDS[k].1, l)).collect())).collect()
}

fn load(root: &Path, topics: &[Topic]) -> (Vec<Cat>, Vec<Word>) {
    let mut cats: Vec<Cat> = topics.iter().map(|t| Cat { slug: slug(&t.name), name: t.name.clone(), n: t.words.len(), art: String::new() }).collect();
    let all: Vec<(&str, &Val)> = topics.iter().zip(&cats).flat_map(|(t, c)| t.words.iter().map(|w| (c.slug.as_str(), w))).collect();
    let rel = Mutex::new(links(root, &all.iter().map(|w| w.1).collect::<Vec<_>>()));
    let mut out: Vec<Word> = all
        .par_iter()
        .map(|(c, w)| {
            let (id, term) = (w.at("id").s(), w.at("term").s());
            let svg = art::render(id, w.at("art"), w.text("alt", term), None);
            let (_, size) = svg.split_once(r#"viewBox="0 0 "#).unwrap();
            let ar = size[..size.find('"').unwrap()].replace(' ', "/");
            Word { id: id.into(), term: term.into(), c: c.to_string(), v: (*w).clone(), rel: rel.lock().unwrap().remove(id).unwrap_or_else(|| panic!("duplicate id {id}")), ar, svg }
        })
        .collect();
    cats.sort_by_cached_key(|c| c.name.to_lowercase());
    out.sort_by_cached_key(|w| (w.c.clone(), w.term.to_lowercase()));
    (cats, out)
}

/// What words.json says about a word: everything but its picture.
fn word_json(w: &Word) -> String {
    let mut o = String::with_capacity(1500);
    for (k, v) in
        [("id", w.s("id")), ("term", &w.term), ("c", &w.c), ("def", w.s("def")), ("scen", w.s("scenario")), ("long", w.s("long")), ("prompt", w.s("prompt")), ("contrast", w.v.text("contrast", ""))]
    {
        write!(o, "{}\"{k}\":", if o.is_empty() { '{' } else { ',' }).unwrap();
        quote(v, &mut o);
    }
    let list = |l: &[String]| l.iter().map(|i| quoted(i)).collect::<Vec<_>>().join(",");
    write!(o, ",\"rel\":[{}]", w.rel.iter().map(|(h, l)| format!("[{},[{}]]", quoted(h), list(l))).collect::<Vec<_>>().join(",")).unwrap();
    for k in ["details", "catch", "choose", "aka"] {
        if let Some(v) = w.v.some(k) {
            write!(o, ",\"{k}\":").unwrap();
            v.write_json(&mut o);
        }
    }
    if let Some(s) = w.v.some("story") {
        write!(o, ",\"story\":[{}]", [story_heading(s.at("kind").s()), s.at("text").s(), s.at("source").s(), s.at("url").s()].map(quoted).join(",")).unwrap();
    }
    write!(o, ",\"ar\":{}}}", quoted(&w.ar)).unwrap();
    o
}

/// Dark-mode recolouring for illustrations, taken from the deck's own style.css.
fn art_css(root: &Path) -> String {
    let css = read(root, "templates/style.css");
    let night = &re(r":is\(\.nightMode,\.night_mode\) \.card[^{]*\{([^}]*)\}").captures(&css).unwrap()[1];
    let dark = re(r"--a\d+[fs]:#[0-9a-fA-F]+").find_iter(night).map(|m| m.as_str()).collect::<Vec<_>>().join(";");
    let rules = css.lines().filter(|l| l.starts_with("svg.art [")).collect::<Vec<_>>().join("\n");
    format!(":root[data-theme=\"dark\"]{{{dark}}}\n@media (prefers-color-scheme:dark){{:root:not([data-theme=\"light\"]){{{dark}}}}}\n{rules}\n")
}

fn front_page(by_id: &ById, page: &str) -> String {
    let (mut chips, mut swaps) = (String::new(), String::new());
    for (i, w) in SWAP.iter().map(|x| by_id[x]).enumerate() {
        let (id, term) = (&w.id, esc(&w.term));
        write!(chips, r#"<button type="button" data-id="{id}" aria-pressed="{}">{term}</button>"#, i == 0).unwrap();
        write!(
            swaps,
            r#"<div class="swap" data-id="{id}"{}><div class="long"><h3>What you’re picturing</h3><p>{}</p></div><div class="short"><div class="pic frame">{}</div><h3>How to say it exactly</h3><p>{}</p><a href="words/{id}/">See “{term}”</a></div></div>"#,
            if i > 0 { " hidden" } else { "" }, w.s("long"), w.svg, w.s("prompt")
        )
        .unwrap();
    }
    let strip: String = STRIP.iter().map(|x| by_id[x]).map(|w| format!(r#"<a href="words/{}/"><div class="pic frame">{}</div><b>{}</b></a>"#, w.id, w.svg, esc(&w.term))).collect();
    let here = |i: &str| -> &Word { by_id.get(i).unwrap_or_else(|| panic!("the front page links to {i}, which is not in the deck")) };
    re(r#"data-w="([^"]+)""#).captures_iter(page).for_each(|m| {
        here(&m[1]);
    });
    let page = re(r"<!--pic:([a-z0-9-]+)-->").replace_all(page, |m: &Captures| here(&m[1]).svg.clone());
    let page = re(r#"<a data-w="([^"]+)">"#).replace_all(&page, r#"<a href="words/$1/">"#);
    let swap = format!("<div class=\"chips\" role=\"group\" aria-label=\"Pick a word\">{chips}</div>\n  <div aria-live=\"polite\">{swaps}</div>");
    page.replace("__SWAP__", &swap).replace("__STRIP__", &strip)
}

fn wall(by_id: &ById) -> Val {
    let tile = |x: &&str| format!(r#"<div class="tile"><div class="pic frame">{}</div></div>"#, by_id[x].svg);
    Val::List(WALL.iter().map(|col| format!(r#"<div class="col">{}</div>"#, col.iter().map(tile).collect::<String>()).into()).collect())
}

/// The list of topics at the side, and the same for the menu on a phone. library.js (index) draws the same HTML. Change both together.
fn topic_index(cats: &[Cat], current: &Cat) -> (String, String) {
    let (mut side, mut menu) = (String::new(), String::new());
    for c in cats {
        let (me, name) = (c.slug == current.slug, esc(&c.name));
        write!(side, r#"<button type="button" data-k="{}"{}><span>{name}</span> <small>{}<span class="sr"> words</span></small></button>"#, c.slug, if me { " aria-current" } else { "" }, c.n)
            .unwrap();
        write!(menu, r#"<option value="{}"{}>{name} ({})</option>"#, c.slug, if me { " selected" } else { "" }, c.n).unwrap();
    }
    (side, menu)
}

/// The topic that is in the page itself. library.js (item, section) draws the same HTML for the other topics. Change both together.
fn first_topic(cat: &Cat, words: &[&Word], up: &str, pictures: bool) -> String {
    let mut items = String::new();
    for w in words {
        write!(
            items,
            r#"<a class="it" href="{up}{id}/" data-id="{id}"><div class="pic" data-art="{id}" style="aspect-ratio:{}">{}</div><b>{}</b><span>{}</span></a>"#,
            w.ar,
            if pictures { &w.svg } else { "" },
            esc(&w.term),
            w.s("def"),
            id = w.id
        )
        .unwrap();
    }
    format!(r#"<section data-k="{}"><div class="hd"><h2>{}</h2><span>{}</span></div><div class="items">{items}</div></section>"#, cat.slug, esc(&cat.name), words.len())
}

/// One word as HTML. `up` is the way to words/. library.js (entry) draws the same. Change both together.
fn entry(w: &Word, by_id: &ById, topic: &str, up: &str) -> String {
    let sec = |label: &str| format!(r#"<h3 class="sec">{}{label}</h3>"#, section_icon(label));
    let mut o = String::with_capacity(w.svg.len() + 6000);
    write!(o, r##"<article class="entry"><p class="in-topic"><a href="{up}#topic-{}">{}</a></p><h2 class="term">{}</h2><p class="def">{}</p>"##, w.c, esc(topic), esc(&w.term), w.s("def")).unwrap();
    if w.v.yes("aka") {
        write!(o, r#"<p class="aka">Also called: {}</p>"#, w.v.strs("aka").join(", ")).unwrap();
    }
    write!(
        o,
        r#"<div class="pic" data-art="{id}" style="aspect-ratio:{}">{}</div><p class="scen">{}</p><div class="say">{}<p>{}</p><button type="button" data-copy="{id}">Copy</button></div>"#,
        w.ar,
        w.svg,
        w.s("scenario"),
        sec("Say it like"),
        w.s("prompt"),
        id = w.id
    )
    .unwrap();
    if w.v.yes("details") {
        let li: String = w.v.strs("details").iter().map(|d| format!("<li>{d}</li>")).collect();
        write!(o, "<div>{}<ul>{li}</ul></div>", sec("Details to give")).unwrap();
    }
    let mut part = |label: &str, text: &str| write!(o, "<div>{}<p>{text}</p></div>", sec(label)).unwrap();
    if w.v.yes("catch") {
        part("The catch", w.s("catch"));
    }
    part("The long way, without the word", w.s("long"));
    if w.v.yes("choose") {
        part("When to use which", w.s("choose"));
    }
    if !w.rel.is_empty() {
        o += r#"<div class="rel">"#;
        for (name, some) in &w.rel {
            let all: String = some.iter().map(|i| format!(r#"<a href="{up}{i}/">{}</a>"#, esc(&by_id[i.as_str()].term))).collect();
            write!(o, "<h3>{name}</h3><p>{all}</p>").unwrap();
        }
        o += "</div>";
    }
    if let Some(s) = w.v.some("story") {
        let [text, source, url] = ["text", "source", "url"].map(|k| s.at(k).s());
        write!(o, r#"<div class="story">{}<p>{text}</p><p class="src">Source: <a href="{url}">{source}</a></p></div>"#, sec(story_heading(s.at("kind").s()))).unwrap();
    }
    o + "</article>"
}

/// The library page, cut at the places where the page of one word says something else. Every other byte is the same on all of them.
struct Mold {
    still: Vec<String>,
    gaps: Vec<Gap>,
    die: String,
}
#[derive(Clone, Copy, PartialEq)]
enum Gap {
    Art,
    About,
    Body,
    Side,
    Menu,
    List,
    Sheet,
}
impl Mold {
    fn new(library: &str) -> Mold {
        let die = re(r#"<svg class="die".*?</svg>"#).find(library).expect("the library has no die").as_str().to_string();
        let page = re(r#"(["'(])\.\./"#).replace_all(library, "$1../../").into_owned(); // one folder deeper
        // from, to, whether these two stay in the page, and what comes in between (nothing: it is only taken out)
        let cuts: [(&str, &str, bool, Option<Gap>); 9] = [
            ("</head>", "", true, Some(Gap::Art)),
            ("<!-- about this page", "<!-- /about this page -->\n", false, Some(Gap::About)),
            (r#"<body class="lib"#, "\"", true, Some(Gap::Body)),
            (r#"<nav id="l-index" aria-label="Jump to">"#, "</nav>", true, Some(Gap::Side)),
            (r#"<select id="l-jump">"#, "</select>", true, Some(Gap::Menu)),
            (r#"<main id="l-list" aria-busy="true">"#, "</main>", true, Some(Gap::List)),
            (r#"<aside id="l-pane" aria-label="Word""#, "</aside>", true, None),
            (r#"<dialog id="l-word" aria-label="Word"></dialog>"#, "", false, Some(Gap::Sheet)),
            ("<noscript>", "</noscript>\n", false, None),
        ];
        let mut found: Vec<(usize, usize, Option<Gap>, &str)> = vec![];
        for (from, to, stay, gap) in cuts {
            assert!(page.matches(from).count() == 1, "word page: {from} found {} times", page.matches(from).count());
            let a = page.find(from).unwrap();
            let end = a + from.len();
            let b = end + page[end..].find(to).unwrap_or_else(|| panic!("word page: {from} does not end"));
            found.push(match gap {
                Some(Gap::Art) => (a, a, gap, ""),
                None if stay => (end, b, gap, ">"),
                _ if stay => (end, b, gap, ""),
                _ => (a, b + to.len(), gap, ""),
            });
        }
        found.sort_by_key(|f| f.0);
        let (mut still, mut gaps, mut text, mut at) = (vec![], vec![], String::new(), 0);
        for (a, b, gap, instead) in found {
            text += &page[at..a];
            text += instead;
            at = b;
            if let Some(g) = gap {
                still.push(std::mem::take(&mut text));
                gaps.push(g);
            }
        }
        still.push(text + &page[at..]);
        Mold { still, gaps, die }
    }

    fn fill(&self, part: impl Fn(Gap, &mut String)) -> String {
        let mut o = String::with_capacity(self.still.iter().map(String::len).sum::<usize>() + 40_000);
        for (s, g) in self.still.iter().zip(&self.gaps) {
            o += s;
            part(*g, &mut o);
        }
        o + &self.still[self.gaps.len()]
    }
}

/// words/<id>/index.html: the library with this word already open, and a title, text and picture of its own for link previews and search engines.
#[allow(clippy::too_many_arguments)]
fn word_page(mold: &Mold, by_id: &ById, cat: &Cat, last: bool, list: &str, side: &str, menu: &str, in_order: &[&Word], i: usize) -> String {
    let w = in_order[i];
    let (id, n) = (&w.id, in_order.len());
    mold.fill(|gap, o| match gap {
        // fetches the pictures of its own topic early. On a phone the word covers them
        Gap::Art => writeln!(o, r#"<link rel="preload" href="../../{}" as="fetch" fetchpriority="low" crossorigin media="(min-width:641px)">"#, cat.art).unwrap(),
        Gap::About => {
            let (term, meaning, url) = (esc(&w.term), plain(w.s("def")), format!("{SITE_URL}words/{id}/"));
            write!(
                o,
                r#"<meta charset="utf-8">
<title>{term} · Speak Engineer</title>
<meta name="description" content="{meaning}">
<meta property="og:site_name" content="Speak Engineer">
<meta property="og:title" content="{term}">
<meta property="og:description" content="{meaning}">
<meta property="og:type" content="article">
<meta property="og:url" content="{url}">
<meta property="og:image" content="{SITE_URL}previews/{id}.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{term}, drawn">
<meta name="twitter:card" content="summary_large_image">
<link rel="canonical" href="{url}" data-root="{SITE_URL}words/">
"#
            )
            .unwrap()
        }
        Gap::Body => *o += if last { " own last" } else { " own" },
        Gap::Side => *o += side,
        Gap::Menu => *o += menu,
        Gap::List => *o += list,
        Gap::Sheet => {
            let turn = |k: i32, name: &str, arrow: &str| {
                let near = in_order[(i as i32 + k).rem_euclid(n as i32) as usize];
                let term = esc(&near.term);
                format!(r#"<a data-turn="{k}" href="../{}/" aria-label="{name} word: {term}"><i aria-hidden="true">{arrow}</i><span><small>{name}</small><b>{term}</b></span></a>"#, near.id)
            };
            write!(
                o,
                r#"<dialog id="l-word" aria-label="Word" open><div class="sheet"><div class="bar"><span>{} of {n}</span><button type="button" data-x aria-label="Close">×</button></div><div class="track">{}</div><nav class="turn" aria-label="Previous and next word">{}<button type="button" data-lucky aria-label="Surprise me">{}</button>{}</nav></div></dialog>"#,
                i + 1, entry(w, by_id, &cat.name, "../"), turn(-1, "Previous", "←"), mold.die, turn(1, "Next", "→")
            )
            .unwrap()
        }
    })
}

/// A text without its tags, safe inside an attribute.
fn plain(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(a) = rest.find('<') {
        let Some(b) = rest[a..].find('>') else { break };
        out += &rest[..a];
        rest = &rest[a + b + 1..];
    }
    esc(&unescape(&(out + rest)))
}

/// The page at the address of a retired word: it leads to the word that took its place.
fn forward(i: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Speak Engineer</title><meta name="robots" content="noindex"><meta name="color-scheme" content="light dark">
<link rel="canonical" href="{SITE_URL}words/{i}/"><meta http-equiv="refresh" content="0; url=../{i}/"></head>
<body><a href="../{i}/">This word moved</a></body></html>
"#
    )
}

const MANY: usize = 100; // "What's new" folds more new words than this,
const FEW: usize = 20; // more moved words than this,
const TEXTS: usize = 8; // and more changed texts than this (each one is long)

/// One entry of "What's new", and the file with the pictures behind its words: its name and the JSON in it.
fn change(e: &Entry, by_id: &ById) -> (String, Option<(String, String)>) {
    let (f, said) = (&e.facts, &e.said);
    let title = esc(&said.at("title").to_string());
    let Some(v) = &e.version else {
        let date = said.at("site").s();
        let li: String = said.at("changes").list().iter().map(|x| format!("<li>{}</li>", esc(&x.to_string()))).collect();
        return (
            format!(r#"<section class="site"><div class="when"><b>Website</b><time datetime="{date}">{}</time></div><div class="what"><h2>{title}</h2><ul>{li}</ul></div></section>"#, day(date)),
            None,
        );
    };
    let (new, redrawn): (Vec<&String>, Vec<&String>) = (e.new_words(), ids(&f.redrawn).collect());
    let here = |i: &str| by_id.contains_key(i);
    let term = |i: &str| esc(&f.words[i].term);
    let link = |i: &str, inside: &str| format!(r#"<a data-id="{i}" href="../{}">{inside}</a>"#, if here(i) { format!("words/{i}/") } else { String::new() });
    let names = |some: &[String]| some.iter().map(|i| link(i, &term(i))).collect::<String>();
    let page_link = |i: &str| if here(i) { format!(r#"<a href="../words/{i}/">{}</a>"#, term(i)) } else { format!("<span>{}</span>", term(i)) };
    let frame = |svg: &str| format!(r#"<div class="pic frame">{svg}</div>"#);
    let rows = |g: &history::Groups| {
        let each: String = g.iter().map(|(t, some)| format!(r#"<h4>{}</h4><div class="names">{}</div>"#, esc(t), names(some))).collect();
        format!(r#"<div class="rows">{each}</div>"#)
    };
    let counts: String = [
        (new.len(), "new word", "new words"),
        (redrawn.len(), "picture redrawn", "pictures redrawn"),
        (f.text.len(), "text changed", "texts changed"),
        (f.renamed.len(), "word renamed", "words renamed"),
        (f.moved.len(), "word moved", "words moved"),
        (f.retired.len(), "word retired", "words retired"),
    ]
    .iter()
    .filter(|c| c.0 > 0)
    .map(|(n, one, many)| format!("<span>{n} {}</span>", if *n == 1 { one } else { many }))
    .collect();
    let card = |i: &String| link(i, &format!("{}<b>{}</b><span>{}</span>", frame(&f.now[i]), term(i), f.words[i].def));
    let cards = |some: &[String]| format!(r#"<div class="cards">{}</div>"#, some.iter().map(card).collect::<String>());
    let fold = |label: &str, inside: &str| format!("<details><summary>{label}</summary>{inside}</details>");

    let mut body = format!(r#"<h2>{title}</h2><p class="sum">{}</p>"#, esc(&said.at("summary").to_string()));
    if let Some(t) = said.get("todo") {
        write!(body, r#"<div class="todo"><b>Do this once</b>{}</div>"#, esc(&t.to_string())).unwrap();
    }
    for (i, right) in said.at("corrections").map() {
        write!(body, r#"<div class="fix"><b>{}</b><span>Correction</span><p>If you learned this before v{v}, it was wrong. {}</p></div>"#, term(i), esc(&right.to_string())).unwrap();
    }
    let mut fresh = String::new();
    for (t, some) in &f.new_topics {
        let first = some.len().min(3);
        write!(fresh, r#"<h3>{}<small>New topic, {} words</small></h3>{}<div class="names">{}</div>"#, esc(t), some.len(), cards(&some[..first]), names(&some[first..])).unwrap();
    }
    if !f.added.is_empty() {
        let some: Vec<String> = ids(&f.added).cloned().collect();
        if f.new_topics.is_empty() {
            write!(fresh, r#"<div style="margin-top:28px">{}</div>"#, cards(&some[..some.len().min(3)])).unwrap();
        } else {
            write!(fresh, "<h3>Added to topics that were already there<small>{} words</small></h3>", some.len()).unwrap();
        }
        fresh += &rows(&f.added);
    }
    if new.len() > MANY {
        let some: Vec<String> = f.new_topics.iter().chain(&f.added).take(3).map(|t| t.1[0].clone()).collect();
        fresh = format!(r#"<div style="margin-top:28px">{}</div>{}"#, cards(&some), fold(&format!("See all {} new words, by topic", new.len()), &fresh));
    }
    body += &fresh;
    for (i, why) in said.at("show").map() {
        write!(
            body,
            r#"<div class="feat"><p><b>{}</b>{}</p><div class="ba"><figure><figcaption>Before</figcaption>{}</figure><figure><figcaption>Now</figcaption>{}</figure></div></div>"#,
            term(i),
            esc(&why.to_string()),
            frame(&f.before[i]),
            frame(&f.now[i])
        )
        .unwrap();
    }
    let texts: String = f.text.iter().map(|[i, part, was, now]| format!(r#"<div class="fix"><b>{}</b><span>{part}</span><p><del>{was}</del></p><p><ins>{now}</ins></p></div>"#, term(i))).collect();
    body += &if f.text.len() > TEXTS { fold(&format!("See all {} changed texts", f.text.len()), &texts) } else { texts };
    let retired = |[i, was]: &[String; 2]| {
        let to = RETIRED.iter().find(|r| r.0 == i).and_then(|r| r.1);
        esc(was) + &to.map_or(String::new(), |t| format!(" is now part of {}", page_link(t)))
    };
    let lists: [(&str, Vec<String>); 3] = [
        ("Renamed", f.renamed.iter().map(|[i, was, _]| format!("<del>{}</del> is now {}", esc(was), page_link(i))).collect()),
        ("Moved to another topic", f.moved.iter().map(|[i, was, now]| format!("{}: from {} to {}", page_link(i), esc(was), esc(now))).collect()),
        ("Retired", f.retired.iter().map(retired).collect()),
    ];
    for (head, items) in lists.iter().filter(|l| !l.1.is_empty()) {
        let ul = format!("<ul>{}</ul>", items.iter().map(|x| format!("<li>{x}</li>")).collect::<String>());
        body += &if items.len() > FEW { fold(&format!("{head} ({})", items.len()), &ul) } else { format!("<h3>{head}</h3>{ul}") };
    }
    if !f.retired.is_empty() {
        body += r#"<p class="sum">Anki keeps the cards of a retired word. To remove them, search for the word in Anki's browser and delete its note.</p>"#;
    }
    if !redrawn.is_empty() {
        let every = if redrawn.len() > 1 { format!("See all {} redrawn pictures, by topic", redrawn.len()) } else { "See the redrawn picture".into() };
        body += &fold(&every, &rows(&f.redrawn));
    }
    if let Some(t) = said.get("thanks") {
        write!(body, r#"<p class="sum">{}</p>"#, esc(&t.to_string())).unwrap();
    }
    let pictures = (!new.is_empty() || !redrawn.is_empty()).then(|| {
        let mut o = String::from("{");
        for i in new.iter().chain(&redrawn) {
            let w = &f.words[*i];
            if o.len() > 1 {
                o.push(',');
            }
            quote(i, &mut o);
            for (k, v) in [(":{\"term\":", &w.term), (",\"def\":", &w.def), (",\"topic\":", &w.topic), (",\"now\":", &f.now[*i])] {
                o += k;
                quote(v, &mut o);
            }
            write!(o, ",\"here\":{}", here(i)).unwrap();
            if let Some(svg) = f.before.get(*i) {
                o += ",\"before\":";
                quote(svg, &mut o);
            }
            if let Some(why) = said.at("show").get(i) {
                o += ",\"why\":";
                quote(&esc(&why.to_string()), &mut o);
            }
            o.push('}');
        }
        o + "}"
    });
    let pictures = pictures.map(|p| (hashed(&format!("changes/v{v}.json"), p.as_bytes()), p));
    let file = pictures.as_ref().map_or(String::new(), |p| format!(r#" data-art="{}""#, p.0));
    let html = format!(
        r#"<section id="v{}"{file}><div class="when"><b>v{v}</b><time datetime="{}">{}</time>{counts}<a href="{REPO_URL}/releases/tag/v{v}" rel="noopener">On GitHub</a></div><div class="what">{body}</div></section>"#,
        v.replace('.', "-"),
        f.date,
        day(&f.date)
    );
    (html, pictures)
}

fn sitemap(words: &[Word]) -> String {
    let all = ["", "words/", "changes/"].map(|p| format!("{SITE_URL}{p}")).into_iter().chain(words.iter().map(|w| format!("{SITE_URL}words/{}/", w.id)));
    let urls: String = all.map(|u| format!("<url><loc>{u}</loc></url>\n")).collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n")
}

/// CSS or JavaScript without the comments and blank lines. Only comments that start a line go, so no string can be hit.
/// The offline switch in the library says how much it downloads, as the server sends it: compressed. When site/offline.yaml says off, there is no switch.
fn offer(pages: Vec<String>, on: bool, files: &Files, saved: &[String]) -> Vec<String> {
    let size = |b: &[u8]| {
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
        std::io::Write::write_all(&mut z, b).unwrap();
        z.finish().unwrap().len()
    };
    let saved: HashSet<&str> = saved.iter().map(String::as_str).collect();
    let all: usize = files.todo.par_iter().filter(|f| saved.contains(f.0.as_str())).map(|f| size(&f.1)).sum::<usize>() + pages[..2].par_iter().map(|p| size(p.as_bytes())).sum::<usize>();
    let all = format!("{:.1}", all as f64 / 1e6);
    pages.into_iter().map(|p| if on { p.replace("__MEGABYTES__", &all) } else { re("(?s)<!-- offline -->.*?<!-- /offline -->\\n?").replace(&p, "").into_owned() }).collect()
}

fn slim(code: &str) -> String {
    let code = re(r"(?ms)^[ \t]*/\*.*?\*/[ \t]*\n?").replace_all(code, "");
    re(r"\n\s*\n").replace_all(&code, "\n").trim().to_string()
}
fn style(css: &str) -> String {
    format!("<style>\n{}\n</style>", slim(css))
}

/// site/phrases/: other ways to say each word, which only search reads.
fn phrases(root: &Path, topics: &[Topic]) -> String {
    let each: Vec<String> = topics
        .par_iter()
        .map(|t| {
            let name = format!("site/phrases/{}", t.file);
            assert!(root.join(&name).exists(), "{name} is missing: every topic needs search phrases, see site/README.md");
            let said = parse_yaml(&read(root, &name), &name);
            let (a, b): (HashSet<&str>, HashSet<&str>) = (said.map().iter().map(|p| p.0.as_str()).collect(), t.words.iter().map(|w| w.at("id").s()).collect());
            let odd: Vec<_> = a.symmetric_difference(&b).collect();
            assert!(odd.is_empty(), "{name}: these words need phrases, or are not in this topic: {odd:?}");
            let mut o = String::new();
            for (i, text) in said.map() {
                let (text, loose) = text.s().split_once('|').unwrap_or((text.s(), ""));
                let (each, loose): (Vec<&str>, Vec<&str>) = (text.split(';').map(str::trim).collect(), loose.split_whitespace().collect());
                let different = |l: &[&str]| l.iter().collect::<HashSet<_>>().len() == l.len();
                assert!((3..=8).contains(&each.len()) && each.iter().all(|p| !p.is_empty()) && different(&each), "{name}, {i}: give 3 to 8 different phrases, with a semicolon between them");
                assert!((5..=20).contains(&loose.len()) && different(&loose), "{name}, {i}: give 5 to 20 different loose words after a |, with spaces between them");
                write!(o, "{},", quoted(i) + ":" + &quoted(&format!("{}|{}", each.join(";"), loose.join(" ")))).unwrap();
            }
            o
        })
        .collect();
    format!("{{{}}}", each.concat().trim_end_matches(','))
}

/// words.json becomes words.3f9a1c2b4d.json: changed content gets a new name, so nothing can answer with an old copy.
fn hashed(name: &str, data: &[u8]) -> String {
    let (stem, ext) = name.rsplit_once('.').unwrap();
    format!("{stem}.{}.{ext}", fingerprint(data))
}

/// The files of the site. Their names are remembered in the order in which they came.
struct Files<'a> {
    out: &'a Path,
    names: Vec<(String, String)>,
    todo: Vec<(String, Vec<u8>)>,
}
impl Files<'_> {
    fn add(&mut self, name: &str, data: impl Into<Vec<u8>>) -> String {
        let data = data.into();
        let as_ = hashed(name, &data);
        self.names.push((name.into(), as_.clone()));
        self.todo.push((as_.clone(), data));
        as_
    }
    fn name(&self, name: &str) -> &str {
        &self.names.iter().find(|n| n.0 == name).unwrap_or_else(|| panic!("no file {name}")).1
    }
    /// Points the quoted or url() mentions of these files at their fingerprinted names.
    fn link(&self, text: String, names: &[&str]) -> String {
        names.iter().fold(text, |text, name| {
            let (mut out, mut done, mut n) = (String::with_capacity(text.len() + 100), 0, 0);
            for (i, _) in text.match_indices(name) {
                let before = text[..i].strip_suffix("../").unwrap_or(&text[..i]);
                if before.ends_with(['"', '\'', '(']) && text[i + name.len()..].starts_with(['"', '\'', ')']) {
                    out += &text[done..i];
                    out += self.name(name);
                    done = i + name.len();
                    n += 1;
                }
            }
            assert!(n > 0, "nothing links to {name}");
            out + &text[done..]
        })
    }
    /// Writes what is waiting, side by side.
    fn flush(&mut self) -> Vec<String> {
        let todo = std::mem::take(&mut self.todo);
        todo.par_iter().for_each(|(name, data)| save(self.out.join(name), data));
        todo.into_iter().map(|t| t.0).collect()
    }
}

fn manifest(files: &Files) -> String {
    let icon = |name: &str, size: i32, purpose: &str| map!["src" => files.name(&format!("icons/{name}")), "sizes" => format!("{size}x{size}"), "type" => "image/png", "purpose" => purpose];
    map![
        "id" => "/speak-engineer/", "name" => "Speak Engineer", "short_name" => "Speak Engineer", "lang" => "en",
        "description" => "The words engineers need to think clearly and be understood, drawn and explained.",
        "start_url" => "words/", "scope" => "./", "display" => "standalone", "background_color" => "#fffaf3", "theme_color" => "#fffaf3",
        "icons" => Val::List(vec![icon("icon-192.png", 192, "any"), icon("icon-512.png", 512, "any"), icon("maskable-512.png", 512, "maskable")]),
    ]
    .json()
}

/// Stops when a page shows a character that the fonts of the site were cut without, though the full font has it.
fn check_fonts(root: &Path, shown: &[&str]) {
    let all = parse_json(&read(root, "site/fonts/characters.json"));
    let used: HashSet<char> = shown.par_iter().map(|s| s.chars().filter(|c| !c.is_ascii()).collect::<HashSet<char>>()).reduce(HashSet::new, |a, b| a.union(&b).copied().collect());
    for (font, f) in all.map() {
        let (has, kept) = (f.at("has").s(), f.at("kept").s());
        let gone: String = has.chars().filter(|c| used.contains(c) && !kept.contains(*c)).collect();
        assert!(gone.is_empty(), "the site's copy of the font {font} misses {gone}. Cut it again: cargo run --release --features fonts -- fonts");
    }
}

/// Takes away what an earlier build left behind. download/ stays: the Pages workflow fills it first.
fn sweep(out: &Path, made: &HashSet<&str>, folders: &HashSet<&str>, at: &str) {
    let Ok(all) = fs::read_dir(out.join(at)) else { return };
    for f in all.map(|f| f.unwrap()) {
        let name = format!("{at}{}", f.file_name().to_str().unwrap());
        if f.file_type().unwrap().is_dir() {
            if name == "download" {
            } else if folders.contains(name.as_str()) {
                sweep(out, made, folders, &(name + "/"));
            } else {
                fs::remove_dir_all(f.path()).unwrap();
            }
        } else if !made.contains(name.as_str()) {
            fs::remove_file(f.path()).unwrap();
        }
    }
}

pub fn build(root: &Path, o: &Options) -> String {
    let topics = words::topics(root);
    let ((mut cats, words), (log, said)) = rayon::join(|| load(root, &topics), || rayon::join(|| history::load(root, &topics), || phrases(root, &topics)));
    let by_id: ById = words.iter().map(|w| (w.id.as_str(), w)).collect();
    for i in SWAP.iter().chain(STRIP).chain(WALL.iter().copied().flatten()) {
        assert!(by_id.contains_key(i), "front page ids not in the deck: {i}");
    }
    let bytes = |name: &str| fs::read(root.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mine = |name: &str| read(root, &format!("site/{name}"));

    // Files that others link to come first: a file's fingerprint has to cover the names inside it.
    let mut files = Files { out: &o.out, names: vec![], todo: vec![] };
    for f in ["inter.woff2", "bricolage.woff2"] {
        files.add(&format!("fonts/{f}"), bytes(&format!("site/fonts/{f}")));
    }
    for f in ["favicon.svg", "henry.jpg"] {
        files.add(f, bytes(&format!("site/{f}")));
    }
    files.add("search.js", slim(&mine("search.js")));
    let optional = root.join("site/offline.js").exists(); // a version from before it has to build too: its files stay on the site for a while (publish.rs)
    if optional {
        files.add("offline.js", slim(&mine("offline.js")));
    }
    files.add("wall.json", wall(&by_id).json());
    let in_order: Vec<&Word> = cats.iter().flat_map(|c| words.iter().filter(|w| w.c == c.slug)).collect(); // as in the list
    let of = |c: &Cat| -> Vec<&Word> { words.iter().filter(|w| w.c == c.slug).collect() };
    let drawn: Vec<(String, String)> = cats
        .par_iter()
        .map(|c| {
            let mut s = String::from("{");
            for w in of(c) {
                write!(s, "{}{}:", if s.len() > 1 { "," } else { "" }, quoted(&w.id)).unwrap();
                quote(&w.svg, &mut s);
            }
            s.push('}');
            (hashed(&format!("art/{}.json", c.slug), s.as_bytes()), s)
        })
        .collect();
    for (c, (name, data)) in cats.iter_mut().zip(drawn) {
        files.names.push((format!("art/{}.json", c.slug), name.clone()));
        files.todo.push((name.clone(), data.into_bytes()));
        c.art = name;
    }
    let text = words.par_iter().map(word_json).collect::<Vec<_>>().join(",");
    let list = cats.iter().map(|c| map!["slug" => &*c.slug, "name" => &*c.name, "n" => crate::val::Num::from(c.n), "art" => &*c.art].json()).collect::<Vec<_>>().join(",");
    files.add("words.json", format!("{{\"topics\":[{list}],\"words\":[{text}]}}"));
    files.add("phrases.json", said);
    let icons = Val::Map(SECTIONS.iter().map(|s| (s.0.into(), section_icon(s.0).into())).collect()).json();
    files.add("library.js", files.link(slim(&mine("library.js").replace("__ICONS__", &icons)), &["words.json", "phrases.json"]));
    files.add("changes.js", slim(&mine("changes.js")));
    files.add("app.js", slim(&mine("app.js")));
    let saves = |n: &str| [".js", ".json", ".woff2", ".svg", ".jpg"].iter().any(|e| n.ends_with(e));
    let offline: Vec<String> = files.names.iter().map(|n| n.1.clone()).filter(|n| saves(n) && !n.starts_with("changes")).collect(); // everything that is saved on a device: the library and the front page
    let (changes, pictures): (Vec<String>, Vec<Option<(String, String)>>) = log.par_iter().map(|e| change(e, &by_id)).unzip();
    files.todo.extend(pictures.into_iter().flatten().map(|(name, p)| (name, p.into_bytes())));
    let changes = changes.join("\n").replacen("</section>", "</section><script>drawn()</script>", 1);
    for f in ["apple-180.png", "icon-192.png", "icon-512.png", "maskable-512.png"] {
        files.add(&format!("icons/{f}"), bytes(&format!("site/icons/{f}")));
    }
    files.todo.push(("manifest.webmanifest".into(), manifest(&files).into_bytes()));
    files.todo.push(("og.png".into(), bytes("site/og.png")));

    let partials = mine("partials.html");
    let part = |k: &str| {
        let (_, rest) = partials.split_once(&format!("<!-- {k} -->\n")).unwrap_or_else(|| panic!("partials.html has no {k}"));
        rest.split_once(&format!("\n<!-- /{k} -->")).unwrap().0
    };
    let (side, menu) = topic_index(&cats, &cats[0]);
    let first = of(&cats[0]);
    let logo = mine("favicon.svg").trim().replace("<svg ", r#"<svg width="36" height="36" aria-hidden="true" "#);
    let count = {
        let n = words.len().to_string();
        let from = n.len() % 3;
        let mut s = n[..from].to_string();
        n[from..].as_bytes().chunks(3).for_each(|c| s += &format!("{}{}", if s.is_empty() { "" } else { "," }, std::str::from_utf8(c).unwrap()));
        s
    };
    let (css, art_rules) = (mine("site.css"), art_css(root));
    let (library_css, changes_css, first_js) = (style(&mine("library.css")), style(&mine("changes.css")), slim(&mine("first.js")));
    let (topic, word) = (first_topic(&cats[0], &first, "", true), entry(first[0], &by_id, &cats[0].name, ""));
    let (download, attr) = if o.apkg.is_empty() { (format!("{REPO_URL}/releases/latest"), "") } else { (format!("download/{}", o.apkg), "download") };
    let names = [("index.html", ""), ("words/index.html", "../"), ("changes/index.html", "../"), ("404.html", "")];
    let pages: Vec<String> = names
        .par_iter()
        .map(|&(name, up)| {
            let mut page = mine(name);
            if name == "index.html" {
                page = front_page(&by_id, &page);
            }
            let library = name == "words/index.html";
            for (k, v) in [
                ("__HEAD__", part("head")),
                ("__CSS__", &style(&(css.replace("url(\"", &format!("url(\"{up}")) + &art_rules))),
                ("__LIBRARY_CSS__", &library_css),
                ("__CHANGES_CSS__", &changes_css),
                ("__CHANGES__", &changes),
                ("__FIRST_JS__", &first_js),
                ("__FIRST_TOPIC__", &topic),
                ("__INDEX__", &side),
                ("__JUMP__", &menu),
                ("__FIRST_WORD__", &word),
                ("__FIRST_ID__", &first[0].id),
                ("__LOGO__", &logo),
                ("__THEME__", part("theme")),
                ("__FOOT__", part("foot")),
                ("__ROOT__", up),
                ("__FIT__", if library { ", viewport-fit=cover" } else { "" }),
                ("__NOTE__", &words::note(root, if library { "library" } else { "front-page-and-deck" }).replace("<a ", r#"<a target="_blank" "#)),
                ("__VERSION__", &o.version),
                ("__N_WORDS__", &count),
                ("__DOWNLOAD__", &download),
                ("__DOWNLOAD_ATTR__", attr),
                ("__REPO__", REPO_URL),
                ("__SITE_URL__", SITE_URL),
                ("__BASE__", BASE),
            ] {
                if page.contains(k) {
                    page = page.replace(k, v);
                }
            }
            for m in re("__[A-Z_]+__").find_iter(&page) {
                assert!(["__BUILD__", "__MEGABYTES__", PLACEHOLDER].contains(&m.as_str()), "unfilled placeholder in {name}: {}", m.as_str());
            }
            let mut to = vec!["favicon.svg", "fonts/inter.woff2", "fonts/bricolage.woff2", "icons/apple-180.png", "app.js"];
            if page.contains("henry.jpg") {
                to.push("henry.jpg");
            }
            to.extend(match name {
                "words/index.html" => if optional { &["search.js", "offline.js", "library.js"][..] } else { &["search.js", "library.js"] },
                "changes/index.html" => &["changes.js"],
                "index.html" => &["wall.json"],
                _ => &[],
            });
            files.link(page, &to)
        })
        .collect();
    let shown: Vec<&str> = pages.iter().map(String::as_str).chain([text.as_str()]).chain(words.iter().map(|w| w.svg.as_str())).collect();
    check_fonts(root, &shown);

    // The build's name changes when anything on the site does: the pages hold the names of all other files.
    let switch = mine("offline.yaml");
    let on = match switch.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).collect::<Vec<_>>()[..] {
        ["offline: on"] => true,
        ["offline: off"] => false,
        _ => panic!("site/offline.yaml: write offline: on, or offline: off"),
    };
    let pages = offer(pages, on, &files, &offline);
    let sw = slim(&mine(if on { "sw.js" } else { "sw-off.js" })); // always at the address sw.js, where browsers look for the next one
    let build = fingerprint((sw.clone() + &pages.concat()).as_bytes());
    let mut saved: Vec<(String, Val)> = vec![];
    let pages: Vec<String> = pages.par_iter().map(|p| p.replace("__BUILD__", &build)).collect();
    for ((name, _), page) in names.iter().zip(&pages) {
        files.todo.push((name.to_string(), page.clone().into_bytes()));
        if !["404.html", "changes/index.html"].contains(name) {
            let folder = name.strip_suffix("index.html").unwrap();
            saved.push((folder.into(), files.add(&format!("{folder}offline.html"), page.clone()).into()));
        }
    }
    files.todo.push(("sitemap.xml".into(), sitemap(&words).into_bytes()));
    // A single file that is not there would stop every browser from saving this version.
    let there: HashSet<&str> = files.todo.iter().map(|f| f.0.as_str()).collect();
    for f in saved.iter().map(|s| s.1.s()).chain(offline.iter().map(String::as_str)) {
        assert!(there.contains(f), "sw.js saves {f}, which is not on the site");
    }
    let keep = Val::List(saved.iter().map(|s| s.1.clone()).chain(offline.into_iter().map(Val::from)).collect());
    files.todo.push(("sw.js".into(), sw.replace("__BUILD__", &build).replace("__PAGES__", &Val::Map(saved).json()).replace("__FILES__", &keep.json()).into_bytes()));
    files.todo.push((".nojekyll".into(), vec![]));
    for (was, now) in RETIRED {
        if let Some(now) = now {
            files.todo.push((format!("words/{was}/index.html"), forward(now).into_bytes()));
        }
    }

    // One page per word. The pictures that chats show with them come from previews.rs.
    let mold = Mold::new(&pages[1]);
    let around: HashMap<&str, (usize, String, (String, String))> =
        cats.par_iter().enumerate().map(|(k, c)| (c.slug.as_str(), (k, first_topic(c, &of(c), "../", false), topic_index(&cats, c)))).collect();
    let (mut made, _) = rayon::join(
        || files.flush(),
        || {
            (0..in_order.len()).into_par_iter().for_each(|i| {
                let w = in_order[i];
                let (k, list, (side, menu)) = &around[w.c.as_str()];
                let page = word_page(&mold, &by_id, &cats[*k], *k == cats.len() - 1, list, side, menu, &in_order, i);
                save(o.out.join("words").join(&w.id).join("index.html"), page.as_bytes());
            })
        },
    );
    made.extend(words.iter().map(|w| format!("words/{}/index.html", w.id)));
    let folders: HashSet<&str> = made.iter().flat_map(|m| m.match_indices('/').map(|(i, _)| &m[..i])).collect();
    sweep(&o.out, &made.iter().map(String::as_str).collect(), &folders, "");
    let said = format!("{}: {} words in {} topics, version {}, download -> {}", o.out.display(), words.len(), cats.len(), o.version, if o.apkg.is_empty() { "Releases" } else { &o.apkg });
    std::mem::forget((by_id, around, log, pages, mold)); // the program ends here: giving back this much memory piece by piece only takes time
    std::mem::forget((words, topics));
    said
}
