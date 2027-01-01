//! Reads the recipe of every picture and finds what a drawing got wrong before, without opening a browser.
//!
//!   ignored   a key or a name in the recipe that src/art.rs never reads: a typing mistake, so something is missing from the picture
//!   zero      a shape that grows from nothing, so half of the time the picture shows the wrong size
//!   arrow     an arrow between two boxes that stand too close, so nothing of it shows; or an arrowhead that aims wrong
//!   color     a dot in another color than its red, green, or amber line, or a label that names a color that is not in the picture
//!   drift     parts of one thing that turn or move separately, each around its own middle
//!   letters   words that move around, or come in one after the other, while someone reads them
//!   tail      a speech bubble that points at nobody
//!   person    a user, a customer, or an attacker drawn as a box or a dot
//!   device    a laptop, a phone, or a browser drawn as a box
//!   boxes     nothing but boxes with words in them, for a word that is not about software
//!   still     something that moves in the Diagrams topic
//!   strips    a smooth blend built from strips, which shows seams
//!   frame     an empty frame that moves from step to step, which distracts
//!   crooked   a lock, a check mark, or another small icon that is a little off the line of its neighbors, its row, or the words beside it
//!   magnifier a magnifying glass whose handle does not point down and to the right, at about five o'clock
//!   icon      a word that people know by an icon, such as search or payments, in a plain box; the wrong icon for it; or an icon on some boxes of a set, and not on the others
//!   overlap   two spans on one line of a timeline that cover each other: they look like one bar with a mistake in it
//!   place     a café, a store, or another building drawn as a box with its name in it
//!   code      digits such as 0-1-0 that nothing on the card explains
//!   verdict   something said in red and something said in green: only one of them can be the word, and nobody can tell which
//!   growth    a list of numbers that shoots up, instead of a chart
//!   agree     a picture that disagrees with itself or its card: a total that is not where the last step ended, a time without its unit
//!             ("done at 4.4"), k = 3 next to an example that says 5 times, or a constant such as ONE_DAY_SEC that the text calls something else
//!   answer    the word itself, on the question side of its card, also in the description that a screen reader reads out
//!
//! What is right for a reason is in check_recipe_ok.yaml: {rule: [words]}. A word that is no longer found there has to go, so that the list stays short.
//! Speech, servers, and votes are in drawing.rs. Text that runs out of its box is in fit.rs.
use super::drawing::{BOXES, flat, label, scenes, shape};
use super::*;
use crate::rx;
use crate::val::{PART, g, watch};
use rayon::prelude::*;
use std::collections::BTreeSet;

const PERSON: &str = r"(?i)\A(?:(?:the|a|an|your|our|new|other|first|second|each|same|angry|happy|real) )*(?:users?|customers?|attackers?|hackers?|you|me|manager|team lead|lead|engineers?|developers?|devs?|reviewers?|author|boss|colleagues?|teammates?|visitors?|buyers?|sellers?|employees?|new hire|mentor|sponsor|facilitator|patients?|students?|teachers?|designers?|expert|beginner|CEO|founder|admin|intern|everyone|somebody|someone|nobody|human|person|people|owner|speaker|listener)(?: [A-Z0-9])?$";
const DEVICE: &str = r"(?i)\A(?:(?:the|a|your|my|user's|client's|old|new) )*(?:laptop|phone|mobile|tablet|browser|computer|desktop|smartphone)(?: [A-Z0-9])?$";
const ICONS: &[&str] = &["check", "cross", "lock", "key", "toggle", "spinner", "heart"]; // small, with a clear middle
// services and functions have no looks of their own, so a box is right
pub const SOFTWARE: &str = "frontend-architecture resilience-failure-handling correctness-concurrency data-state distributed-systems security observability databases-queries apis-networking performance-engineering
    algorithms-data-structures logic-precise-language code-shape-api-design design-patterns architecture-styles refactoring-moves code-smells testing-verification build-deploy-ops version-control-review
    privacy-compliance agent-collaboration cloud-networking talking-about-code machine-learning diagrams";
/// (icon, the words that people know it by), without a word in front such as "real" or "your".
const FAMILIAR: &[(&str, &str)] = &[
    ("cloud", "internet|network"), // as a shape, with the word in it: that is how people have always drawn it
    ("bag", "orders"),
    ("bell", "alerts?|alert badge|notifications?"),
    ("book", "catalog"),
    ("box", "inventory|stock"),
    ("card", "payments?|payment provider|charge card"),
    ("cart", "cart|checkout"),
    ("chart", "analytics|reports|charts?"),
    ("clock", "clock"),
    ("file", "files|logs?"),
    ("gear", "config|settings"),
    ("globe", "web"),
    ("headset", "support|support tool"),
    ("mail", "e?mails?|newsletter"),
    ("person", "accounts|users"),
    ("receipt", "billing|invoic(?:e|es|ing)"),
    ("return", "refunds"),
    ("search", "search|search index"),
    ("shield", "fraud check|new fraud check"),
    ("shop", "shop|store|web store"),
    ("tag", "prices"),
    ("truck", "shipping"),
    ("warehouse", "warehouse"),
];
// right where they are used, and not worth asking for elsewhere
const ALSO: &[(&str, &str)] = &[("plane", "flight"), ("bed", "hotel"), ("db", "db|database"), ("clock", r"\d+:\d\d"), ("card", "stand-in")];

