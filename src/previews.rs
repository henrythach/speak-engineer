//! Draws the link-preview pictures (1200 x 630) of the words: what Slack, iMessage, and others show when a word is shared.
//!
//!     speak previews debounce circuit-breaker   # -> site/_previews/<id>.png
//!     speak previews                            # every word
//!     speak previews --cache <folder>           # every word, but draws only those that are not in the folder yet
//!
//! With `--count` it draws nothing, and says how many still have to be drawn: without any, a workflow does not have to install a browser.
//!
//! A preview is a still picture. It shows the illustration as people with reduced motion see it, unless parts that take turns would then lie on top of
//! each other. In that case it shows the clearest moment of the animation (js/hold.js). Chats shrink it to about 360 px wide. That is why the drawing
//! gets nearly all the room and the definition is left out: chats print it as text above or below the picture.
use crate::browser::{Browser, VERSION, v};
use crate::screens::base64;
use crate::text::{esc, hex};
use crate::val::Val;
use crate::words::{self, names, save};
use crate::{art, logo, obj};
use rayon::prelude::*;
use sha2::Digest;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const W: i64 = 1200;
const H: i64 = 630;
const HOLD: &str = include_str!("js/hold.js");

/// Pictures whose point is only clear at one moment, as a part of the loop (0 to 1). Found by looking at every preview.
pub const AT: &[(&str, f64)] = &[
    // a highlight that spreads: show it near the end
    ("breadth-first-search", 0.42), ("trie", 0.45),
    // one of two states is the word
    ("active-state", 0.5), ("crossfade", 0.42), ("rubber-banding", 0.35),
    // removal is the lesson: the part is gone and its outline is left
    ("blue-green-deployment", 0.75), ("bus-factor", 0.8), ("cattle-not-pets", 0.8), ("compaction", 0.8), ("container-orchestration", 0.8), ("crypto-shredding", 0.8), ("force-push", 0.7),
    ("git-reset", 0.8), ("hedging", 0.8), ("immutable-infrastructure", 0.8), ("orphaned-record", 0.8), ("price-elasticity", 0.8), ("remove-dead-code", 0.8),
    ("soft-delete", 0.8), ("throwaway-prototype", 0.7), ("tree-shaking", 0.8), ("undo-window", 0.5), ("write-skew", 0.8),
    // what is sent is the lesson: halfway its arrow
    ("consensus", 0.9), ("service-worker", 0.08), ("crdt", 0.22), ("build-artifact", 0.5), ("lakehouse", 0.2),
    // things that move: where they are furthest apart
    ("batching", 0.35), ("big-o-notation", 0.7),
    ("anticipation", 0.20), ("churn", 0.45), ("autonomy-level", 0.4), ("compositor-friendly-properties", 0.29), ("damping", 0.16), ("delta-time", 0.29), ("duration", 0.18),
    ("ease-in", 0.27), ("ease-out", 0.24), ("easing-curve", 0.18), ("fill-mode", 0.41), ("first-mover-advantage", 0.62), ("follow-through", 0.20), ("frame-rate", 0.29),
    ("interruptible-animation", 0.25), ("iterator-pattern", 0.35), ("jank", 0.29), ("keyframe", 0.21), ("knockback", 0.35), ("lerp", 0.2), ("livelock", 0.25),
    ("parallax", 0.5), ("magnetism", 0.25), ("momentum-scrolling", 0.28), ("overshoot", 0.25), ("ping-pong-loop", 0.25), ("render-interpolation", 0.16),
    ("round-trip-time", 0.45), ("scroll-snapping", 0.15), ("smooth-scrolling", 0.45), ("spring-physics", 0.18), ("squash-and-stretch", 0.44), ("stagger", 0.2),
];

