//! Finds pictures that move too fast to sit beside a text that someone is reading.
//!
//! Reads the finished animation of each picture (not the recipe) and fails when something moves, fades, grows, or turns faster than
//! the limits in `src/art.rs`, when a loop repeats too soon, when something jumps back at the end of its loop, or when a step comes after 100% of it (browsers skip those,
//! so the load in `batching` never left its box). That dots take their time inside a box is not measured here: `art.rs` does that for every picture. It also slows down what
//! is too fast by itself, so a failure here usually means a new kind of animation that does not go through `Ctx.loop`.
//! Where the speed itself is the lesson, set `real_speed: true` in the recipe and list the word below.
use super::*;
use crate::art::{FADE_SPEED, MOTION_PEAK, MOVE_SPEED, SCALE_SPEED, SHORTEST_LOOP, SPIN, TURN_SPEED};
use crate::rx;
use crate::val::g;
use rayon::prelude::*;

/// The speed is the lesson; each of these stands still for a while in every loop.
const REAL_SPEED: &str = "";
/// Words about movement itself: `quick: true` lets them move up to MOTION_PEAK, because at the usual speed a spring or a stagger can no longer be seen.
const QUICK: &str = "
    anticipation compositor-friendly-properties damping delta-time duration ease-in ease-out easing-curve fill-mode follow-through frame-rate interruptible-animation jank
    keyframe lerp magnetism momentum-scrolling overshoot ping-pong-loop render-interpolation scroll-snapping smooth-scrolling spring-physics squash-and-stretch stagger
";
pub const LISTS: &[(&str, &str)] = &[("REAL_SPEED", REAL_SPEED), ("QUICK", QUICK)];
const MARGIN: f64 = 1.05; // rounding

/// Position, scale, rotation, and opacity in one keyframe; only what it mentions.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pose {
    pub xy: Option<(f64, f64)>,
    pub size: Option<(f64, f64)>,
    pub turn: Option<f64>,
    pub opacity: Option<f64>,
}
impl Pose {
    fn of(css: &str) -> Pose {
        // the numbers in the brackets after this name
        let call = |name: &str| {
            let (_, r) = css.split_once(name)?;
            let inside = &r[..r.find(')')?];
            Some(inside.split(',').filter_map(|n| n.trim().trim_end_matches("px").trim_end_matches("deg").parse::<f64>().ok()).collect::<Vec<_>>())
        };
        let xy = call("translate(").or_else(|| call("translateX(")).filter(|v| !v.is_empty()).map(|v| (v[0], v.get(1).copied().unwrap_or(0.0)));
        let size = call("scale(").map(|v| (v[0], v.get(1).copied().unwrap_or(v[0]))).or_else(|| call("scaleX(").map(|v| (v[0], 1.0))).or_else(|| call("scaleY(").map(|v| (1.0, v[0])));
        let opacity = css.split_once("opacity:").and_then(|(_, r)| {
            let r = r.trim_start();
            r[..r.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(r.len())].parse().ok()
        });
        Pose { xy, size, turn: call("rotate(").map(|v| v[0]), opacity }
    }
    pub fn at(&self) -> (f64, f64) {
        self.xy.unwrap_or_default()
    }
    pub fn seen(&self) -> f64 {
        self.opacity.unwrap_or(1.0)
    }
    fn size(&self) -> (f64, f64) {
        self.size.unwrap_or((1.0, 1.0))
    }
    /// What this keyframe does not mention stays as it was.
    fn after(mut self, a: &Pose) -> Pose {
        self.xy = self.xy.or(a.xy);
        self.size = self.size.or(a.size);
        self.turn = self.turn.or(a.turn);
        self.opacity = self.opacity.or(a.opacity);
        self
    }
    fn apart(&self, b: &Pose) -> f64 {
        let (p, q) = (self.at(), b.at());
        (p.0 - q.0).hypot(p.1 - q.1)
    }
}

pub struct Loop<'a> {
    pub name: &'a str,
    pub seconds: f64,
    pub timing: &'a str,
    pub frames: Vec<(f64, Pose)>,
    wheel: bool,
}
/// Every animation in a picture.
pub fn loops(svg: &str) -> Vec<Loop<'_>> {
    let css = svg.split_once("</style>").map_or("", |s| s.0);
    let mut frames: HashMap<&str, (Vec<(f64, Pose)>, bool)> = HashMap::new();
    for m in rx!(r"@keyframes (\w+)\{((?:[^{}]*\{[^{}]*\})*)\}").captures_iter(css) {
        let m = m.unwrap();
        let steps: Vec<(f64, &str)> = rx!(r"([\d.]+)%\{([^}]*)\}").captures_iter(m.get(2).unwrap().as_str()).map(|s| s.unwrap()).map(|s| (s[1].parse().unwrap(), s.get(2).unwrap().as_str())).collect();
        let wheel = steps.last().is_some_and(|s| s.1.contains("rotate(360deg)"));
        frames.insert(m.get(1).unwrap().as_str(), (steps.iter().map(|s| (s.0, Pose::of(s.1))).collect(), wheel));
    }
    rx!(r"animation:(\w+) ([\d.]+)s ([\w-]+(?:\([^)]*\))?) infinite")
        .captures_iter(css)
        .map(|m| {
            let m = m.unwrap();
            let name = m.get(1).unwrap().as_str();
            let (f, wheel) = frames.get(name).unwrap_or_else(|| panic!("{name} has no keyframes"));
            Loop { name, seconds: m[2].parse().unwrap(), timing: m.get(3).unwrap().as_str(), frames: f.clone(), wheel: *wheel }
        })
        .collect()
}