fn num(e: &Val, k: &str, other: f64) -> f64 {
    e.get(k).map_or(other, Val::f)
}
fn is(e: &Val, k: &str, some: &[&str]) -> bool {
    matches!(e.get(k), Some(Val::Str(v)) if some.contains(&v.as_str()))
}
fn general(x: f64) -> String {
    g(x, 6)
}

/// The icon that people know this word by. A second line in the box, such as “(source)”, does not matter.
fn familiar(label: &str) -> Option<&'static str> {
    static ALL: std::sync::LazyLock<Vec<(&str, Regex)>> =
        std::sync::LazyLock::new(|| FAMILIAR.iter().map(|(i, w)| (*i, re(&format!(r"(?i)\A(?:(?:the|a|an|your|our|real|fake|public) )?(?:{w})\z")))).collect());
    let (first, whole) = (label.split('\n').next().unwrap().trim(), label.replace('\n', " "));
    ALL.iter().find(|(_, r)| has(r, whole.trim()) || has(r, first)).map(|(i, _)| *i)
}

/// A copy of a recipe in which every part has a number, so that we know which keys of which part were read.
fn numbered(o: &Val, n: &mut i64) -> Val {
    match o {
        Val::Map(m) => {
            let mut out = vec![(PART.to_string(), Val::from(crate::val::Num::from(*n)))];
            *n += 1;
            out.extend(m.iter().map(|(k, v)| (k.clone(), numbered(v, n))));
            Val::Map(out)
        }
        Val::List(l) => Val::List(l.iter().map(|x| numbered(x, n)).collect()),
        _ => o.clone(),
    }
}
/// (what it is, the part itself) of everything in a recipe, such as ("box", {...}) and ("box anim", {...}).
fn parts<'a>(o: &'a Val, name: &'a str, out: &mut Vec<(&'a str, &'a Val)>) {
    match o {
        Val::Map(m) => {
            let name = ["p", "preset", "kind"].iter().find_map(|k| o.some(k)).map_or(name, Val::s);
            out.push((name, o));
            m.iter().for_each(|(k, v)| parts(v, k, out));
        }
        Val::List(l) => l.iter().for_each(|x| parts(x, name, out)),
        _ => {}
    }
}
fn every_part(o: &Val) -> Vec<(&str, &Val)> {
    let mut out = vec![];
    parts(o, "", &mut out);
    out
}

/// The free space between two boxes, in a straight line.
fn gap(a: &Val, b: &Val) -> f64 {
    let (w, h) = (|n: &Val| num(n, "w", 60.0), |n: &Val| num(n, "h", 30.0));
    let (ax, ay, bx, by) = (a.at("x").f(), a.at("y").f(), b.at("x").f(), b.at("y").f());
    let (dx, dy) = ((bx - ax - w(a)).max(ax - bx - w(b)).max(0.0), (by - ay - h(a)).max(ay - by - h(b)).max(0.0));
    dx.hypot(dy)
}
/// Whether this part goes somewhere else, instead of only getting brighter or darker.
fn moves(e: &Val) -> bool {
    let a = e.at("anim");
    is(a, "preset", &["move", "pop", "follow", "swing", "tip", "pull", "spin"]) || a.is("preset", "keys") && a.at("frames").list().iter().any(|f| f.list().iter().skip(1).take(2).any(|x| x.f().abs() > 6.0))
}
fn words_in(r: &Val) -> Vec<(&Val, String)> {
    let els = flat(r.at("els")).into_iter().chain(r.at("nodes").list()).filter(|e| e.yes("label")).map(|e| (e, label(e)));
    els.chain(r.at("notes").list().iter().filter(|n| n.yes("text")).map(|n| (n, n.at("text").to_string()))).collect()
}
/// The middle of a small icon as it is drawn: a lock, a key, and a toggle do not hang from their middle.
fn icon_middle(e: &Val) -> (f64, f64) {
    let (x, y) = (e.at("x").f(), e.at("y").f());
    match e.at("p").s() {
        "lock" => (x, y + 1.5),
        "key" => (x + 7.0, y),
        "toggle" => (x + 18.0, y + 10.0),
        _ => (x, y),
    }
}

