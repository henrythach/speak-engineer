//! Reads every text that a reader sees and finds the slips that a rule can name: cards, words in pictures, the website, the README, and changelog.yaml.
//!
//!   ending    a sentence that stops halfway, the sign that YAML cut it at an unquoted # or comma
//!   british   words, phrases, and examples that are not American (`speak deck` refuses British spellings)
//!   comma     a list of three or more without the comma before "and" or "or"
//!   short     an abbreviation that its card never spells out, also when only the picture has it
//!   money     an amount without its dollar sign
//!   escaped   &gt; or &amp; where a reader would see it as code
//!   dash      an em dash
//!   mixup     two ideas that people mix up, one said where the other is meant: a stacking context (what is on top) that cuts something off (clipping)
//!   direction something that goes the wrong way: less of a color dial gives a paler color, a letter moves under its neighbor, or a color is made lighter on a dark background to look the same (it already looks lighter there)
//!   promise   a definition or its long way that says that something can never go wrong. That is true of a guarantee, and not of most tools
//!   belittles an example with commits called wip or oops, which makes a neutral word look like a way to hide mistakes
//!   missing   a card without a part that every card has, or a misspelled key that would silently be ignored
//!   pitch     a page that sells fewer words instead of the exact word, or promises that Anki keeps MyNotes
//!
//! Some hits are right as they are. Those are in check_text_ok.yaml, with a piece of the sentence, so that the next slip on the same card is still found.
//! Whether a sentence is clear, a fact is true, or a title is the most common name is not something a script can see: read the rules in CLAUDE.md.
use super::*;
use crate::rx;
use fancy_regex::Captures;
use rayon::prelude::*;

const SENTENCES: &[&str] = &["def", "scenario", "long", "prompt", "catch", "choose"];
const NEEDED: &[&str] = &["alt?", "art", "def", "id", "long", "prompt", "related", "scenario", "term"];
const MORE: &[&str] = &["contrast", "details", "catch", "aka", "choose", "story", "source", "alt", "back_art", "back_alt"];

// what a British writer says and an American does not. Words that an American uses in another sense ("the store shelf", "in one go-around") are not here
const BRITISH: &str = r"(?ix)\b(
    work(?:s|ed|ing)?\ (?:\w+\ )?out\ (?:the|a|an|which|what|who|how|where|when|why|whether|if|for|from|on)|carr(?:y|ies|ied|ying)\ on|in\ one\ go(?!-)|straight\ away|any\ more\ (?=[,.;:]|because|so|than\ that)|
    every\ second\ (?:mon|tues|wednes|thurs|fri|satur|sun)day|the\ other\ way\ round|goes?\ round|going\ round|way\ round|at\ (?:the\ )?weekends?|on\ holidays?|bank\ holiday|(?:just|people|they|you|who)\ turn\ up|
    agree\ (?:a|the)\ \w+|have\ a\ look|afterwards|backwards(?=[\ .,;])(?!-)|towards|tick(?:s|ed|ing)?\ (?:off|the|a|it|them)|a\ green\ tick|untick\w*|queues?\ (?:up\ (?:at|for)|at\ the|out\ the|in\ the\ (?:shop|store|bank))|
    autumn|payslips?|satnav|pavements?|lorr(?:y|ies)|rotas?|till\ receipt|new\ till|the\ lift|canteens?|courier|car\ park|mobile\ phone|post\ code|chemist'?s?|maths|bin\ it|whilst|
    kilomet\w+|centimet\w+|pounds\ sterling|\d\ quid|half\ (?:past\ )?(?:one|two|three|four|five|six|seven|eight|nine)\ o'clock|fill(?:s|ed)?\ in\ a\ form|(?<!real\ )estate\ agents?|cooker|jumper|trousers|holidaymakers?|cv|a\ tidy[\ -]up|meant\ to\ be\ \w+ing
)\b";
const BRITISH_DATE: &str = r"\b\d{1,2} (?:January|February|March|April|May|June|July|August|September|October|November|December)(?: \d{4})?\b";

