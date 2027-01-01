//! Builds the website and the Anki deck.
//!
//!     cargo run --release -- site                                  # -> site/_site/
//!     cargo run --release -- site --version 2.1 --apkg speak-engineer-v2.1.apkg --out <folder>
//!     cargo run --release -- deck 1.0                              # -> dist/speak-engineer-v1.0.apkg
//!
//! The Python build (site/make_site.py and build.py) is still the one that goes live. compare_builds.py proves that both make the same.
mod art;
mod deck;
mod history;
mod icons;
mod site;
mod text;
mod val;
mod words;
mod world;
use std::path::PathBuf;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn usage(why: &str) -> ! {
    eprintln!("{why}\n\n  speak site [--version 2.1] [--apkg <file name in download/>] [--out <folder>]\n  speak deck <version> [--out <file>]");
    std::process::exit(2);
}

fn main() {
    let start = std::time::Instant::now();
    let root = PathBuf::from(std::env::var_os("SPEAK_ENGINEER").unwrap_or_else(|| ".".into()));
    if !root.join("words").is_dir() {
        usage("There is no words/ here. Run this in the folder of the repository.");
    }
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_else(|| usage("Build what?"));
    let (mut version, mut apkg, mut out) = (None, None, None);
    while let Some(a) = args.next() {
        let to = match (what.as_str(), a.as_str()) {
            ("site", "--version") => &mut version,
            ("site", "--apkg") => &mut apkg,
            ("site" | "deck", "--out") => &mut out,
            ("deck", v) if version.is_none() && !v.starts_with('-') => {
                version = Some(a);
                continue;
            }
            _ => usage(&format!("What is {a}?")),
        };
        *to = Some(args.next().unwrap_or_else(|| usage(&format!("{a} needs a value."))));
    }
    let said = match what.as_str() {
        "site" => site::build(
            &root,
            &site::Options { version: version.unwrap_or_else(|| words::version(&root)), apkg: apkg.unwrap_or_default(), out: out.map_or_else(|| root.join("site/_site"), PathBuf::from) },
        ),
        "deck" => {
            let version = version.unwrap_or_else(|| usage("Which version?"));
            let out = out.map_or_else(|| root.join(format!("dist/speak-engineer-v{version}.apkg")), PathBuf::from);
            deck::build(&root, &out)
        }
        _ => usage(&format!("What is {what}?")),
    };
    println!("{said} ({} ms)", start.elapsed().as_millis());
}