/// Small icons that are nearly in line. Far off is meant that way, such as a check on the corner of a box; a little off is a slip.
fn crooked(r: &Val, put: &mut impl FnMut(String)) {
    let els = flat(r.at("els"));
    let icons: Vec<(&Val, &str, f64, f64)> = els.iter().filter(|e| is(e, "p", ICONS)).map(|e| (*e, e.at("p").s(), icon_middle(e).0, icon_middle(e).1)).collect();
    for (i, (_, a, x, y)) in icons.iter().enumerate() {
        for (_, b, u, v) in &icons[i + 1..] {
            let off = (x - u).abs().min((y - v).abs());
            if (x - u).hypot(y - v) <= 45.0 && off > 0.5 && off <= 6.0 {
                put(format!("a {a} and a {b} are {} out of line", general(off)));
            }
        }
    }
    let boxes: Vec<&Val> =
        els.iter().copied().chain(r.at("nodes").list()).filter(|e| ["row", "box", "field", "button", "chip"].contains(&e.text("p", "box")) && num(e, "w", 0.0) >= 40.0 && (14.0..=36.0).contains(&num(e, "h", 0.0))).collect();
    let texts: Vec<&Val> = els.iter().copied().filter(|e| e.is("p", "text")).collect();
    let words: Vec<&Val> = texts.iter().copied().filter(|e| e.text("anchor", "start") == "start").collect();
    for &(_, kind, x, y) in &icons {
        for b in &boxes {
            let (bx, h) = (b.at("x").f(), b.at("h").f());
            let off = (y - b.at("y").f() - h / 2.0).abs();
            if (bx - x).max(x - bx - b.at("w").f()) < 30.0 && 0.6 < off && off < h / 2.0 - 4.0 {
                put(format!("a {kind} is {} above or below the middle of its {}", general(off), b.text("p", "box")));
            }
        }
        for t in &texts {
            // its caption; a long line belongs to the whole picture
            let off = (x - t.at("x").f()).abs();
            if t.is("anchor", "middle") && label(t).chars().count() <= 20 && (t.at("y").f() - y).abs() < 36.0 && off > 0.5 && off <= 6.0 {
                put(format!("a {kind} is {} left or right of the middle of “{}”", general(off), label(t)));
            }
        }
        for t in &words {
            let (tx, ty) = (t.at("x").f(), t.at("y").f());
            let off = (y - ty + num(t, "size", 11.0) * 0.36).abs(); // the middle of a capital letter
            let two_lines = words.iter().any(|o| !std::ptr::eq(*o, *t) && o.at("x").f() == tx && (o.at("y").f() - ty).abs() < 18.0); // the icon is then in the middle of both
            if 0.0 < tx - x && tx - x < 30.0 && 1.6 < off && off < 8.0 && !two_lines {
                put(format!("a {kind} is {off:.1} above or below the words “{}”", label(t)));
            }
        }
    }
}

/// Words in plain boxes that people know by an icon. A script can only suggest: whether the icon helps on this card is for a person to judge.
fn iconless(r: &Val, put: &mut impl FnMut(String)) {
    let els = flat(r.at("els")).into_iter().chain(r.at("nodes").list());
    let boxes: Vec<(&Val, String)> = els.filter(|e| e.yes("label") && ["box", "chip", "pill"].contains(&e.some("p").map_or_else(|| shape(e, "box"), Val::s))).map(|e| (e, label(e))).collect();
    let size = |e: &Val| (num(e, "w", 80.0).to_bits(), e.get("h").map(|h| h.f().to_bits()), e.get("p").map(Val::to_string));
    // in one row or column with at least two boxes of its size that have an icon
    let left_out = |e: &Val| {
        let same: Vec<&Val> = boxes.iter().map(|b| b.0).filter(|o| o.yes("icon") && size(o) == size(e)).collect();
        ["x", "y"].iter().any(|k| same.iter().filter(|o| o.at(k).same(e.at(k))).count() > 1)
    };
    for (e, t) in &boxes {
        let (want, icon, short) = (familiar(t), e.some("icon").map(Val::s), t.replace('\n', " "));
        let known = |i: &str| FAMILIAR.iter().chain(ALSO).filter(|f| f.0 == i).any(|f| has(&re(&format!(r"(?i)\b(?:{})\b", f.1)), t));
        match (want, icon) {
            (Some("cloud"), _) => put(format!("“{short}” is a box: draw a cloud with the word in it")),
            (Some(w), Some(i)) if w != i => put(format!("“{short}” has the icon {i}, and {w} on other cards")),
            (None, Some(i)) if !known(i) => put(format!("“{short}” has the icon {i}, which FAMILIAR does not know it by")),
            (Some(w), None) => put(format!("“{short}” is a plain box: give it `icon: {w}`")),
            (None, None) if left_out(e) => put(format!("“{short}” has no icon, and boxes of the same set do")),
            _ => {}
        }
    }
}

/// A ring with a thicker line that starts on its edge and points away from it is a magnifying glass. People hold it in the right hand.
fn magnifiers(r: &Val, put: &mut impl FnMut(String)) {
    let some = |p: &str| r.at("els").list().iter().filter(|e| e.is("p", p)).collect::<Vec<_>>();
    let lines = some("line");
    for o in some("ring") {
        for e in &lines {
            let (x, y) = (e.at("x").f(), e.at("y").f());
            let (sx, sy, dx, dy) = (x - o.at("x").f(), y - o.at("y").f(), e.at("x2").f() - x, e.at("y2").f() - y);
            let (start, long) = (sx.hypot(sy), dx.hypot(dy));
            if long > 0.0 && num(e, "sw", 2.0) > num(o, "sw", 2.0) && (start - o.at("r").f()).abs() <= 6.0 && sx * dx + sy * dy > 0.95 * start * long && !(dx > 0.0 && dy > 0.0) {
                let hour = dx.atan2(-dy).to_degrees().rem_euclid(360.0) / 30.0;
                put(format!("the handle points to {:.0} o'clock", if hour == 0.0 { 12.0 } else { hour }));
            }
        }
    }
}