fn quick(r: &Val) -> bool {
    r.yes("quick") || r.at("panels").list().iter().any(quick)
}
fn kind(r: &Val, k: &str) -> bool {
    r.is("kind", k) || r.at("panels").list().iter().any(|p| kind(p, k))
}

fn faults(d: &Deck, c: &Card) -> Vec<String> {
    let (recipe, svg, mut out) = (c.w.at("art"), d.plain(c), vec![]);
    let (moving, flow) = (kind(recipe, "motion"), kind(recipe, "flow"));
    let seamless = recipe.json().replace(' ', "").contains("\"seamless\":true"); // a moving pattern: the end of its loop looks like the start
    let panel = if recipe.is("kind", "split") { (340.0 - 12.0) / 2.0 / 340.0 } else { 1.0 };
    for l in loops(svg) {
        let (name, long) = (l.name, l.seconds);
        let mark = svg.contains(&format!(r#"class="{name}" data-mark="""#));
        let small = || {
            let tag = svg.match_indices(&format!(r#"class="{name}""#)).find_map(|(i, _)| {
                let open = svg[..i].rfind('<')?;
                svg[open..].starts_with("<circle").then(|| &svg[i..i + svg[i..].find('>').unwrap()])
            })?;
            tag.split_once(" r=\"")?.1.split('"').next()?.parse::<f64>().ok()
        };
        let dot = small().is_some_and(|r| r <= 12.0) || mark;
        let least = if dot && flow { 1.2 } else if dot { 4.0 } else { SHORTEST_LOOP };
        if long * MARGIN < least && !moving && !l.wheel {
            out.push(format!("repeats every {} s, at least {}", g(long, 6), g(least, 6)));
        }
        let last = l.frames.iter().map(|f| f.0).fold(0.0, f64::max);
        if last > 100.0 {
            out.push(format!("has a step at {}% of its loop: a browser skips every step after 100%, so the part stops short or jumps back", g(last, 6)));
        }
        let (cut, mut a) = (l.timing == "step-end", l.frames[0].1);
        for w in l.frames.windows(2) {
            let (share, b) = (w[1].0 - w[0].0, w[1].1.after(&a));
            let t = share / 100.0 * long;
            if share <= 0.2 || cut {
                // a cut: fine when it is faint
                if a.apart(&b) * panel > 12.0 && a.seen().min(b.seen()) > 0.35 && !moving && !cut {
                    out.push("jumps from one place to another".into());
                }
            } else if a.seen().max(b.seen()) >= 0.05 {
                let (speed, most) = (a.apart(&b) * panel / t, if quick(recipe) { MOTION_PEAK } else { MOVE_SPEED });
                if speed > most * MARGIN {
                    out.push(format!("moves {speed:.0} units a second, at most {most}"));
                }
                let fade = (a.seen() - b.seen()).abs() / t;
                if fade > FADE_SPEED * MARGIN * if dot || svg.contains(&format!(r#"data-mark="" class="{name}"#)) { 4.5 } else { 1.0 } {
                    out.push(format!("fades in {:.1} s, at least {:.1}", 1.0 / fade, 1.0 / FADE_SPEED));
                }
                let turn = (a.turn.unwrap_or(0.0) - b.turn.unwrap_or(0.0)).abs() / t;
                if turn > TURN_SPEED.max(360.0 / SPIN) * MARGIN && !moving {
                    out.push(format!("turns {turn:.0} degrees a second, at most {TURN_SPEED}"));
                }
                let (p, q) = (a.size(), b.size());
                let size = (p.0 - q.0).abs().max((p.1 - q.1).abs()) / t;
                if size > SCALE_SPEED * MARGIN && !moving {
                    out.push(format!("grows {size:.1} times its size a second, at most {SCALE_SPEED}"));
                }
            }
            a = b;
        }
        let first = l.frames[0].1;
        if first.apart(&a) * panel > 12.0 && first.seen().min(a.seen()) > 0.35 && !moving && !seamless && !cut {
            out.push("jumps back at the end of the loop".into());
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn find(d: &Deck) -> Vec<Found> {
    d.cards().par_iter().flat_map_iter(|c| faults(d, c).into_iter().map(|f| found(c.id, "motion", f)).collect::<Vec<_>>()).collect()
}

pub fn check(d: &Deck) -> Said {
    let listed = |some: &str, id: &str| some.split_whitespace().any(|w| w == id);
    let mut bad: Vec<Found> = find(d).into_iter().filter(|f| !listed(REAL_SPEED, &f.at)).collect();
    for c in d.cards() {
        let r = c.w.at("art");
        if r.yes("real_speed") && !listed(REAL_SPEED, c.id) {
            bad.push(found(c.id, "motion", "has `real_speed`, but is not listed in motion.rs"));
        }
        if quick(r) && !listed(QUICK, c.id) {
            bad.push(found(c.id, "motion", "has `quick`, but is not listed in motion.rs"));
        }
    }
    let wrong = grouped(&bad, 4);
    Said { sum: format!("{} pictures, {} too restless", d.cards().len(), wrong.len()), wrong }
}
