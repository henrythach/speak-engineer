//! Builds the Anki deck, with checks on every word. The ids here are permanent: see "Update-safety rules" in CLAUDE.md.
use crate::text::slug;
use crate::val::{Num, Val, parse_json};
use crate::words::{self, SECTIONS, Topic, read, section_icon, story_heading};
use crate::{art, map};
use rayon::prelude::*;
use regex::Regex;
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MODEL_ID: i64 = 1734567101;
pub const DECK_ID: i64 = 1734567102;
const GUID_NS: &str = "speak-engineer";
pub const FIELDS: [&str; 16] =
    ["ID", "Term", "Category", "Level", "Definition", "Scenario", "LongWay", "Prompt", "Contrast", "Related", "Illustration", "IllustrationBack", "Source", "Spare1", "Spare2", "MyNotes"];

/// The name by which Anki knows a note, as genanki.guid_for makes it: the first 8 bytes of a SHA-256, written with 91 characters.
fn guid(id: &str) -> String {
    use sha2::Digest;
    const TABLE: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&()*+,-./:;<=>?@[]^_`{|}~";
    let hash = sha2::Sha256::digest(format!("{GUID_NS}__{id}").as_bytes());
    let mut n = u64::from_be_bytes(hash[..8].try_into().unwrap());
    let mut out = vec![];
    while n > 0 {
        out.push(TABLE[(n % 91) as usize]);
        n /= 91;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

/// What is on the front of a template when only these fields hold something: {{Field}}, {{#Field}}..{{/Field}} and {{^Field}}..{{/Field}}.
fn front(mut t: &str, full: &dyn Fn(&str) -> bool) -> bool {
    while let Some(a) = t.find("{{") {
        let b = a + t[a..].find("}}").expect("a template has {{ without }}");
        let tag = &t[a + 2..b];
        t = &t[b + 2..];
        if let Some(name) = tag.strip_prefix(['#', '^']) {
            let end = format!("{{{{/{name}}}}}");
            let (inside, rest) = t.split_once(&end).unwrap_or_else(|| panic!("a template has no {end}"));
            if full(name) == tag.starts_with('#') && front(inside, full) {
                return true;
            }
            t = rest;
        } else if full(tag) {
            return true;
        }
    }
    false
}

/// Which fields a card needs to exist: all of these, or any of them. Anki reads this from the deck, and genanki works it out in the same way.
fn required(front_side: &str) -> (bool, Vec<usize>) {
    let all: Vec<usize> = (0..FIELDS.len()).filter(|&i| !front(front_side, &|n| n != FIELDS[i])).collect();
    if !all.is_empty() {
        return (true, all);
    }
    let any: Vec<usize> = (0..FIELDS.len()).filter(|&i| front(front_side, &|n| n == FIELDS[i])).collect();
    assert!(!any.is_empty(), "the front of a card shows no field");
    (false, any)
}

static BRITISH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(\w*(?:behaviour|colour|favour|flavour|honour|neighbour|rumour|armour|labour|catalogue|sceptic)\w*|(?:data-?)?centres?|greys?|greyed|cheques?|maths|licences?|judgements?|acknowledgements?|kilomet\w+|metres?|litres?|whilst|amongst|learnt|spelt|programmes?|(?:cancel|label|model|travel|signal)l(?:ed|ing)|practis(?:e[sd]?|ing)|(?:popular|organ|recogn|optim|normal|summar|prior\w+|minim|maxim|real|custom|categor|general|serial|synchron|initial|emphas|critic|author|standard|visual|final|apolog)is(?:e[sdr]?|ing|ations?|able)|analys(?:e[sd]?|ing)|fortnights?|postcodes?|satnav|timetables?|(?:pre-|un)?ticked|parcels?)\b",
    )
    .unwrap()
});
/// The same without the edges of the words. It reads many times as fast, and a word that it finds nothing in is fine.
static MAYBE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i-u)behaviour|colour|favour|flavour|honour|neighbour|rumour|armour|labour|catalogue|sceptic|centre|grey|cheque|maths|licence|judgement|acknowledgement|kilomet|metre|litre|whilst|amongst|learnt|spelt|programme|(?:cancel|label|model|travel|signal)l|practis|(?:popular|organ|recogn|optim|normal|summar|prior[a-z]+|minim|maxim|real|custom|categor|general|serial|synchron|initial|emphas|critic|author|standard|visual|final|apolog)is|analys(?:e|ing)|fortnight|postcode|satnav|timetable|ticked|parcel",
    )
    .unwrap()
});
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""[^"]*"|<i>.*?</i>"#).unwrap());
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<b>(.*?)</b>").unwrap());

/// British spellings and words on a card. Quotes and the titles in a source keep their own.
fn british(w: &Val) -> Vec<String> {
    fn texts<'a>(v: &'a Val, out: &mut Vec<&'a str>) {
        match v {
            Val::Map(m) => m.iter().filter(|(k, _)| !matches!(k.as_str(), "id" | "source" | "url" | "related" | "story")).for_each(|(_, v)| texts(v, out)),
            Val::List(l) => l.iter().for_each(|v| texts(v, out)),
            Val::Str(s) => out.push(s),
            _ => {}
        }
    }
    let mut all = vec![];
    texts(w, &mut all);
    let prose = QUOTED.replace_all(w.some("source").map_or("", Val::s), "").into_owned();
    all.push(&prose);
    let joined = all.join("\n");
    if !MAYBE.is_match(&joined) {
        return vec![];
    }
    BRITISH.find_iter(&joined).map(|m| m.as_str().to_string()).collect()
}

/// Keys with no value inside a recipe: the sign of an unquoted comma cutting a value short.
fn cut_values(v: &Val, out: &mut Vec<String>) {
    match v {
        Val::Map(m) => m.iter().for_each(|(k, v)| if let Val::Null = v { out.push(k.clone()) } else { cut_values(v, out) }),
        Val::List(l) => l.iter().for_each(|v| cut_values(v, out)),
        _ => {}
    }
}
/// Words such as yes, no, on and off that YAML read as true or false because they were not quoted.
fn boolean_labels(v: &Val, out: &mut Vec<String>) {
    match v {
        Val::Map(m) => {
            m.iter().for_each(|(k, v)| if matches!(v, Val::Bool(_)) && matches!(k.as_str(), "label" | "text" | "title" | "note" | "sub") { out.push(k.clone()) } else { boolean_labels(v, out) })
        }
        Val::List(l) => l.iter().for_each(|v| boolean_labels(v, out)),
        _ => {}
    }
}

/// The first tag in a text that is not <b> or <i>.
fn raw_html(s: &str) -> Option<&str> {
    let ok = |t: &str| ["<b>", "</b>", "<i>", "</i>"].iter().any(|k| t.starts_with(k));
    s.match_indices('<').map(|(i, _)| &s[i..]).find(|t| !ok(t)).map(|t| &t[..t.find('>').map_or(t.len(), |i| i + 1)])
}
fn stray_backslash(s: &str) -> bool {
    s.contains("\\\"") || s.contains("\\'")
}

/// The colors in a picture, as `fill #xxxxxx`, that style.css has no dark version of.
fn light_only(svg: &str, dark: &HashSet<String>) -> Vec<String> {
    let mut out = vec![];
    for a in ["fill", "stroke"] {
        for (i, m) in svg.match_indices(&format!("{a}=\"#")) {
            let c = &svg[i + m.len() - 1..];
            let c = &c[..c.find('"').unwrap()];
            let key = format!("{a} {}", c.to_ascii_lowercase());
            if !dark.contains(&key) && !out.contains(&key) {
                out.push(key);
            }
        }
    }
    out
}

fn check(w: &Val, terms: &HashMap<&str, &str>) {
    let id = w.at("id").s();
    assert!(w.has("art"), "{id} has no illustration");
    let b = british(w);
    assert!(b.is_empty(), "{id} has British wording {b:?}; the deck is in American English");
    for k in ["term", "def", "scenario", "long", "prompt", "contrast", "choose", "catch", "details", "aka", "source", "alt"] {
        let text = match w.at(k) {
            Val::Null => continue,
            Val::List(l) => l.iter().map(Val::s).collect::<Vec<_>>().join(" "),
            v => v.to_string(),
        };
        if let Some(bad) = raw_html(&text) {
            panic!("{id}.{k} has raw HTML {bad}; write &lt; and &gt;");
        }
        assert!(!stray_backslash(&text), "{id}.{k} shows a backslash before a quote; inside '...' write \" as is and ' as ''");
    }
    if let Some(c) = w.some("choose") {
        assert!(BOLD.captures_iter(c.s()).map(|m| m[1].to_string()).collect::<HashSet<_>>().len() == 2, "{id}.choose must name both sides in bold");
    }
    if let Some(s) = w.some("story") {
        let mut keys: Vec<&str> = s.map().iter().map(|k| k.0.as_str()).collect();
        keys.sort();
        assert!(
            keys == ["kind", "source", "text", "url"] && matches!(s.at("kind").s(), "origin" | "fact") && s.at("url").s().starts_with("https://"),
            "{id}.story needs kind (origin or fact), text, source and an https url"
        );
        let all = s.at("text").s().to_string() + s.at("source").s();
        assert!(raw_html(&all).is_none() && !stray_backslash(&all), "{id}.story has raw HTML or a stray backslash");
    }
    let (mut cut, mut flag) = (vec![], vec![]);
    for k in ["art", "back_art"] {
        cut_values(w.at(k), &mut cut);
        boolean_labels(w.at(k), &mut flag);
    }
    assert!(cut.is_empty(), "{id}.art has a value cut at a comma (stray {cut:?}); quote it");
    assert!(flag.is_empty(), "{id}.art has yes/no/on/off without quotes in {flag:?}; quote it");
    for r in w.strs("related") {
        assert!(terms.contains_key(r), "{id} relates to unknown id {r}");
    }
}

/// The 16 fields of a word, in the order of FIELDS.
fn fields(t: &Topic, w: &Val, terms: &HashMap<&str, &str>, dark: &HashSet<String>) -> [String; 16] {
    check(w, terms);
    let (id, term) = (w.at("id").s(), w.at("term").s());
    let get = |k: &str| w.text(k, "").to_string();
    let aka = if w.yes("aka") { format!(r#"<div class="aka">Also called: {}</div>"#, w.strs("aka").join(", ")) } else { String::new() };
    let hidden = art::hide_pattern(term, &[]).map_or_else(|| get("scenario"), |p| art::blank_with(w.at("scenario").s(), &p));
    let story = w.some("story").map_or(String::new(), |s| {
        let label = story_heading(s.at("kind").s());
        format!(r#"<i>{}{}</i>{}<small>Source: <a href="{}">{}</a></small>"#, section_icon(label), label.to_uppercase(), s.at("text").s(), s.at("url").s(), s.at("source").s())
    });
    let section = |label: &str, body: String| if body.is_empty() { body } else { format!(r#"<div class="long"><i>{}{label}</i>{body}</div>"#, section_icon(label)) };
    let details: String = w.strs("details").iter().map(|d| format!("<li>{d}</li>")).collect();
    let extras =
        section("Details to give", if details.is_empty() { details } else { format!("<ul>{details}</ul>") }) + &section("The catch", get("catch")) + &section("When to use which", get("choose"));
    let picture = art::render(id, w.at("art"), w.text("alt", "Illustration"), Some(term));
    let back = w.some("back_art").map_or(String::new(), |a| art::render(&format!("{id}:back"), a, w.text("back_alt", "Illustration"), None));
    for svg in [&picture, &back] {
        let stuck = light_only(svg, dark);
        assert!(stuck.is_empty(), "{id}.art uses {stuck:?}, which has no dark mode entry in templates/style.css; add one, or set keep: true if it must look the same in both");
    }
    let related = w.strs("related").iter().map(|r| terms[r]).collect::<Vec<_>>().join(" · ");
    let none = String::new;
    [id.into(), term.into(), t.name.clone(), none(), get("def") + &aka, hidden, get("long"), get("prompt"), none(), related, picture, back, get("source"), story, extras, none()]
}

/// A zip file without compression, as Anki's importer reads it and genanki writes it.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::with_capacity(files.iter().map(|f| f.1.len() + 200).sum()), vec![]);
    for (name, data) in files {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let size = (data.len() as u32).to_le_bytes();
        // version 2.0, no flags, stored, and the date 1980-01-01: the same deck gives the same file
        let mut head = vec![20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0];
        head.extend(crc.sum().to_le_bytes());
        head.extend(size);
        head.extend(size);
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]); // no comment, disk 0, and no attributes
        list.extend((out.len() as u32).to_le_bytes());
        list.extend(name.as_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(*data);
    }
    let (at, n) = ((out.len() as u32).to_le_bytes(), (files.len() as u16).to_le_bytes());
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([n, n].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at);
    out.extend([0, 0]);
    out
}

/// Every note of the deck: its GUID, its tags, and its 16 fields. Stops at a card that is not right.
pub fn notes(root: &Path, topics: &[Topic]) -> Vec<(String, String, [String; 16])> {
    let mut terms: HashMap<&str, &str> = HashMap::new();
    for w in topics.iter().flat_map(|t| &t.words) {
        assert!(terms.insert(w.at("id").s(), w.at("term").s()).is_none(), "duplicate id {}", w.at("id").s());
    }
    let css = read(root, "templates/style.css");
    let dark: HashSet<String> = Regex::new(r#"svg\.art \[(fill|stroke)="(#[0-9a-f]+)" i\]"#).unwrap().captures_iter(&css).map(|m| format!("{} {}", &m[1], &m[2])).collect();
    let all: Vec<(&Topic, &Val)> = topics.iter().flat_map(|t| t.words.iter().map(move |w| (t, w))).collect();
    all.par_iter().map(|(t, w)| (guid(w.at("id").s()), format!(" vocab::{} ", slug(&t.name)), fields(t, w, &terms, &dark))).collect()
}
/// A fingerprint of everything that a learner gets, for `speak check updates`.
pub fn print_of(root: &Path, notes: &[(String, String, [String; 16])]) -> String {
    use sha2::Digest;
    let mut all = sha2::Sha256::new();
    notes.iter().for_each(|(guid, tags, f)| all.update(format!("{guid}\x1e{tags}\x1e{}\x1d", f.join("\x1f"))));
    all.update(include_str!("anki.json"));
    for folder in ["templates", "media"] {
        for f in words::names(&root.join(folder), "").iter().filter(|f| *f != "compare.html") {
            all.update(f);
            all.update(fs::read(root.join(folder).join(f)).unwrap());
        }
    }
    crate::text::hex(&all.finalize())
}
/// The names of the card templates.
pub fn templates() -> Vec<String> {
    parse_json(include_str!("anki.json")).at("model").at("tmpls").list().iter().map(|t| t.at("name").s().into()).collect()
}

pub fn build(root: &Path, out: &Path) -> String {
    let topics = words::topics(root);
    let notes = notes(root, &topics);
    let css = read(root, "templates/style.css");

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let seconds = now.as_secs() as i64;
    let int = |n: i64| Num::from(n);
    let base = parse_json(include_str!("anki.json"));
    let with_icons = |page: String| SECTIONS.iter().fold(page, |p, (label, _)| p.replace(&format!("<i>{label}</i>"), &format!("<i>{}{label}</i>", section_icon(label))));
    let side = |name: &str| with_icons(read(root, &format!("templates/{name}.html")));
    let (mut cards, mut needs) = (vec![], vec![]);
    for (i, (t, name)) in base.at("model").at("tmpls").list().iter().zip(["name", "explain", "apart"]).enumerate() {
        let q = side(&format!("{name}_front"));
        needs.push(required(&q));
        let (every, some) = &needs[i];
        let _ = (every, some);
        cards.push(t.with("qfmt", q.into()).with("afmt", side(&format!("{name}_back")).into()));
    }
    let req = needs
        .iter()
        .enumerate()
        .map(|(i, (every, some))| Val::List(vec![Num::from(i).into(), if *every { "all" } else { "any" }.into(), Val::List(some.iter().map(|&f| Num::from(f).into()).collect())]));
    let model = base.at("model").with("css", css.into()).with("mod", int(seconds).into()).with("req", Val::List(req.collect())).with("tmpls", Val::List(cards));
    assert!(model.at("id").s() == MODEL_ID.to_string() && model.at("flds").list().iter().map(|f| f.at("name").s()).eq(FIELDS), "src/anki.json is not the note type of this deck");
    let key = DECK_ID.to_string();
    let decks = base.at("decks").with(&key, base.at("decks").at(&key).with("desc", words::note(root, "front-page-and-deck").into()));

    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("anki.sql")).unwrap();
    let all = db.transaction().unwrap();
    all.execute(
        "INSERT INTO col VALUES(1,1411124400,1425279151694,1425279151690,11,0,0,0,?,?,?,?,'{}')",
        params![base.at("conf").json(), map![MODEL_ID => model].json(), decks.json(), base.at("dconf").json()],
    )
    .unwrap();
    let mut id = now.as_millis() as i64;
    {
        let mut note = all.prepare("INSERT INTO notes VALUES(?,?,?,?,-1,?,?,?,0,0,'')").unwrap();
        let mut card = all.prepare("INSERT INTO cards VALUES(?,?,?,?,?,-1,0,0,0,0,0,0,0,0,0,0,0,'')").unwrap();
        for (guid, tags, f) in &notes {
            let nid = id;
            note.execute(params![nid, guid, MODEL_ID, seconds, tags, f.join("\x1f"), f[0]]).unwrap();
            id += 1;
            for (ord, (every, some)) in needs.iter().enumerate() {
                let full = |i: &usize| !f[*i].is_empty();
                if if *every { some.iter().all(full) } else { some.iter().any(full) } {
                    card.execute(params![id, nid, DECK_ID, ord as i64, seconds]).unwrap();
                    id += 1;
                }
            }
        }
    }
    all.commit().unwrap();
    let collection = db.serialize("main").unwrap();
    let media = words::names(&root.join("media"), "");
    let list = Val::Map(media.iter().enumerate().map(|(i, m)| (i.to_string(), m.as_str().into())).collect()).json();
    let data: Vec<(String, Vec<u8>)> = media.iter().enumerate().map(|(i, m)| (i.to_string(), fs::read(root.join("media").join(m)).unwrap())).collect();
    let mut files: Vec<(&str, &[u8])> = vec![("collection.anki2", &collection), ("media", list.as_bytes())];
    files.extend(data.iter().map(|(n, d)| (n.as_str(), d.as_slice())));
    words::save(out.into(), &zip(&files));
    format!("{}: {} notes in {} categories", out.display(), notes.len(), topics.len())
}
