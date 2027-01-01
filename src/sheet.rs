//! Every illustration of one topic on one picture, to look at after a change.
//!
//!     speak preview words/06-accessibility.yaml light 1500            # the answer side, 1.5 s into the animation
//!     speak preview words/06-accessibility.yaml dark-question 3000    # dark mode, with the word itself blanked out
use crate::browser::Browser;
use crate::val::{Val, parse_yaml};
use crate::words::{read, save};
use crate::{art, obj};
use std::path::{Path, PathBuf};

pub const MODES: [&str; 4] = ["light", "dark", "question", "dark-question"];

pub fn draw(root: &Path, file: &str, mode: &str, ms: f64) -> PathBuf {
    let (dark, question) = (mode.contains("dark"), mode.contains("question"));
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let topic = parse_yaml(&text, file);
    let cell = |w: &Val| {
        let (id, term) = (w.at("id").s(), w.at("term").s());
        let back = if w.yes("back_art") && !question { art::render(&format!("{id}:back"), w.at("back_art"), "", None) } else { String::new() };
        format!(r#"<div class="c"><p>{term}</p>{}{back}</div>"#, art::render(id, w.at("art"), "", Some(term)))
    };
    let cells: String = topic.at("words").list().iter().map(cell).collect();
    let css = read(root, "templates/style.css").replace("url(\"_", &format!("url(\"file://{}/media/_", root.canonicalize().unwrap().display()));
    let html = format!(
        r#"<!doctype html><meta charset="utf-8"><style>{css}
body.card{{margin:0;padding:0;background:var(--surf)}}.g{{display:grid;grid-template-columns:repeat(5,340px);gap:14px;padding:14px}}
.c p{{margin:0 0 4px;font:600 13px Inter}}.c svg{{width:340px;display:block;margin-bottom:6px}}</style>
<body class="card{}"><div class="g{}">{cells}</div>"#,
        if dark { " nightMode" } else { "" },
        if question { " ask-art" } else { "" }
    );
    let name = Path::new(file).file_stem().unwrap().to_string_lossy().into_owned();
    let (tmp, out) = (std::env::temp_dir(), format!("prev_{name}_{mode}_{ms}.png"));
    let page_file = tmp.join(format!("prev_{name}.html"));
    save(page_file.clone(), html.as_bytes());
    let browser = Browser::launch("chromium", &[]);
    let page = browser.page(obj! {"viewport": obj! {"width": 5 * 354 + 14, "height": 800}});
    page.goto(&format!("file://{}", page_file.display()));
    page.with("ms => document.fonts.ready.then(() => document.getAnimations().forEach(a => { a.pause(); a.currentTime = ms; }))", ms);
    save(tmp.join(&out), &page.shot(true, ""));
    browser.close();
    tmp.join(out)
}
