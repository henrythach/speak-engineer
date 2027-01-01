//! The text and the picture of a GitHub release, from changelog.yaml and history/.
//!
//!     speak notes          # the version in VERSION -> dist/notes-v1.7.md and dist/changes-v1.7.png
//!
//! release.yml runs this. On a pull request with a new version, both files are in the "release-notes" artifact of the run.
//! GitHub can't play the pictures side by side, so the notes show a still and link to the "What's new" page of the site.
use crate::browser::{Browser, Page, VERSION};
use crate::history::{Entry, Groups, ids, load};
use crate::screens::{base64, picture};
use crate::text::{esc, hex};
use crate::val::Val;
use crate::words::{RETIRED, Topic, save, topics, version};
use crate::{obj, rx};
use image::RgbImage;
use sha2::Digest;
use std::path::Path;

const REPO: &str = "https://github.com/henrythach/speak-engineer";
const SITE: &str = "https://henrythach.com/speak-engineer/";
/// How much of a picture has to change, as a share of what is drawn in it, before a reader sees it at a glance.
const DIFFER: f64 = 0.25;
/// Where before and after are stopped, in ms: old pictures often had something missing half way.
const MOMENT: i64 = 2600;
/// What GitHub takes, in characters.
const LONGEST: usize = 125_000;

/// Text that Markdown leaves alone.
fn plain(s: &str) -> String {
    rx!(r"([\\`*_\[\]<>~|])").replace_all(s, r"\$1").into_owned()
}
/// The same for text from words/, which may hold <b> and <i>.
fn prose(s: &str) -> String {
    rx!(r"([\\`*_\[\]~|])").replace_all(s, r"\$1").into_owned()
}
fn commas(n: usize) -> String {
    let s = n.to_string();
    s.char_indices().map(|(i, c)| if i > 0 && (s.len() - i) % 3 == 0 { format!(",{c}") } else { c.to_string() }).collect()
}

/// The new words in the picture: up to nine, spread over the new topics.
fn featured(e: &Entry) -> Vec<&String> {
    let f = &e.facts;
    let groups = if f.new_topics.is_empty() { &f.added } else { &f.new_topics };
    let mut some: Vec<&String> = (0..9).flat_map(|k| groups.iter().filter_map(move |g| g.1.get(k))).take(9).collect();
    let order = e.new_words();
    some.sort_by_key(|i| order.iter().position(|o| o == i));
    some
}
fn shown(e: &Entry) -> Vec<&String> {
    e.said.at("show").map().iter().map(|s| &s.0).collect()
}

