//! Checks the repository itself: do the checks run, do the instructions still fit the files, and do the style sheets stay out of each other's way?
//!
//!   wired     every check runs on every pull request, and CLAUDE.md says what it does
//!   fresh     no workflow can run a program that was compiled from other code
//!   files     every file that CLAUDE.md or site/README.md names exists, and every command and workflow is named in one of them
//!   words     every word that an exception, a rule, or an example in CLAUDE.md names is still in the deck
//!   css       no class or variable means one thing on the front page and another in the library
//!   language  everything is written in Rust, and nothing that is built is committed
use super::*;
use crate::rx;

/// Classes that site.css sets for every page and library.css or changes.css refines on purpose: the picture and the card are on both pages, and
/// "What's new" only moves the menu.
const SHARED: [&str; 4] = ["hold", "it", "pic", "nav"];
/// What has to run on every pull request.
const RUNS: [&str; 6] = ["check", "check pictures", "past", "screens", "app", "live"];

fn wired(d: &Deck, put: &mut dyn FnMut(String)) {
    let folder = d.root.join(".github/workflows");
    let flows: Vec<String> = crate::words::names(&folder, ".yml").iter().map(|f| d.read(&format!(".github/workflows/{f}")).unwrap()).filter(|t| t.contains("pull_request:")).collect();
    for what in RUNS {
        let run = re(&format!(r"(?m)\bspeak {what}(?: (?:[-$]|chromium|webkit)[^\n]*)?$"));
        match flows.iter().find(|t| has(&run, t)) {
            None => put(format!("`speak {what}` does not run on pull requests")),
            Some(t) if has(rx!(r"(?m)^  pull_request:\s*\n\s+paths"), t) => put(format!("`speak {what}` runs only when some files change, so a change to another one is not tested")),
            _ => {}
        }
    }
    let guide = d.read("CLAUDE.md").unwrap();
    for c in QUICK.iter().chain(PICTURES) {
        if !guide.contains(&format!("| `{}` |", c.0)) {
            put(format!("CLAUDE.md does not say what the check {} does", c.0));
        }
    }
}

/// Cargo takes a program that was compiled after the files were checked out for up to date, also when another run compiled it, from other code.
fn fresh(d: &Deck, put: &mut dyn FnMut(String)) {
    let action = d.read(".github/actions/speak/action.yml").unwrap();
    if has(rx!(r"run: cargo build"), &action) || !has(rx!(r"touch src/main\.rs\s+cargo build --release"), &action) {
        put("the speak action compiles without `touch src/main.rs` right before it, so a kept program from other code counts as up to date".into());
    }
}

fn files(d: &Deck, put: &mut dyn FnMut(String)) {
    let (guide, site) = (d.read("CLAUDE.md").unwrap(), d.read("site/README.md").unwrap());
    for (at, text, folder) in [("CLAUDE.md", &guide, ""), ("site/README.md", &site, "site")] {
        let mut all: Vec<String> = rx!(r"`([\w./-]+\.(?:rs|py|js|css|yaml|yml|html|md|sh|txt|woff2|toml))`").captures_iter(text).map(|m| m.unwrap()[1].to_string()).collect();
        all.sort();
        for name in once(all) {
            let there = [folder, "", "site", "src", "src/check", "src/screens", "templates", "media", "readme", "data", ".github/workflows"].iter().any(|f| d.root.join(f).join(&name).exists());
            if !there && !has(rx!(r"^_|/_|NN-|^words/\w+/|^(?:index\.html|words\.json)$"), &name) {
                put(format!("{at} names {name}, which does not exist"));
            }
        }
    }
    let both = guide + &site;
    for f in crate::words::names(&d.root.join(".github/workflows"), ".yml").into_iter().filter(|f| !both.contains(f.as_str())) {
        put(format!("neither CLAUDE.md nor site/README.md says what {f} is"));
    }
    for (name, _) in crate::COMMANDS {
        let name = name.split(' ').next().unwrap();
        if !both.contains(&format!("speak {name}")) {
            put(format!("neither CLAUDE.md nor site/README.md says what `speak {name}` does"));
        }
    }
}