// a stacking context or a z-index decides what is on top, and cuts nothing off. "The z-index doesn't help, because it is clipped" is right, so only a cause counts
const MIXUP: &str = r"(?i)\b(?:clipp?(?:ed|ing)?|cut(?:ting)? off|cropp?(?:ed|ing)?) (?:by|because of|due to|behind|under|in|inside) (?:\w+ ){0,3}?(?:stacking (?:context|order)|z-index)|\b(?:stacking (?:context|order)|z-index) (?:is |that )?(?:clip|cut|crop|hid(?:e|ing) (?:everything|what\w*) (?:outside|past))";

// only the directions that were once wrong. Less saturation or opacity does make a color paler, so a sentence that names those is fine
const DIRECTION: &str = r"(?x)
    \b(?:[Tt]urn(?:ed|ing)?|[Dd]ial(?:ed|ing)?)\ down\b(?![^.!?]*\b(?:saturation|opacity|alpha|chroma)\b)[^.!?]*\b(?:paler|lighter)\b|\b(?:lower|drop|reduce|decrease)\w*\ the\ lightness\b[^.!?]*\b(?:paler|lighter)\b|
    \b(?:pull|push|move|slide|tuck|nudge)\w*\ (?:the\ )?[A-Z]\ (?:\w+\ )?(?:under|below|beneath)\ the\ [A-Z]\b|
    \blighter\ \w+\ on\ (?:the|a)\ dark\ [^.!?]*\blooks?\ the\ same\b|\bdarker\ \w+\ on\ (?:the|a)\ (?:light|white|pale)\ [^.!?]*\blooks?\ the\ same\b
";

// everyone at work knows these without their long form, or they are names. Last lines: words of a language, which are always in capitals
const EVERYDAY: &str = "
    API HTML HTTP HTTPS UI UX CPU GPU JSON URL SQL CSV ID PR CSS PDF AI IP OK README KB MB GB TB DB CI JS ZIP XML SVG PNG TV OS US UK USD EUR IT CEO GPS FAQ PIN UTC IBM IKEA MIT DIY SMS QA VP HR
    AA RFC SHA SSL SSH XY ES DR ISO JPEG GIF AM PM
    GET PUT POST PATCH DELETE HEAD SELECT UPDATE INSERT FROM WHERE FOR COMMIT BEGIN OFFSET LIKE NULL TRUE FALSE AND OR NOT ON IN IS LIMIT JOIN EXPLAIN ANALYZE COALESCE RESTRICT TODO FIXME MUST SHOULD MAY MAJOR MINOR
";
const LITTLE: &[&str] = &["of", "and", "the", "to", "for", "in", "a", "an", "as", "on", "or", "by", "is", "with", "per", "at", "vs"];

// a word that starts a new clause, not the last item but one of a list
const CLAUSE: &str = "
    so then with in to where it they we you i he she and but or for from on at by as if when while because since which who that until before after not no even also than like such each both either let make
    keep give without within into over under between through during just still this these those there their its your our his her is are was were be been has have had can could will would should might must do
    does did never always sometimes often usually rather instead including plus though although unless once about across against along around how what why whether nothing nobody everyone someone anyone
    something everything one another using ignoring showing based used
";
const OPENER: &str = r"(?i)\A\W*(?:if|when|once|before|after|from|next|with|in|at|by|on|for|to|whenever|wherever|without|instead|as|between|above|below|under|while|during|given|since|around|because)\b";
const LIST: &str = r#"([^,.;:!?()"“”]+), ([^,.;:!?()"“”]{1,60}?) (?:and|or) ([^,.;:!?()"“”]+)"#;
const MONEY: &str = r"(?i)\b(?:costs?|pays?|paid|earns?|price[ds]?(?: of| at)?|salary of|worth|budget of|revenue of|loses?|charges?|fee of|saves?)(?: about| only| over| up to)? ((?>\d+(?:[.,]\d+)*)(?: (?:thousand|million|billion))?)(?! ?(?:%|x\b|\w*(?:second|minute|hour|day|week|month|year|point|time|ms|MB|GB|KB|user|token|request|row|item|people|engineer|row|quer|cent|of\b|lines?\b)))";
const PROMISE: &str = r"\bso (?:[\w'’]+ ){0,5}?(?:there's )?(?:never|always)\b[^.;,]*|\bcan't (?:happen again|spread|go wrong|fail)\b[^.;,]*";
const PITCH: &str = r"(?i)\b(?:fewer words|less typing|type less|shorter prompts?|say (?:it|more) (?:with|in) (?:less|fewer)|in fewer|replaces? a (?:whole )?paragraph|(?:turns?|shrinks?) a paragraph|\d+ words (?:instead|become)|reviews? gets? shorter|saves? you (?:words|typing))\b";
const KEPT: &str = r"(?i)MyNotes`?[^.\n]{0,60}\b(?:is|are|stays?|will be) (?:kept|preserved|safe|untouched)|(?:keeps?|preserves?|never (?:touch|overwrit|wip)\w*)[^.\n]{0,30}MyNotes";

