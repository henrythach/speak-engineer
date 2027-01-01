//! Finds pictures that draw a thing as a box when the deck has a drawing for it.
//!
//! 1. said      What a person says is in a speech bubble (`speech`), not in a box, a chip, or a loose quote, also when nobody is drawn.
//! 2. machine   A machine is drawn as a machine (`server`), not as a box with "prod" or "replica" in it.
//! 3. votes     When boxes send different things to one place, such as votes for A and B, the traveling dots say which (`carry`).
//! 4. scribble  A signature is handwriting (`signature`), not a wave.
//!
//! It reads the recipes in words/. Where a plain box or quote is right, the word is in a list below, with the reason.
//! Whether a chart, a still picture, or a step-by-step story would teach more is not something a script can see: read the rules in CLAUDE.md.
use super::*;
use crate::rx;
use std::collections::BTreeSet;

// quoted words that nobody in the picture says out loud: text on a screen or in data; values in code; written on a page or a board, a result, or a question that a step asks;
// thoughts, what several people share, and what is not said; words that belong to a bubble next to them, or that stay unsaid
const NOT_SAID: &str = "
    captions alt-text idor structured-logging oltp-vs-olap linter pull-quote re-identification worked-example few-shot-prompting zero-shot-prompting temperature model-drift
    random-seed stemming cattle-not-pets hash-map hash-collision truthy-and-falsy robustness-principle
    preempting-objections dot-voting brainwriting round-robin go-and-see spike route-guard pair-programming crux
    bystander-effect intent-vs-impact interview-debrief feedback-sandwich catastrophizing rumination
    loaded-question gish-gallop xy-problem
";
const NOT_A_MACHINE: &str = "sequence-diagram diagrams-as-code"; // the Diagrams topic: real diagrams use boxes
const NOT_VOTES: &str = "graph"; // the letters are the names of the boxes, not what they send
const HANDWRITTEN: &str = "responsibility-vs-accountability"; // a real name in handwriting: Mo
const ALLOWED: &[(&str, &str)] = &[("said", NOT_SAID), ("machine", NOT_A_MACHINE), ("votes", NOT_VOTES), ("scribble", HANDWRITTEN)];

pub const BOXES: &[&str] = &["box", "chip", "button", "field", "pill", "circle"];
const QUOTED: &str = r#"\A\s*["“][^"“”]*[A-Za-z]{2}|[.,!?…]["”]\s*$"#;
// "sorry, I'm on it" or "it crashed!", without quotation marks
const SPOKEN: &str = r"\b(I|I'm|I'll|I've|we|We|let's|Let's|you|You|sorry|Sorry|please|Please)\b.*\s|[a-z][!?]$|[a-z]\?\s";
const MACHINE: &str = r"(?i)\A((old|new|the|same|your|our) )*(server|node|host|machine|prod|production|staging|replica|leader|follower|primary|secondary)( ?[A-Z0-9]\b| \(\w+\))?(\n.*)?$";

/// Every part of a picture, also the ones in groups.
pub fn flat(els: &Val) -> Vec<&Val> {
    els.list().iter().flat_map(|e| std::iter::once(e).chain(flat(e.at("els")))).collect()
}
/// The halves of a split picture, or the picture itself.
pub fn scenes(r: &Val) -> Vec<&Val> {
    if r.yes("panels") && r.is("kind", "split") { r.at("panels").list().iter().flat_map(scenes).collect() } else { vec![r] }
}
/// What a node looks like. `shape: false` is a label without a box.
pub fn shape<'a>(e: &'a Val, other: &'a str) -> &'a str {
    e.get("shape").map_or(other, |s| if let Val::Str(s) = s { s } else { "" })
}
pub fn label(e: &Val) -> String {
    e.get("label").map_or(String::new(), Val::to_string)
}

fn faults(id: &str, recipe: &Val) -> Vec<Found> {
    let mut out = vec![];
    for r in scenes(recipe) {
        let nodes = r.at("nodes").list();
        let mut parts: Vec<(&str, String, &Val)> = flat(r.at("els")).into_iter().map(|e| (e.at("p").s(), label(e), e)).collect();
        parts.extend(nodes.iter().map(|n| (shape(n, "box"), label(n), n)));
        parts.extend(r.at("notes").list().iter().map(|n| ("text", n.at("text").to_string(), n)));
        let people = parts.iter().any(|p| p.0 == "person");
        for (kind, label, _) in &parts {
            let (short, boxed) = (label.replace('\n', " "), BOXES.contains(kind));
            let quoted = has(rx!(QUOTED), label);
            if *kind == "speech" && quoted {
                out.push(found(id, "said", format!("“{short}” is in a bubble, so it needs no quotation marks")));
            } else if (boxed || *kind == "text" || *kind == "person") && quoted {
                out.push(found(id, "said", format!("“{short}” is a quote: use a speech bubble")));
            } else if people && boxed && has(rx!(SPOKEN), label) {
                out.push(found(id, "said", format!("“{short}” sounds like something a person says: use a speech bubble")));
            }
            if boxed && has(rx!(MACHINE), label) {
                out.push(found(id, "machine", format!("“{short}” is a box: draw a server")));
            }
        }
        if parts.iter().any(|p| has(rx!(r"(?i)\bsigned\b|\bsignature\b"), &p.1)) {
            for (kind, _, e) in &parts {
                let curves = e.some("d").map_or(0, |d| d.s().chars().filter(|c| "QCSqcs".contains(*c)).count());
                if *kind == "path" && !e.yes("fill") && !e.yes("head") && curves > 2 {
                    out.push(found(id, "scribble", "the signature is a wave drawn by hand: use `p: signature`, which looks like handwriting"));
                }
            }
        }
        let name: Vec<(&Val, String)> = nodes.iter().map(|n| (n.at("id"), label(n))).collect();
        for (to, _) in &name {
            let into: Vec<&Val> = r.at("edges").list().iter().filter(|e| e.at("to").same(to) && e.yes("dots") && !e.yes("carry")).collect();
            let sent: BTreeSet<&str> = into.iter().filter_map(|e| name.iter().find(|n| e.at("from").same(n.0)).map(|n| n.1.as_str())).collect();
            if into.len() > 1 && sent.len() > 1 && sent.iter().all(|s| (1..=2).contains(&s.chars().count())) {
                out.push(found(id, "votes", format!("{} all send the same dot: give each arrow a `carry`", sent.into_iter().collect::<Vec<_>>().join(", "))));
            }
        }
    }
    out
}

pub fn find(d: &Deck) -> Vec<Found> {
    once(d.cards().iter().flat_map(|c| faults(c.id, c.w.at("art"))).collect())
}
pub fn lists() -> Vec<(&'static str, &'static str)> {
    ALLOWED.to_vec()
}

pub fn check(d: &Deck) -> Said {
    let fine = |f: &Found| ALLOWED.iter().any(|(rule, some)| *rule == f.rule && some.split_whitespace().any(|w| w == f.at));
    let wrong = grouped(&find(d).into_iter().filter(|f| !fine(f)).collect::<Vec<_>>(), 9);
    Said { sum: format!("{} pictures, {} draw a thing as a box or a quote", d.cards().len(), wrong.len()), wrong }
}