/// The text of the release. `brief` only names the words whose text changed; the "What's new" page shows how.
fn notes(e: &Entry, before: &str, todos: &[&str], size: (usize, usize), brief: bool) -> String {
    let (f, version) = (&e.facts, e.version.as_deref().unwrap());
    let (name, page) = (format!("v{version}"), format!("{SITE}changes/#v{}", version.replace('.', "-")));
    let term = |i: &str| f.words[i].term.as_str();
    let link = |i: &str| format!("[{}]({SITE}words/{i}/)", plain(term(i)));
    let links = |some: &[String]| some.iter().map(|i| link(i)).collect::<Vec<_>>().join(", ");
    let picture = |alt: &str| format!(r#"<img src="{REPO}/releases/download/{name}/changes-{name}.png" alt="{}" width="100%">"#, esc(alt));
    let terms = |some: &[&String]| some.iter().map(|i| term(i)).collect::<Vec<_>>().join(", ");
    let several = |n: usize| if n > 1 { "s" } else { "" };
    let count = |g: &Groups| ids(g).count();
    let by_topic = |g: &Groups| g.iter().map(|(t, some)| format!("- **{}** ({}): {}", plain(t), some.len(), links(some))).collect::<Vec<_>>().join("\n");
    let (show, fixed) = (e.said.at("show").map(), e.said.at("corrections").map());
    let mut out = vec![format!("**{}.** {}", plain(e.said.at("title").s()), plain(e.said.at("summary").s()))];
    if let Some(todo) = e.said.some("todo") {
        out.push(format!("> [!IMPORTANT]\n> {}", plain(todo.s())));
    }
    if !fixed.is_empty() {
        let all: Vec<String> = fixed.iter().map(|(i, t)| format!("- **{}:** if you learned this before {name}, it was wrong. {}", link(i), plain(t.s()))).collect();
        out.extend(["## Corrections".into(), all.join("\n")]);
    }
    let new = e.new_words().len();
    if new > 0 {
        out.push(format!("## {new} new word{}", several(new)));
        if show.is_empty() {
            out.push(picture(&format!("Some of the new words, drawn: {}", terms(&featured(e)))));
        }
        out.extend(f.new_topics.iter().map(|(t, some)| format!("**{}** (new topic, {}): {}", plain(t), some.len(), links(some))));
        if !f.added.is_empty() {
            if !f.new_topics.is_empty() {
                out.push("**Added to topics that were already there**".into());
            }
            out.push(f.added.iter().map(|(t, some)| format!("- **{}:** {}", plain(t), links(some))).collect::<Vec<_>>().join("\n"));
        }
    }
    let redrawn = count(&f.redrawn);
    if redrawn > 0 {
        out.push(format!("## {redrawn} picture{} redrawn", several(redrawn)));
        if !show.is_empty() {
            out.push(picture(&format!("Before and now: {}", terms(&shown(e)))));
            out.push(show.iter().map(|(i, t)| format!("- **{}:** {}", link(i), plain(t.s()))).collect::<Vec<_>>().join("\n"));
        }
        out.push(format!("<details>\n<summary>All redrawn pictures, by topic</summary>\n\n{}\n\n</details>", by_topic(&f.redrawn)));
    }
    if !f.text.is_empty() && brief {
        let some = crate::check::once(f.text.iter().map(|t| t[0].clone()).collect());
        out.push("## Changed text".into());
        out.push(format!("{} words read differently. [See each one before and after]({page}).", some.len()));
        out.push(format!("<details>\n<summary>All words with changed text</summary>\n\n{}\n\n</details>", links(&some)));
    } else if !f.text.is_empty() {
        out.push("## Changed text".into());
        out.push(f.text.iter().map(|[i, part, was, now]| format!("- **{}**, {}: <del>{}</del> {}", link(i), part.to_lowercase(), prose(was), prose(now))).collect::<Vec<_>>().join("\n"));
    }
    let mut other: Vec<String> = f.renamed.iter().map(|[i, was, _]| format!("- **Renamed:** {} is now {}", plain(was), link(i))).collect();
    other.extend(f.moved.iter().map(|[i, a, b]| format!("- **Moved:** {}, from {} to {}", link(i), plain(a), plain(b))));
    other.extend(f.retired.iter().map(|[i, was]| {
        let instead = RETIRED.iter().find(|r| r.0 == i).and_then(|r| r.1).map_or(String::new(), |w| format!(", now part of {}", link(w)));
        format!("- **Retired:** {}{instead}. Anki keeps its cards until you delete the note.", plain(was))
    }));
    if !other.is_empty() {
        out.extend(["## Other words".into(), other.join("\n")]);
    }
    if let Some(thanks) = e.said.some("thanks") {
        out.push(plain(thanks.s()));
    }
    out.push("## Install or update".into());
    out.push("Download the `.apkg` file below and open it with Anki. Coming from an older version? Your cards are updated in place: no duplicates, and your review history is kept.".into());
    out.push("Anki replaces everything else on an updated note, so first copy out anything you typed in MyNotes and any tags you added.".into());
    out.extend(todos.iter().map(|t| plain(t)));
    let compare = if before.is_empty() { String::new() } else { format!(" · [Everything that changed in the code]({REPO}/compare/v{before}...{name})") };
    out.push(format!("{} words in {} topics. [See this update with moving pictures]({page}){compare}", commas(size.0), size.1));
    out.join("\n\n") + "\n"
}

/// The text of the version in VERSION, or a shorter one when it is too long for GitHub.
pub fn text(all: &[Entry], topics: &[Topic]) -> String {
    let versions: Vec<&Entry> = all.iter().filter(|e| e.version.is_some()).collect();
    let before = versions.get(1).and_then(|e| e.version.as_deref()).unwrap_or("");
    let todos: Vec<&str> = versions[1..].iter().filter_map(|e| e.said.some("todo")).map(Val::s).collect(); // for people who skipped a version
    let size = (topics.iter().map(|t| t.words.len()).sum(), topics.len());
    let good = [false, true].into_iter().map(|brief| notes(versions[0], before, &todos, size, brief)).find(|t| t.chars().count() < LONGEST);
    good.unwrap_or_else(|| panic!("GitHub takes at most 125,000 characters, and these notes have more, also when they only name the words whose text changed"))
}

const STOP: &str = "at => document.fonts.ready.then(() => document.getAnimations().forEach(a => { a.pause(); a.currentTime = at; }))";

/// The same for the picture of a release, but a drawing that fills in step by step stops where most of it is drawn, not with half of its steps faint.
const FULLEST: &str = r#"async at => {
  await document.fonts.ready;
  for (const svg of document.querySelectorAll("svg")) {
    const moving = svg.getAnimations({ subtree: true }), parts = [...svg.querySelectorAll("text, rect, circle, ellipse, path, line, polygon")];
    const stop = t => moving.forEach(a => { a.pause(); a.currentTime = t; });
    const drawn = t => { stop(t); return parts.reduce((sum, e) => { let o = 1; for (; e !== svg; e = e.parentNode) o *= getComputedStyle(e).opacity; return sum + o; }, 0); };
    const loop = Math.max(0, ...moving.map(a => a.effect.getTiming().duration));
    let best = at, most = drawn(at) + .5;
    for (let m = 1; m < 24; m++) { const t = loop * m / 24, d = drawn(t); if (d > most) [best, most] = [t, d]; }
    stop(best);
  }
}"#;