/// The words in a picture.
pub fn labels(r: &Val) -> Vec<String> {
    match r {
        Val::Map(m) => {
            let own = m.iter().filter(|(k, v)| matches!(k.as_str(), "label" | "text" | "title" | "note" | "sub" | "playhead_label" | "frozen_label" | "flash_label") && !matches!(v, Val::Null));
            own.map(|(_, v)| v.to_string()).chain(m.iter().flat_map(|(_, v)| labels(v))).collect()
        }
        Val::List(l) => l.iter().flat_map(labels).collect(),
        _ => vec![],
    }
}

/// (key, text) of everything on a card that is written in sentences.
pub fn prose(w: &Val) -> Vec<(&'static str, &str)> {
    let one = SENTENCES.iter().chain(&["alt", "back_alt"]).filter_map(|k| w.some(k).map(|v| (*k, v.s())));
    one.chain(w.at("details").list().iter().map(|d| ("details", d.s()))).chain(w.some("story").map(|s| ("story", s.at("text").s()))).collect()
}

/// Lists of three or more that miss the comma before the last item.
fn lists(text: &str, out: &mut Vec<String>) {
    static STOP: std::sync::LazyLock<HashSet<&str>> = std::sync::LazyLock::new(|| CLAUSE.split_whitespace().collect());
    if !text.contains(", ") {
        return;
    }
    for m in rx!(LIST).captures_iter(text) {
        let m: Captures = m.unwrap();
        let part = |i: usize| m[i].split_whitespace().collect::<Vec<_>>();
        let (first, middle, last) = (part(1), part(2), part(3));
        if first.is_empty() || middle.is_empty() || last.is_empty() || has(rx!(OPENER), &m[1]) && !end(&text[..m.get(0).unwrap().start()], 30).contains(',') {
            continue;
        }
        let ends = |x: &str| x.ends_with("ing") || x.ends_with("ed"); // "a saved result, refreshed on a schedule or trigger": this describes the first part, and is no list
        if ends(middle[0]) && !ends(first[0]) && !ends(last[0]) {
            continue;
        }
        if middle.len() <= 4 && !STOP.contains(middle[0].to_lowercase().as_str()) && !["so", "then", "it", "they", "you", "we", "i", "that", "which", "not"].contains(&last[0].to_lowercase().as_str()) {
            out.push(m[0].trim().into());
        }
    }
}

/// Whether the words that an abbreviation stands for are in the text: the first letters of words in a row, little words left out or not.
fn spelled_out(short: &str, words: &[&str]) -> bool {
    let letters = short.to_lowercase();
    fn fits(rest: &[u8], at: usize, words: &[&str], all: &str) -> bool {
        let Some(&c) = rest.first() else { return true };
        let Some(&w) = words.get(at) else { return false };
        w.as_bytes()[0] == c && w != all && fits(&rest[1..], at + 1, words, all) || LITTLE.contains(&w) && rest.len() < all.len() && fits(rest, at + 1, words, all)
    }
    (0..words.len()).any(|k| fits(letters.as_bytes(), k, words, &letters))
}