fn listed(d: &Deck, put: &mut dyn FnMut(String)) {
    let ids: HashSet<&str> = d.topics.iter().flat_map(|t| &t.words).map(|w| w.at("id").s()).collect();
    let topics: HashSet<String> = d.topics.iter().map(|t| text::slug(&t.name)).collect();
    let lists = [("drawing.rs", drawing::ALLOWED), ("motion.rs", motion::LISTS), ("pictures.rs, contrast", pictures::contrast::MEANT_PARTS), ("pictures.rs, hidden", pictures::hidden::ALLOWED), ("pictures.rs, fit", pictures::fit::ALLOWED), ("pictures.rs, timing", pictures::timing::ALLOWED)];
    for (at, rules) in lists {
        for (rule, some) in rules {
            some.split_whitespace().filter(|w| !ids.contains(w)).for_each(|w| put(format!("src/check/{at}: {rule} lists {w}, which is not in the deck")));
        }
    }
    recipe::SOFTWARE.split_whitespace().filter(|t| !topics.contains(*t)).for_each(|t| put(format!("src/check/recipe.rs: SOFTWARE lists {t}, which is not a topic")));
    crate::previews::AT.iter().filter(|a| !ids.contains(a.0)).for_each(|a| put(format!("src/previews.rs: AT lists {}, which is not in the deck", a.0)));
    let guide = d.read("CLAUDE.md").unwrap();
    for m in rx!(r"\(`([a-z][a-z0-9]*(?:-[a-z0-9]+)+)`").captures_iter(&guide) {
        let w = m.unwrap()[1].to_string(); // an example in brackets: (`stable-sort`)
        if !ids.contains(w.as_str()) {
            put(format!("CLAUDE.md gives {w} as an example, which is not in the deck"));
        }
    }
}

/// (selector, body) of every rule, also inside @media.
fn rules(css: &str) -> Vec<(String, String)> {
    let css = rx!(r"(?s)/\*.*?\*/").replace_all(css, "").into_owned();
    let css = rx!(r"@(?:media|supports|layer|container)[^{]*\{").replace_all(&css, "").into_owned();
    let each = rx!(r"([^{}]+)\{([^{}]*)\}").captures_iter(&css).map(|m| m.unwrap()).filter(|m| !m[1].trim().starts_with('@'));
    each.flat_map(|m| m[1].split(',').map(|s| (s.trim().to_string(), m[2].to_string())).collect::<Vec<_>>()).collect()
}
fn css(d: &Deck, put: &mut dyn FnMut(String)) {
    let sheet = |f: &str| {
        let all = rules(&d.read(&format!("site/{f}")).unwrap());
        let of = |r: &Regex, s: &str| r.captures_iter(s).map(|m| m.unwrap()[1].to_string()).collect::<Vec<_>>();
        let root: HashSet<String> = all.iter().filter(|r| [":root", "html", "body"].contains(&r.0.as_str())).flat_map(|r| of(rx!(r"(--[\w-]+)\s*:"), &r.1)).collect();
        // not inside another part: .sheet {...}, but not .wall .sheet {...}
        let first: HashSet<String> = all.iter().flat_map(|r| of(rx!(r"\A\.([\w-]+)(?![\w-])"), &r.0)).collect();
        (root, first)
    };
    let site = sheet("site.css");
    for other in ["library.css", "changes.css"] {
        let (root, first) = sheet(other);
        let both = |a: &HashSet<String>, b: &HashSet<String>| {
            let mut all: Vec<String> = a.intersection(b).cloned().collect();
            all.sort();
            all
        };
        both(&site.0, &root).iter().for_each(|v| put(format!("{v} is set for the whole page in site.css and again in {other}: the second one changes everything that uses the first")));
        both(&site.1, &first).iter().filter(|c| !SHARED.contains(&c.as_str())).for_each(|c| put(format!(".{c} is styled for every page in site.css and again in {other}: put the first one inside its section, or give it another name")));
    }
}

fn language(d: &Deck, put: &mut dyn FnMut(String)) {
    for f in git(&d.root, &["ls-files", "*.apkg", "dist", "target", "site/_*"]).lines() {
        put(format!("{f} is built: do not commit it"));
    }
    for f in git(&d.root, &["ls-files", "-co", "--exclude-standard", "*.py", "*.rb", "*.pl", "*.go", "*.ts"]).lines().filter(|f| d.root.join(f).exists()) {
        put(format!("{f}: everything here is written in Rust. Make it a command of `speak`"));
    }
}

pub fn check(d: &Deck) -> Said {
    let mut wrong = vec![];
    for (name, rule) in [("wired", wired as fn(&Deck, &mut dyn FnMut(String))), ("fresh", fresh), ("files", files), ("words", listed), ("css", css), ("language", language)] {
        rule(d, &mut |what| wrong.push(format!("{name}: {what}")));
    }
    let wrong = once(wrong);
    Said { sum: if wrong.is_empty() { "the checks run, and the instructions fit the files".into() } else { format!("{} things do not fit", wrong.len()) }, wrong }
}