/// The brightness of every dot, as an eye sees it, and how wide and high the picture is.
fn grays(p: &RgbImage) -> (Vec<u8>, usize, usize) {
    (p.pixels().map(|c| ((c[0] as u32 * 19595 + c[1] as u32 * 38470 + c[2] as u32 * 7471 + 0x8000) >> 16) as u8).collect(), p.width() as usize, p.height() as usize)
}
/// The words under `show` whose before and after look the same: a reader would search for a difference that is hardly there.
pub fn alike(e: &Entry, page: &Page) -> Vec<String> {
    let drawn = |svg: &str, at: i64| {
        page.size(340, 260);
        page.html(&format!("<style>*{{margin:0}}svg{{display:block;width:340px}}</style>{svg}"));
        page.size(340, page.rect("svg").h.round() as i64);
        page.with(STOP, at);
        grays(&picture(&page.shot(false, "")))
    };
    let share = |i: &str, at: i64| {
        let (was, now) = (drawn(&e.facts.before[i], at), drawn(&e.facts.now[i], at));
        let paper = now.0[2 * now.1 + now.1 / 2];
        let dot = |p: &(Vec<u8>, usize, usize), x: usize, y: usize| if x < p.1 && y < p.2 { p.0[y * p.1 + x] } else { 0 };
        let (mut differs, mut marks) = (0, 0);
        for y in 0..was.2.max(now.2) {
            for x in 0..was.1.max(now.1) {
                let n = dot(&now, x, y);
                differs += (dot(&was, x, y).abs_diff(n) >= 40) as usize;
                marks += (paper.abs_diff(n) >= 40) as usize;
            }
        }
        differs as f64 / marks.max(1) as f64
    };
    shown(e).into_iter().filter(|i| [MOMENT, 5000].iter().any(|at| share(i, *at) < DIFFER)).cloned().collect()
}
/// Stops when a before and after under `show` look the same.
pub fn compared(e: &Entry, browser: &Browser) {
    if shown(e).is_empty() {
        return;
    }
    let page = browser.page(obj! {"viewport": obj! {"width": 340, "height": 260}});
    let same = alike(e, &page);
    page.close();
    assert!(same.is_empty(), "changelog.yaml, {}: before and after look nearly the same for {}. Show words that differ at a glance", e.version.as_deref().unwrap(), same.join(", "));
}

/// The before and after pictures of `show`, or else some of the new words. Nothing when there is nothing to show.
fn page(e: &Entry, root: &Path) -> Option<String> {
    let (label, f) = (|i: &str| esc(&e.facts.words[i].term), &e.facts);
    let show = shown(e);
    let cells: String = if !show.is_empty() {
        show.iter().map(|i| format!("<div><p>{}, before</p>{}</div><div><p class='now'>now</p>{}</div>", label(i), f.before[*i], f.now[*i])).collect()
    } else {
        featured(e).iter().map(|i| format!("<div>{}<p>{}</p></div>", f.now[*i], label(i))).collect()
    };
    let font = base64(&std::fs::read(root.join("media/_inter.woff2")).unwrap());
    let css = format!(
        "@font-face{{font-family:Inter;src:url(data:font/woff2;base64,{font}) format(\"woff2\");font-weight:100 900}}*{{box-sizing:border-box;margin:0}}body{{display:grid;grid-template-columns:repeat({},1fr);gap:20px;padding:24px;background:#fffaf3;color:#1c1917;font:600 17px/1.3 Inter}}svg{{display:block;width:100%}}p{{margin:6px 0}}.now{{color:#1d4ed8}}",
        if show.is_empty() { 3 } else { 2 }
    );
    (!cells.is_empty()).then(|| format!("<style>{css}</style>{cells}"))
}

pub fn run(root: &Path) -> String {
    let (name, topics) = (version(root), topics(root));
    let all = load(root, &topics);
    let e = all.iter().find(|e| e.version.is_some()).unwrap();
    let out = root.join("dist");
    save(out.join(format!("notes-v{name}.md")), text(&all, &topics).as_bytes());
    let said = format!("dist/notes-v{name}.md");
    let Some(html) = page(e, root) else { return said };
    let file = out.join(format!("changes-v{name}.png"));
    // the picture of a version that did not change is still right
    let mut key = sha2::Sha256::new();
    for part in [&html, include_str!("release.rs"), VERSION] {
        key.update(part);
    }
    let (key, mark) = (hex(&key.finalize()[..16]), root.join("target/measured/notes"));
    let kept = mark.with_extension("png");
    if std::fs::read_to_string(&mark).is_ok_and(|k| k == key) && kept.exists() {
        save(file, &std::fs::read(&kept).unwrap());
    } else {
        let browser = Browser::launch("chromium", &[]);
        let motion = if shown(e).is_empty() { "reduce" } else { "no-preference" };
        let page = browser.page(obj! {"viewport": obj! {"width": 1000, "height": 300}, "deviceScaleFactor": 2, "reducedMotion": motion});
        page.html(&html);
        page.with(FULLEST, MOMENT);
        let shot = page.shot(true, "");
        compared(e, &browser);
        browser.close();
        save(file, &shot);
        save(kept, &shot);
        save(mark, key.as_bytes());
    }
    format!("{said} and dist/changes-v{name}.png")
}
