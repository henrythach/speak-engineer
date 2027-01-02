//! Turns the `art:` recipe of a word into one animated SVG. Up to version 1.15, lib/art.py did this. The names and the
//! order are still the same, and where a reason is not written here, it may be there: `git show v1.15:lib/art.py`.
use crate::icons::ICONS;
use crate::text::{esc, unescape};
use crate::val::{Num, Val, g, modulo, round, sum};
use crate::{map, world};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::f64::consts::PI;
use std::fmt::Write;

pub const INK: &str = "#1c1917";
const MUTED: &str = "#57534e";
const LINE: &str = "#c4beb8";
const TRACK: &str = "#dedad5";
pub const BG: &str = "#f5f1ea";
pub const ACCENT: &str = "#2563eb";
const ACCENT_DARK: &str = "#1d4ed8";
const TINT: &str = "#dbe6fd";
const RED: &str = "#dc2626";
const RED_TINT: &str = "#fde2e2";
const GREEN: &str = "#15803d";
const AMBER: &str = "#c2650a";
const AMBER_TINT: &str = "#fef3c7";
const SCRIM: &str = "#57534f";
const SHADOW: &str = "#a8a29d";
const BAR: &str = "#7b899d";
const CODE: &str = "#b3bfce";
const W: i32 = 340;

fn tones(t: &str) -> &str {
    match t {
        "amber" => AMBER,
        "scrim" => SCRIM,
        "shadow" => SHADOW,
        "ink" => INK,
        "muted" => MUTED,
        "line" => LINE,
        "accent" => ACCENT,
        "red" => RED,
        "green" => GREEN,
        "tint" => TINT,
        "bar" => BAR,
        "white" => "#ffffff",
        t => t,
    }
}
pub fn tone(t: &str) -> &str {
    if t.is_empty() { INK } else { tones(t) }
}
fn fill(t: &str) -> &str {
    match t {
        "" | "white" => "#ffffff",
        "amber" => AMBER_TINT,
        "scrim" => SCRIM,
        "shadow" => SHADOW,
        "ink" => INK,
        "muted" => TRACK,
        "accent" => TINT,
        "red" => RED_TINT,
        "green" => "#dcfce7",
        "none" => "none",
        "bg" => BG,
        t => t,
    }
}
fn solid(t: &str) -> &str {
    if matches!(t, "accent" | "red" | "green" | "amber" | "bar") { tones(t) } else { fill(if t.is_empty() { "muted" } else { t }) }
}
/// The value of a key that may also be there without one (None in Python).
fn word<'a>(v: &'a Val, k: &str, default: &'a str) -> &'a str {
    match v.get(k) {
        None => default,
        Some(Val::Null) => "",
        Some(s) => s.s(),
    }
}

const DOT_SPEED: f64 = 45.0;
pub const MOVE_SPEED: f64 = 60.0;
pub const FADE_SPEED: f64 = 1.0;
pub const SCALE_SPEED: f64 = 0.6;
pub const TURN_SPEED: f64 = 60.0;
pub const SHORTEST_LOOP: f64 = 6.0;
pub const SPIN: f64 = 5.0;
const FAINT: f64 = 0.4;
pub const RM: &str = "@media (prefers-reduced-motion: reduce){*{animation:none !important}}";

type Pt = (f64, f64);

/// Every system has its own sine, and they differ in the last digit: on a Mac, a few pictures came out a hair different, and the deck looked changed.
/// These are the same everywhere.
trait Same {
    fn sine(self) -> f64;
    fn cosine(self) -> f64;
    fn angle(self, x: f64) -> f64;
    fn power(self, n: f64) -> f64;
}
impl Same for f64 {
    fn sine(self) -> f64 {
        libm::sin(self)
    }
    fn cosine(self) -> f64 {
        libm::cos(self)
    }
    fn angle(self, x: f64) -> f64 {
        libm::atan2(self, x)
    }
    fn power(self, n: f64) -> f64 {
        libm::pow(self, n)
    }
}

/// Python's math.hypot, which is a little more exact than the one of the C library.
pub fn hypot(a: f64, b: f64) -> f64 {
    let (x, y) = if a.abs() > b.abs() { (a.abs(), b.abs()) } else { (b.abs(), a.abs()) };
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let h = (x * x + y * y).sqrt();
    // one step of correction, with the rounding errors of the squares
    let (x2, y2, h2) = (x * x, y * y, h * h);
    let (ex, ey, eh) = (x.mul_add(x, -x2), y.mul_add(y, -y2), h.mul_add(h, -h2));
    let rest = (x2 - h2) + y2 + (ex + ey - eh);
    h + rest / (2.0 * h)
}
pub fn dist(p: Pt, q: Pt) -> f64 {
    hypot(p.0 - q.0, p.1 - q.1)
}
fn rad(a: f64) -> f64 {
    a * (PI / 180.0)
}
fn deg(a: f64) -> f64 {
    a * (180.0 / PI)
}

// ---------------------------------------------------------------- hiding the word on the question side
thread_local! { static HIDE: RefCell<Option<Hide>> = const { RefCell::new(None) }; }

fn alnum_runs(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

/// The words that the question side leaves blank. Python has a regex for this. Comparing word by word finds the same, in a fraction of the time.
pub struct Hide(Vec<Form>);
struct Form {
    first: Vec<String>,               // these words as they are,
    stem: String,                     // then one that starts like this
    endings: &'static [&'static str], // and ends like one of these, or not at all. An s, es or ies may still follow.
}

/// A term and its short forms: "TTL (time to live)" gives "TTL" and "time to live". `extra` words are hidden too.
pub fn hide_pattern(term: &str, extra: &[String]) -> Option<Hide> {
    let (mut bare, mut inside) = (String::new(), vec![]); // without the parts in brackets, and those parts
    let mut rest = term;
    while let Some(a) = rest.find('(') {
        let Some(b) = rest[a..].find(')') else { break };
        bare += &rest[..a];
        inside.push(&rest[a + 1..a + b]);
        rest = &rest[a + b + 1..];
    }
    bare += rest;
    let mut forms = vec![bare.clone()];
    for g in inside {
        if g.contains(',') {
            let words = g.split(|c: char| !(c.is_alphanumeric() || c == '_'));
            forms.extend(words.filter(|w| w.chars().any(|c| c.is_numeric())).map(String::from));
        } else {
            forms.push(g.into());
        }
    }
    if bare.contains('/') {
        forms.extend(bare.split('/').map(String::from));
    }
    let words = forms.iter().map(|f| alnum_runs(f)).filter(|w| w.concat().len() > 1 && w.concat().bytes().any(|c| c.is_ascii_alphabetic()));

    /// The last word in its other forms too: "debounce" also hides debounced and debouncing, and "orchestration" hides orchestrator.
    fn ending(w: &str) -> (&str, &'static [&'static str]) {
        if w.len() > 7 && w.ends_with("ion") {
            return (&w[..w.len() - if w.ends_with("ization") { 5 } else { 3 }], &["ation", "ion", "e", "ed", "ing", "or", "er"]);
        }
        let stem = ["ing", "ed", "e", "y", "s"].iter().find_map(|e| w.strip_suffix(e)).unwrap_or(w);
        if stem.len() > 3 || stem.len() == 3 && 3 < w.len() { (stem, &["e", "y", "ed", "ing", "er", "ier", "ied"]) } else { (w, &[]) }
    }
    let form = |w: Vec<&str>, other: bool| {
        let (last, first) = w.split_last().expect("a word to hide has no letters");
        let (stem, endings) = if other { ending(last) } else { (*last, &[][..]) };
        Form { first: first.iter().map(|s| s.to_ascii_lowercase()).collect(), stem: stem.to_ascii_lowercase(), endings }
    };
    let mut parts: Vec<Form> = words.enumerate().map(|(k, w)| form(w, k == 0)).collect();
    parts.extend(extra.iter().map(|e| form(alnum_runs(e), false)));
    parts.sort_by_key(|f| std::cmp::Reverse(f.first.len()));
    (!parts.is_empty()).then_some(Hide(parts))
}

impl Form {
    fn ends(&self, word: &str) -> bool {
        let Some(tail) = word.strip_prefix(&self.stem) else { return false };
        let plural = |t: &str| matches!(t, "" | "s" | "es" | "ies");
        plural(tail) || self.endings.iter().any(|e| tail.strip_prefix(e).is_some_and(plural))
    }
}

/// What the question side of a card leaves blank: its word, each side of "X vs Y", and what its recipe lists under `hide`.
pub fn hide_on_question(term: &str, recipe: &Val) -> Option<Hide> {
    let extra: Vec<String> = recipe.at("hide").list().iter().map(Val::to_string).chain(sides(term)).collect();
    hide_pattern(term, &extra)
}
/// The scenario as the question side shows it. What the picture hides is hidden here too, or the sentence above it would give it away.
pub fn scenario_on_question(term: &str, recipe: &Val, scenario: &str) -> String {
    // a letter that stands for a word in the picture, as in the STAR method, is the article in “a hard incident”
    let extra: Vec<String> = recipe.at("hide").list().iter().map(Val::to_string).filter(|h| h.len() > 1).collect();
    hide_pattern(term, &extra).map_or(scenario.into(), |p| blank_with(scenario, &p))
}

/// Each side of "X vs Y" is half of the answer.
pub fn sides(term: &str) -> Vec<String> {
    let mut bare = String::new();
    let mut rest = term;
    while let Some(a) = rest.find('(') {
        let Some(b) = rest[a..].find(')') else { break };
        bare += &rest[..a];
        rest = &rest[a + b + 1..];
    }
    bare += rest;
    let both: Vec<Vec<&str>> = bare.split(" vs ").map(|t| t.split_whitespace().collect()).collect();
    if both.len() < 2 {
        return vec![];
    }
    let short = both.iter().map(Vec::len).min().unwrap();
    let mut out: Vec<String> = both.iter().map(|t| t.join(" ")).collect();
    if short > 1 {
        out.push(both[0][both[0].len() - short..].join(" "));
    }
    out.extend(both[1..].iter().map(|t| t[..short].join(" ")));
    out
}

/// Swaps the hidden word for underscores, keeping line breaks and spacing.
pub fn blank_with(s: &str, hide: &Hide) -> String {
    swap(s, hide, |out, words| {
        for (gap, word) in words {
            *out += gap;
            *out += &"_".repeat(word.len().max(2));
        }
    })
}
/// Swaps the hidden word for what `put` writes. It gets every word of it, with what stands between that word and the one before.
fn swap(s: &str, hide: &Hide, put: impl Fn(&mut String, &[(&str, &str)])) -> String {
    let mut runs: Vec<(usize, usize)> = vec![];
    for (i, c) in s.bytes().enumerate() {
        match runs.last_mut() {
            _ if !c.is_ascii_alphanumeric() => {}
            Some(r) if r.1 == i => r.1 = i + 1,
            _ => runs.push((i, i + 1)),
        }
    }
    let low = s.to_ascii_lowercase();
    let word = |k: usize| &low[runs[k].0..runs[k].1];
    let joined = |k: usize| s[runs[k].1..runs[k + 1].0].chars().all(|c| c.is_whitespace() || matches!(c, '/' | '-' | '_'));
    let (mut out, mut done, mut k) = (String::with_capacity(s.len()), 0, 0);
    while k < runs.len() {
        let here = |f: &&Form| {
            let n = f.first.len();
            k + n < runs.len() && f.first.iter().enumerate().all(|(j, w)| word(k + j) == w && joined(k + j)) && f.ends(word(k + n))
        };
        let Some(n) = hide.0.iter().find(here).map(|f| f.first.len() + 1) else {
            k += 1;
            continue;
        };
        out += &s[done..runs[k].0];
        let words: Vec<(&str, &str)> = (k..k + n).map(|j| (if j == k { "" } else { &s[runs[j - 1].1..runs[j].0] }, &s[runs[j].0..runs[j].1])).collect();
        put(&mut out, &words);
        done = runs[k + n - 1].1;
        k += n;
    }
    out + &s[done..]
}
/// “An elevator” becomes “a blank”: “an” is wrong there, and says that the word starts with a vowel.
fn say_blank(out: &mut String, _: &[(&str, &str)]) {
    if ["an ", "An "].iter().any(|an| out.strip_suffix(an).is_some_and(|before| !before.ends_with(char::is_alphanumeric))) {
        out.truncate(out.len() - 2);
        out.push(' ');
    }
    *out += "blank";
}
fn blank(s: &str) -> String {
    HIDE.with_borrow(|p| p.as_ref().map_or_else(|| s.to_string(), |p| blank_with(s, p)))
}

// ---------------------------------------------------------------- calm motion
#[derive(Clone, Copy, Default)]
struct Pose {
    x: Option<f64>,
    y: Option<f64>,
    sx: Option<f64>,
    sy: Option<f64>,
    turn: Option<f64>,
    opacity: Option<f64>,
}

/// A number at the start of `s`, and what comes after it.
fn lead(s: &str) -> Option<(f64, &str)> {
    let n = s.bytes().enumerate().take_while(|&(i, c)| c.is_ascii_digit() || c == b'.' || i == 0 && c == b'-').count();
    Some((s[..n].parse().ok()?, &s[n..]))
}
/// The one or two numbers between the brackets that follow.
fn pair(s: &str, unit: &str) -> Option<(f64, Option<f64>)> {
    let (a, s) = lead(s)?;
    let s = s.strip_prefix(unit).unwrap_or(s);
    if s.starts_with(')') {
        return Some((a, None));
    }
    let (b, s) = lead(s.strip_prefix(',')?.trim_start())?;
    s.strip_prefix(unit).unwrap_or(s).starts_with(')').then_some((a, Some(b)))
}

/// Position, scale, rotation and opacity in one keyframe; only what it mentions.
fn pose(css: &str) -> Pose {
    let mut out = Pose::default();
    let after = |name: &str| css.find(name).map(|i| &css[i + name.len()..]);
    if let Some((x, y)) = after("translate").and_then(|s| pair(s.strip_prefix('X').unwrap_or(s).strip_prefix('(')?, "px")) {
        (out.x, out.y) = (Some(x), Some(y.unwrap_or(0.0)));
    }
    if let Some(s) = after("scale") {
        let axis = s.as_bytes()[0];
        if let Some((v, o)) = pair(if axis == b'(' { &s[1..] } else { &s[2..] }, "") {
            (out.sx, out.sy) = match axis {
                b'X' => (Some(v), Some(1.0)),
                b'Y' => (Some(1.0), Some(v)),
                _ => (Some(v), Some(o.unwrap_or(v))),
            };
        }
    }
    out.turn = after("rotate(").and_then(lead).filter(|(_, s)| s.starts_with("deg)")).map(|t| t.0);
    out.opacity = after("opacity:").and_then(|s| lead(s.trim_start())).map(|t| t.0);
    out
}

/// The fewest seconds that a change from pose `a` to pose `b` may take. Nothing counts while it is invisible.
fn shortest(a: &Pose, b: &Pose, scale: f64, small: bool) -> f64 {
    let or = |v: Option<f64>, d: f64| v.unwrap_or(d);
    if or(a.opacity, 1.0).max(or(b.opacity, 1.0)) < 0.05 {
        return 0.0;
    }
    let far = |p: Option<f64>, q: Option<f64>, rest: f64| (or(p, rest) - or(q, rest)).abs();
    let trip = hypot(far(a.x, b.x, 0.0), far(a.y, b.y, 0.0)) * scale / MOVE_SPEED;
    let grow = far(a.sx, b.sx, 1.0).max(far(a.sy, b.sy, 1.0)) / SCALE_SPEED;
    trip.max(grow).max(far(a.turn, b.turn, 0.0) / TURN_SPEED).max(far(a.opacity, b.opacity, 1.0) / if small { 4.0 } else { 1.0 } / FADE_SPEED)
}

fn without_opacity(css: &str) -> String {
    let Some(i) = css.find("opacity:") else { return css.into() };
    let after = css[i + 8..].trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    format!("{}{after}", css[..i].strip_suffix(';').unwrap_or(&css[..i]))
}

type Frames = Vec<(f64, String)>;
struct Loop {
    c: String,
    t: Vec<f64>,
    d: Vec<String>,
    l: f64,
    timing: String,
    rule: String,
    delay: f64,
    small: bool,
    fixed: bool,
    scale: f64,
    done: bool,
    seamless: bool,
    back: bool,
}

#[derive(Clone, Copy, Default)]
struct How {
    delay: f64,
    small: bool,
    fixed: bool,
    seamless: bool,
}

/// How something rides along a path.
struct Ride<'a> {
    d: &'a str,
    base: f64,
    offset: f64,
    side: f64,
    at: (f64, f64),
    span: (f64, f64),
    ease: Option<&'a str>,
    steps: i64,
    fade: bool,
    fixed: bool,
    rest: f64,
}

#[derive(Clone, Copy, PartialEq)]
struct Rect4(Num, Num, Num, Num);

/// Collects the CSS for one illustration; class names are prefixed per word.
struct Ctx {
    p: String,
    n: usize,
    css: String,
    loops: Vec<Loop>,
    scale: f64,
    real: bool,
    steps: i64,
    dots: (HashMap<String, (f64, f64)>, f64),
    path: HashMap<String, Vec<Pt>>,
    behind: HashMap<String, (Option<Rect4>, Option<Rect4>)>,
}

/// A moment in `t` of a loop, with what it says.
fn fr(t: f64, d: impl Into<String>) -> (f64, String) {
    (t, d.into())
}