const PLACE: &str = r"(?i)\A(?:(?:the|a|an|your|our|new|old) )*(?:cafés?|cafe|coffee shop|restaurant|bakery|shop|store|bank|school|hospital|hotel|house|library building|museum|factory|airport)(?: [A-Z0-9])?$";
const CODE: &str = r"(?<![\w-])\d(?:-\d){2,}(?![\w-])";

fn scene_faults(r: &Val, word: &Val, category: &str, put: &mut impl FnMut(&'static str, String)) {
    let (els, nodes, edges) = (flat(r.at("els")), r.at("nodes").list(), r.at("edges").list());
    let software = SOFTWARE.split_whitespace().any(|t| t == text::slug(category));
    let every = || els.iter().copied().chain(nodes);
    let people: Vec<&Val> = els.iter().copied().filter(|e| e.is("p", "person")).chain(nodes.iter().filter(|n| n.is("shape", "person"))).collect();
    let words = words_in(r);
    // arrow
    let node = |id: &Val| nodes.iter().find(|n| n.at("id").same(id)).unwrap_or_else(|| panic!("an arrow goes to {id}, which is not there"));
    for e in edges {
        let (a, b) = (node(e.at("from")), node(e.at("to")));
        let space = gap(a, b);
        if !e.yes("nohead") && !e.at("from").same(e.at("to")) && space < 18.0 {
            let name = |n: &Val| n.get("label").unwrap_or(n.at("id")).to_string();
            put("arrow", format!("only {space:.0} between {} and {}", name(a), name(b)));
        }
    }
    for e in els.iter().filter(|e| e.is("p", "path") && e.yes("head")) {
        if has(rx!("[HVZhvz]"), e.at("d").s()) {
            put("arrow", format!("the arrowhead ignores H, V, and Z in {}", start(e.at("d").s(), 40)));
        }
    }
    // color
    let mut drawn: HashSet<&str> = HashSet::new();
    for v in every().chain(edges).flat_map(|e| ["tone", "fill", "stroke", "dot_tone", "text_tone"].into_iter().filter_map(|k| e.get(k))) {
        let v = v.to_string();
        drawn.extend(["red", "green", "amber", "accent"].iter().filter(|c| v.contains(*c)));
    }
    if els.iter().any(|e| is(e, "p", &["button", "toggle", "spinner", "check"]) && !e.has("fill") && !e.has("tone")) {
        drawn.insert("accent"); // blue by themselves
    }
    for (_, t) in &words {
        for m in rx!(r"(?i)\b(red|green|amber|blue) (?:\w+ )?(?:button|box|card|line|dot|check(?:mark)?|light|heart|bar|circle|text|banner)\b|\b(?:turns|is|goes) (red|green|amber|blue)\b").captures_iter(t) {
            let m = m.unwrap();
            let c = m.get(1).or(m.get(2)).unwrap().as_str().to_lowercase();
            // a color written out, such as #1d4ed8
            let (name, shade) = match c.as_str() {
                "red" => ("red", r"(?i)#[b-f]\w[0-5]\w[0-5]\w"),
                "green" => ("green", r"(?i)#[0-8]\w[6-f]\w[0-9]\w"),
                "amber" => ("amber", r"(?i)#[c-f]\w[6-c]\w[0-6]\w"),
                _ => ("accent", r"(?i)#[0-9]\w[0-b]\w[c-f]\w"),
            };
            if !drawn.contains(name) && !every().flat_map(Val::map).any(|(_, v)| has(&re(shade), &v.json())) {
                put("color", format!("“{t}”, and nothing in the picture is {c}"));
            }
        }
    }
    // drift: a seesaw, or anything else that turns, in separate parts
    for preset in ["swing", "tip", "spin"] {
        let some: Vec<&Val> = els.iter().map(|e| e.at("anim")).filter(|a| a.is("preset", preset)).collect();
        let pivots: HashSet<String> = some.iter().map(|a| a.at("pivot").json()).collect();
        if pivots.len() < some.len() || some.len() > 1 && some.iter().any(|a| !a.yes("pivot")) {
            put("drift", format!("{} parts each {preset} by themselves: put them in one group", some.len()));
        }
    }
    // frame
    for e in &els {
        if e.is("p", "box") && e.is("fill", "none") && !e.yes("label") && num(e, "w", 0.0) > 24.0 && num(e, "h", 0.0) > 14.0 && e.at("anim").is("preset", "keys") {
            let at: Vec<(u64, u64)> = e.at("anim").at("frames").list().iter().map(|f| (f.list()[1].f().to_bits(), f.list()[2].f().to_bits())).collect();
            let rests: HashSet<_> = at.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0]).collect();
            if rests.len() > 2 {
                put("frame", format!("an empty frame moves to {} places: light the steps up one by one instead (`step`)", rests.len()));
            }
        }
    }
    // overlap
    for t in r.at("tracks").list() {
        let mut spans: Vec<(f64, f64)> = t.at("windows").list().iter().map(|w| (w.at("from").f(), w.at("to").f())).collect();
        spans.sort_by(|a, b| a.partial_cmp(b).unwrap());
        if spans.windows(2).any(|w| w[1].0 < w[0].1 - 0.01) {
            put("overlap", format!("two spans on “{}” cover each other: give each its own line", label(t)));
        }
    }
    // place
    for (e, t) in &words {
        if !software && is(e, "p", &["box", "chip", "button"]) && !e.yes("icon") && has(rx!(PLACE), t.trim()) {
            put("place", format!("“{t}” is a box: draw the building"));
        }
    }
    // code
    for (_, t) in &words {
        for c in all(rx!(CODE), t) {
            if !["term", "def", "scenario", "long", "prompt", "details", "choose"].iter().any(|k| word.get(k).is_some_and(|v| v.json().contains(c))) {
                put("code", format!("“{c}” is not explained on the card"));
            }
        }
    }
    // verdict
    let bubbles: Vec<&Val> = els.iter().copied().filter(|e| e.is("p", "speech")).collect();
    if bubbles.iter().any(|e| e.is("tone", "red")) && bubbles.iter().any(|e| e.is("tone", "green")) {
        put("verdict", "one thing is said in red and another in green: show only what the word means".into());
    }
    // letters
    let carried: Vec<String> = words.iter().filter(|(e, t)| (is(e, "p", BOXES) || e.is("p", "text")) && moves(e) && has(rx!(r"\w"), t)).map(|(_, t)| format!("“{t}”").replace('\n', " ")).collect();
    if !carried.is_empty() {
        put("letters", format!("{} move{}", carried.iter().take(3).cloned().collect::<Vec<_>>().join(", "), if carried.len() == 1 { "s" } else { "" }));
    }
    // tail
    let devices = els.iter().any(|x| is(x, "p", &["phone", "laptop", "mobile", "tablet", "browser", "window", "server"]));
    for e in &bubbles {
        let Some(tail) = e.some("tail").map(|t| (t.list()[0].f(), t.list()[1].f())) else {
            put("tail", format!("“{}” has no tail", label(e)));
            continue;
        };
        let near = people.iter().map(|p| (tail.0 - p.at("x").f() - num(p, "w", 0.0) / 2.0).hypot(tail.1 - p.at("y").f())).reduce(f64::min);
        if !devices && near.is_none_or(|n| n > 60.0) {
            put("tail", format!("“{}” points at nobody", start(&label(e), 30)).replace('\n', " "));
        }
    }
    // person, device
    for (e, t) in &words {
        let kind = e.some("p").map_or_else(|| shape(e, if e.has("id") { "box" } else { "text" }), Val::s);
        if BOXES.contains(&kind) {
            let first = t.split('\n').next().unwrap();
            for (rule, r) in [("person", rx!(PERSON)), ("device", rx!(DEVICE))] {
                if has(r, first) {
                    put(rule, format!("“{t}” is a {kind}").replace('\n', " "));
                }
            }
        }
    }
    let dots: Vec<&Val> = els.iter().copied().filter(|e| is(e, "p", &["dot", "ring"]) && num(e, "r", 6.0) >= 5.0).collect();
    for (e, t) in &words {
        if people.is_empty() && e.is("p", "text") && has(rx!(PERSON), t) && dots.iter().any(|d| (d.at("x").f() - e.at("x").f()).abs() < 26.0 && (d.at("y").f() - e.at("y").f()).abs() < 34.0) {
            put("person", format!("“{t}” is a dot"));
        }
    }
    // boxes
    let drawn: Vec<&Val> = els.iter().copied().filter(|e| !is(e, "p", &["text", "arrow", "line", "group"]) && !e.is("side", "question")).chain(nodes).collect();
    let boxed = |e: &Val| {
        let kind = e.get("p").map_or_else(|| shape(e, "box"), Val::s);
        BOXES.contains(&kind) || kind == "none"
    };
    if drawn.len() >= 2 && drawn.iter().all(|e| boxed(e) && e.yes("label")) && !software && is(r, "kind", &["scene", "flow"]) {
        put("boxes", "only boxes with words in them: draw the thing itself".into());
    }
    // still
    if category == "Diagrams" && (els.iter().any(|e| e.yes("dot") || e.yes("anim")) || edges.iter().any(|e| e.yes("dots")) || r.yes("order")) {
        put("still", "a diagram is read standing still".into());
    }
    // strips
    let mut row: Vec<(f64, f64, f64, f64, String)> = vec![];
    for e in &els {
        if e.is("p", "box") && !e.yes("label") && (!e.has("stroke") || e.is("stroke", "none")) {
            let (x, y) = (e.at("x").f(), e.at("y").f());
            row.push((y, y + e.at("h").f(), x, x + e.at("w").f(), e.at("fill").to_string()));
        } else if e.is("tone", "none")
            && let Some(m) = e.some("d").and_then(|d| rx!(r"\AM([\d.]+) ([\d.]+) H([\d.]+) V([\d.]+) H([\d.]+) Z\z").captures(d.s()).unwrap())
        {
            let n = |i: usize| m[i].parse::<f64>().unwrap();
            row.push((n(2), n(4), n(1), n(3), e.at("fill").to_string()));
        }
    }
    row.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for same in row.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        if same.len() >= 12 && same.iter().map(|s| &s.4).collect::<HashSet<_>>().len() > 6 && same.windows(2).all(|w| (w[0].3 - w[1].2).abs() < 1.5) {
            put("strips", format!("{} strips side by side: use a gradient", same.len()));
        }
    }
    // growth
    let mut columns: Vec<(String, Vec<(f64, f64)>)> = vec![];
    for (e, t) in &words {
        if has(rx!(r"\A(?:over )?\d+(?:,\d{3})*(?:\.\d+)?(?: (?:thousand|million|billion))?(?: →)?\z"), t.trim()) {
            let times = [("thousand", 1e3), ("million", 1e6), ("billion", 1e9)].iter().find(|n| t.contains(n.0)).map_or(1.0, |n| n.1);
            let big = t.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse::<f64>().unwrap() * times;
            let color = e.some("tone").or(e.get("fill")).map_or(String::new(), Val::to_string);
            let at = (e.at("y").f(), big);
            match columns.iter_mut().find(|c| c.0 == color) {
                Some(c) => c.1.push(at),
                None => columns.push((color, vec![at])),
            }
        }
    }
    for (_, some) in &mut columns {
        some.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (up, rows) = (some.iter().map(|s| s.1).collect::<Vec<_>>(), some.iter().map(|s| s.0.to_bits()).collect::<HashSet<_>>().len());
        if up.len() >= 4 && up.windows(2).all(|w| w[0] < w[1]) && up[up.len() - 1] >= 50.0 * up[0].max(1.0) && rows >= 4 && !els.iter().any(|e| e.is("p", "path") && !e.yes("fill")) {
            put("growth", format!("{}: draw a chart", up.iter().map(|n| general(*n)).collect::<Vec<_>>().join(", ")));
        }
    }
    if category != "Diagrams" {
        iconless(r, &mut |what| put("icon", what)); // real diagrams use boxes
    }
    crooked(r, &mut |what| put("crooked", what));
    magnifiers(r, &mut |what| put("magnifier", what));
}