fn short_forms(w: &Val, prose: &[(&str, &str)], labels: &[String]) -> Vec<String> {
    static KNOWN: std::sync::LazyLock<HashSet<&str>> = std::sync::LazyLock::new(|| EVERYDAY.split_whitespace().collect());
    let parts = std::iter::once(w.at("term").s()).chain(prose.iter().filter(|(k, _)| !k.contains("alt")).map(|(_, t)| *t)).chain(labels.iter().map(String::as_str)); // not `contrast`: no card shows it
    let text = parts.map(plain).collect::<Vec<_>>().join(" ");
    let mut shorts: Vec<&str> = all(rx!(r"\b[A-Z][A-Z0-9]*[A-Z][A-Z0-9]*s?\b"), &text).into_iter().map(|a| a.strip_suffix('s').unwrap_or(a)).filter(|a| !KNOWN.contains(a)).collect();
    shorts.sort();
    shorts.dedup();
    if shorts.is_empty() || has(rx!("[Ss]hort for|stands for"), &text) {
        return vec![];
    }
    let low = text.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect();
    let usual: HashSet<String> = all(rx!(r"\b[A-Za-z]?[a-z]+\b"), &text).into_iter().map(str::to_lowercase).collect(); // CUSTOMER in a sentence that also says customer
    let fine = |a: &str| {
        has(rx!(r"\A[A-Z]+\d+\z"), a)
            || usual.contains(&a.to_lowercase())
            || has(&re(&format!(r"\({a}\)|\b{a} \(|\b{a}, an? ")), &text)
            || spelled_out(a, &words)
            || a.len() > 3 && has(&re(&format!(r"(?i)\b{}\w*", a.chars().map(String::from).collect::<Vec<_>>().join(r"\w*\W+(?:\w+\W+){0,3}?"))), &text) // with other words in between, such as "conflict-free replicated data type"
    };
    shorts.into_iter().filter(|a| !fine(a)).map(String::from).collect()
}

