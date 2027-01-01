//! Draws the banner of the README: readme/banner.svg (wide) and readme/banner-phone.svg (tall, for narrow screens).
//!
//!     cargo run --release --features fonts -- banner
//!
//! GitHub shows a README picture as a plain image, so it can't load web fonts or run scripts. All text is therefore turned into outlines, and all motion
//! is CSS inside the SVG. The pictures come from the deck.
use crate::art::{self, ACCENT, BG, INK, RM};
use crate::fonts::full;
use crate::rx;
use crate::text::unescape;
use crate::val::{Val, g, parse_yaml};
use crate::words::{read, save};
use rustybuzz::ttf_parser::{self, GlyphId, OutlineBuilder, Tag};
use std::path::Path;

/// (file, word, the long way to say it). Each word is on screen for SLOT seconds.
const WORDS: [(&str, &str, &str); 4] = [
    ("01-interaction-feel", "debounce", "Wait until they stop typing, then run the search just once."),
    ("10-correctness-concurrency", "race-condition", "Two things ran at once and one wrote over the other."),
    ("02-perceived-performance", "skeleton-screen", "Show gray shapes where the posts will go while they load."),
    ("09-resilience", "circuit-breaker", "If it keeps failing, stop calling it for a while, then test it once."),
];
const SLOT: f64 = 6.0; // matches the 6 s loop of the timeline pictures, so each one starts from its beginning
const BLUE: &str = "#1d4ed8";
const WHITE: &str = "#ffffff";
const CARD: &str = "#fffaf3";

/// The two fonts: for headings, and for everything else.
struct Fonts {
    head: Vec<u8>,
    body: Vec<u8>,
}
/// How a line of text looks: its size, its weight, whether it is a heading, and the space between letters.
#[derive(Clone, Copy)]
struct Type(f64, f32, bool, f64);