fn css(root: &Path) -> String {
    let font = |f: &str| base64(&std::fs::read(root.join("media").join(f)).unwrap_or_else(|e| panic!("media/{f}: {e}")));
    format!(
        r#"@font-face{{font-family:Inter;src:url(data:font/woff2;base64,{}) format("woff2");font-weight:100 900}}
@font-face{{font-family:Bricolage;src:url(data:font/woff2;base64,{}) format("woff2");font-weight:800}}
*{{box-sizing:border-box;margin:0}}
body{{width:{W}px;height:{H}px;padding:32px;display:flex;flex-direction:column;gap:24px;background:#1d4ed8;color:#fff;font-family:Inter}}
.pic{{flex:1;min-height:0;border-radius:24px;overflow:hidden;background:{}}}
.pic svg{{display:block;width:100%;height:100%}}
.word{{display:flex;align-items:center;gap:32px;padding:0 12px 4px}}
.word div{{flex:1}}
h1{{font:800 88px/1 Bricolage;letter-spacing:-.015em;text-wrap:balance}}
h1.long{{font-size:58px}}
p{{font-weight:500;font-size:34px;line-height:1.2;margin-top:4px;color:#dbe6fd}}
.logo{{flex:none;width:104px;height:104px;margin:-10px 0}}"#,
        font("_inter.woff2"),
        font("_bricolage.woff2"),
        art::BG
    )
}

fn body(term: &str, svg: &str) -> String {
    // "BATNA (best alternative to ...)": the part in brackets goes on a smaller line of its own
    let (name, extra) = term.strip_suffix(')').and_then(|t| t.split_once(" (")).map_or((term, ""), |(a, b)| (a, b));
    let long = if name.chars().count() > 24 { r#" class="long""# } else { "" };
    let extra = if extra.is_empty() { String::new() } else { format!("<p>{}</p>", esc(extra)) };
    format!(r#"<div class="pic">{svg}</div><div class="word"><div><h1{long}>{}</h1>{extra}</div><svg class="logo" viewBox="0 0 64 64">{}</svg></div>"#, esc(name), logo::mark("#1d4ed8"))
}

struct Word<'a> {
    id: &'a str,
    term: &'a str,
    svg: String,
    name: String,
}

/// Draws some of them, and gives the ones that were stopped at a clearer moment.
fn draw(root: &Path, some: &[&Word], out: &Path) -> Vec<String> {
    let (next, held, css) = (AtomicUsize::new(0), Mutex::new(vec![]), css(root));
    std::thread::scope(|s| {
        for _ in 0..some.len().div_ceil(8).min(std::thread::available_parallelism().map_or(4, |n| n.get())) {
            s.spawn(|| {
                let browser = Browser::launch("chromium", &[]);
                let page = browser.page(obj! {"viewport": obj! {"width": W, "height": H}, "reducedMotion": "no-preference"});
                page.html(&format!("<style>{css}</style>"));
                while let Some(w) = some.get(next.fetch_add(1, Ordering::Relaxed)) {
                    page.with("html => { document.body.innerHTML = html; return document.fonts.ready.then(() => 0) }", body(w.term, &w.svg));
                    let over = page.is(&format!("document.documentElement.scrollHeight > {H} || [...document.querySelectorAll('h1,p')].some(e => e.scrollWidth > e.clientWidth)"));
                    assert!(!over, "{}: the word does not fit", w.id);
                    let at = AT.iter().find(|a| a.0 == w.id).map_or(Val::Null, |a| v(a.1));
                    let at = page.with(HOLD, at);
                    if !matches!(at, Val::Null) {
                        held.lock().unwrap().push(format!("{} ({:.1} s)", w.id, at.f() / 1000.0));
                    }
                    save(out.join(format!("{}.png", w.id)), &page.shot(false, ""));
                }
                browser.close();
            });
        }
    });
    let mut held = held.into_inner().unwrap();
    held.sort();
    held
}

pub fn run(root: &Path, ids: &[String], out: &Path, cache: Option<&Path>, count: bool) -> String {
    let mut same = sha2::Sha256::new();
    for part in [include_str!("previews.rs"), include_str!("logo.rs"), HOLD, VERSION] {
        same.update(part);
    }
    for f in ["media/_inter.woff2", "media/_bricolage.woff2"] {
        same.update(std::fs::read(root.join(f)).unwrap_or_else(|e| panic!("{f}: {e}")));
    }
    let topics = words::topics(root);
    let all: Vec<&Val> = topics.iter().flat_map(|t| &t.words).collect();
    let known: HashSet<&str> = all.iter().map(|w| w.at("id").s()).collect();
    for i in ids.iter().map(String::as_str).chain(AT.iter().map(|a| a.0)) {
        assert!(known.contains(i), "there is no word {i}");
    }
    // the name in the cache changes when anything the picture is made from does
    let every: Vec<Word> = all
        .par_iter()
        .filter(|w| ids.is_empty() || ids.iter().any(|i| w.is("id", i)))
        .map(|w| {
            let (id, term, mut h) = (w.at("id").s(), w.at("term").s(), same.clone());
            let svg = art::render(id, w.at("art"), w.text("alt", term), None);
            h.update(term);
            h.update(&svg);
            Word { id, term, svg, name: hex(&h.finalize()[..10]) + ".png" }
        })
        .collect();
    std::fs::create_dir_all(out).unwrap();
    let mut kept: HashSet<String> = HashSet::new();
    if let Some(cache) = cache {
        std::fs::create_dir_all(cache).unwrap();
        kept = names(cache, "").into_iter().collect();
        every.par_iter().filter(|w| kept.contains(&w.name)).for_each(|w| {
            std::fs::copy(cache.join(&w.name), out.join(format!("{}.png", w.id))).unwrap();
        });
        let used: HashMap<&str, ()> = every.iter().map(|w| (w.name.as_str(), ())).collect();
        kept.iter().filter(|f| ids.is_empty() && !used.contains_key(f.as_str())).for_each(|f| std::fs::remove_file(cache.join(f)).unwrap());
    }
    let todo: Vec<&Word> = every.iter().filter(|w| !kept.contains(&w.name)).collect();
    if count {
        return todo.len().to_string();
    }
    let held = draw(root, &todo, out);
    if let Some(cache) = cache {
        todo.par_iter().for_each(|w| {
            std::fs::copy(out.join(format!("{}.png", w.id)), cache.join(&w.name)).unwrap(); // only what passed gets here
        });
    }
    format!("{}: {} previews, {} of them drawn now, {} of those stopped at a clearer moment: {}", out.display(), every.len(), todo.len(), held.len(), held.join(", "))
}