/// Numbers and names in the picture that do not fit each other, or the text of the card.
fn disagrees(word: &Val, recipe: &Val, put: &mut impl FnMut(String)) {
    let mut seen: Vec<&str> = vec![];
    for (_, o) in every_part(recipe) {
        seen.extend(["label", "text", "title", "axis"].iter().filter_map(|k| if let Some(Val::Str(s)) = o.get(k) { Some(s.as_str()) } else { None }));
        if let Some(values) = o.get("values") {
            let labels: HashMap<i64, String> = o.at("labels").list().iter().filter(|l| l.has("i")).map(|l| (l.at("i").n().int(), l.at("text").to_string())).collect();
            for (&i, t) in &labels {
                if i > 0 && has(rx!("(?i)\\A(?:total|score)"), t) && labels.get(&(i - 1)).is_some_and(|l| l.starts_with('+')) && !values.list()[i as usize].same(&values.list()[i as usize - 1]) {
                    put(format!("the steps add up to {}, and the {} is {}", values.list()[i as usize - 1], t.split_whitespace().next().unwrap(), values.list()[i as usize]));
                }
            }
        }
    }
    seen.iter().filter(|t| has(rx!(r"\b(?:at|after|in) \d+\.\d+$"), t)).for_each(|t| put(format!("“{t}” has no unit")));
    if let Some(least) = rx!(r"at least (\d+) times").captures(word.text("scenario", "")).unwrap() {
        for t in &seen {
            if rx!(r"\A[a-z] = (\d+)\z").captures(t).unwrap().is_some_and(|m| m[1] != least[1]) {
                put(format!("the picture says {t}, and the example at least {} times", &least[1]));
            }
        }
    }
    let constants = |t: &str| all(rx!(r"\b[A-Z]{2,}(?:_[A-Z]+)+\b"), t).into_iter().map(String::from).collect::<Vec<_>>();
    let said = constants(&["def", "scenario", "long", "prompt", "alt"].map(|k| word.text(k, "")).join(" "));
    if !said.is_empty() {
        seen.iter().flat_map(|t| constants(t)).filter(|c| !said.contains(c)).for_each(|c| put(format!("the picture says {c}, and the text {}", said[0])));
    }
}