impl Ctx {
    fn add(&mut self, frames: Frames, l: f64, timing: &str, rule: String, how: How) -> String {
        self.n += 1;
        let c = format!("{}{}", self.p, self.n);
        let (t, d) = frames.into_iter().map(|(p, d)| (p / 100.0 * l, d)).unzip();
        self.loops.push(Loop {
            c: c.clone(),
            t,
            d,
            l,
            timing: timing.into(),
            rule,
            delay: how.delay,
            small: how.small,
            fixed: how.fixed || self.real,
            scale: self.scale,
            done: false,
            seamless: how.seamless,
            back: false,
        });
        c
    }
    fn anim(&mut self, frames: Frames, l: f64, timing: &str, origin: &str, how: How) -> String {
        self.add(frames, l, timing, format!("transform-box:fill-box;transform-origin:{origin}"), how)
    }
    fn raw(&mut self, frames: Frames, l: f64, rest: &str, small: bool, fixed: bool) -> String {
        self.add(frames, l, "linear", format!("transform-origin:0 0;{rest}"), How { small, fixed, ..How::default() })
    }

    /// Stretches the parts of each loop that are too quick. Animations that share a loop are stretched together, so they stay in step.
    fn calm(&mut self) {
        let mut lengths: Vec<f64> = self.loops.iter().filter(|a| !a.fixed).map(|a| a.l).collect();
        lengths.sort_by(f64::total_cmp);
        lengths.dedup();
        for l in lengths {
            let group: Vec<usize> = (0..self.loops.len()).filter(|&i| self.loops[i].l == l && !self.loops[i].fixed && !self.loops[i].done).collect();
            let mut legs: Vec<(f64, f64, f64)> = vec![];
            let mut glides: Vec<(f64, f64)> = vec![];
            let mut tail = 0.0;
            for &i in &group {
                let a = &mut self.loops[i];
                let mut poses: Vec<Pose> = a.d.iter().map(|d| pose(d)).collect();
                for k in 1..poses.len() {
                    let b = poses[k - 1];
                    let p = &mut poses[k];
                    p.x = p.x.or(b.x).or(Some(0.0));
                    p.y = p.y.or(b.y).or(Some(0.0));
                    p.sx = p.sx.or(b.sx).or(Some(1.0));
                    p.sy = p.sy.or(b.sy).or(Some(1.0));
                    p.turn = p.turn.or(b.turn).or(Some(0.0));
                    p.opacity = p.opacity.or(b.opacity).or(Some(1.0));
                }
                let (last, first) = (poses[poses.len() - 1], poses[0]);
                let far = hypot(last.x.unwrap() - first.x.unwrap_or(0.0), last.y.unwrap() - first.y.unwrap_or(0.0)) * a.scale;
                a.back = far > 12.0 && last.opacity.unwrap().min(first.opacity.unwrap_or(1.0)) > FAINT && !a.seamless;
                if a.back {
                    tail = 1.6;
                }
                for k in 1..poses.len() {
                    let (p, q) = (&poses[k - 1], &poses[k]);
                    let need = shortest(p, q, a.scale, a.small);
                    if a.t[k] - a.t[k - 1] > 0.002 * l && need != 0.0 {
                        let t0 = modulo(a.t[k - 1] + a.delay, l);
                        let t1 = t0 + a.t[k] - a.t[k - 1];
                        legs.push((t0, t1, need));
                        if hypot(q.x.unwrap() - p.x.unwrap_or(0.0), q.y.unwrap() - p.y.unwrap_or(0.0)) > 12.0 {
                            glides.push((t0, t1));
                        }
                    }
                }
            }
            let mut cuts = vec![0.0, l];
            cuts.extend(legs.iter().flat_map(|q| [round(modulo(q.0, l), 4), round(modulo(q.1, l), 4)]));
            cuts.sort_by(f64::total_cmp);
            cuts.dedup();
            let slices: Vec<Pt> = cuts.windows(2).map(|w| (w[0], w[1])).collect();
            let during = |a: f64, b: f64, c: Pt| {
                let m = (c.0 + c.1) / 2.0;
                a < m && m < b || a < m + l && m + l < b
            };
            let mut times: Vec<f64> = slices.iter().map(|&c| legs.iter().filter(|q| during(q.0, q.1, c)).map(|q| q.2 / (q.1 - q.0)).fold(1.0, f64::max)).collect();
            loop {
                let even: Vec<f64> = (0..slices.len())
                    .map(|c| {
                        let mut most = times[c];
                        for g in glides.iter().filter(|g| during(g.0, g.1, slices[c])) {
                            for d in 0..slices.len() {
                                if times[d] > most && during(g.0, g.1, slices[d]) {
                                    most = times[d];
                                }
                            }
                        }
                        most
                    })
                    .collect();
                if even == times {
                    break;
                }
                times = even;
            }
            let size: Vec<f64> = slices.iter().zip(&times).map(|(c, t)| (c.1 - c.0) * t).collect();
            let new = sum(size.iter().copied());
            let more = 1.0f64.max((SHORTEST_LOOP - tail) / new);
            let at = |t: f64| {
                let m = modulo(t, l);
                let turns = ((t - m) / l).round();
                turns * (new * more + tail) + more * sum(slices.iter().zip(&size).map(|(&(u, v), s)| s * 0.0f64.max(1.0f64.min((m - u) / (v - u)))))
            };
            for &i in &group {
                let a = &mut self.loops[i];
                if a.back && a.delay != 0.0 {
                    a.t.iter_mut().for_each(|t| *t = *t / l * new * more);
                    a.delay = a.delay / l * (new * more + tail);
                } else {
                    let late = at(a.delay);
                    a.t.iter_mut().for_each(|t| *t = at(*t + a.delay) - late);
                    a.delay = late;
                    if a.back {
                        a.t.iter_mut().for_each(|t| *t = t.min(new * more));
                    }
                }
                (a.l, a.done) = (new * more + tail, true);
                let end = a.t[a.t.len() - 1];
                if a.back {
                    let (last, first) = (without_opacity(&a.d[a.d.len() - 1]), without_opacity(&a.d[0]));
                    a.t.extend([0.8, 0.801, tail].map(|t| end + t));
                    a.d.extend([format!("{last};opacity:.3"), format!("{first};opacity:.3"), format!("{first};opacity:1")]);
                    a.d[0] = format!("{first};opacity:1");
                    let k = a.d.len() - 4;
                    a.d[k] = format!("{last};opacity:1");
                } else if end < a.l - 0.01 {
                    a.t.push(a.l);
                    a.d.push(a.d[a.d.len() - 1].clone());
                }
            }
        }
        let css = &mut self.css;
        for a in &self.loops {
            let (c, late) = (&a.c, a.delay);
            write!(css, ".{c}{{{}{}animation:{c} {}s {} infinite", a.rule, if a.rule.is_empty() { "" } else { ";" }, g(a.l, 4), a.timing).unwrap();
            if late != 0.0 {
                write!(css, ";animation-delay:{late:.2}s{}", if late > 0.0 { ";animation-fill-mode:backwards" } else { "" }).unwrap();
            }
            write!(css, "}}@keyframes {c}{{").unwrap();
            for (t, d) in a.t.iter().zip(&a.d) {
                write!(css, "{:.2}%{{{d}}}", 100.0 * t / a.l).unwrap();
            }
            css.push('}');
        }
    }

    fn settle(&mut self, l: f64, start: f64, axis: &str, origin: &str) -> String {
        let (a, b) = (100.0 * start / l, 100.0 * (start + 1.1).min(l * 0.7) / l);
        let (dim, full) = (format!("opacity:.35;transform:scale{axis}(.9)"), format!("opacity:1;transform:scale{axis}(1)"));
        self.anim(vec![fr(0.0, &*dim), fr(a, &*dim), fr(b, &*full), fr(85.0, &*full), fr(100.0, &*dim)], l, "ease-in-out", origin, How::default())
    }

    fn follow(&mut self, o: Ride, l: f64) -> String {
        let pts = sample_path(o.d);
        let mut along = vec![0.0];
        for w in pts.windows(2) {
            along.push(along[along.len() - 1] + dist(w[1], w[0]));
        }
        let total = along[along.len() - 1];
        let point = |s: f64| {
            let s = 0.0f64.max(total.min(s));
            let k = (1..along.len()).find(|&j| along[j] >= s).unwrap_or(along.len() - 1);
            let step = along[k] - along[k - 1];
            let f = (s - along[k - 1]) / if step != 0.0 { step } else { 1.0 };
            let (u, v) = (pts[k - 1], pts[k]);
            (u.0 + (v.0 - u.0) * f, u.1 + (v.1 - u.1) * f)
        };
        let place = |u: f64| {
            let s = u * total;
            let b = if o.base != 0.0 { o.base } else { 2.0 };
            let ((ax, ay), (bx, by)) = (point(s - b), point(s + b));
            let ang = (by - ay).angle(bx - ax);
            let (x, y) = if o.base != 0.0 { ((ax + bx) / 2.0, (ay + by) / 2.0) } else { point(s) };
            let (x, y) = (x + o.offset * o.side * ang.sine(), y - o.offset * o.side * ang.cosine());
            format!("transform:translate({x:.1}px,{y:.1}px) rotate({:.1}deg)", if o.base != 0.0 { deg(ang) } else { 0.0 })
        };
        let ((t0, t1), (u0, u1)) = (o.at, o.span);
        let ease = |t: f64| match o.ease {
            Some("in") => t * t,
            Some("inout") => t * t * (3.0 - 2.0 * t),
            _ => t,
        };
        let hide = o.fade;
        let mut f = vec![fr(0.0, place(u0) + if hide && t0 != 0.0 { ";opacity:0" } else { ";opacity:1" })];
        if hide && t0 != 0.0 {
            f.push(((t0 - 27.0 / l).max(0.1), place(u0) + ";opacity:0"));
        }
        let mut shares: Vec<f64> = (0..=o.steps).map(|k| k as f64 / o.steps as f64).collect();
        if !o.d.contains(['Q', 'C', 'S']) && o.ease.is_none() && u1 > u0 {
            shares.extend(along.iter().map(|u| (u / total - u0) / (u1 - u0)).filter(|&k| 0.0 < k && k < 1.0));
            shares.sort_by(f64::total_cmp);
            shares.dedup();
        }
        f.extend(shares.iter().map(|&k| (t0 + (t1 - t0) * k, place(u0 + (u1 - u0) * ease(k)) + ";opacity:1")));
        if hide {
            let gone = if o.fixed { (t1 + 27.0 / l).min(99.0) } else { 99.0 };
            f.extend([(t1.max(gone - 27.0 / l), place(u1) + ";opacity:1"), (gone, place(u1) + ";opacity:0"), (100.0, place(u1) + ";opacity:0")]);
        } else {
            f.push((100.0, place(u1) + ";opacity:1"));
        }
        let rest = place(o.rest);
        self.raw(f, l, &rest, true, o.fixed)
    }

    /// An `anim:` of a recipe. `at` takes the place of its own one.
    fn preset_of(&mut self, a: &Val, l: f64, at: Option<f64>) -> String {
        self.preset(a.at("preset").s(), a.num("L", l).f(), a.num("delay", 0).f(), a, at)
    }

    fn preset(&mut self, name: &str, l: f64, delay: f64, o: &Val, at: Option<f64>) -> String {
        let how = How { delay, ..How::default() };
        let at = at.or_else(|| o.get("at").filter(|v| matches!(v, Val::Num(_))).map(Val::f));
        let all = |f: &[(f64, &str)]| -> Frames { f.iter().map(|&(t, d)| fr(t, d)).collect() };
        if name == "keys" {
            let frames = o.at("frames").list().iter().map(|f| {
                let f = f.list();
                let v = |i: usize, d: i32| f.get(i).map_or(Num::from(d), Val::n);
                fr(v(0, 0).f(), format!("transform:translate({}px,{}px) scale({},{});opacity:{}", v(1, 0), v(2, 0), v(4, 1), v(5, 1), v(3, 1)))
            });
            return self.anim(frames.collect(), l, o.text("ease", "ease-in-out"), o.text("origin", "center"), How { seamless: o.yes("seamless"), ..how });
        }
        if let (true, Some(at)) = (matches!(name, "pop" | "pulse" | "shake"), at) {
            let (t, s) = (100.0 * at, 100.0 / l);
            let (still, moved): (&str, &[&str]) = match name {
                "pop" => ("transform:scale(1)", &["transform:scale(1.05)"]),
                "pulse" => ("opacity:1", &["opacity:.6"]),
                _ => ("transform:translate(0,0)", &["transform:translate(-2px,0)", "transform:translate(2px,0)"]),
            };
            let mut f = all(&[(0.0, still), (t, still)]);
            f.extend(moved.iter().enumerate().map(|(k, m)| fr(99.0f64.min(t + 0.5 * s * (k + 1) as f64), *m)));
            f.extend(all(&[(99.5f64.min(t + (0.7 + 0.5 * moved.len() as f64) * s), still), (100.0, still)]));
            return self.anim(f, l, "ease-in-out", "center", How::default());
        }
        let (dx, dy) = (o.num("dx", 0), o.num("dy", 0));
        let (timing, origin, f): (&str, &str, Frames) = match name {
            "blink" => ("ease-in-out", "center", all(&[(0.0, "opacity:.2"), (50.0, "opacity:1"), (100.0, "opacity:.2")])),
            "pulse" => ("ease-in-out", "center", vec![fr(0.0, "opacity:1"), fr(50.0, format!("opacity:{}", o.num("dim", 0.65))), fr(100.0, "opacity:1")]),
            "shake" => (
                "ease-in-out",
                "center",
                [(0, 0), (8, -2), (20, 2), (30, -1), (36, 0), (100, 0)]
                    .map(|(t, x)| fr(t as f64, if x == 0 { "transform:translate(0,0)".into() } else { format!("transform:translate({x}px,0)") }))
                    .into(),
            ),
            "move" => {
                let hold = o.num("hold", 15).f();
                let (home, there, end) = ("transform:translate(0,0)", format!("transform:translate({dx}px,{dy}px)"), 100.0 - hold);
                let f = if hypot(dx.f(), dy.f()) < 24.0 {
                    vec![fr(0.0, home), fr(end * 0.6, &*there), fr(100.0 - end * 0.4, there), fr(100.0, home)]
                } else {
                    vec![fr(0.0, home), fr(end, &*there), fr(100.0, there)]
                };
                (o.text("ease", "ease-in-out"), "center", f)
            }
            "fadein" => {
                let t = at.unwrap_or(0.5);
                let f = [(0.0, "opacity:0"), (100.0 * t, "opacity:0"), (100.0 * t + o.num("fade", 5).f(), "opacity:1"), (95.0, "opacity:1"), (100.0, "opacity:0")];
                ("linear", "center", all(&f))
            }
            "fadeout" => {
                let t = at.unwrap_or(0.5);
                let f = [(0.0, "opacity:1"), (100.0 * t, "opacity:1"), (100.0 * t + o.num("fade", 8).f(), "opacity:0"), (95.0, "opacity:0"), (100.0, "opacity:1")];
                ("linear", "center", all(&f))
            }
            "grow" => ("linear", "left", all(&[(0.0, "transform:scaleX(0)"), (85.0, "transform:scaleX(1)"), (100.0, "transform:scaleX(1)")])),
            "shrink" => ("linear", "left", all(&[(0.0, "transform:scaleX(1)"), (90.0, "transform:scaleX(0)"), (100.0, "transform:scaleX(0)")])),
            "rise" => return self.settle(l.max(6.0), delay, "Y", "bottom"),
            "extend" => return self.settle(l.max(6.0), delay, "X", "left"),
            "follow" => {
                let two = |k: &str, d: Pt| o.get(k).map_or(d, |v| (v.list()[0].f(), v.list()[1].f()));
                let span = two("span", (0.0, 1.0));
                let n = |k: &str, d: f64| o.num(k, d).f();
                let ride = Ride {
                    d: o.at("d").s(),
                    base: n("base", 0.0),
                    offset: n("offset", 0.0),
                    side: n("side", 1.0),
                    at: two("at", (0.0, 85.0)),
                    span,
                    ease: o.get("ease").map(Val::s),
                    steps: o.num("steps", 36).int(),
                    fade: o.yes("fade"),
                    fixed: o.yes("fixed"),
                    rest: n("rest", span.1),
                };
                return self.follow(ride, l);
            }
            "swing" | "tip" if o.yes("pivot") => {
                let (px, py) = (o.at("pivot").list()[0].n(), o.at("pivot").list()[1].n());
                let most = o.num("deg", 12);
                let rot = |a: Num| format!("transform:translate({px}px,{py}px) rotate({a}deg) translate({}px,{}px)", -px, -py);
                let zero = Num::from(0);
                let (poses, rest): (Vec<(f64, Num)>, Num) = if name == "tip" {
                    (vec![(0.0, zero), (12.0, zero), (30.0, most * 1.2), (40.0, most * 0.85), (48.0, most), (88.0, most), (100.0, zero)], most)
                } else {
                    (vec![(0.0, -most), (15.0, -most), (50.0, most), (65.0, most), (100.0, -most)], zero)
                };
                let mut f: Frames = vec![];
                for w in poses.windows(2) {
                    let ((p0, a0), (p1, a1)) = (w[0], w[1]);
                    let (a0, a1) = (a0.f(), a1.f());
                    for k in 0..if a0 != a1 { 6 } else { 1 } {
                        let k = k as f64;
                        f.push((p0 + (p1 - p0) * k / 6.0, rot(Num::F(round(a0 + (a1 - a0) * (k / 6.0).powi(2) * (3.0 - k / 3.0), 2)))));
                    }
                }
                f.push((100.0, rot(poses[poses.len() - 1].1)));
                return self.raw(f, l, &rot(rest), false, false);
            }
            "spin" if o.yes("pivot") => {
                let (px, py) = (o.at("pivot").list()[0].n(), o.at("pivot").list()[1].n());
                let turn = |a: i32| format!("transform:translate({}px,{}px) rotate({a}deg) translate({}px,{}px)", g(px, 6), g(py, 6), g(-px, 6), g(-py, 6));
                return self.raw(vec![(0.0, turn(0)), (100.0, turn(360))], l.max(SPIN), &turn(0), false, true);
            }
            "spin" => return self.anim(all(&[(0.0, "transform:rotate(0deg)"), (100.0, "transform:rotate(360deg)")]), l.max(SPIN), "linear", "center", How { fixed: true, ..how }),
            "press" => ("linear", "center", all(&[(0.0, "transform:scale(1)"), (10.0, "transform:scale(.95)"), (25.0, "transform:scale(1)"), (100.0, "transform:scale(1)")])),
            "ripple" => ("ease-out", "center", all(&[(0.0, "transform:scale(.3);opacity:.9"), (40.0, "transform:scale(1.6);opacity:0"), (100.0, "transform:scale(1.6);opacity:0")])),
            "shimmer" => ("ease-in-out", "center", all(&[(0.0, "opacity:1"), (50.0, "opacity:.65"), (100.0, "opacity:1")])),
            "flash" => ("linear", "center", all(&[(0.0, "opacity:0"), (5.0, "opacity:1"), (15.0, "opacity:0"), (100.0, "opacity:0")])),
            "swing" => ("ease-in-out", "center", all(&[(0.0, "transform:rotate(-12deg)"), (50.0, "transform:rotate(12deg)"), (100.0, "transform:rotate(-12deg)")])),
            "pull" => {
                let dy = o.num("dy", 30);
                let f = vec![
                    fr(0.0, "transform:translate(0,0)"),
                    fr(35.0, format!("transform:translate({dx}px,{dy}px)")),
                    fr(55.0, format!("transform:translate({:.1}px,{:.1}px)", -dx * 0.12, -dy * 0.12)),
                    fr(68.0, "transform:translate(0,0)"),
                    fr(100.0, "transform:translate(0,0)"),
                ];
                ("ease-out", "center", f)
            }
            "fill" => ("linear", "left", all(&[(0.0, "transform:scaleX(0)"), (60.0, "transform:scaleX(1)"), (100.0, "transform:scaleX(1)")])),
            _ => panic!("unknown preset {name}"),
        };
        self.anim(f, l, timing, origin, how)
    }
}