struct Pen {
    d: String,
    x: f64,
    k: f64,
}
impl Pen {
    fn put(&mut self, sign: char, points: &[(f32, f32)]) {
        let all: Vec<String> = points.iter().map(|(a, b)| format!("{:.1} {:.1}", self.x + *a as f64 * self.k, -(*b as f64) * self.k)).collect();
        self.d += &format!("{sign}{}", all.join(" "));
    }
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.put('M', &[(x, y)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.put('L', &[(x, y)]);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.put('Q', &[(a, b), (x, y)]);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.put('C', &[(a, b), (c, d), (x, y)]);
    }
    fn close(&mut self) {
        self.d.push('Z');
    }
}

impl Fonts {
    /// The outline of a line of text that starts at 0,0 on the baseline, and its width.
    fn outline(&self, s: &str, Type(size, weight, head, track): Type) -> (String, f64) {
        let data = if head { &self.head } else { &self.body };
        let mut face = rustybuzz::Face::from_slice(data, 0).unwrap();
        face.set_variations(&[rustybuzz::Variation { tag: Tag::from_bytes(b"wght"), value: weight }]);
        let mut drawn = ttf_parser::Face::parse(data, 0).unwrap();
        drawn.set_variation(Tag::from_bytes(b"wght"), weight); // nothing happens in a font with one weight
        let mut text = rustybuzz::UnicodeBuffer::new();
        text.push_str(s);
        let shaped = rustybuzz::shape(&face, &[], text);
        let mut pen = Pen { d: String::new(), x: 0.0, k: size / drawn.units_per_em() as f64 };
        let mut x = 0.0;
        for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            assert!(info.glyph_id > 0, "the font has no letter for a character in “{s}”");
            pen.x = x + pos.x_offset as f64 * pen.k;
            drawn.outline_glyph(GlyphId(info.glyph_id as u16), &mut pen);
            x += pos.x_advance as f64 * pen.k + track * size;
        }
        (pen.d, x)
    }
    fn text(&self, x: f64, y: f64, s: &str, color: &str, how: Type) -> String {
        format!(r#"<path transform="translate({} {})" fill="{color}" d="{}"/>"#, g(x, 6), g(y, 6), self.outline(s, how).0)
    }
    fn wrap(&self, s: &str, size: f64, width: f64) -> Vec<String> {
        let mut lines = vec![String::new()];
        for w in s.split(' ') {
            let last = lines.last_mut().unwrap();
            let longer = format!("{last} {w}").trim().to_string();
            if self.outline(&longer, Type(size, 500.0, false, 0.0)).1 > width { lines.push(w.into()) } else { *last = longer }
        }
        lines
    }
    /// One illustration of the deck in a frame, with its text turned into outlines.
    fn picture(&self, key: &str, recipe: &Val, [x, y, w, h]: [f64; 4]) -> String {
        let svg = art::render(&format!("banner:{key}"), recipe, "", None);
        let svg = rx!(r"<text([^>]*)>([^<]*)</text>")
            .replace_all(&svg, |m: &fancy_regex::Captures| {
                let a = |k: &str| m[1].split(&format!(" {k}=\"")).nth(1).map_or("", |v| v.split('"').next().unwrap());
                let n = |k: &str| a(k).parse::<f64>().unwrap();
                let (d, width) = self.outline(&unescape(&m[2]), Type(n("font-size"), n("font-weight") as f32, false, 0.0));
                let left = match a("text-anchor") {
                    "middle" => width / 2.0,
                    "end" => width,
                    _ => 0.0,
                };
                // the class sits on a wrapper: its CSS transform would replace the translate
                let class = if a("class").is_empty() { String::new() } else { format!(r#" class="{}""#, a("class")) };
                format!(r#"<g{class}><path transform="translate({:.1} {})" fill="{}" d="{d}"/></g>"#, n("x") - left, a("y"), a("fill"))
            })
            .into_owned();
        assert!(!svg.contains("<text"), "{key}: a text is left");
        let svg = rx!(r#"<svg class="art" role="img" aria-label="[^"]*""#).replace(&svg, format!(r#"<svg x="{x}" y="{y}" width="{w}" height="{h}""#)).into_owned();
        format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="16" fill="{BG}"/>{svg}"#)
    }
}

/// Where everything is. `bubbles` is their left, top, and width.
struct Layout<'a> {
    size: (f64, f64),
    head: &'a [&'a str],
    head_at: (f64, f64),
    head_size: f64,
    logo_at: (f64, f64),
    bubbles: (f64, f64, f64),
    say_size: f64,
    picture: f64,
    word_size: f64,
}

fn banner(root: &Path, f: &Fonts, l: &Layout) -> String {
    let (wide, high) = l.size;
    let total = SLOT * WORDS.len() as f64;
    let at = |t: f64| format!("{:.2}%", 100.0 * t / total);
    let css = [
        format!(".s{{opacity:0;animation:s {total}s linear infinite}}.s0{{opacity:1}}.w{{animation:w {SLOT}s cubic-bezier(.2,.8,.3,1) infinite}}.b{{opacity:0;animation:b {SLOT}s linear infinite}}"),
        // a slide fades out before the next fades in, so two texts never overlap. The first is the still picture under reduced motion
        format!("@keyframes s{{0%{{opacity:0}}{},{}{{opacity:1}}{},100%{{opacity:0}}}}", at(0.3), at(SLOT - 0.25), at(SLOT)),
        // the word is a blank first, then lands
        "@keyframes w{0%,24%{opacity:0;transform:translateY(14px)}32%,100%{opacity:1;transform:none}}".into(),
        "@keyframes b{0%,24%{opacity:1}30%,100%{opacity:0}}".into(),
    ];
    let ((x, y, w), pad, size) = (l.bubbles, 28.0, l.say_size);
    let longs: Vec<Vec<String>> = WORDS.iter().map(|(.., long)| f.wrap(long, size, w - 2.0 * pad)).collect();
    let n = longs.iter().map(Vec::len).max().unwrap() as f64;
    let lead = size * 1.36;
    let say = (n * lead + 40.0).round();
    let cy = y + say + 34.0;
    let card = 16.0 + l.picture + (l.word_size * 1.75).round();
    let mut out = vec![format!(r#"<rect width="{wide}" height="{high}" rx="28" fill="{BLUE}"/>"#), f.text(l.logo_at.0, l.logo_at.1, "Speak Engineer", WHITE, Type(32.0, 800.0, true, 0.0))];
    out.extend(l.head.iter().enumerate().map(|(i, line)| f.text(l.head_at.0, l.head_at.1 + i as f64 * l.head_size * 0.98, line, WHITE, Type(l.head_size, 800.0, true, -0.015))));
    // two speech bubbles: the long way (an outline), then the word (solid)
    out.push(format!(
        r##"<path d="M{} {y}h{}a20 20 0 0 1 20 20v{}a20 20 0 0 1 -20 20H{}l-26 20v-20h-16a20 20 0 0 1 -20 -20V{}a20 20 0 0 1 20 -20z" fill="none" stroke="#a9c2ff" stroke-width="2.5" stroke-linejoin="round"/>"##,
        x + 20.0,
        w - 40.0,
        say - 40.0,
        x + 62.0,
        y + 20.0
    ));
    out.push(format!(
        r#"<path d="M{} {cy}h{}a24 24 0 0 1 24 24v{}a24 24 0 0 1 -24 24h-14v26l-34 -26H{}a24 24 0 0 1 -24 -24V{}a24 24 0 0 1 24 -24z" fill="{CARD}"/>"#,
        x + 24.0,
        w - 48.0,
        card - 48.0,
        x + 24.0,
        cy + 24.0
    ));
    let base = cy + 16.0 + l.picture + l.word_size * 1.12;
    for (i, ((file, id, _), lines)) in WORDS.iter().zip(&longs).enumerate() {
        let name = format!("words/{file}.yaml");
        let topic = parse_yaml(&read(root, &name), &name);
        let word = topic.at("words").list().iter().find(|w| w.is("id", id)).unwrap_or_else(|| panic!("{name} has no {id}"));
        let (term, big) = (word.at("term").s(), Type(l.word_size, 800.0, true, -0.01));
        let top = y + 20.0 + (n - lines.len() as f64) * lead / 2.0 + size * 1.02;
        let mut all: String = lines.iter().enumerate().map(|(k, line)| f.text(x + pad, top + k as f64 * lead, line, WHITE, Type(size, 500.0, false, 0.0))).collect();
        all += &f.picture(id, word.at("art"), [x + 16.0, cy + 16.0, w - 32.0, l.picture]);
        all += &format!(r#"<rect class="b" x="{}" y="{}" width="{:.0}" height="5" rx="2.5" fill="{ACCENT}"/>"#, x + pad, g(base - 4.0, 6), f.outline(term, big).1);
        all += &format!(r#"<g class="w">{}</g>"#, f.text(x + pad, base, term, INK, big));
        let (first, delay) = if i == 0 { (" s0", String::new()) } else { ("", format!(r#" style="animation-delay:{}s""#, i as f64 * SLOT)) };
        out.push(format!(r#"<g class="s{first}"{delay}>{all}</g>"#));
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {wide} {high}" width="{wide}" height="{high}" role="img" aria-label="Speak Engineer. You can only ask for what you can imagine."><style>{}{RM}</style>{}</svg>"#,
        css.concat(),
        out.concat()
    ) + "\n"
}

pub fn run(root: &Path) -> String {
    let f = Fonts { head: full(root, "bricolage"), body: full(root, "inter") };
    let wide = Layout { size: (1280.0, 640.0), head: &["You can", "only ask for", "what you", "can imagine."], head_at: (60.0, 254.0), head_size: 96.0, logo_at: (60.0, 92.0), bubbles: (708.0, 44.0, 520.0), say_size: 27.0, picture: 285.0, word_size: 54.0 };
    let phone = Layout { size: (720.0, 1080.0), head: &["You can only", "ask for what you", "can imagine."], head_at: (40.0, 178.0), head_size: 78.0, logo_at: (40.0, 76.0), bubbles: (40.0, 382.0, 640.0), say_size: 34.0, picture: 330.0, word_size: 66.0 };
    for (name, l) in [("banner", wide), ("banner-phone", phone)] {
        save(root.join(format!("readme/{name}.svg")), banner(root, &f, &l).as_bytes());
    }
    "readme/banner.svg and readme/banner-phone.svg: commit them.".into()
}