/// Every text in a picture with its attributes, and the description that a screen reader reads out.
fn shown(svg: &str) -> Vec<(&str, String)> {
    let description = svg.split_once("aria-label=\"").map(|(_, r)| ("aria", text::unescape(&r[..r.find('"').unwrap()])));
    let texts = svg.split("<text").skip(1).filter_map(|t| {
        let (how, rest) = t.split_once('>')?;
        let (said, close) = rest.split_once('<')?;
        close.starts_with("/text>").then(|| (how, text::unescape(said)))
    });
    description.into_iter().chain(texts).filter(|(how, _)| !has(rx!(r#"class="[^"]*\bans\b"#), how)).collect()
}
fn without_brackets(t: &str) -> String {
    rx!(r"\(.*?\)").replace_all(t, "").into_owned()
}
fn alnum(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// The scenario as the question side shows it.
fn scenario(c: &Card) -> String {
    art::scenario_on_question(c.term, c.w.at("art"), &text::unescape(&rx!("<[^>]+>").replace_all(c.w.at("scenario").s(), "")))
}
/// The start of a word, so that "debouncing", "stable sorted", and "orchestrator" for orchestration count too.
fn stem(x: &str) -> String {
    let short = rx!("(?:ations?|ators?|ions?|ors?|ing|ed|es|s|e|y|ies)$").replace(x, "").into_owned();
    if short.len() > 2 { short } else { x.into() }
}
const SMALL: [&str; 9] = ["vs", "the", "a", "an", "of", "to", "and", "in", "on"];

/// The word itself, where the question side of the card can show it.
fn answers(d: &Deck, c: &Card, put: &mut impl FnMut(String)) {
    if c.w.at("art").yes("show_term") {
        return;
    }
    let (term, shown) = (without_brackets(c.term).trim().to_string(), shown(d.full(c)));
    let stem: Vec<String> = alnum(&term).iter().filter(|x| !SMALL.contains(&x.as_str()) && *x != "for").map(|x| stem(x)).collect();
    if stem.concat().len() <= 2 {
        return;
    }
    let scenario = scenario(c);
    let text = shown.iter().map(|s| s.1.as_str()).chain([scenario.as_str()]).collect::<Vec<_>>().join(" | ").to_lowercase();
    if text.contains(&stem[0]) && has(&re(&stem.iter().map(|s| format!(r"\b{s}\w{{0,4}}")).collect::<Vec<_>>().join(r"[\s/-]+")), &text) {
        let at = shown.iter().find(|s| s.1.to_lowercase().contains(&stem[0])).map_or("the scenario", |s| &s.1);
        put(format!("“{term}” can be read on the question side: {at}"));
    }
}

/// A part of the title that is as good as the answer, on the question side: one side of “X vs Y”, or a few words in a row from a long title.
fn halves(d: &Deck, c: &Card, put: &mut impl FnMut(String)) {
    if c.w.at("art").yes("show_term") {
        return;
    }
    let shown: Vec<String> = shown(d.full(c)).iter().map(|s| alnum(&s.1).join(" ")).collect();
    let title = without_brackets(c.term).to_lowercase();
    let mut sides: Vec<String> = art::sides(&title).iter().map(|t| alnum(t).join(" ")).collect();
    let (words, small) = (alnum(&title), |x: &String| ["vs", "the", "a", "an", "of", "to", "and", "in", "on", "for", "with", "by", "or", "then"].contains(&x.as_str()));
    if sides.is_empty() && words.iter().filter(|x| !small(x)).count() > 2 {
        for i in 0..words.len() {
            sides.extend((i + 2..=words.len()).filter(|&j| !small(&words[i]) && !small(&words[j - 1])).map(|j| words[i..j].join(" ")));
        }
    }
    for t in once(sides) {
        // as a whole word, or with an s
        let whole = |x: &String| {
            let edge = |c: Option<char>| c.is_none_or(|c| c == ' ');
            x.match_indices(&t).any(|(i, _)| {
                let rest = &x[i + t.len()..];
                edge(x[..i].chars().next_back()) && (edge(rest.chars().next()) || edge(rest.strip_prefix('s').map_or(Some('x'), |r| r.chars().next())))
            })
        };
        if !t.is_empty() && shown.iter().any(whole) {
            put(format!("“{t}” is part of the answer, and can be read on the question side"));
        }
    }
}

/// A word that this many cards use is an everyday word of the deck, such as server, test, or cache: it tells a reader nothing about the title.
const EVERYDAY: usize = 20;
/// How many cards use a word, by its stem.
fn used(d: &Deck) -> HashMap<String, usize> {
    let mut n: HashMap<String, usize> = HashMap::new();
    for c in d.all() {
        let said = ["def", "scenario", "long"].map(|k| c.w.text(k, "")).join(" ");
        let words: HashSet<String> = alnum(&said).iter().map(|x| stem(x)).collect();
        words.into_iter().for_each(|w| *n.entry(w).or_default() += 1);
    }
    n
}

/// One telling word of a longer title, on the question side: “prototype” for throwaway prototype leaves only half of the answer to guess.
fn one_word(d: &Deck, c: &Card, used: &HashMap<String, usize>, put: &mut impl FnMut(String)) {
    if c.w.at("art").yes("show_term") {
        return;
    }
    let (shown, scenario) = (shown(d.full(c)), scenario(c));
    let seen = || shown.iter().map(|s| (if s.0 == "aria" { "the description" } else { "the picture" }, s.1.as_str())).chain([("the scenario", scenario.as_str())]);
    for w in alnum(&without_brackets(c.term)) {
        if SMALL.contains(&w.as_str()) || used.get(&stem(&w)).is_some_and(|n| *n >= EVERYDAY) {
            continue;
        }
        let Some(p) = art::hide_pattern(&w, &[]) else { continue };
        if let Some((at, t)) = seen().find(|(_, t)| art::blank_with(t, &p) != **t) {
            put(format!("“{w}” is a telling word of the title, and {at} shows it on the question side: {}. List it under `hide`", start(t, 70)));
        }
    }
    // “indirect” still says “direct”
    let hidden: Vec<String> = alnum(&without_brackets(c.term)).into_iter().filter(|w| !SMALL.contains(&w.as_str())).collect();
    for w in hidden.iter().filter(|w| w.len() > 4) {
        let Some(p) = art::hide_pattern(w, &[]) else { continue };
        let is_hidden = c.w.at("art").at("hide").list().iter().any(|h| art::blank_with(&h.to_string(), &p) != h.to_string());
        let longer = |t: &str| alnum(t).into_iter().find(|x| x.len() > w.len() && x.contains(w.as_str()));
        if let Some((at, x)) = is_hidden.then(|| seen().find_map(|(at, t)| longer(t).map(|x| (at, x)))).flatten() {
            put(format!("“{w}” is hidden on the question side, but {at} still says it there, in “{x}”. List that under `hide` too"));
        }
    }
}

/// What a dot that travels along a colored line looks like.
fn dots(svg: &str, put: &mut impl FnMut(String)) {
    let name = |c: &str| ["red", "green", "amber", "accent"].into_iter().find(|n| art::tone(n) == c);
    let mut line: Option<&str> = None;
    for m in rx!(r"<(line|path|circle)\b([^>]*)>").captures_iter(svg) {
        let m = m.unwrap();
        let (kind, how) = (m.get(1).unwrap().as_str(), m.get(2).unwrap().as_str());
        let colors: Vec<&str> = rx!(r#"\b(?:stroke|fill)="(#\w+)""#).captures_iter(how).map(|c| c.unwrap().get(1).unwrap().as_str()).collect();
        if kind == "line" {
            line = colors.first().copied();
        } else if kind == "circle" && how.contains("class=\"") && !how.contains("stroke") {
            let (Some(line), Some(dot)) = (line.and_then(name), colors.last().and_then(|c| name(c))) else { continue };
            if line != "accent" && dot != line {
                put(format!("a {dot} dot on a {line} line"));
            }
        }
    }
}

/// {what it is: the keys that src/art.rs reads from it, in some picture}, and the numbered recipes.
fn learn(d: &Deck) -> HashMap<String, BTreeSet<String>> {
    let each: Vec<Vec<(String, String)>> = d
        .all()
        .par_iter()
        .map(|c| {
            let recipe = numbered(c.w.at("art"), &mut 0);
            let (_, read) = watch(|| art::render(c.id, &recipe, "", Some(c.term)));
            let names: HashMap<i64, &str> = every_part(&recipe).into_iter().map(|(n, o)| (o.at(PART).n().int(), n)).collect();
            read.into_iter().map(|(part, key)| (names[&part].to_string(), key)).collect()
        })
        .collect();
    let mut out: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (n, k) in each.into_iter().flatten() {
        out.entry(n).or_default().insert(k);
    }
    out
}

pub fn find(d: &Deck) -> Vec<Found> {
    let known = if d.drawn.is_empty() { Some(learn(d)) } else { None }; // src/art.rs may no longer know what an old picture asks for
    let used = used(d);
    let one = |c: &Card| {
        let (recipe, mut out) = (c.w.at("art"), vec![]);
        let mut put = |rule: &'static str, what: String| out.push(found(c.id, rule, what));
        for (name, o) in every_part(recipe) {
            for (k, v) in o.map() {
                if known.as_ref().is_some_and(|known| !known.get(name).is_some_and(|s| s.contains(k))) {
                    put("ignored", format!("{name} has `{k}: {}`", start(&v.to_string(), 30)));
                }
            }
        }
        let svg = d.full(c);
        let css = svg.split_once("</style>").map_or("", |s| s.0);
        let zero = |m: fancy_regex::Captures| has(rx!(r"scale[XY]?\((?:0?\.0\d*|0)[,)]"), &m[1]);
        if css.contains("scale") && rx!(r"@keyframes \w+\{((?:[^{}]*\{[^{}]*\})*)\}").captures_iter(css).any(|m| zero(m.unwrap())) {
            put("zero", "a shape grows from nothing".into());
        }
        answers(d, c, &mut |what| put("answer", what));
        halves(d, c, &mut |what| put("answer", what));
        one_word(d, c, &used, &mut |what| put("word", what));
        disagrees(c.w, recipe, &mut |what| put("agree", what));
        if recipe.is("kind", "flow") && !recipe.at("edges").list().iter().any(|e| e.yes("dot_tone")) {
            dots(svg, &mut |what| put("color", what));
        }
        for r in scenes(recipe) {
            scene_faults(r, c.w, c.topic, &mut put);
        }
        out
    };
    once(d.cards().par_iter().flat_map_iter(one).collect())
}

pub fn check(d: &Deck) -> Said {
    let fine = d.yaml("check_recipe_ok.yaml");
    let (ok, bad): (Vec<Found>, Vec<Found>) = find(d).into_iter().partition(|f| fine.strs(f.rule).contains(&f.at.as_str()));
    let used: HashSet<(&str, &str)> = ok.iter().map(|f| (f.rule, f.at.as_str())).collect();
    let mut wrong = grouped(&bad, 3);
    let n = wrong.len();
    if d.only.is_empty() {
        for (rule, some) in fine.map() {
            wrong.extend(some.list().iter().map(Val::s).filter(|i| !used.contains(&(rule.as_str(), *i))).map(|i| format!("check_recipe_ok.yaml: {rule}, {i} is no longer found, so take it out")));
        }
    }
    Said { wrong, sum: format!("{} recipes, {n} faults", d.cards().len()) }
}