/// Every number in a text, as the regex -?\d+\.?\d* finds them.
fn numbers(s: &str) -> Vec<f64> {
    let (b, mut i, mut out) = (s.as_bytes(), 0, vec![]);
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let from = if i > 0 && b[i - 1] == b'-' { i - 1 } else { i };
        let digits = |mut i: usize| {
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1
            }
            i
        };
        i = digits(i);
        if i < b.len() && b[i] == b'.' {
            i = digits(i + 1);
        }
        out.push(s[from..i].parse().unwrap());
    }
    out
}

/// Points along a path of absolute M L Q C S commands.
pub fn sample_path(d: &str) -> Vec<Pt> {
    const N: i32 = 24;
    let (mut pts, mut cur, mut ctrl): (Vec<Pt>, Pt, Option<Pt>) = (vec![], (0.0, 0.0), None);
    let letters: Vec<(usize, char)> = d.char_indices().filter(|(_, c)| c.is_ascii_alphabetic()).collect();
    for (k, &(i, cmd)) in letters.iter().enumerate() {
        let step = match cmd {
            'M' | 'L' => 1,
            'Q' | 'S' => 2,
            'C' => 3,
            _ => continue,
        };
        let v = numbers(&d[i + 1..letters.get(k + 1).map_or(d.len(), |n| n.0)]);
        let xy: Vec<Pt> = v.chunks_exact(2).map(|p| (p[0], p[1])).collect();
        for seg in xy.chunks(step) {
            let mut seg = seg.to_vec();
            if cmd == 'S' {
                seg.insert(0, ctrl.map_or(cur, |c| (2.0 * cur.0 - c.0, 2.0 * cur.1 - c.1)));
            }
            if step == 1 {
                pts.push(seg[0]);
            } else {
                for k in 1..=N {
                    let mut b = vec![cur];
                    b.extend(&seg);
                    while b.len() > 1 {
                        let (k, n) = (k as f64, N as f64);
                        b = b.windows(2).map(|w| (w[0].0 + (w[1].0 - w[0].0) * k / n, w[0].1 + (w[1].1 - w[0].1) * k / n)).collect();
                    }
                    pts.push(b[0]);
                }
            }
            ctrl = if matches!(cmd, 'C' | 'S') { Some(seg[seg.len() - 2]) } else { None };
            cur = seg[seg.len() - 1];
        }
    }
    pts
}

fn cloud_path(x: Num, y: Num, w: Num, h: Num) -> String {
    let (x, y, w, h) = (x.f(), y.f(), w.f(), h.f());
    let px = |v: f64| format!("{:.1}", x + v * w / 62.0);
    let py = |v: f64| format!("{:.1}", y + v * h / 42.0);
    let r = |r: f64| format!("{:.1} {:.1}", r * w / 62.0, r * h / 42.0);
    format!("M{} {} A{} 0 0 1 {} {} A{} 0 0 1 {} {} A{} 0 0 1 {} {} Z", px(14.0), py(40.0), r(12.5), px(13.0), py(15.5), r(16.5), px(44.0), py(12.0), r(14.2), px(47.0), py(40.0))
}
fn in_cloud(u: f64, v: f64) -> bool {
    [(15.9, 27.7, 12.5), (29.1, 19.1, 16.5), (43.7, 26.2, 14.2)].iter().any(|&(a, b, r)| hypot(u - a, v - b) <= r) || (14.0..=47.0).contains(&u) && (20.0..=40.0).contains(&v)
}

/// About how wide a word is in Inter 600.
fn wide(s: &str, size: Num) -> Num {
    let each = s.chars().map(|c| {
        if "iljI.,:' ".contains(c) {
            0.28
        } else if "tfr()-".contains(c) {
            0.4
        } else if "mwMW".contains(c) {
            0.9
        } else if c.is_uppercase() {
            0.68
        } else {
            0.59
        }
    });
    if s.is_empty() { Num::from(0) } else { size * sum(each) }
}

type Spot = (Num, Num);
fn iconed(name: &str, x: Num, y: Num, w: Num, h: Num, lines: &[&str], size: Num) -> ((Num, Num, Num), Spot) {
    assert!(ICONS.iter().any(|i| i.0 == name), "unknown icon {name}: src/icons.rs has {}", ICONS.iter().map(|i| i.0).collect::<Vec<_>>().join(", "));
    let tall = Num::from(lines.len()) * (size + 2);
    let across = lines.iter().map(|t| wide(t, size)).reduce(|a, b| a.max(b)).unwrap();
    if h >= 21 + tall + 8 {
        let k = Num::from(26).min(h - tall - 11);
        let top = y + (h - k - 4 - tall) / 2;
        return ((x + (w - k) / 2, top, k), (x + w / 2, top + k + 4 + tall / 2));
    }
    let k = Num::from(18).min(h - 10);
    let left = x + (w - k - 6 - across) / 2;
    ((left, y + (h - k) / 2, k), (left + k + 6 + across / 2, y + h / 2))
}

