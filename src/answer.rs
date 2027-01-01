//! Answers the checks that are still written in Python (lib/art.py asks). One question per line, as JSON, and one answer per line:
//!
//!     {"draw": {recipe}, "key": "debounce", "label": "...", "term": "debounce"}   -> {"svg": "...", "read": [[part, key], ...]}
//!     {"hide": "a text", "term": "debounce"}                                      -> {"text": "a ____"}
//!     {"sides": "X vs Y"}                                                         -> {"sides": ["X", "Y"]}
//!     {"limits": true}                                                            -> the colors and limits of the pictures
//!
//! A recipe that can't be drawn gives {"error": "why"}.
use crate::val::{Num, Val, parse_json, watch};
use crate::{art, map};
use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local! { static WHY: RefCell<String> = const { RefCell::new(String::new()) }; }

fn answer(q: &Val) -> Val {
    if let Some(recipe) = q.get("draw") {
        let (svg, read) = watch(|| art::render(q.at("key").s(), recipe, q.text("label", ""), q.some("term").map(Val::s)));
        let read = read.into_iter().map(|(part, key)| Val::List(vec![Num::from(part).into(), key.into()])).collect();
        map!["svg" => svg, "read" => Val::List(read)]
    } else if let Some(text) = q.get("hide") {
        map!["text" => art::hide_pattern(q.at("term").s(), &[]).map_or_else(|| text.s().to_string(), |p| art::blank_with(text.s(), &p))]
    } else if let Some(term) = q.get("sides") {
        map!["sides" => Val::List(art::sides(term.s()).into_iter().map(Val::from).collect())]
    } else if q.yes("limits") {
        art::limits()
    } else {
        panic!("what is {}?", q.json())
    }
}

pub fn all() {
    std::panic::set_hook(Box::new(|e| WHY.set(e.to_string())));
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let said = catch_unwind(AssertUnwindSafe(|| answer(&parse_json(&line)))).unwrap_or_else(|_| map!["error" => WHY.take()]);
        writeln!(out, "{}", said.json()).unwrap();
        out.flush().unwrap();
    }
}