/// The slips that any text can have, on a card, in a picture, or on a page.
fn words_of(text: &str, put: &mut impl FnMut(&'static str, String)) {
    let text = plain(text);
    for (rule, r) in [("british", rx!(BRITISH)), ("british", rx!(BRITISH_DATE))] {
        all(r, &text).into_iter().for_each(|m| put(rule, m.into()));
    }
    let mut some = vec![];
    lists(&text, &mut some);
    some.into_iter().for_each(|x| put("comma", x));
    if text.bytes().any(|c| c.is_ascii_digit()) {
        all(rx!(MONEY), &text).into_iter().filter(|m| !m.contains('$')).for_each(|m| put("money", m.into()));
    }
    all(rx!(MIXUP), &text).into_iter().for_each(|m| put("mixup", m.into()));
    all(rx!(DIRECTION), &text).into_iter().for_each(|m| put("direction", m.into()));
    if text.contains('—') {
        all(rx!(r".{0,25}—.{0,25}"), &text).into_iter().for_each(|m| put("dash", m.trim().into()));
    }
}

/// Every slip on one card.
fn faults(d: &Deck, c: &Card) -> Vec<Found> {
    let (w, mut out) = (c.w, vec![]);
    let mut put = |rule: &'static str, what: String| out.push(found(c.id, rule, what));
    let mut odd: Vec<&str> = w.map().iter().map(|(k, _)| k.as_str()).filter(|k| !NEEDED.contains(k) && !MORE.contains(k)).collect();
    odd.sort();
    if !odd.is_empty() {
        put("missing", format!("unknown keys {}", odd.join(", ")));
    }
    let lost: Vec<&str> = NEEDED[1..].iter().filter(|k| !w.yes(k)).copied().collect();
    if !lost.is_empty() {
        put("missing", format!("no {}", lost.join(", ")));
    }
    let (sentences, said) = (prose(w), labels(w.at("art")));
    for (k, t) in &sentences {
        let p = plain(t);
        if !k.contains("alt") && !has(rx!(r#"[.!?…]["'”’)]*$"#), p.trim()) {
            put("ending", format!("{k} ends with “{}”", end(&p, 40)));
        }
        words_of(t, &mut put);
    }
    for k in ["def", "long"] {
        all(rx!(PROMISE), &plain(w.text(k, ""))).into_iter().for_each(|m| put("promise", m.into()));
    }
    said.iter().for_each(|t| words_of(t, &mut put));
    for t in sentences.iter().map(|(_, t)| *t).chain(said.iter().map(String::as_str)) {
        all(rx!(r"\b(?:wip|oops)\b"), t).into_iter().for_each(|m| put("belittles", m.into()));
    }
    // the finished picture and the finished text, because src/art.rs escapes too
    let shown = d.full(c).to_string() + &sentences.iter().map(|(_, t)| *t).collect::<Vec<_>>().join(" ");
    if shown.contains("&amp;") {
        all(rx!(r"&amp;(?:amp|lt|gt|quot|#\d+);\w*"), &shown).into_iter().for_each(|m| put("escaped", m.into()));
    }
    short_forms(w, &sentences, &said).into_iter().for_each(|a| put("short", a));
    out
}

/// (file, text) of what a visitor reads that is not on a card.
pub fn pages(d: &Deck) -> Vec<(String, String)> {
    let site = d.root.join("site");
    let mut files: Vec<String> = crate::words::names(&site, ".html").into_iter().map(|f| format!("site/{f}")).collect();
    files.extend(crate::words::names(&site, "").into_iter().filter(|f| f != "_site" && site.join(f).join("index.html").exists()).map(|f| format!("site/{f}/index.html")));
    files.sort();
    files.insert(0, "README.md".into());
    let mut out = vec![];
    for f in files {
        let Some(t) = d.read(&f) else { continue };
        let t = if f.ends_with(".html") {
            rx!(r"(?s)<(script|style|svg)\b.*?</\1>|<!--.*?-->|<[^>]+>").replace_all(&t, " \n").into_owned()
        } else {
            rx!(r"(?s)```.*?```").replace_all(&t, "").into_owned()
        };
        out.push((f, rx!(r"[ \t]+").replace_all(&t, " ").into_owned()));
    }
    if d.read("changelog.yaml").is_some() {
        for e in d.yaml("changelog.yaml").list() {
            let name = format!("changelog.yaml, {}", e.some("version").unwrap_or(e.at("site")));
            let values = |k: &str| e.at(k).map().iter().map(|(_, v)| v.to_string()).collect::<Vec<_>>();
            let one = ["title", "summary", "todo"].iter().filter_map(|k| e.get(k).map(Val::to_string));
            let every = one.chain(values("show")).chain(values("corrections")).chain(e.at("changes").list().iter().map(Val::to_string));
            out.extend(every.map(|t| (name.clone(), t)));
        }
    }
    out
}

fn page_faults(name: &str, text: &str) -> Vec<Found> {
    let mut out = vec![];
    for line in text.split('\n') {
        words_of(line, &mut |rule, what| out.push(found(name, rule, what)));
        for r in [rx!(PITCH), rx!(KEPT)] {
            out.extend(all(r, line).into_iter().filter(|m| !has(rx!(r"\b(?:not|never|n't)\b"), m)).map(|m| found(name, "pitch", m)));
        }
    }
    out
}

pub fn find(d: &Deck) -> Vec<Found> {
    let mut out: Vec<Found> = d.cards().par_iter().flat_map_iter(|c| faults(d, c)).collect();
    if d.only.is_empty() {
        out.extend(pages(d).par_iter().flat_map_iter(|(name, t)| page_faults(name, t)).collect::<Vec<_>>());
    }
    once(out)
}

pub fn check(d: &Deck) -> Said {
    let (fine, mut used, mut bad) = (d.yaml("check_text_ok.yaml"), HashSet::new(), vec![]);
    for f in find(d) {
        let ok: Vec<String> = fine.at(f.rule).at(&f.at).list().iter().map(Val::to_string).filter(|x| f.what.contains(x.as_str())).collect();
        if ok.is_empty() {
            bad.push(Found { what: format!("“{}”", f.what), ..f });
        } else {
            used.extend(ok.into_iter().map(|x| (f.rule.to_string(), f.at.clone(), x)));
        }
    }
    let mut wrong = grouped(&bad, 4);
    let n = wrong.len();
    if d.only.is_empty() {
        for (rule, some) in fine.map() {
            for (at, xs) in some.map() {
                wrong.extend(xs.list().iter().map(Val::to_string).filter(|x| !used.contains(&(rule.clone(), at.clone(), x.clone()))).map(|x| format!("check_text_ok.yaml: {rule}, {at}: “{x}” is no longer found, so take it out")));
            }
        }
    }
    Said { wrong, sum: format!("{} cards{}, {n} slips", d.cards().len(), if d.only.is_empty() { " and the pages" } else { "" }) }
}