fn short(q: f64, digits: usize) -> String {
    let s = format!("{q:.digits$}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn icon(name: &str, (x, y, k): (Num, Num, Num), col: &str) -> String {
    let (x, y, f) = (x.f(), y.f(), k.f() / 24.0);
    let all = ICONS.iter().find(|i| i.0 == name).unwrap().1;
    let n = |q: f64| short(q, 2);
    let mut d: Vec<String> = vec![];
    for (i, letter) in all.char_indices().filter(|c| c.1.is_ascii_uppercase()) {
        let rest = &all[i + 1..];
        let v: Vec<f64> = rest[..rest.find(|c: char| c.is_ascii_uppercase()).unwrap_or(rest.len())].split_whitespace().map(|v| v.parse().unwrap()).collect();
        let p: Vec<String> = if letter == 'A' {
            vec![n(v[0] * f), n(v[1] * f), g(v[2], 6), g(v[3], 6), g(v[4], 6), n(x + v[5] * f), n(y + v[6] * f)]
        } else {
            v.iter().enumerate().map(|(i, q)| n(if i % 2 == 1 { y } else { x } + q * f)).collect()
        };
        d.push(format!("{letter}{}", p.join(" ")));
    }
    format!(r#"<path d="{}" fill="none" stroke="{col}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#, d.join(" "))
}

fn bubble_path(x: Num, y: Num, w: Num, h: Num) -> String {
    let n = 9;
    let (cx, cy, rx, ry) = ((x + w / 2).f(), (y + h / 2).f(), (w / 2 * 0.84).f(), (h / 2 * 0.82).f());
    let p: Vec<Pt> = (0..n).map(|k| 2.0 * PI * (k as f64 + 0.5) / n as f64 + PI / 2.0).map(|a| (cx + rx * a.cosine(), cy + ry * a.sine())).collect();
    let mut d = format!("M{:.1} {:.1}", p[0].0, p[0].1);
    for (k, a) in p.iter().enumerate() {
        let b = p[(k + 1) % n];
        let r = hypot(b.0 - a.0, b.1 - a.1) * 0.56;
        write!(d, " A{r:.1} {r:.1} 0 0 1 {:.1} {:.1}", b.0, b.1).unwrap();
    }
    d + " Z"
}

fn speech_path(x: f64, y: f64, w: f64, h: f64, tail: Option<Pt>, r: f64, mut base: f64) -> String {
    let r = r.min(h * 0.3).min(w * 0.3);
    let (mut side, mut at) = ("", 0.0);
    if let Some((tx, ty)) = tail {
        let out = [("bottom", ty - (y + h)), ("top", y - ty), ("right", tx - (x + w)), ("left", x - tx)];
        side = out.iter().fold(out[0], |a, &b| if b.1 > a.1 { b } else { a }).0;
        let level = matches!(side, "top" | "bottom");
        base = base.min((if level { w } else { h }) - 2.0 * r);
        let (lo, hi) = if level { (x + r, x + w - r - base) } else { (y + r, y + h - r - base) };
        at = lo.max(hi.min((if level { tx } else { ty }) - base / 2.0));
    }
    let spike = |name: &str, a: Pt, b: Pt| match tail {
        Some(t) if side == name => format!(" L{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1}", a.0, a.1, t.0, t.1, b.0, b.1),
        _ => String::new(),
    };
    let (e, b) = (x + w, y + h);
    format!("M{:.1} {y:.1}", x + r)
        + &spike("top", (at, y), (at + base, y))
        + &format!(" L{:.1} {y:.1} Q{e:.1} {y:.1} {e:.1} {:.1}", x + w - r, y + r)
        + &spike("right", (e, at), (e, at + base))
        + &format!(" L{e:.1} {:.1} Q{e:.1} {b:.1} {:.1} {b:.1}", y + h - r, x + w - r)
        + &spike("bottom", (at + base, b), (at, b))
        + &format!(" L{:.1} {b:.1} Q{x:.1} {b:.1} {x:.1} {:.1}", x + r, y + h - r)
        + &spike("left", (x, at + base), (x, at))
        + &format!(" L{x:.1} {:.1} Q{x:.1} {y:.1} {:.1} {y:.1} Z", y + r, x + r)
}

struct Font<'a> {
    size: Num,
    color: &'a str,
    weight: Num,
    anchor: &'a str,
    cls: &'a str,
    font: &'a str,
}
fn font<'a>(size: impl Into<Num>, color: &'a str, weight: i32, anchor: &'a str) -> Font<'a> {
    Font { size: size.into(), color, weight: weight.into(), anchor, cls: "", font: "Inter" }
}

fn one_text(x: f64, y: f64, s: &str, f: &Font, cls: &str) -> String {
    let c = if cls.is_empty() { String::new() } else { format!(r#" class="{cls}""#) };
    let color = match f.color {
        ACCENT => ACCENT_DARK,
        RED => "#b91c1c",
        GREEN => "#166534",
        AMBER => "#92400e",
        c => c,
    };
    let family = match f.font {
        "Inter" => "Inter, sans-serif",
        "heading" => "Bricolage Grotesque, Inter, sans-serif",
        o => panic!("unknown font {o}"),
    };
    format!(r#"<text{c} x="{x:.1}" y="{y:.1}" font-family="{family}" font-size="{}" font-weight="{}" fill="{color}" text-anchor="{}">{}</text>"#, f.size, f.weight, f.anchor, esc(s))
}
fn masked_text(x: impl Into<Num>, y: impl Into<Num>, s: &str, f: &Font, masked: &str) -> String {
    let (x, y) = (x.into().f(), y.into().f());
    if masked != s {
        let cls = |k: &str| format!("{} {k}", f.cls).trim().to_string();
        return one_text(x, y, s, f, &cls("ans")) + &one_text(x, y, masked, f, &cls("ans-gap"));
    }
    one_text(x, y, s, f, f.cls)
}
fn text(x: impl Into<Num>, y: impl Into<Num>, s: &str, f: &Font) -> String {
    masked_text(x, y, s, f, &blank(s))
}

fn arrow_head(x2: f64, y2: f64, ang: f64, color: &str, size: f64) -> String {
    let (a1, a2) = (ang + rad(150.0), ang - rad(150.0));
    format!(
        r#"<path d="M{:.1} {:.1} L{x2:.1} {y2:.1} L{:.1} {:.1}" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
        x2 + size * a1.cosine(),
        y2 + size * a1.sine(),
        x2 + size * a2.cosine(),
        y2 + size * a2.sine()
    )
}
fn class(c: &str) -> String {
    if c.is_empty() { String::new() } else { format!(r#" class="{c}""#) }
}

// ---------------------------------------------------------------- timeline
const LEAD: f64 = 0.3;
const GLOW: f64 = 0.24;
const REST: f64 = 1.6;

fn timeline(r: &Val, cx: &mut Ctx) -> (Num, String) {
    let l = r.num("L", 6.0).f();
    let tracks = r.at("tracks").list();
    let (x0, x1) = (96, W - 16);
    let span = (x1 - x0) as f64;
    let tx = |t: f64| x0 as f64 + span * t / l;
    let sweep = l.max(span * cx.scale / MOVE_SPEED).max(SHORTEST_LOOP - LEAD - REST);
    let full = LEAD + sweep + REST;
    let light = |cx: &mut Ctx, t: f64| {
        let on = LEAD + sweep * t / l;
        let at = [(0.0, "0.15"), (on, "0.15"), (on + GLOW, "1"), ((on + GLOW).max(full - REST), "1"), (full - REST / 2.0, "0.15"), (full, "0.15")];
        let f = at.iter().map(|&(u, o)| fr(100.0 * u / full, format!("opacity:{o}"))).collect();
        cx.add(f, full, "linear", String::new(), How { small: true, fixed: true, ..How::default() })
    };
    let rowh = r.num("rowh", 44);
    let h = 20 + rowh * tracks.len() + if r.yes("axis") { 16 } else { 0 };
    let mut s = String::new();
    for (i, tr) in tracks.iter().enumerate() {
        let y = 28 + Num::from(i) * rowh;
        s += &text(12, y + 4, &tr.at("label").to_string(), &font(10.5, MUTED, 600, "start"));
        write!(s, r#"<line x1="{x0}" y1="{y}" x2="{x1}" y2="{y}" stroke="{LINE}" stroke-width="2"/>"#).unwrap();
        for w in tr.at("windows").list() {
            let (a, b, t) = (tx(w.at("from").f()), tx(w.at("to").f()), word(w, "tone", "accent"));
            write!(s, r#"<rect x="{a:.1}" y="{}" width="{:.1}" height="26" rx="5" fill="{}" stroke="{}" stroke-width="1.2"/>"#, y - 13, b - a, fill(t), tone(t)).unwrap();
            if let Some(lab) = w.some("label") {
                s += &text((a + b) / 2.0, y - 16, &lab.to_string(), &font(9, tone(t), 600, "middle"));
            }
        }
        let col = tone(word(tr, "tone", "ink"));
        for t in tr.at("dots").list() {
            let x = tx(t.f());
            let ca = if r.flag("animate", true) { format!(r#" data-mark="" class="{}""#, light(cx, t.f())) } else { String::new() };
            match tr.text("kind", "dot") {
                "check" => write!(s, r##"<g{ca}><circle cx="{x:.1}" cy="{y}" r="9" fill="{col}"/><path d="M{:.1} {y} L{:.1} {} L{:.1} {}" fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round"/></g>"##, x - 4.0, x - 1.0, y + 4, x + 4.5, y - 4),
                "cross" => write!(s, r##"<g{ca}><circle cx="{x:.1}" cy="{y}" r="9" fill="{RED}"/><path d="M{a:.1} {t} L{b:.1} {u} M{b:.1} {t} L{a:.1} {u}" stroke="#fff" stroke-width="2.2" stroke-linecap="round"/></g>"##, a = x - 4.0, b = x + 4.0, t = y - 4, u = y + 4),
                "heart" => write!(s, r#"<path{ca} d="M{x:.1} {} L{:.1} {y} A7.5 7.5 0 0 1 {x:.1} {} A7.5 7.5 0 0 1 {:.1} {y} Z" fill="{RED}"/>"#, y + 11, x - 11.0, y - 9, x + 11.0),
                "tick" => write!(s, r#"<line{ca} x1="{x:.1}" y1="{}" x2="{x:.1}" y2="{}" stroke="{col}" stroke-width="3" stroke-linecap="round"/>"#, y - 9, y + 9),
                _ => write!(s, r#"<circle{ca} cx="{x:.1}" cy="{y}" r="6" fill="{col}"/>"#),
            }
            .unwrap();
        }
        for lab in tr.at("labels").list() {
            s += &text(tx(lab.at("t").f()), y + 22, &lab.at("text").to_string(), &font(9, MUTED, 500, "middle"));
        }
    }
    if let Some(a) = r.some("axis") {
        s += &text(x0, h - 4, &a.to_string(), &font(9, MUTED, 500, "start"));
    }
    if r.flag("playhead", true) {
        let w = x1 - x0;
        let at = [(0.0, 0, "1"), (LEAD, 0, "1"), (LEAD + sweep, w, "1"), (full - REST / 2.0, w, "0.3"), (full - REST / 2.0 + 0.001, 0, "0.3"), (full, 0, "1")];
        let f = at.iter().map(|&(u, x, o)| fr(100.0 * u / full, format!("transform:translateX({x}px);opacity:{o}"))).collect();
        let c = cx.anim(f, full, "linear", "center", How { fixed: true, ..How::default() });
        write!(s, r#"<line class="{c}" x1="{x0}" y1="10" x2="{x0}" y2="{}" stroke="{INK}" stroke-width="1.5" stroke-opacity=".35"/>"#, h - 8).unwrap();
    }
    (h, s)
}

// ---------------------------------------------------------------- flow
struct Edge<'a> {
    v: &'a Val,
    from: String,
    to: String,
    ends: (Pt, Pt),
}
impl Edge<'_> {
    fn dots(&self) -> i64 {
        self.v.some("dots").map_or(0, |d| d.n().int())
    }
    fn blocked(&self) -> bool {
        self.v.yes("blocked")
    }
}

/// Step number for each dotted edge: an edge starts once every edge into its first box has finished.
fn edge_order(edges: &[Edge]) -> HashMap<usize, Vec<i64>> {
    struct Walk<'a> {
        live: Vec<usize>,
        edges: &'a [Edge<'a>],
        state: HashMap<&'a str, u8>,
        back: BTreeSet<usize>,
    }
    impl<'a> Walk<'a> {
        fn walk(&mut self, n: &'a str) {
            self.state.insert(n, 1);
            for i in self.live.clone() {
                let e = &self.edges[i];
                if e.from != n {
                    continue;
                }
                match self.state.get(e.to.as_str()) {
                    Some(1) => {
                        self.back.insert(i);
                    }
                    None => self.walk(&e.to),
                    _ => {}
                }
            }
            self.state.insert(n, 2);
        }
        fn level(&self, i: usize) -> i64 {
            let before = self.live.iter().filter(|&&p| self.edges[p].to == self.edges[i].from && !self.back.contains(&p));
            1 + before.map(|&p| self.level(p)).max().unwrap_or(0)
        }
    }
    let live: Vec<usize> = (0..edges.len()).filter(|&i| edges[i].v.yes("dots")).collect();
    let mut w = Walk { live: live.clone(), edges, state: HashMap::new(), back: BTreeSet::new() };
    let first = live.iter().filter(|&&i| !live.iter().any(|&j| edges[j].to == edges[i].from));
    for &i in first.chain(&live) {
        if !w.state.contains_key(edges[i].from.as_str()) {
            w.walk(&edges[i].from);
        }
    }
    live.iter().map(|&i| (i, vec![w.level(i)])).collect()
}

/// The same for the arrows of a recipe, by their place in the list.
pub fn order_of(edges: &[Val]) -> HashMap<usize, i64> {
    let all: Vec<Edge> = edges.iter().map(|v| Edge { v, from: v.at("from").to_string(), to: v.at("to").to_string(), ends: Default::default() }).collect();
    edge_order(&all).into_iter().map(|(i, s)| (i, s[0])).collect()
}

/// Seconds a dot spends inside a box between coming in at `p` and leaving at `q`.
fn through(p: Pt, q: Pt, v: f64) -> f64 {
    dist(p, q).max(36.0) / v
}

#[allow(clippy::too_many_arguments)]
fn cylinder(x: Num, y: Num, w: Num, h: Num, fl: &str, stroke: &str, cls: &str) -> String {
    format!(
        r#"<g{cls}><path d="M{x} {} L{x} {} A{r} 6 0 0 0 {e} {} L{e} {}" fill="{fl}" stroke="{stroke}" stroke-width="2"/><ellipse cx="{}" cy="{}" rx="{r}" ry="6" fill="{fl}" stroke="{stroke}" stroke-width="2"/></g>"#,
        y + 6,
        y + h - 6,
        y + h - 6,
        y + 6,
        x + w / 2,
        y + 6,
        r = w / 2,
        e = x + w
    )
}

/// `carry: B` on an edge or an arrow: a traveling dot with a letter or a short value in it.
fn carried(c: &str, x: f64, y: f64, word: &str, col: &str) -> String {
    let w = 19.0f64.max(9.0 + 6.6 * word.chars().count() as f64);
    format!(r##"<g class="{c}" data-mark=""><rect x="{:.1}" y="{:.1}" width="{w:.1}" height="19" rx="9.5" fill="#fff" stroke="{col}" stroke-width="2"/>"##, x - w / 2.0, y - 9.5)
        + &text(x, y + 4.0, word, &font(11, col, 700, "middle"))
        + "</g>"
}

fn is_device(s: &str) -> bool {
    matches!(s, "server" | "laptop" | "mobile" | "tablet" | "browser")
}
pub fn tower(x: Num, w: Num, h: Num) -> (Num, Num) {
    let tw = w.min(h * 0.62);
    (x + (w - tw) / 2, tw)
}

/// Dots that leave one box, or go into one box, set off and arrive together. `trips`: (key, end, from, to). Returns when each one arrives.
fn together<K: PartialEq>(trips: &[(usize, f64, K, K)]) -> HashMap<usize, f64> {
    let mut ends: Vec<f64> = trips.iter().map(|t| t.1).collect();
    loop {
        let new: Vec<f64> = trips.iter().map(|t| trips.iter().zip(&ends).filter(|(u, _)| u.2 == t.2 || u.3 == t.3).map(|(_, e)| *e).fold(f64::NEG_INFINITY, f64::max)).collect();
        if new == ends {
            return trips.iter().map(|t| t.0).zip(ends).collect();
        }
        ends = new;
    }
}

struct Trip {
    t0: f64,
    t1: f64,
    back: bool,
    period: f64,
    late: f64,
}
type Trips = HashMap<usize, Vec<Trip>>;

/// When each dot travels, and the length of the loop.
fn dot_trips(all: &[Edge], steps: &HashMap<usize, Vec<i64>>, l: f64, v: f64) -> (Trips, f64) {
    let edges: Vec<usize> = (0..all.len()).filter(|i| steps.contains_key(i) || steps.is_empty() && all[*i].v.yes("dots")).collect();
    let lasts = |i: usize| dist(all[i].ends.0, all[i].ends.1) * if all[i].blocked() { 0.5 } else { 1.0 } / v;
    let mut out: Trips = HashMap::new();
    if !steps.is_empty() {
        let (mut landed, mut clock): (HashMap<&str, Vec<(f64, Pt)>>, f64) = (HashMap::new(), 0.5);
        for k in steps.values().flatten().map(|k| k.abs()).collect::<BTreeSet<_>>() {
            let now: Vec<(usize, bool)> = edges.iter().flat_map(|&e| steps[&e].iter().filter(|j| j.abs() == k).map(move |&j| (e, j < 0))).collect();
            let mut plan: Vec<(f64, f64, &str, &str)> = vec![];
            for &(e, back) in &now {
                let d = &all[e];
                let (n, m, p) = if back { (&d.to, &d.from, d.ends.1) } else { (&d.from, &d.to, d.ends.0) };
                let t0 = landed.get(n.as_str()).into_iter().flatten().map(|&(t, at)| t + through(at, p, v)).reduce(f64::max).unwrap_or(clock);
                plan.push((t0, t0 + lasts(e), n, m));
            }
            let free: Vec<_> = plan.iter().enumerate().filter(|(i, _)| !all[now[*i].0].blocked()).map(|(i, t)| (i, t.1, t.2, t.3)).collect();
            let stop = together(&free);
            let mut just: HashMap<&str, Vec<(f64, Pt)>> = HashMap::new();
            let mut latest = f64::NEG_INFINITY;
            for (i, &(e, back)) in now.iter().enumerate() {
                let (t0, t1) = (plan[i].0, stop.get(&i).copied().unwrap_or(plan[i].1));
                out.entry(e).or_default().push(Trip { t0, t1, back, period: 0.0, late: 0.0 });
                just.entry(plan[i].3).or_default().push((t1, if back { all[e].ends.0 } else { all[e].ends.1 }));
                latest = latest.max(t1);
            }
            landed = just;
            clock = latest + 0.6;
        }
        let l = SHORTEST_LOOP.max(clock + 1.0);
        out.values_mut().flatten().for_each(|t| t.period = l);
        return (out, l);
    }
    if edges.is_empty() {
        return (out, l);
    }
    // steady traffic: every edge keeps its own rhythm, and a dot leaves a box when one that went in would come out
    let dur = |i: usize| all[i].v.num("dur", l).f();
    let mut slow = 1.0f64;
    for &i in &edges {
        slow = slow.max((lasts(i) + if all[i].v.yes("packed") { 1.3 } else { 0.8 }) / dur(i));
        slow = slow.max((if all[i].dots() == 1 { 3.5 } else { 0.6 * all[i].dots() as f64 }) / dur(i));
    }
    struct Came {
        t: f64,
        at: Pt,
        gap: f64,
        taken: i64,
        turn: bool,
    }
    let (mut into, order): (HashMap<&str, Vec<Came>>, _) = (HashMap::new(), edge_order(all));
    for k in edges.iter().map(|e| order[e][0]).collect::<BTreeSet<_>>() {
        let now: Vec<usize> = edges.iter().copied().filter(|e| order[e][0] == k).collect();
        let (mut plan, mut turns): (Vec<(f64, f64, &str, &str)>, BTreeSet<usize>) = (vec![], BTreeSet::new());
        for (i, &e) in now.iter().enumerate() {
            let d = &all[e];
            let came = into.get_mut(d.from.as_str());
            let (mut start, mut every) = (0.0, 0.0);
            let gap = dur(e) * slow / d.dots() as f64;
            if let Some(came) = came {
                (start, every) = came.iter().map(|c| (c.t + through(c.at, d.ends.0, v), c.gap)).reduce(|a, b| if b.0 > a.0 || b.0 == a.0 && b.1 > a.1 { b } else { a }).unwrap();
                if gap > 1.4 * every {
                    start += every * came[0].taken as f64;
                    came[0].taken += 1;
                    turns.insert(i);
                }
                if came.iter().any(|c| c.turn) {
                    turns.insert(i);
                }
            }
            let _ = every;
            plan.push((start, start + lasts(e), &d.from, &d.to));
        }
        let free: Vec<_> = plan.iter().enumerate().filter(|(i, _)| !turns.contains(i) && !all[now[*i]].blocked()).map(|(i, t)| (i, t.1, t.2, t.3)).collect();
        let stop = together(&free);
        for (i, &e) in now.iter().enumerate() {
            let (start, t1) = (plan[i].0, stop.get(&i).copied().unwrap_or(plan[i].1));
            let period = dur(e) * slow;
            let t1 = t1.min(start + lasts(e).max(period - 0.8));
            let gap = period / all[e].dots() as f64;
            let each = (0..all[e].dots()).map(|j| Trip { t0: 0.5, t1: 0.5 + t1 - start, back: false, period, late: modulo(start + j as f64 * gap, period) });
            out.insert(e, each.collect());
            into.entry(&all[e].to).or_default().push(Came { t: t1, at: all[e].ends.1, gap, taken: 0, turn: turns.contains(&i) });
        }
    }
    (out, l)
}

fn flow(r: &Val, cx: &mut Ctx) -> (Num, String) {
    let all = r.at("nodes").list();
    let sized = |n: &Val| (n.at("x").n(), n.at("y").n(), n.num("w", 80), n.num("h", 40));
    let node = |id: &str| all.iter().rev().find(|n| n.at("id").to_string() == id).unwrap_or_else(|| panic!("a flow has no node {id}"));
    let h = r.num("h", 170);
    let mut l = r.num("L", 2.0).f();
    let v = DOT_SPEED / cx.scale;
    let center = |n: &Val| {
        let (x, y, w, h) = sized(n);
        ((x + w / 2).f(), (y + h / 2).f())
    };
    let edge_pt = |n: &Val, (tx, ty): Pt, (px, py): Pt| -> Pt {
        let (cx_, cy_) = center(n);
        let (dx, dy) = (tx - px, ty - py);
        if dx == 0.0 && dy == 0.0 {
            return (px, py);
        }
        let (x, y, w, h) = sized(n);
        if n.is("shape", "cloud") {
            let out = |k: f64| !in_cloud((px + dx * k - x.f()) * 62.0 / w.f(), (py + dy * k - y.f()) * 42.0 / h.f());
            let k = (0..=400).map(|k| k as f64 / 400.0).find(|&k| out(k)).unwrap_or(0.0);
            return (px + dx * k, py + dy * k);
        }
        let w = if n.is("shape", "server") { tower(x, w, h).1 } else { w };
        let sx = if dx != 0.0 { (w.f() / 2.0 + (cx_ - px) * 1f64.copysign(dx)) / dx.abs() } else { 1e9 };
        let sy = if dy != 0.0 { (h.f() / 2.0 + (cy_ - py) * 1f64.copysign(dy)) / dy.abs() } else { 1e9 };
        let k = 0.0f64.max(sx.min(sy));
        (px + dx * k, py + dy * k)
    };
    let edges: Vec<Edge> = r
        .at("edges")
        .list()
        .iter()
        .map(|e| {
            let (from, to) = (e.at("from").to_string(), e.at("to").to_string());
            let (a, b) = (node(&from), node(&to));
            let ((mut ax, mut ay), (mut bx, mut by)) = (center(a), center(b));
            let off = e.num("offset", 0).f();
            if off != 0.0 {
                let (nx, ny) = (-(by - ay), bx - ax);
                let mut ln = hypot(nx, ny);
                if ln == 0.0 {
                    ln = 1.0;
                }
                let (sx, sy) = (nx / ln * off, ny / ln * off);
                (ax, ay, bx, by) = (ax + sx, ay + sy, bx + sx, by + sy);
            }
            let ends = (edge_pt(a, (bx, by), (ax, ay)), edge_pt(b, (ax, ay), (bx, by)));
            Edge { v: e, from, to, ends }
        })
        .collect();
    let mut steps: HashMap<usize, Vec<i64>> = HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        if let Some(k) = e.v.some("step") {
            steps.insert(i, if let Val::List(l) = k { l.iter().map(|k| k.n().int()).collect() } else { vec![k.n().int()] });
        }
    }
    if steps.is_empty() && r.yes("order") {
        steps = edge_order(&edges);
    }
    let els = r.at("els").list();
    let mut s = String::new();
    for el in els.iter().filter(|e| e.is("p", "map")) {
        s += &prim(el, cx, l);
    }
    let (trips, new) = dot_trips(&edges, &steps, l, v);
    l = new;
    let mut arrive: HashMap<&str, f64> = HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        for t in trips.get(&i).into_iter().flatten() {
            let n = arrive.entry(if t.back { &e.from } else { &e.to }).or_insert(0.0);
            *n = t.t1.max(*n);
        }
    }
    for (i, ed) in edges.iter().enumerate() {
        let (e, ((x1, y1), (x2, y2))) = (ed.v, ed.ends);
        let first = s.len();
        let col = tone(word(e, "tone", "ink"));
        let dash = if e.yes("dashed") { r#" stroke-dasharray="5 4""# } else { "" };
        let ang = (y2 - y1).angle(x2 - x1);
        let (cos, sin) = (ang.cosine(), ang.sine());
        let (x2g, y2g, x1g, y1g) = (x2 - 4.0 * cos, y2 - 4.0 * sin, x1 + 4.0 * cos, y1 + 4.0 * sin);
        let (mx, my) = ((x1g + x2g) / 2.0, (y1g + y2g) / 2.0);
        write!(s, r#"<line x1="{x1g:.1}" y1="{y1g:.1}" x2="{x2g:.1}" y2="{y2g:.1}" stroke="{col}" stroke-width="2"{dash}/>"#).unwrap();
        if ed.blocked() {
            let (a, b, c, d) = (mx - 6.0, my - 6.0, mx + 6.0, my + 6.0);
            write!(s, r#"<path d="M{a:.1} {b:.1} L{c:.1} {d:.1} M{c:.1} {b:.1} L{a:.1} {d:.1}" stroke="{RED}" stroke-width="3" stroke-linecap="round"/>"#).unwrap();
        } else {
            if !e.yes("nohead") {
                s += &arrow_head(x2g, y2g, ang, col, 7.0);
            }
            if e.yes("both") {
                s += &arrow_head(x1g, y1g, ang + PI, col, 7.0);
            }
        }
        if let Some(lab) = e.some("label") {
            s += &text(mx + e.num("lx", 0).f(), my + e.num("ly", -7).f(), &lab.to_string(), &font(9, tone(word(e, "label_tone", "muted")), 600, "middle"));
        }
        if let Some(a) = e.some("anim") {
            let c = cx.preset_of(a, l, None);
            s.insert_str(first, &format!(r#"<g class="{c}">"#));
            s += "</g>";
        }
        let own = word(e, "tone", "");
        let dcol = tone(e.some("dot_tone").map_or(if matches!(own, "red" | "green" | "amber") { own } else { "accent" }, Val::s));
        let Some(mine) = trips.get(&i).filter(|t| !t.is_empty()) else { continue };
        let blocked = ed.blocked();
        let stop = if blocked { 0.5 } else { 1.0 };
        let covers = |id: &str| matches!(word(node(id), "shape", "box"), "box" | "pill" | "db" | "cloud");
        let opaque = [covers(&ed.from), covers(&ed.to)];
        let under = |u: usize| opaque[u] && !(u == 1 && blocked);
        let packed = e.some("packed").map(|p| p.n().int());
        let columns = |p: i64| (p as f64 / 2.0).ceil();
        let size: Num = packed.map_or(4.5.into(), |p| (4.5 * columns(p) + 4.0).into());
        let spot = |u: usize, spare: f64| {
            let k = if under(u) { spare } else { -4.0 };
            let u = u as f64;
            (x1 + (x2 - x1) * u * stop + (2.0 * u - 1.0) * k * cos, y1 + (y2 - y1) * u * stop + (2.0 * u - 1.0) * k * sin)
        };
        let room = size.f() + 2.0;
        let home = spot(0, room);
        let put = |p: Pt, o: i32| format!("transform:translate({:.1}px,{:.1}px);opacity:{o}", p.0 - home.0, p.1 - home.1);
        let lanes: Vec<&[Trip]> = if steps.is_empty() { mine.chunks(1).collect() } else { vec![&mine[..]] };
        for lane in lanes {
            let period = lane[0].period;
            let mut f: Frames = vec![];
            for t in lane {
                let (a, b) = if t.back { (1, 0) } else { (0, 1) };
                let pace = dist(spot(0, 0.0), spot(1, 0.0)) / (t.t1 - t.t0);
                let before = if under(a) { room.min(0.45 * pace) } else { 0.0 };
                let after = if under(b) { room } else { 0.0 };
                let (p, q) = (spot(a, before), spot(b, after));
                let (g0, g1, blink) = (100.0 * (t.t0 - before / pace) / period, 100.0 * (t.t1 + after / pace) / period, 100.0 * 0.25 / period);
                let last = if blocked || under(b) { 0.0 } else { blink };
                let along = |share: f64| put((p.0 + (q.0 - p.0) * share, p.1 + (q.1 - p.1) * share), 1);
                f.push((g0 - 0.01, put(p, 0)));
                f.push((g0 + blink, along(blink / (g1 - g0))));
                f.push((g1 - last, along(1.0 - last / (g1 - g0))));
                f.push((g1 + if blocked { 3.0 * blink } else { 0.01 }, put(q, 0)));
            }
            let start = f[0].1.clone();
            f.insert(0, (0.0, start.clone()));
            f.push((100.0, start));
            let steady = steps.is_empty();
            let c = cx.anim(f, period, "linear", "center", How { small: true, delay: if steady { lane[0].late - period } else { 0.0 }, fixed: steady, seamless: false });
            let (x, y) = home;
            let n = e.get("packed").map_or(1, |p| p.n().int());
            if let Some(w) = e.some("carry") {
                s += &carried(&c, x, y, &w.to_string(), dcol);
            } else if n > 1 {
                let many = columns(n);
                let wide = 9 * many as i64 + 7;
                write!(
                    s,
                    r##"<g class="{c}" data-mark=""><rect x="{:.1}" y="{:.1}" width="{wide}" height="25" rx="7" fill="#fff" stroke="{dcol}" stroke-width="1.8"/>"##,
                    x - wide as f64 / 2.0,
                    y - 12.5
                )
                .unwrap();
                for k in 0..n {
                    let (a, b) = (x + 9.0 * ((k / 2) as f64 - (many - 1.0) / 2.0), y + 9.0 * (k % 2) as f64 - 4.5);
                    write!(s, r#"<circle cx="{a:.1}" cy="{b:.1}" r="3.2" fill="{dcol}"/>"#).unwrap();
                }
                s += "</g>";
            } else {
                write!(s, r#"<circle class="{c}" cx="{x:.1}" cy="{y:.1}" r="{size}" fill="{dcol}"/>"#).unwrap();
            }
        }
    }
    cx.steps = last_step(all);
    for n in all {
        let first = s.len();
        let st = word(n, "tone", "white");
        let stroke = tone(word(n, "stroke", if st != "red" { "ink" } else { "red" }));
        let shape = word(n, "shape", "box");
        let id = n.at("id").to_string();
        let mut cls = String::new();
        let mut whole = false;
        if let Some(a) = n.some("anim") {
            let c = if steps.is_empty() {
                cx.preset_of(a, l, None)
            } else {
                let mut when: Vec<f64> = vec![];
                for i in 0..edges.len() {
                    if let (Some(ts), Some(ks)) = (trips.get(&i), steps.get(&i)) {
                        let mut ks = ks.clone();
                        ks.sort_by_key(|k| k.abs());
                        when.extend(ts.iter().zip(ks).filter(|(_, k)| a.get("step").is_some_and(|s| s.n().int() == k.abs())).map(|(t, _)| t.t1));
                    }
                }
                if when.is_empty() {
                    when.extend(arrive.get(id.as_str()));
                }
                cx.preset(a.at("preset").s(), l, 0.0, a, when.into_iter().reduce(f64::max).map(|t| t / l))
            };
            cls = class(&c);
            whole = !matches!(a.at("preset").s(), "pulse" | "blink" | "shimmer");
        }
        if whole {
            write!(s, "<g{cls}>").unwrap();
            cls.clear();
        }
        let (x, y, w, h) = sized(n);
        let dash = if n.yes("dashed") { r#" stroke-dasharray="5 4""# } else { "" };
        let mut col = "";
        match shape {
            "db" => s += &cylinder(x, y, w, h, fill(st), stroke, &cls),
            "circle" => write!(s, r#"<circle{cls} cx="{}" cy="{}" r="{}" fill="{}" stroke="{stroke}" stroke-width="2"/>"#, x + w / 2, y + h / 2, w.min(h) / 2, fill(st)).unwrap(),
            "pill" => write!(s, r#"<rect{cls} x="{x}" y="{y}" width="{w}" height="{h}" rx="{}" fill="{}" stroke="{stroke}" stroke-width="2"/>"#, h / 2, fill(st)).unwrap(),
            "cloud" => write!(s, r#"<path{cls} d="{}" fill="{}" stroke="{stroke}" stroke-width="2" stroke-linejoin="round"{dash}/>"#, cloud_path(x, y, w, h), fill(st)).unwrap(),
            "none" => {}
            "person" => {
                let (k, many) = (h / 46, n.num("count", 1).int());
                col = if st == "white" { "ink" } else { st };
                for j in 0..many {
                    let at = x + w / 2 + (Num::from(j) - Num::from(many - 1) / 2) * 21 * k;
                    s += &prim(&map!["p" => "person", "x" => at, "y" => y + 8 * k, "s" => k, "tone" => word(n, "stroke", col)], cx, l);
                }
            }
            d if is_device(d) => {
                col = word(n, "stroke", if st == "white" { "ink" } else { st });
                let drawn = prim(&map!["p" => d, "x" => x, "y" => y, "w" => w, "h" => h, "tone" => col, "fill" => st, "dashed" => n.yes("dashed")], cx, l);
                write!(s, "<g{cls}>{drawn}</g>").unwrap();
            }
            _ => write!(s, r#"<rect{cls} x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{}" stroke="{stroke}" stroke-width="2"{dash}/>"#, fill(st)).unwrap(),
        }
        let label = n.get("label").map_or(String::new(), Val::to_string).replace("\\n", "\n");
        let lines: Vec<&str> = label.split('\n').collect();
        let many = Num::from(lines.len());
        let mut tc = if st == "ink" { "#ffffff" } else { INK };
        let fs = n.num("size", 11);
        let hidden = blank(&label);
        let masked: Vec<&str> = hidden.split('\n').collect();
        let mut mid = y + h / 2 + if shape == "db" && lines.len() > 1 { 6 } else { 0 };
        let below = shape == "person" || is_device(shape);
        if below {
            tc = tone(col);
            mid = y + h + fs - 1 + (many - 1) / 2 * (fs + 2);
            if n.is("label_at", "top") {
                mid = y - 10 - (many - 1) / 2 * (fs + 2);
            }
        }
        let mut mx = x + w / 2;
        if shape == "cloud" {
            mid = y + h * 0.6;
        }
        if let Some(i) = n.some("icon") {
            let (at, m) = iconed(i.s(), x, y, w, h, &lines, fs);
            (mx, mid) = m;
            s += &icon(i.s(), at, tc);
        }
        for (j, ln) in lines.iter().enumerate() {
            let yy = mid + 4 + (Num::from(j) - (many - 1) / 2) * (fs + 2);
            s += &masked_text(mx, yy, ln, &font(fs, tc, 600, "middle"), masked[j]);
        }
        if let Some(sub) = n.some("sub") {
            s += &text(x + w / 2, y + h + 13 + if below { many * (fs + 2) } else { 0.into() }, &sub.to_string(), &font(9, MUTED, 500, "middle"));
        }
        if whole {
            s += "</g>";
        }
        if let Some(k) = n.some("step") {
            let c = step_class(true, k.n().int(), cx, steps_loop(l, cx.steps));
            s.insert_str(first, &format!(r#"<g class="{c}">"#));
            s += "</g>";
        }
        if n.yes("keep") {
            let kept = keep_colors(&s[first..]);
            s.truncate(first);
            s += &kept;
        }
    }
    for nt in r.at("notes").list() {
        let f = Font { size: nt.num("size", 10), color: tone(word(nt, "tone", "muted")), weight: nt.num("weight", 500), anchor: nt.text("anchor", "start"), cls: "", font: "Inter" };
        s += &text(nt.at("x").n(), nt.at("y").n(), &nt.at("text").to_string(), &f);
    }
    scene_dots(els, cx);
    for el in els.iter().filter(|e| !e.is("p", "map")) {
        s += &prim(el, cx, l);
    }
    (h, s)
}

// ---------------------------------------------------------------- motion
const ONION: f64 = 0.16;
const MOTION_SPEED: f64 = 70.0;
pub const MOTION_PEAK: f64 = 220.0;

/// How far along (0 to 1) a CSS timing function is after the part `t` of its time.
fn eased(timing: &str, t: f64) -> f64 {
    if timing == "step-end" {
        return if t >= 1.0 { 1.0 } else { 0.0 };
    }
    if let Some(n) = timing.strip_prefix("steps(").and_then(|s| s.strip_suffix(')')).and_then(|n| n.parse::<f64>().ok()) {
        return (t * n + 1e-6).floor() / n;
    }
    let (x1, y1, x2, y2) = match timing {
        "linear" => (0.0, 0.0, 1.0, 1.0),
        "ease" => (0.25, 0.1, 0.25, 1.0),
        "ease-in" => (0.42, 0.0, 1.0, 1.0),
        "ease-out" => (0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => (0.42, 0.0, 0.58, 1.0),
        t => {
            let v: Vec<f64> = t.split(['(', ')', ',']).filter_map(|v| v.trim().parse().ok()).collect();
            (v[0], v[1], v[2], v[3])
        }
    };
    let (mut lo, mut hi, mut u) = (0.0, 1.0, 0.0f64);
    let at = |u: f64, a: f64, b: f64| 3.0 * (1.0 - u).powi(2) * u * a + 3.0 * (1.0 - u) * u * u * b + u.power(3.0);
    for _ in 0..30 {
        u = (lo + hi) / 2.0;
        if at(u, x1, x2) < t { lo = u } else { hi = u }
    }
    at(u, y1, y2)
}

/// Where a row is at each of these moments (percent), without the ones that repeat.
fn trail(frames: &[Val], timing: &str, times: &[f64]) -> Vec<[f64; 3]> {
    let all: Vec<[f64; 6]> = frames
        .iter()
        .map(|f| {
            let (f, mut v) = (f.list(), [0.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
            f.iter().enumerate().for_each(|(i, n)| v[i] = n.f());
            v
        })
        .collect();
    let mut out: Vec<[f64; 3]> = vec![];
    for &t in times {
        let last = all[all.len() - 1];
        let (a, b) = all.windows(2).find(|w| w[0][0] <= t && t <= w[1][0]).map_or((last, last), |w| (w[0], w[1]));
        let e = if b[0] > a[0] { eased(timing, (t - a[0]) / (b[0] - a[0])) } else { 0.0 };
        let p = [1, 2, 5].map(|k| a[k] + (b[k] - a[k]) * e);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn motion(r: &Val, cx: &mut Ctx) -> (Num, String) {
    let rows = r.at("rows").list();
    let (mut go, pause) = (r.num("L", 2.4).f(), r.num("rest", 0).f());
    let (x0, x1) = (r.num("x0", 96), Num::from(W - 24));
    let span = x1 - x0;
    let nums = |row: &Val| -> Vec<Vec<Num>> { row.at("frames").list().iter().map(|f| f.list().iter().map(Val::n).collect()).collect() };
    let all: Vec<Vec<Vec<Num>>> = rows.iter().map(nums).collect();
    if !r.yes("real_speed") {
        let (quick, room) = (r.yes("quick"), span.f());
        for (row, fs) in rows.iter().zip(&all) {
            let xs = || fs.iter().map(|f| f[1].f());
            let far = xs().fold(f64::NEG_INFINITY, f64::max) - xs().fold(f64::INFINITY, f64::min);
            let busy = sum(fs.windows(2).filter(|w| w[0][1] != w[1][1]).map(|w| (w[1][0] - w[0][0]).f())) / 100.0;
            if row.text("timing", "linear") != "step-end" {
                for w in fs.windows(2).filter(|w| w[1][0] > w[0][0]) {
                    let v = (w[1][1] - w[0][1]).f().abs() / (w[1][0] - w[0][0]).f();
                    go = go.max(100.0 * v * room * cx.scale / if quick { MOTION_PEAK } else { MOVE_SPEED });
                }
            }
            if busy != 0.0 {
                go = go.max(far * room * cx.scale / if quick { MOTION_SPEED } else { MOVE_SPEED });
            }
        }
    }
    let (l, lead) = (go + pause, 0.5f64.min(pause));
    let rowh = r.num("rowh", 50);
    let h = r.num("h", 16 + rowh * rows.len());
    let mut s = String::new();
    for (i, row) in rows.iter().enumerate() {
        let y = 30 + Num::from(i) * rowh + row.num("dy", 0);
        if let Some(lab) = row.some("label") {
            s += &text(12, y + 4, &lab.to_string(), &font(10.5, MUTED, 600, "start"));
        }
        if row.flag("track", true) {
            write!(s, r#"<line x1="{x0}" y1="{a}" x2="{x1}" y2="{a}" stroke="{LINE}" stroke-width="2"/>"#, a = y + 12).unwrap();
        }
        for m in row.at("marks").list() {
            let mx = x0 + span * m.at("at").n();
            write!(s, r#"<line x1="{mx:.1}" y1="{}" x2="{mx:.1}" y2="{}" stroke="{}" stroke-width="1.5" stroke-dasharray="3 3"/>"#, y - 14, y + 14, tone(word(m, "tone", "muted"))).unwrap();
            if let Some(lab) = m.some("label") {
                s += &text(mx, y - 17, &lab.to_string(), &font(9, MUTED, 600, "middle"));
            }
        }
        let fs = &all[i];
        let timing = row.text("timing", "linear");
        let mut f: Frames = fs
            .iter()
            .map(|f| {
                let v = |i: usize, d: i32| f.get(i).copied().unwrap_or(d.into());
                fr(f[0].f(), format!("transform:translate({:.1}px,{}px) scale({},{}) rotate({}deg)", f[1] * span, v(2, 0), v(3, 1), v(4, 1), v(5, 0)))
            })
            .collect();
        if pause != 0.0 {
            let (a, b) = (f[0].1.clone(), f[f.len() - 1].1.clone());
            f.iter_mut().for_each(|f| f.0 = 100.0 * (lead + f.0 / 100.0 * go) / l);
            f.insert(0, (0.0, a));
            f.push((100.0, b));
        }
        let c = cx.anim(f, l, timing, row.text("origin", "center"), How { fixed: true, ..How::default() });
        let col = tone(word(row, "tone", "accent"));
        let shp = row.text("shape", "ball");
        if let Some(on) = r.some("onion") {
            let still = |fs: &Vec<Vec<Num>>| (0..fs.len()).rev().find(|&k| k == 0 || fs[k][1..] != fs[k - 1][1..]).map(|k| fs[k][0].f()).unwrap();
            let end = all.iter().map(still).fold(f64::NEG_INFINITY, f64::max);
            let times: Vec<f64> = if let Val::Num(n) = on { (0..=n.int()).map(|k| end * k as f64 / n.f()).collect() } else { fs.iter().map(|f| f[0].f()).collect() };
            for [x, yy, rot] in trail(row.at("frames").list(), timing, &times) {
                let (a, b) = (x0.f() + x * span.f(), y.f() + yy);
                if shp == "box" {
                    write!(s, r#"<rect x="{:.1}" y="{:.1}" width="20" height="20" rx="4" fill="{col}" opacity="{ONION}" transform="rotate({rot:.0} {a:.1} {b:.1})"/>"#, a - 10.0, b - 10.0).unwrap();
                } else {
                    write!(s, r#"<circle cx="{a:.1}" cy="{b:.1}" r="10" fill="{col}" opacity="{ONION}"/>"#).unwrap();
                }
            }
        }
        match shp {
            "box" => write!(s, r#"<rect class="{c}" x="{}" y="{}" width="20" height="20" rx="4" fill="{col}"/>"#, x0 - 10, y - 10),
            "bar" => write!(s, r#"<rect class="{c}" x="{}" y="{}" width="6" height="26" rx="3" fill="{col}"/>"#, x0 - 3, y - 14),
            _ => write!(s, r#"<circle class="{c}" cx="{x0}" cy="{y}" r="10" fill="{col}"/>"#),
        }
        .unwrap();
        if let Some(n) = row.some("note") {
            s += &text(x1, y + row.num("note_dy", 28), &n.to_string(), &font(9, MUTED, 500, "end"));
        }
    }
    (h, s)
}

// ---------------------------------------------------------------- scene primitives
fn scene(r: &Val, cx: &mut Ctx) -> (Num, String) {
    let els = r.at("els").list();
    let mut l = r.num("L", 2.4).f();
    cx.steps = r.some("steps").map_or_else(|| last_step(els), |s| s.n().int());
    if cx.steps != 0 {
        l = steps_loop(l, cx.steps);
    }
    scene_dots(els, cx);
    (r.num("h", 180), els.iter().map(|el| prim(el, cx, l)).collect())
}

/// Writes colours as rgb(), which the dark mode selectors in style.css do not match.
fn keep_colors(svg: &str) -> String {
    let (mut out, mut rest) = (String::new(), svg);
    while let Some(i) = rest.find("\"#") {
        out += &rest[..i];
        rest = &rest[i..];
        let hex = &rest[2..2 + rest[2..].bytes().take_while(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')).count()];
        if !matches!(hex.len(), 3 | 6) || !rest[2 + hex.len()..].starts_with('"') {
            out += "\"#";
            rest = &rest[2..];
            continue;
        }
        let v = |k: usize| u8::from_str_radix(&if hex.len() == 6 { hex[2 * k..2 * k + 2].to_string() } else { hex[k..k + 1].repeat(2) }, 16).unwrap();
        write!(out, "\"rgb({},{},{})\"", v(0), v(1), v(2)).unwrap();
        rest = &rest[3 + hex.len()..];
    }
    out + rest
}

fn steps_loop(l: f64, n: i64) -> f64 {
    l.max(1.6 * n.min(6) as f64 + 0.8 * (n - 6).max(0) as f64 + 4.0)
}
fn last_step(els: &[Val]) -> i64 {
    els.iter().map(|e| e.num("step", 0).int().max(e.num("drop", 0).int()).max(last_step(e.at("els").list()))).max().unwrap_or(0)
}
fn step_class(step: bool, n: i64, cx: &mut Ctx, l: f64) -> String {
    let slot = (62.0 / cx.steps as f64).min(20.0);
    let (before, after) = if step { ("opacity:0.4", "opacity:1") } else { ("opacity:1", "opacity:0.4") };
    let t = 6.0 + (n - 1) as f64 * slot;
    cx.anim(vec![fr(0.0, before), fr(t, before), fr(t + 10.0f64.min(slot * 0.8), after), fr(91.0, after), fr(100.0, before)], l, "linear", "center", How::default())
}

fn split_strokes(d: &str) -> Vec<String> {
    d.split('M').skip(1).map(|p| format!("M{p}").trim().to_string()).collect()
}
/// The path of each stroke of an arrow, a line or a path.
pub fn strokes(el: &Val) -> Vec<String> {
    match el.some("d") {
        Some(d) => split_strokes(d.s()),
        None => vec![format!("M{} {} L{} {}", el.at("x"), el.at("y"), el.at("x2"), el.at("y2"))],
    }
}
fn flat<'a>(els: &'a [Val], out: &mut Vec<&'a Val>) {
    for e in els {
        out.push(e);
        flat(e.at("els").list(), out);
    }
}
/// The point `far` past `q`, on the line from `p`.
fn further(p: Pt, q: Pt, far: f64) -> Pt {
    let mut k = dist(p, q);
    if k == 0.0 {
        k = 1.0;
    }
    (q.0 + (q.0 - p.0) / k * far, q.1 + (q.1 - p.1) / k * far)
}
fn length(q: &[Pt]) -> f64 {
    sum(q.windows(2).map(|w| dist(w[0], w[1])))
}

/// When the dot on each stroke of a scene travels, and the loop they share.
fn scene_dots(els: &[Val], cx: &mut Ctx) {
    let v = DOT_SPEED / cx.scale;
    let mut els_ = vec![];
    flat(els, &mut els_);
    let els = els_;
    let mut lines: Vec<String> = vec![];
    for d in els.iter().filter(|e| e.yes("dot")).flat_map(|e| strokes(e)) {
        if !lines.contains(&d) {
            lines.push(d);
        }
    }
    cx.dots = (HashMap::new(), SHORTEST_LOOP - 1.0);
    (cx.path, cx.behind) = (HashMap::new(), HashMap::new());
    if lines.is_empty() {
        return;
    }
    let solid: Vec<Rect4> = els
        .iter()
        .filter(|e| matches!(e.at("p").s(), "box" | "button" | "chip" | "field" | "window" | "phone" | "db") && e.has("w") && e.has("h") && !e.is("fill", "none") && !e.yes("side"))
        .map(|e| Rect4(e.at("x").n(), e.at("y").n(), e.at("w").n(), e.at("h").n()))
        .collect();
    let inside = |b: &Rect4, u: Pt| {
        let (x, y, w, h) = (b.0.f(), b.1.f(), b.2.f(), b.3.f());
        x <= u.0 && u.0 <= x + w && y <= u.1 && u.1 <= y + h
    };
    let beyond = |p: Pt, q: Pt| {
        for far in 1..21 {
            let on = further(p, q, far as f64);
            if let Some(b) = solid.iter().find(|b| inside(b, on) && !inside(b, q)) {
                return (Some(*b), on);
            }
        }
        (None, q)
    };
    let mut path: Vec<Vec<Pt>> = vec![];
    for d in &lines {
        let mut q = sample_path(d);
        let ((first, a), (last, b)) = (beyond(q[1], q[0]), beyond(q[q.len() - 2], q[q.len() - 1]));
        if first.is_some() {
            q.insert(0, a);
        }
        if last.is_some() {
            q.push(b);
        }
        cx.behind.insert(d.clone(), (first, last));
        cx.path.insert(d.clone(), q.clone());
        path.push(q);
    }
    let mut boxes: Vec<[f64; 4]> = vec![];
    for e in &els {
        let p = e.at("p").s();
        let at = || (e.at("x").f(), e.at("y").f());
        if p == "person" {
            let (k, (x, y)) = (e.num("s", 1).f(), at());
            boxes.push([x - 12.0 * k, y - 9.0 * k, x + 12.0 * k, y + 40.0 * k]);
        } else if p == "dot" || p == "ring" {
            let (r, (x, y)) = (e.num("r", 6).f(), at());
            boxes.push([x - r, y - r, x + r, y + r]);
        } else if e.has("w") && e.has("x") && p != "bars" && p != "gradient" && e.at("w").f() < 200.0 {
            let (x, y) = at();
            boxes.push([x, y, x + e.at("w").f(), y + e.num("h", 20).f()]);
        }
    }
    let gap = |b: &[f64; 4], q: Pt| hypot((b[0] - q.0).max(0.0).max(q.0 - b[2]), (b[1] - q.1).max(0.0).max(q.1 - b[3]));
    let near = |b: &[f64; 4], q: Pt| b[0] - 24.0 <= q.0 && q.0 <= b[2] + 24.0 && b[1] - 24.0 <= q.1 && q.1 <= b[3] + 24.0;
    let end = |i: usize| path[i][path[i].len() - 1];
    let n = lines.len();
    let joined: Vec<Vec<bool>> = (0..n).map(|c| (0..n).map(|d| dist(end(c), path[d][0]) < 12.0 || boxes.iter().any(|b| near(b, end(c)) && near(b, path[d][0]))).collect()).collect();
    let place = |q: Pt| -> Vec<i64> {
        let mut best: Option<(f64, &[f64; 4])> = None;
        for b in &boxes {
            let d = gap(b, q);
            if best.is_none_or(|(m, _)| d < m) {
                best = Some((d, b));
            }
        }
        match best {
            Some((d, b)) if d <= 24.0 => b.iter().map(|v| v.to_bits() as i64).collect(),
            _ => vec![(q.0 / 12.0).round_ties_even() as i64, (q.1 / 12.0).round_ties_even() as i64],
        }
    };
    struct Chain {
        joined: Vec<Vec<bool>>,
        came: Vec<Vec<usize>>,
        turn: Vec<usize>,
    }
    impl Chain {
        /// Whether the dot of `d` goes on, over other lines, to the one of `c`.
        fn leads(&self, d: usize, c: usize, seen: &mut Vec<usize>) -> bool {
            for e in 0..self.turn.len() {
                if e == d || seen.contains(&e) || !self.joined[d][e] {
                    continue;
                }
                if e == c {
                    return true;
                }
                seen.push(d);
                let yes = self.leads(e, c, seen);
                seen.pop();
                if yes {
                    return true;
                }
            }
            false
        }
        /// 1 for a dot that nothing comes before, 2 for the next one in the chain.
        fn order(&mut self, d: usize, seen: &mut Vec<usize>) -> usize {
            if self.turn[d] == 0 {
                let came: Vec<usize> = (0..self.turn.len()).filter(|&c| c != d && !seen.contains(&c) && self.joined[c][d] && !(c > d && self.leads(d, c, &mut vec![]))).collect();
                self.came[d] = came.clone();
                let mut most = 0;
                for c in came {
                    seen.push(d);
                    most = most.max(self.order(c, seen));
                    seen.pop();
                }
                self.turn[d] = 1 + most;
            }
            self.turn[d]
        }
    }
    let mut chain = Chain { joined, came: vec![vec![]; n], turn: vec![0; n] };
    let last = (0..n).map(|d| chain.order(d, &mut vec![d])).max().unwrap();
    let mut out: Vec<Option<Pt>> = vec![None; n];
    for k in 1..=last {
        let mut plan = vec![];
        let mut starts = HashMap::new();
        for d in (0..n).filter(|&d| chain.turn[d] == k) {
            let t0 = chain.came[d].iter().filter_map(|&c| out[c].map(|o| o.1 + through(end(c), path[d][0], v))).reduce(f64::max).unwrap_or(0.9);
            starts.insert(d, t0);
            plan.push((d, t0 + length(&path[d]) / v, place(path[d][0]), place(end(d))));
        }
        for (d, t1) in together(&plan) {
            out[d] = Some((starts[&d], t1));
        }
    }
    let longest = out.iter().flatten().map(|t| t.1 + 1.2).fold(SHORTEST_LOOP - 1.0, f64::max);
    cx.dots = (lines.into_iter().zip(out).filter_map(|(d, o)| Some((d, o?))).collect(), longest);
}

/// `dot: true` on an arrow, a line or a path: a small dot travels along each stroke. It goes behind the box at the end.
fn runner(el: &Val, cx: &mut Ctx, col: &str) -> String {
    let mut out = String::new();
    let period = cx.dots.1;
    let col = if col == LINE { ACCENT } else { col };
    let r = el.num("dot_r", 4);
    for d in strokes(el) {
        let (t0, t1) = cx.dots.0[&d];
        let (pts, (first, last)) = (cx.path[&d].clone(), cx.behind[&d]);
        let speed = length(&pts) / (t1 - t0);
        let room = r.f() + 2.0;
        let before = if first.is_some() { room.min((t0 - 0.35) * speed) } else { 0.0 };
        let after = if last.is_some() { room } else { 0.0 };
        let spot = |q: Pt| format!("{:.1} {:.1}", q.0, q.1);
        let mut way = d.clone();
        if first.is_some() {
            way = format!("M{} L{}", spot(further(pts[1], pts[0], before)), &way[1..]);
        }
        if last.is_some() {
            way += &format!(" L{}", spot(further(pts[pts.len() - 2], pts[pts.len() - 1], after)));
        }
        let at = (100.0 * (t0 - before / speed) / period, 100.0 * (t1 + after / speed) / period);
        let ride = Ride { d: &way, base: 0.0, offset: 0.0, side: 1.0, at, span: (0.0, 1.0), ease: None, steps: if el.yes("d") { 24 } else { 1 }, fade: true, fixed: true, rest: 1.0 };
        let c = cx.follow(ride, period);
        let mut dot = match el.some("carry") {
            Some(w) => carried(&c, 0.0, 0.0, &w.to_string(), col),
            None => format!(r#"<circle data-mark="" class="{c}" cx="0" cy="0" r="{r}" fill="{col}"/>"#),
        };
        if first.is_some() || last.is_some() {
            cx.n += 1;
            let mut all: Vec<Rect4> = [first, last].into_iter().flatten().collect();
            all.sort_by(|a, b| [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().fold(std::cmp::Ordering::Equal, |o, (p, q)| o.then(p.partial_cmp(q).unwrap())));
            all.dedup();
            let holes: String = all.iter().map(|b| format!("M{} {}h{}v{}h{}Z", b.0, b.1, b.2, b.3, -b.2)).collect();
            let id = format!("{}{}", cx.p, cx.n);
            dot = format!(r##"<clipPath id="{id}"><path clip-rule="evenodd" d="M-40 -40H{}V600H-40Z{holes}"/></clipPath><g clip-path="url(#{id})">{dot}</g>"##, W + 40);
        }
        out += &dot;
    }
    out
}

/// The point that a turning element goes around.
fn middle(el: &Val) -> Option<Val> {
    let round = |e: &Val| matches!(e.at("p").s(), "loop" | "ring");
    if round(el) || el.is("p", "dot") {
        return Some(Val::List(vec![el.at("x").clone(), el.at("y").clone()]));
    }
    el.at("els").list().iter().find(|e| round(e)).and_then(middle)
}

fn prim(el: &Val, cx: &mut Ctx, l: f64) -> String {
    if let Some(a) = el.some("anim") {
        if a.is("preset", "spin") && !a.has("pivot") {
            return layer(&el.with("anim", a.with("pivot", middle(el).unwrap_or(Val::Null))), cx, l, 0);
        }
    }
    layer(el, cx, l, 0)
}

/// What is wrapped around an element, from the outside in. `n` says which layers are already there.
fn layer(el: &Val, cx: &mut Ctx, l: f64, n: u8) -> String {
    if let Some(side) = el.some("side").filter(|_| n < 1) {
        let c = match side.s() {
            "answer" => "ans",
            "question" => "ans-gap",
            o => panic!("unknown side {o}"),
        };
        return format!(r#"<g class="{c}">{}</g>"#, layer(el, cx, l, 1));
    }
    for (at, kind) in [(2, "step"), (3, "drop")] {
        if let Some(k) = el.some(kind).filter(|_| n < at) {
            let c = step_class(at == 2, k.n().int(), cx, l);
            let rest = if at == 3 { r#" opacity="0.4""# } else { "" };
            return format!(r#"<g class="{c}"{rest}>{}</g>"#, layer(el, cx, l, at));
        }
    }
    if n < 4 && el.yes("onion") {
        return format!(r#"<g opacity="{:.2}">{}</g>"#, ONION * 1.4, layer(el, cx, l, 4));
    }
    if n < 5 && el.yes("keep") {
        return keep_colors(&layer(el, cx, l, 5));
    }
    element(el, cx, l)
}

fn element(el: &Val, cx: &mut Ctx, l: f64) -> String {
    let p = el.at("p").s();
    if p == "group" {
        let mut body: String = el.at("els").list().iter().map(|e| prim(e, cx, l)).collect();
        if let Some(a) = el.some("anim") {
            body = format!(r#"<g class="{}">{body}</g>"#, cx.preset_of(a, l, None));
        }
        if let Some(c) = el.some("clip") {
            cx.n += 1;
            let (id, c) = (format!("{}{}", cx.p, cx.n), c.list());
            body = format!(r##"<clipPath id="{id}"><rect x="{}" y="{}" width="{}" height="{}" rx="{}"/></clipPath><g clip-path="url(#{id})">{body}</g>"##, c[0], c[1], c[2], c[3], el.num("rx", 0));
        }
        return body;
    }
    let (mut x, y) = (el.num("x", 0), el.num("y", 0));
    let (mut w, h) = (el.num("w", 40), el.num("h", 20));
    let mut cls = String::new();
    if let Some(a) = el.some("anim") {
        cls = if a.is("preset", "pulse") && (p == "text" || el.yes("label")) && !a.has("dim") { cx.preset_of(&a.with("dim", Num::F(0.85).into()), l, None) } else { cx.preset_of(a, l, None) };
    }
    let ca = class(&cls);
    let label_cls = cls.clone();
    let col = tone(word(el, "tone", "ink"));
    let mut fl = fill(word(el, "fill", "white"));
    let label = el.get("label").map_or(String::new(), Val::to_string);
    let has_label = el.yes("label");
    let size = || el.num("size", 11);
    let plain = el.get("fill").is_none_or(|f| matches!(f, Val::Null));
    let dash = if el.yes("dashed") { r#" stroke-dasharray="5 4""# } else { "" };
    let mid = |size: Num, color, weight| font(size, color, weight, "middle");
    // most elements carry their class and their label themselves; the few that don't are wrapped, and get the label below
    let (mut wrap, mut under) = (false, true);
    let mut out = match p {
        "phone" => {
            wrap = true;
            format!(
                r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="16" fill="#fff" stroke="{INK}" stroke-width="2.5"/><rect x="{}" y="{}" width="28" height="5" rx="2.5" fill="{INK}"/>"##,
                x + w / 2 - 14,
                y + 7
            )
        }
        "window" => {
            (wrap, under) = (true, false);
            let mut o = format!(
                r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="#fff" stroke="{INK}" stroke-width="2"/><line x1="{x}" y1="{b}" x2="{}" y2="{b}" stroke="{INK}" stroke-width="1.5"/>"##,
                x + w,
                b = y + 16
            );
            for k in 0..3 {
                write!(o, r#"<circle cx="{}" cy="{}" r="2.5" fill="{LINE}"/>"#, x + 9 + 8 * k, y + 8).unwrap();
            }
            if has_label {
                o += &text(x + w / 2, y + 11.5, &label, &mid(8.5.into(), MUTED, 600));
            }
            o
        }
        "box" | "button" | "field" | "chip" => {
            under = false;
            let bare = p == "button" && plain;
            let corner = match p {
                "field" => 5.into(),
                "chip" => h / 2,
                _ => Num::from(8),
            };
            let rx = corner.min(w / 2).min(h / 2);
            if bare {
                fl = ACCENT;
            }
            let stroke = tone(word(el, "stroke", if p == "field" { "line" } else { "ink" }));
            let sw = if bare { "0" } else { "1.8" };
            let mut o = format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fl}" stroke="{stroke}" stroke-width="{sw}"{dash}/>"#);
            if has_label {
                let tc = if bare || el.is("fill", "ink") { "#ffffff" } else { INK };
                let (mut tx, mut ty) = (if p == "field" { x + 8 } else { x + w / 2 }, y + h / 2);
                if let Some(i) = el.some("icon") {
                    let (at, m) = iconed(i.s(), x, y, w, h, &[&label], size());
                    (tx, ty) = m;
                    o += &icon(i.s(), at, tc);
                }
                let color = el.some("text_tone").map_or(tc, |t| tone(t.s()));
                o += &text(tx, ty + size() * 0.364, &label, &font(size(), color, 600, if p == "field" { "start" } else { "middle" }));
            }
            if cls.is_empty() { o } else { format!(r#"<g class="{cls}">{o}</g>"#) }
        }
        "row" => {
            let f = word(el, "fill", "");
            let edge = if matches!(f, "accent" | "red" | "green" | "amber") { format!(r#" stroke="{}" stroke-width="1.8""#, tone(f)) } else { String::new() };
            format!(
                r#"<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="{fl}"{edge}/><circle cx="{}" cy="{}" r="{}" fill="{}"/><rect x="{}" y="{}" width="{}" height="5" rx="2.5" fill="{LINE}"/><rect x="{}" y="{}" width="{}" height="5" rx="2.5" fill="{TRACK}"/></g>"#,
                x + 14,
                y + h / 2,
                Num::from(9).min(h / 2 - 3),
                solid(word(el, "avatar", "")),
                x + 30,
                y + h / 2 - 7,
                w * 0.5,
                x + 30,
                y + h / 2 + 2,
                w * 0.32
            )
        }
        "bars" => {
            let n = el.num("n", 3);
            let mut o = format!("<g{ca}>");
            for k in 0..n.int() {
                let k = Num::from(k);
                let tall = Num::from(3).max(h / n - 5);
                let w = w * (1 - 0.18 * Num::from(k.int() % 3));
                write!(o, r#"<rect x="{x}" y="{}" width="{w}" height="{tall}" rx="2.5" fill="{}"/>"#, y + k * (h / n), solid(word(el, "fill", ""))).unwrap();
            }
            o + "</g>"
        }
        "text" => {
            under = false;
            let f = Font { size: size(), color: tone(word(el, "tone", "muted")), weight: el.num("weight", 600), anchor: el.text("anchor", "start"), cls: &cls, font: el.text("font", "Inter") };
            text(x, y, &label, &f)
        }
        "line" => format!(r#"<line{ca} x1="{x}" y1="{y}" x2="{}" y2="{}" stroke="{col}" stroke-width="{}"{dash} stroke-linecap="round"/>"#, el.at("x2"), el.at("y2"), el.num("sw", 2)),
        "arrow" => {
            let (x2, y2) = (el.at("x2").n(), el.at("y2").n());
            let ang = (y2 - y).f().angle((x2 - x).f());
            format!(r#"<g{ca}><line x1="{x}" y1="{y}" x2="{x2}" y2="{y2}" stroke="{col}" stroke-width="2"{dash}/>{}</g>"#, arrow_head(x2.f(), y2.f(), ang, col, 7.0))
        }
        "path" => {
            let d = el.at("d").s();
            let mut o = format!(r#"<path d="{d}" fill="{}" stroke="{col}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"{dash}/>"#, fill(word(el, "fill", "none")), el.num("sw", 2));
            if el.yes("head") {
                for sub in split_strokes(d) {
                    let sp = sample_path(&sub);
                    let n = sp.len();
                    let (bx, by) = sp[n - 1];
                    let near = n > 1 && dist(sp[n - 2], sp[n - 1]) >= 8.0;
                    let (ax, ay) = if near { sp[n - 2] } else { sp[n - n.min(4)] };
                    o += &arrow_head(bx, by, (by - ay).angle(bx - ax), col, el.num("head_size", 8).f());
                }
            }
            if cls.is_empty() { o } else { format!("<g{ca}>{o}</g>") }
        }
        "morph" => {
            let n = 16;
            let shape = |t: f64| -> String {
                let corner = |(a, b): (&Val, &Val)| {
                    let (a, b) = (a.list(), b.list());
                    let at = |i: usize| a[i].f() + (b[i].n() - a[i].n()).f() * t;
                    format!("{:.1} {:.1}", at(0), at(1))
                };
                let one = |(f, g): (&Val, &Val)| format!("M{} Z", f.list().iter().zip(g.list()).map(corner).collect::<Vec<_>>().join(" L"));
                el.at("from").list().iter().zip(el.at("to").list()).map(one).collect()
            };
            let mut o = String::new();
            for k in 0..=n {
                let (t, n_) = (k as f64 / n as f64, n as f64);
                let (on, off, back) = (30.0 + 20.0 * t, 30.0 + 20.0 * (k + 1) as f64 / n_, 80.0 + 20.0 * (1.0 - t) - 20.0 / n_);
                let f = if k == 0 {
                    vec![fr(0.0, "opacity:1"), fr(30.0 + 20.0 / n_, "opacity:0"), fr(100.0 - 20.0 / n_, "opacity:1")]
                } else if k == n {
                    vec![fr(0.0, "opacity:0"), fr(on, "opacity:1"), fr(80.0, "opacity:0")]
                } else {
                    vec![fr(0.0, "opacity:0"), fr(on, "opacity:1"), fr(off, "opacity:0"), fr(back, "opacity:1"), fr(back + 20.0 / n_, "opacity:0")]
                };
                let c = cx.add(f, l.max(9.0), "step-end", format!("opacity:{}", (k == n) as i32), How { fixed: true, ..How::default() });
                write!(o, r#"<path class="{c}" d="{}" fill="{col}" stroke="{col}" stroke-width="1" stroke-linejoin="round"/>"#, shape(t * t * (3.0 - 2.0 * t))).unwrap();
            }
            o
        }
        "gradient" => {
            cx.n += 1;
            let id = format!("{}{}", cx.p, cx.n);
            let (x2, y2) = if el.is("dir", "y") { (0, 1) } else { (1, 0) };
            let mut o = format!(r#"<linearGradient id="{id}" x1="0" y1="0" x2="{x2}" y2="{y2}">"#);
            for st in el.at("stops").list() {
                let st = st.list();
                write!(o, r#"<stop offset="{}%" stop-color="{}" stop-opacity="{}"/>"#, st[0], st[1], st.get(2).map_or(1.into(), Val::n)).unwrap();
            }
            write!(o, r##"</linearGradient><rect{ca} x="{x}" y="{y}" width="{w}" height="{h}" rx="{}" fill="url(#{id})"/>"##, el.num("rx", 0)).unwrap();
            o
        }
        "loop" => {
            let (r, a0, sw) = (el.num("r", 30), el.num("start", -60).f(), el.num("sweep", 290).f());
            let pt = |a: f64| (x.f() + r.f() * rad(a).cosine(), y.f() + r.f() * rad(a).sine());
            let ((ax, ay), (bx, by)) = (pt(a0), pt(a0 + sw));
            let size = el.num("head_size", 9).f();
            let ang = rad(a0 + sw + 90.0) - size / (2.0 * r.f());
            format!(
                r#"<g{ca}><path d="M{ax:.1} {ay:.1} A{r} {r} 0 {} 1 {bx:.1} {by:.1}" fill="none" stroke="{col}" stroke-width="{}" stroke-linecap="round"/>{}</g>"#,
                (sw > 180.0) as i32,
                el.num("sw", 2.5),
                arrow_head(bx, by, ang, col, size)
            )
        }
        "dot" => format!(r#"<circle{ca} cx="{x}" cy="{y}" r="{}" fill="{col}"/>"#, el.num("r", 6)),
        "ring" => format!(
            r#"<circle{ca} cx="{x}" cy="{y}" r="{}" fill="none" stroke="{col}" stroke-width="{}"{}/>"#,
            el.num("r", 12),
            el.num("sw", 2),
            if el.yes("dashed") { r#" stroke-dasharray="4 3""# } else { "" }
        ),
        "check" | "cross" => {
            let r = el.num("r", 10);
            let mut k = r.f() / 10.0;
            if k >= 0.8 {
                k = k.max(1.0);
            }
            let marks: &[&[Pt]] = if p == "check" { &[&[(-4.5, 0.0), (-1.0, 4.5), (5.0, -4.5)]] } else { &[&[(-4.0, -4.0), (4.0, 4.0)], &[(4.0, -4.0), (-4.0, 4.0)]] };
            let one = |q: &&[Pt]| format!("M{}", q.iter().map(|(a, b)| format!("{} {}", g(x + a * k, 6), g(y + b * k, 6))).collect::<Vec<_>>().join(" L"));
            let d = marks.iter().map(one).collect::<Vec<_>>().join(" ");
            let c = if p == "check" { tone(word(el, "tone", "accent")) } else { RED };
            format!(r##"<g{ca}><circle cx="{x}" cy="{y}" r="{r}" fill="{c}"/><path d="{d}" fill="none" stroke="#fff" stroke-width="{}" stroke-linecap="round"/></g>"##, g(2.4 * k, 6))
        }
        "finger" => format!(r#"<g{ca}><circle cx="{x}" cy="{y}" r="11" fill="{INK}" opacity=".12"/><circle cx="{x}" cy="{y}" r="6" fill="{INK}" opacity=".55"/></g>"#),
        "cursor" => format!(
            r##"<path{ca} d="M{x} {y} L{x} {} L{} {} L{} {} L{} {} L{} {} L{} {} Z" fill="{INK}" stroke="#fff" stroke-width="1"/>"##,
            y + 16,
            x + 4.5,
            y + 12,
            x + 8,
            y + 19,
            x + 10.5,
            y + 18,
            x + 7,
            y + 11,
            x + 12,
            y + 11
        ),
        "person" => {
            let k = el.num("s", 1).f();
            let (x, y) = (x.f(), y.f());
            let n = |v: f64| short(v, 1);
            let xy = |a: f64, b: f64| format!("{} {}", n(x + a * k), n(y + b * k));
            let legs = match el.get("pose") {
                Some(Val::Str(s)) if s == "desk" => String::new(),
                Some(Val::Str(s)) if s == "sit" => format!(" M{} L{} L{} L{} L{}", xy(-8.0, 42.0), xy(-8.0, 29.0), xy(0.0, 26.0), xy(8.0, 29.0), xy(8.0, 42.0)),
                _ => format!(" M{} L{} M{} L{}", xy(0.0, 26.0), xy(-7.0, 38.0), xy(0.0, 26.0), xy(7.0, 38.0)),
            };
            let sw = n(el.get("sw").map_or_else(|| 1.3f64.max(2.0 * k.power(0.5)), Val::f));
            let mut hands = [(x - 9.0 * k, y + 20.0 * k), (x + 9.0 * k, y + 20.0 * k)];
            if let Some(r) = el.some("reach") {
                let r = (r.list()[0].f(), r.list()[1].f());
                hands[(r.0 > x) as usize] = r;
            }
            let hand = |h: Pt| format!("M{} L{} {}", xy(0.0, 13.0), n(h.0), n(h.1));
            format!(
                r#"<g{ca}><circle cx="{}" cy="{}" r="{}" fill="none" stroke="{col}" stroke-width="{sw}"/><path d="M{} L{} {} {}{legs}" stroke="{col}" stroke-width="{sw}" fill="none" stroke-linecap="round" stroke-linejoin="round"/></g>"#,
                n(x),
                n(y),
                n(7.0 * k),
                xy(0.0, 7.0),
                xy(0.0, 26.0),
                hand(hands[0]),
                hand(hands[1])
            )
        }
        "server" => {
            (x, w) = tower(x, w, h);
            let rx = h * 0.065;
            if el.yes("dashed") {
                return format!(r#"<rect{ca} x="{x:.1}" y="{y}" width="{w:.1}" height="{h}" rx="{rx:.1}" fill="none" stroke="{col}" stroke-width="2" stroke-dasharray="5 4"/>"#);
            }
            let sw = 1.3f64.max(2.4f64.min(h.f() * 0.037));
            let lit = if matches!(word(el, "tone", ""), "red" | "muted") { col } else { ACCENT };
            let mut o = format!(r#"<g{ca}><rect x="{x:.1}" y="{y}" width="{w:.1}" height="{h}" rx="{rx:.1}" fill="{fl}" stroke="{col}" stroke-width="2"/>"#);
            for k in [0.12, 0.31] {
                write!(o, r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="1" fill="{fl}" stroke="{col}" stroke-width="{sw:.1}"/>"#, x + w * 0.18, y + h * k, w * 0.64, h * 0.13).unwrap();
            }
            write!(o, r#"<circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{lit}"/>"#, x + w / 2, y + h * 0.58, 2.0f64.max(h.f() * 0.06)).unwrap();
            for k in [0.74, 0.82, 0.9] {
                let yy = y + h * k;
                write!(o, r#"<line x1="{:.1}" y1="{yy:.1}" x2="{:.1}" y2="{yy:.1}" stroke="{col}" stroke-width="{sw:.1}" stroke-linecap="round"/>"#, x + w * 0.24, x + w * 0.76).unwrap();
            }
            o + "</g>"
        }
        "laptop" => {
            let (b, i) = (Num::from(4).max(h * 0.13), w * 0.11);
            format!(
                r#"<g{ca}><rect x="{:.1}" y="{y}" width="{:.1}" height="{:.1}" rx="4" fill="{fl}" stroke="{col}" stroke-width="2"/><path d="M{x} {t:.1} L{} {t:.1} L{:.1} {} L{:.1} {} Z" fill="{col}" stroke="{col}" stroke-width="2" stroke-linejoin="round"/></g>"#,
                x + i,
                w - 2 * i,
                h - b,
                x + w,
                x + w - b,
                y + h,
                x + b,
                y + h,
                t = y + h - b
            )
        }
        "mobile" | "tablet" => {
            let yy = y + h - 5;
            let button = if p == "mobile" {
                format!(r#"<line x1="{:.1}" y1="{yy:.1}" x2="{:.1}" y2="{yy:.1}" stroke="{col}" stroke-width="2" stroke-linecap="round"/>"#, x + w * 0.36, x + w * 0.64)
            } else {
                format!(r#"<circle cx="{}" cy="{yy:.1}" r="1.8" fill="{col}"/>"#, x + w / 2)
            };
            format!(r#"<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{:.1}" fill="{fl}" stroke="{col}" stroke-width="2"/>{button}</g>"#, w.min(h) * 0.16)
        }
        "browser" => {
            let mut o = format!(
                r#"<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="5" fill="{fl}" stroke="{col}" stroke-width="2"/><line x1="{x}" y1="{b}" x2="{}" y2="{b}" stroke="{col}" stroke-width="1.5"/>"#,
                x + w,
                b = y + 11
            );
            for k in 0..3 {
                write!(o, r#"<circle cx="{}" cy="{}" r="1.8" fill="{LINE}"/>"#, x + 7 + 6 * k, y + 5.8).unwrap();
            }
            for (k, f) in [0.8, 0.55].iter().enumerate().take(((h - 14) / 8).int().max(0) as usize) {
                let yy = y + 19 + 7 * Num::from(k);
                write!(o, r#"<line x1="{}" y1="{yy}" x2="{:.1}" y2="{yy}" stroke="{LINE}" stroke-width="2.5" stroke-linecap="round"/>"#, x + 8, x + w * *f).unwrap();
            }
            o + "</g>"
        }
        "db" => {
            under = false;
            cylinder(x, y, w, h, fl, col, &ca) + &if has_label { text(x + w / 2, y + h / 2 + 7, &label, &mid(size(), INK, 600)) } else { String::new() }
        }
        "cloud" => format!(r##"<path{ca} d="{}" fill="#fff" stroke="{col}" stroke-width="2" stroke-linejoin="round"/>"##, cloud_path(x, y, el.num("w", 62), el.num("h", 42))),
        "thought" => {
            let (w, h) = (el.num("w", 84), el.num("h", 54));
            let mut o = format!(r##"<g{ca}><path d="{}" fill="#fff" stroke="{col}" stroke-width="2" stroke-linejoin="round"/>"##, bubble_path(x, y, w, h));
            if let Some(t) = el.some("tail") {
                let ((sx, sy), (ex, ey)) = (((x + w / 2).f(), (y + h).f()), (t.list()[0].f(), t.list()[1].f()));
                for (f, r) in [(0.35, "4"), (0.85, "2.5")] {
                    write!(o, r##"<circle cx="{:.1}" cy="{:.1}" r="{r}" fill="#fff" stroke="{col}" stroke-width="2"/>"##, sx + (ex - sx) * f, sy + (ey - sy) * f).unwrap();
                }
            }
            o + "</g>"
        }
        "speech" => {
            under = false;
            let (size, hidden) = (size(), blank(&label));
            let (lines, masked): (Vec<&str>, Vec<&str>) = (label.split('\n').collect(), hidden.split('\n').collect());
            let tail = el.some("tail").map(|t| (t.list()[0].f(), t.list()[1].f()));
            let d = speech_path(x.f(), y.f(), w.f(), h.f(), tail, 9f64.max(size.f() * 0.75), 13f64.max(size.f() * 1.1));
            let mut o = format!(r#"<g{ca}><path d="{d}" fill="{fl}" stroke="{col}" stroke-width="1.8" stroke-linejoin="round"/>"#);
            for (j, ln) in lines.iter().enumerate().filter(|l| !l.1.is_empty()) {
                let yy = y + h / 2 + size * 0.364 + (Num::from(j) - Num::from(lines.len() - 1) / 2) * size * 1.35;
                o += &masked_text(x + w / 2, yy, ln, &mid(size, tone(word(el, "text_tone", "ink")), 600), masked[j]);
            }
            o + "</g>"
        }
        "map" => {
            wrap = true;
            cx.n += 1;
            let id = format!("{}{}", cx.p, cx.n);
            let view = el.get("view").map_or(world::WORLD, |v| std::array::from_fn(|i| v.list()[i].f()));
            w = el.num("w", W);
            let h = world::height(&view, w);
            format!(
                r##"<clipPath id="{id}"><rect x="{x}" y="{y}" width="{w}" height="{h:.1}" rx="{}"/></clipPath><path clip-path="url(#{id})" d="{}" fill="{}" fill-rule="evenodd" stroke="{TRACK}" stroke-width="1.5" stroke-linejoin="round"/>"##,
                el.num("rx", 10),
                world::outline(&view, x.f(), y.f(), w.f()),
                fill(word(el, "fill", "white"))
            )
        }
        "signature" => {
            let k = el.num("s", 1);
            const PEN: &str = "M10 -17 C4 -15 2 -10 6 -10 C12 -10 18 -18 15 -20 C12 -21 10 -8 7 0 C6 3 3 3 3 0 C4 -4 14 -5 19 -7 C16 -2 18 0 20 -1 C23 -3 25 -14 25 -17 C24 -19 22 -10 23 -2 C24 1 27 -5 29 -7 C28 -3 28 0 30 -1 C32 -2 33 -7 35 -7 C36 -6 34 -1 36 -1 C39 -1 40 -6 42 -7 C44 -6 41 -1 44 -1 C49 -1 54 -6 64 -5";
            let word = |(i, t): (usize, &str)| {
                let n = t.trim_start_matches(['M', 'C']);
                let v = n.parse::<i32>().unwrap() * k;
                format!("{}{}", &t[..t.len() - n.len()], g(if i % 2 == 0 { x } else { y } + v, 6))
            };
            let d = PEN.split(' ').enumerate().map(word).collect::<Vec<_>>().join(" ");
            format!(r#"<path{ca} d="{d}" fill="none" stroke="{col}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#, el.num("sw", 1.6))
        }
        "heart" => format!(r#"<path{ca} d="M{x} {} L{} {} A7.5 7.5 0 0 1 {x} {} A7.5 7.5 0 0 1 {} {} Z" fill="{}"/>"#, y + 12, x - 11, y + 1, y - 8, x + 11, y + 1, tone(word(el, "tone", "red"))),
        "toast" => {
            under = false;
            let mut o = format!(r#"<g{ca}><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{INK}"/>"#);
            o += &text(x + 10, y + h / 2 + 4, &label, &font(10.5, "#fff", 500, "start"));
            if let Some(a) = el.some("action") {
                o += &text(x + w - 10, y + h / 2 + 4, &a.to_string(), &font(10.5, "#93b4f8", 700, "end"));
            }
            o + "</g>"
        }
        "spinner" => {
            wrap = true;
            let (c, r) = (cx.preset("spin", SPIN, 0.0, &Val::Null, None), el.num("r", 10));
            format!(
                r#"<g class="{c}"><circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{LINE}" stroke-width="3"/><path d="M{x} {} A{r} {r} 0 0 1 {} {y}" fill="none" stroke="{ACCENT}" stroke-width="3" stroke-linecap="round"/></g>"#,
                y - r,
                x + r
            )
        }
        "toggle" => {
            let on = el.flag("on", true);
            format!(
                r##"<g{ca}><rect x="{x}" y="{y}" width="36" height="20" rx="10" fill="{}"/><circle cx="{}" cy="{}" r="7" fill="#fff"/></g>"##,
                if on { ACCENT } else { LINE },
                x + if on { 26 } else { 10 },
                y + 10
            )
        }
        "lock" => format!(
            r#"<g{ca}><rect x="{}" y="{y}" width="18" height="14" rx="3" fill="{col}"/><path d="M{a} {y} L{a} {t} A5 5 0 0 1 {b} {t} L{b} {y}" fill="none" stroke="{col}" stroke-width="2.2"/></g>"#,
            x - 9,
            a = x - 5,
            b = x + 5,
            t = y - 5
        ),
        "key" => format!(
            r#"<g{ca}><circle cx="{x}" cy="{y}" r="6" fill="none" stroke="{col}" stroke-width="2.2"/><path d="M{} {y} L{b} {y} M{a} {y} L{a} {t} M{b} {y} L{b} {t}" stroke="{col}" stroke-width="2.2" stroke-linecap="round"/></g>"#,
            x + 6,
            a = x + 16,
            b = x + 20,
            t = y + 5
        ),
        "doc" => {
            let mut o = format!(r##"<g{ca}><path d="M{x} {y} L{} {y} L{e} {} L{e} {b} L{x} {b} Z" fill="#fff" stroke="{col}" stroke-width="2"/>"##, x + w - 10, y + 10, e = x + w, b = y + h);
            for k in 0..((h - 18) / 8).int() {
                write!(o, r#"<line x1="{}" y1="{a}" x2="{}" y2="{a}" stroke="{LINE}" stroke-width="2"/>"#, x + 6, x + w - 8 - (k % 2) * 8, a = y + 14 + k * 8).unwrap();
            }
            o + "</g>"
        }
        _ => panic!("unknown primitive {p}"),
    };
    if el.yes("dot") && matches!(p, "arrow" | "line" | "path") {
        out += &runner(el, cx, col);
    }
    if wrap && !cls.is_empty() {
        out = format!(r#"<g class="{cls}">{out}</g>"#);
    }
    if under && has_label {
        let h = if p == "map" { world::height(&el.get("view").map_or(world::WORLD, |v| std::array::from_fn(|i| v.list()[i].f())), w) } else { h };
        let (w, h) = if p == "thought" { (el.num("w", 84), el.num("h", 54)) } else { (w, h) };
        out += &text(x + w / 2, y + h + 14, &label, &Font { cls: &label_cls, ..mid(9.5.into(), MUTED, 600) });
    }
    out
}

// ---------------------------------------------------------------- chart
fn chart(r: &Val, cx: &mut Ctx) -> (Num, String) {
    let vals: Vec<f64> = r.at("values").list().iter().map(Val::f).collect();
    let h = r.num("h", 140);
    let l = r.num("L", 0).f().max(6.0);
    let (x0, x1, base, top) = (24.0, (W - 14) as f64, h - 24, 22.0);
    let n = vals.len();
    let step = r.num("stagger", 0).f().min(1.8 / (n as f64 - 1.0).max(1.0));
    let bw = (x1 - x0) / n as f64;
    let most = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max) * 1.1;
    let vmax = r.num("max", if most != 0.0 { most } else { 1.0 }).f();
    let mut s = format!(r#"<line x1="{x0}" y1="{base}" x2="{x1}" y2="{base}" stroke="{LINE}" stroke-width="1.5"/>"#);
    let base = base.f();
    if let Some(Val::Num(lim)) = r.get("limit") {
        let ly = base - (base - top) * lim.f() / vmax;
        write!(s, r#"<line x1="{x0}" y1="{ly:.1}" x2="{x1}" y2="{ly:.1}" stroke="{RED}" stroke-width="1.5" stroke-dasharray="4 4"/>"#).unwrap();
        let lab = r.get("limit_label").map_or("limit".to_string(), Val::to_string);
        let (x, anchor) = if r.is("limit_at", "start") { (x0, "start") } else { (x1, "end") };
        s += &text(x, ly - 5.0, &lab, &font(9, RED, 600, anchor));
    }
    let hl: Vec<i64> = r.at("highlight").list().iter().map(|v| v.n().int()).collect();
    for (i, v) in vals.iter().enumerate() {
        let tall = (base - top) * v / vmax;
        let col = if hl.contains(&(i as i64)) || r.is("tone", "accent") { ACCENT } else { BAR };
        let ca = if r.flag("animate", true) { class(&cx.settle(l, i as f64 * step, "Y", "bottom")) } else { String::new() };
        write!(s, r#"<rect{ca} x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="2" fill="{col}"/>"#, x0 + i as f64 * bw + bw * 0.15, base - tall, bw * 0.7, tall.max(1.0)).unwrap();
    }
    if let Some(t) = r.some("xlabel") {
        s += &text(x0, h - 8, &t.to_string(), &font(9, MUTED, 500, "start"));
    }
    for lb in r.at("labels").list() {
        s += &text(x0 + (lb.at("i").f() + 0.5) * bw, h - 8, &lb.at("text").to_string(), &font(9, MUTED, 600, "middle"));
    }
    (h, s)
}

// ---------------------------------------------------------------- code
fn code(r: &Val, cx: &mut Ctx) -> (Num, String) {
    let panels = r.at("panels").list();
    let l = r.num("L", 2.4).f();
    let (n, gap) = (panels.len() as f64, 12.0);
    let pw = ((W - 16) as f64 - gap * (n - 1.0)) / n;
    let h = 40 + panels.iter().map(|p| p.at("lines").list().len()).max().unwrap() as i32 * 14 + 12;
    let mut s = String::new();
    for (k, pnl) in panels.iter().enumerate() {
        let x = 8.0 + k as f64 * (pw + gap);
        write!(s, r##"<rect x="{x:.1}" y="22" width="{pw:.1}" height="{}" rx="8" fill="#fff" stroke="{LINE}" stroke-width="1.5"/>"##, h - 26).unwrap();
        if let Some(t) = pnl.some("title") {
            s += &text(x + 2.0, 14, &t.to_string(), &font(10, tone(word(pnl, "title_tone", "muted")), 700, "start"));
        }
        for (i, ln) in pnl.at("lines").list().iter().enumerate() {
            let only;
            let ln = if let Val::Num(w) = ln {
                only = map!["w" => *w];
                &only
            } else {
                ln
            };
            let (ind, yy) = (ln.num("i", 0).f() * 12.0, 34 + i as i32 * 14);
            if ln.yes("gap") {
                continue;
            }
            let col = match word(ln, "tone", "muted") {
                "accent" => ACCENT,
                "red" => RED,
                "green" => GREEN,
                "ink" => INK,
                "muted" => CODE,
                "bar" => BAR,
                _ => "None",
            };
            let ww = ((pw - 22.0 - ind) * ln.num("w", 0.7).f()).max(8.0);
            let mut cls = ln.some("anim").map_or(String::new(), |a| class(&cx.preset_of(a, l, None)));
            if let Some(hl) = ln.some("hl") {
                write!(s, r#"<rect{cls} x="{:.1}" y="{}" width="{:.1}" height="13" rx="3" fill="{}"/>"#, x + 4.0, yy - 4, pw - 8.0, fill(hl.s())).unwrap();
                cls.clear();
            }
            write!(s, r#"<rect{cls} x="{:.1}" y="{yy}" width="{ww:.1}" height="6" rx="3" fill="{col}"/>"#, x + 11.0 + ind).unwrap();
            if let Some(lab) = ln.some("label") {
                s += &text(x + 14.0 + ind + ww, yy + 6, &lab.to_string(), &font(8.5, tone(word(ln, "label_tone", "muted")), 600, "start"));
            }
        }
    }
    (h.into(), s)
}

// ---------------------------------------------------------------- frames (animation frame strip)
fn frames(r: &Val, cx: &mut Ctx) -> (Num, String) {
    let angles: Vec<f64> = r.get("angles").map_or(vec![-70.0, -45.0, -20.0, 5.0, 30.0, 55.0, 75.0, 85.0], |a| a.list().iter().map(Val::f).collect());
    let n = angles.len() as i64;
    let set = |k: &str| -> BTreeSet<i64> { r.at(k).list().iter().map(|v| v.n().int()).collect() };
    let (frozen, flash) = (set("frozen"), set("flash"));
    let (bw, gap, x0, y0, h) = (34, 6, 12, 26, 60);
    let mut s = String::new();
    for (i, a) in angles.iter().enumerate() {
        let i = i as i64;
        let x = x0 + i * (bw + gap);
        let (fz, fl) = (frozen.contains(&i), flash.contains(&i));
        let (bg, st, col) = if fl {
            (INK, INK, "#fff")
        } else if fz {
            (TINT, ACCENT, ACCENT)
        } else {
            ("#fff", LINE, INK)
        };
        write!(s, r#"<rect x="{x}" y="{y0}" width="{bw}" height="{h}" rx="5" fill="{bg}" stroke="{st}" stroke-width="1.8"/>"#).unwrap();
        let (cx_, cy_) = (Num::from(x) + Num::from(bw) / 2, y0 + h - 12);
        let rr = rad(a - 90.0);
        let ln = 26f64.min((bw as f64 / 2.0 - 4.0) / rr.cosine().abs().max(0.01));
        write!(s, r#"<line x1="{cx_}" y1="{cy_}" x2="{:.1}" y2="{:.1}" stroke="{col}" stroke-width="3" stroke-linecap="round"/>"#, cx_.f() + ln * rr.cosine(), cy_ as f64 + ln * rr.sine()).unwrap();
        s += &text(cx_, y0 + h + 14, &(i + 1).to_string(), &font(9, MUTED, 600, "middle"));
    }
    if let (Some(a), Some(b)) = (frozen.first(), frozen.last()) {
        let x = x0 as f64 + ((a + b + 1) * (bw + gap)) as f64 / 2.0 - gap as f64 / 2.0;
        s += &text(x, y0 - 8, r.text("frozen_label", "same frame, held"), &font(9.5, ACCENT_DARK, 700, "middle"));
    }
    if let Some(i) = flash.first() {
        s += &text((x0 + i * (bw + gap)) as f64 + bw as f64 / 2.0, y0 - 8, r.text("flash_label", "flash"), &font(9.5, INK, 700, "middle"));
    }
    let f = (0..n).map(|i| fr(100.0 * i as f64 / n as f64, format!("transform:translateX({}px)", i * (bw + gap)))).collect();
    let c = cx.add(f, r.num("L", 3.2).f().max(n as f64 * 0.9), "step-end", String::new(), How { fixed: true, ..How::default() });
    write!(s, r#"<rect class="{c}" x="{}" y="{}" width="{}" height="{}" rx="7" fill="none" stroke="{INK}" stroke-width="2"/>"#, x0 - 3, y0 - 3, bw + 6, h + 6).unwrap();
    ((y0 + h + 24).into(), s)
}

fn kind(r: &Val, cx: &mut Ctx) -> (Num, String) {
    match r.at("kind").s() {
        "timeline" => timeline(r, cx),
        "flow" => flow(r, cx),
        "motion" => motion(r, cx),
        "scene" => scene(r, cx),
        "chart" => chart(r, cx),
        "code" => code(r, cx),
        "frames" => frames(r, cx),
        k => panic!("unknown kind of picture: {k}"),
    }
}

fn render_inner(r: &Val, cx: &mut Ctx) -> (Num, String) {
    if !(r.has("panels") && r.is("kind", "split")) {
        return kind(r, cx);
    }
    let sc = (W - 12) as f64 / 2.0 / W as f64;
    cx.scale = sc;
    let subs: Vec<(Num, String, Option<&Val>)> = r
        .at("panels")
        .list()
        .iter()
        .map(|sub| {
            let (h, body) = kind(sub, cx);
            (h, body, sub.some("title"))
        })
        .collect();
    let h = subs.iter().map(|s| s.0.f()).fold(0.0, f64::max);
    let mut s = String::new();
    for (k, (_, body, title)) in subs.iter().enumerate() {
        let ox = k as f64 * (W as f64 / 2.0 + 6.0);
        write!(s, r#"<g transform="translate({ox:.1} 18) scale({sc:.3})">{body}</g>"#).unwrap();
        if let Some(t) = title {
            let col = r.get("title_tones").map_or(["muted", "accent"][k], |t| t.list()[k].s());
            s += &text(ox + 4.0, 12, &t.to_string(), &font(10, tone(col), 700, "start"));
        }
    }
    if r.flag("divider", true) {
        write!(s, r#"<line x1="{m:.1}" y1="4" x2="{m:.1}" y2="{:.1}" stroke="{LINE}" stroke-width="1.5"/>"#, h * sc + 18.0, m = W as f64 / 2.0).unwrap();
    }
    ((h * sc + 22.0).into(), s)
}

/// A complete <svg> for one recipe. With `term`, the word can be blanked out by the card's CSS.
pub fn render(key: &str, recipe: &Val, label: &str, term: Option<&str>) -> String {
    let hide = term.filter(|_| !recipe.yes("show_term")).and_then(|t| hide_on_question(t, recipe));
    HIDE.set(hide);
    let mut cx = Ctx {
        p: format!("v{}", &crate::text::md5(key)[..5]),
        n: 0,
        css: String::new(),
        loops: vec![],
        scale: 1.0,
        real: recipe.yes("real_speed"),
        steps: 0,
        dots: Default::default(),
        path: HashMap::new(),
        behind: HashMap::new(),
    };
    let (h, body) = render_inner(recipe, &mut cx);
    cx.calm();
    let hide = HIDE.take();
    let label = unescape(label);
    let said = hide.map_or(label.clone(), |h| swap(&label, &h, say_blank)); // a screen reader reads it out on the question side
    let gap = if body.contains("ans-gap") { ".ans-gap{display:none}" } else { "" };
    format!(
        r#"<svg class="art" role="img" aria-label="{}" viewBox="0 0 {W} {h:.0}" xmlns="http://www.w3.org/2000/svg"><style>{}{gap}{RM}</style><rect width="{W}" height="{h:.0}" rx="10" fill="{BG}"/>{body}</svg>"#,
        esc(&said),
        cx.css
    )
}
