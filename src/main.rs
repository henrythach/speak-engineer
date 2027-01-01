//! Builds the website and the Anki deck.
//!
//!     cargo run --release -- site                                  # -> site/_site/
//!     cargo run --release -- site --version 2.1 --apkg speak-engineer-v2.1.apkg --out <folder>
//!     cargo run --release -- deck 1.0                              # -> dist/speak-engineer-v1.0.apkg
//!
//! `speak answer` draws single pictures for the checks, see answer.rs.
mod answer;
mod art;
mod browser;
mod check;
mod compare;
mod deck;
mod history;
mod icons;
mod logo;
mod past;
mod previews;
mod publish;
mod release;
mod screens;
mod sheet;
mod site;
mod text;
mod val;
mod words;
mod world;
use std::path::PathBuf;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn usage(why: &str) -> ! {
    eprintln!(
        "{why}\n\n  speak site [--version 2.1] [--apkg <file name in download/>] [--out <folder>]\n  speak deck <version> [--out <file>]\n  speak previews --cache <folder> [--out <folder>]\n  speak keep <folder>\n  speak note\n  speak place <longitude> <latitude> [--view west,south,east,north] [--box x,y,w]"
    );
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
    if what == "check" {
        let (mut which, mut only, mut rest, mut raw) = (vec![], std::collections::HashSet::new(), false, false);
        for a in args {
            match a.as_str() {
                "--only" => rest = true,
                "--raw" => raw = true,
                a if a.starts_with('-') => usage(&format!("What is {a}?")),
                a if rest => drop(only.insert(a.into())),
                a => which.push(a.into()),
            }
        }
        std::process::exit(!check::run(&root, &which, only, raw) as i32);
    }
    if what == "screens" {
        let mut a = screens::Asked { against: String::new(), browsers: vec![], only: vec![], shard: None, merge: None, out: root.join("site/_check"), site: None };
        let mut list = "";
        while let Some(x) = args.next() {
            let mut value = || args.next().unwrap_or_else(|| usage(&format!("{x} needs a value.")));
            match x.as_str() {
                "--against" => a.against = value(),
                "--merge" => a.merge = Some(value().into()),
                "--out" => a.out = value().into(),
                "--site" => a.site = Some(value().into()),
                "--shard" => {
                    let v = value();
                    let (k, n) = v.split_once('/').and_then(|(k, n)| Some((k.parse().ok()?, n.parse().ok()?))).unwrap_or_else(|| usage("--shard is a part, such as 2/7."));
                    a.shard = Some((k, n));
                }
                "--only" => list = "only",
                "--browsers" => list = "browsers",
                _ if list == "only" && !x.starts_with("--") => a.only.push(x),
                "chromium" | "webkit" | "firefox" if list == "browsers" => a.browsers.push(x),
                _ => usage(&format!("What is {x}?")),
            }
        }
        if a.browsers.is_empty() {
            a.browsers = ["firefox", "webkit", "chromium"].map(String::from).into();
        }
        std::process::exit(!screens::run(&root, &a) as i32);
    }
    if what == "past" {
        let (mut a, mut rest) = (past::Asked { only: vec![], quick: false, show: false }, false);
        let args: Vec<String> = args.collect();
        if let [save, id, words @ ..] = &args[..]
            && save == "--save"
        {
            return println!("{}", past::save_example(&root, id, words));
        }
        for x in args {
            match x.as_str() {
                "--only" => rest = true,
                "--quick" => a.quick = true,
                "--show" => a.show = true,
                x if x.starts_with('-') || !rest => usage(&format!("What is {x}?")),
                x => a.only.push(x.into()),
            }
        }
        std::process::exit(!past::run(&root, &a) as i32);
    }
    if what == "preview" {
        let some: Vec<String> = args.collect();
        let [file, rest @ ..] = &some[..] else { usage("Which file? words/06-accessibility.yaml, for example.") };
        let mode = rest.first().map_or("light", String::as_str);
        if !sheet::MODES.contains(&mode) {
            usage(&format!("There is no mode {mode}. Use one of {}.", sheet::MODES.join(", ")));
        }
        let ms = rest.get(1).map_or(1500.0, |t| t.parse().unwrap_or_else(|_| usage(&format!("{t} is not a number of milliseconds."))));
        return println!("{}", sheet::draw(&root, file, mode, ms).display());
    }
    if what == "app" {
        let some: Vec<String> = args.collect();
        let all = ["webkit".to_string(), "chromium".to_string()];
        if let Some(x) = some.iter().find(|x| !all.contains(x)) {
            usage(&format!("What is {x}?"));
        }
        std::process::exit(!screens::app::run(&root, if some.is_empty() { &all } else { &some }) as i32);
    }
    let (mut version, mut apkg, mut out, mut cache, mut view, mut frame, mut at) = (None, None, None, None, None, None, vec![]);
    let mut some = vec![];
    while let Some(a) = args.next() {
        let to = match (what.as_str(), a.as_str()) {
            ("site", "--version") => &mut version,
            ("site", "--apkg") => &mut apkg,
            ("site" | "deck" | "previews" | "keep", "--out") => &mut out,
            ("previews", "--cache") => &mut cache,
            ("place", "--view") => &mut view,
            ("place", "--box") => &mut frame,
            ("place", v) if at.len() < 2 && v.parse::<f64>().is_ok() => {
                at.push(v.parse::<f64>().unwrap());
                continue;
            }
            ("previews", v) if !v.starts_with('-') => {
                some.push(a);
                continue;
            }
            ("keep", v) if cache.is_none() && !v.starts_with('-') => {
                cache = Some(a);
                continue;
            }
            ("deck", v) if version.is_none() && !v.starts_with('-') => {
                version = Some(a);
                continue;
            }
            _ => usage(&format!("What is {a}?")),
        };
        *to = Some(args.next().unwrap_or_else(|| usage(&format!("{a} needs a value."))));
    }
    let said = match what.as_str() {
        "answer" => return answer::all(),
        "names" => return check::names::show(&root),
        "changelog" => return history::show(&root),
        "freeze" => history::freeze(&root),
        "reviews" => return check::review::list(&root),
        "site" => site::build(
            &root,
            &site::Options { version: version.unwrap_or_else(|| words::version(&root)), apkg: apkg.unwrap_or_default(), out: out.map_or_else(|| root.join("site/_site"), PathBuf::from) },
        ),
        "deck" => {
            let version = version.unwrap_or_else(|| usage("Which version?"));
            let out = out.map_or_else(|| root.join(format!("dist/speak-engineer-v{version}.apkg")), PathBuf::from);
            deck::build(&root, &out)
        }
        "previews" => previews::run(&root, &some, &out.map_or_else(|| root.join("site/_previews"), PathBuf::from), cache.as_deref().map(AsRef::as_ref)),
        "compare" => compare::build(&root),
        "icons" => logo::icons(&root),
        "notes" => release::run(&root),
        "keep" => publish::keep(&root, &out.map_or_else(|| root.join("site/_site"), PathBuf::from), cache.unwrap_or_else(|| usage("Which folder keeps them?")).as_ref()),
        "place" => {
            let numbers = |s: Option<String>, n: usize| {
                let all: Option<Vec<f64>> = s.map(|s| s.split(',').map(|v| v.parse().unwrap_or_else(|_| usage(&format!("{v} is not a number.")))).collect());
                all.inspect(|v| {
                    if v.len() != n {
                        usage(&format!("That needs {n} numbers, with a comma between them."))
                    }
                })
            };
            let (view, frame) = (numbers(view, 4).map_or(world::WORLD, |v| [v[0], v[1], v[2], v[3]]), numbers(frame, 3).unwrap_or(vec![0.0, 0.0, 340.0]));
            let &[lon, lat] = &at[..] else { usage("Which place? Give its longitude and latitude.") };
            let (x, y) = world::place((lon, lat), &view, frame[0], frame[1], frame[2]);
            return println!("{x:.1} {y:.1}");
        }
        "note" => {
            words::written(&root);
            "Both notes are written.".into()
        }
        _ => usage(&format!("What is {what}?")),
    };
    println!("{said} ({} ms)", start.elapsed().as_millis());
}
