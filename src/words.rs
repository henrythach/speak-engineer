//! Everything that the website and the deck both read: the words, the notes, and the icons and headings of the sections.
use crate::val::{Val, parse_yaml};
use rayon::prelude::*;
use regex::Regex;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Topic {
    pub file: String,
    pub name: String,
    pub words: Vec<Val>,
}

pub fn read(root: &Path, name: &str) -> String {
    fs::read_to_string(root.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The names of the files in a folder that end like this, A to Z.
pub fn names(folder: &Path, end: &str) -> Vec<String> {
    let all = fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    let mut out: Vec<String> = all.map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| f.ends_with(end)).collect();
    out.sort();
    out
}

pub fn topics(root: &Path) -> Vec<Topic> {
    names(&root.join("words"), ".yaml")
        .into_par_iter()
        .map(|file| {
            let name = format!("words/{file}");
            let Val::Map(all) = parse_yaml(&read(root, &name), &name) else { panic!("{name}: it needs a category and words") };
            let mut t = Topic { file, name: String::new(), words: vec![] };
            for (k, v) in all {
                match (k.as_str(), v) {
                    ("category", v) => t.name = v.s().into(),
                    ("words", Val::List(l)) => t.words = l,
                    (k, _) => panic!("{name}: what is {k}?"),
                }
            }
            t
        })
        .collect()
}

pub fn version(root: &Path) -> String {
    read(root, "VERSION").trim().into()
}

pub const PLACEHOLDER: &str = "__PLACEHOLDER__";

/// Stops while one of the two notes of the owner is not written yet: nothing goes live before it is.
pub fn written(root: &Path) {
    for name in ["library", "front-page-and-deck"] {
        let text = read(root, &format!("notes/{name}.md"));
        assert!(
            !text.trim().is_empty() && !text.contains(PLACEHOLDER),
            "notes/{name}.md is empty or still says {PLACEHOLDER}. Put in the text that the owner wrote or approved. Nothing goes live before that."
        );
    }
}

/// A note of the owner in notes/. An empty line starts a new paragraph, **this** is bold, and [this](https://example.com) is a link.
/// HTML works too, so write &lt; for a literal <. The website opens the links in a new tab.
pub fn note(root: &Path, name: &str) -> String {
    let raw = read(root, &format!("notes/{name}.md"));
    let re = |r: &str| Regex::new(r).unwrap();
    let text = re(r#"\[([^\]]+)\]\((https?://[^)\s"]+)\)"#).replace_all(raw.trim(), r#"<a href="$2" rel="noopener">$1</a>"#).into_owned();
    let text = re(r"\*\*(.+?)\*\*").replace_all(&text, "<b>$1</b>").into_owned();
    re(r"\n\s*\n").split(&text).map(|p| format!("<p>{}</p>", p.split_whitespace().collect::<Vec<_>>().join(" "))).collect::<Vec<_>>().join("\n")
}

const LONG: &str = r#"<circle cx="6" cy="19" r="2.5"/><path d="M9 19h8.5a3.5 3.5 0 0 0 0-7h-11a3.5 3.5 0 0 1 0-7H15"/><circle cx="18" cy="5" r="2.5"/>"#;
/// The icon beside the label of each section of a word, drawn on a 24 x 24 grid.
pub const SECTIONS: &[(&str, &str)] = &[
    ("Say it like", r#"<path d="M4 5h16v11h-8l-5 4v-4H4z"/>"#),
    ("The long way", LONG),
    ("The long way, without the word", LONG),
    ("Details to give", r#"<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>"#),
    ("The catch", r#"<path d="M12 4 3 20h18zM12 10v5M12 17.5v.5"/>"#),
    ("When to use which", r#"<path d="M12 21v-8M12 13 5 6M12 13l7-7M5 11V6h5M14 6h5v5"/>"#),
    ("Did you know?", r#"<path d="M9 17.5h6M10 21h4M8.5 14.5a6 6 0 1 1 7 0c-.6.5-.8 1.7-.8 3H9.3c0-1.3-.2-2.5-.8-3z"/>"#),
    ("Where the word comes from", r#"<path d="M12 21v-9M12 12c0-4-3-6-7-6 0 4 3 6 7 6zM12 14c0-3 2.5-5 7-5 0 3.5-3 5-7 5z"/>"#),
];
pub fn section_icon(label: &str) -> String {
    let lines = SECTIONS.iter().find(|s| s.0 == label).unwrap_or_else(|| panic!("the section {label} has no icon")).1;
    format!(r#"<svg class="ico" viewBox="0 0 24 24" aria-hidden="true">{lines}</svg>"#)
}
pub fn story_heading(kind: &str) -> &'static str {
    match kind {
        "origin" => "Where the word comes from",
        "fact" => "Did you know?",
        k => panic!("a story is an origin or a fact, not {k}"),
    }
}

/// Words that the owner took out of the deck, and the word that took the place of each.
pub const RETIRED: &[(&str, Option<&str>)] = &[
    ("make-the-change-easy", Some("preparatory-refactoring")),
    ("replace-magic-number-with-constant", Some("magic-number")),
    ("replace-nested-conditional-with-guard-clauses", Some("guard-clause")),
    ("separate-query-from-modifier", Some("command-query-separation")),
    ("replace-primitive-with-object", Some("primitive-obsession")),
    ("introduce-parameter-object", Some("data-clumps")),
    ("hide-delegate", Some("message-chain")),
    ("parallelism", Some("concurrency-vs-parallelism")),
];

/// Writes a file, and makes the folders it needs. An older copy is written over instead of emptied first: Linux then waits for the disk.
pub fn save(path: PathBuf, data: &[u8]) {
    let open = || fs::OpenOptions::new().write(true).create(true).truncate(false).open(&path);
    let mut f = open().or_else(|_| fs::create_dir_all(path.parent().unwrap()).and_then(|_| open())).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    f.write_all(data).and_then(|_| f.set_len(data.len() as u64)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}
