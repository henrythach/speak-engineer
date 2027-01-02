//! Everything that Speak Engineer is made with: the website, the Anki deck, the pictures, and every check.
//!
//!     cargo build --release     # once, and after a change in src/
//!     target/release/speak      # lists the commands
//!
//! The file of each command says how it works.
mod art;
#[cfg(feature = "fonts")]
mod banner;
mod browser;
mod check;
mod compare;
mod deck;
#[cfg(feature = "fonts")]
mod fonts;
mod history;
mod icons;
mod live;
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

/// Every command, and what it does.
pub const COMMANDS: &[(&str, &str)] = &[
    ("site [--version 2.1] [--apkg <name in download/>] [--out <folder>]", "builds the website in site/_site/"),
    ("deck <version> [--out <file>]", "builds the Anki deck in dist/"),
    ("check [<check> ...] [pictures] [--only <word> ...] [--raw]", "checks the cards, the pictures, and this repository"),
    ("screens [--against <ref>] [--browsers <browser> ...] [--only <screen> ...] [--shard 2/7] [--merge <folder>] [--site <folder>] [--out <folder>]", "checks the layout of the website in real browsers"),
    ("app [webkit] [chromium] [firefox] [--against <ref>] [--site <folder>]", "checks what the site keeps on your device: it works without a connection, and no faulty version can get stuck"),
    ("past [--quick] [--show] [--shard 2/3] [--only <mistake> ...]", "puts every past mistake back, and sees that its check still catches it"),
    ("past --save <mistake> <word> ...", "keeps some cards as the example of a mistake, before they are repaired"),
    ("preview <file> [light|dark|question|dark-question] [ms]", "draws every picture of one topic on a sheet"),
    ("reviews", "says which cards still need a review, and what to look at"),
    ("compare", "makes the before-and-after page for the owner"),
    ("notes", "writes the release notes and their picture"),
    ("changelog", "lists what changed in every version"),
    ("freeze", "keeps what changed in the version that was just released"),
    ("names", "shows the name bank"),
    ("note", "fails while a note of the owner is not written yet"),
    ("place <longitude> <latitude> [--view west,south,east,north] [--box x,y,w]", "turns a place on earth into a spot on the map"),
    ("previews [<word> ...] [--cache <folder>] [--count] [--out <folder>]", "draws the link previews"),
    ("serve [port]", "shows the website at http://localhost:8000, and follows every file that you save"),
    ("live [webkit] [chromium]", "checks that `speak serve` does so"),
    ("icons", "draws the icons from the logo"),
    ("fonts", "cuts the fonts of the website down to the characters that it uses"),
    ("banner", "draws the banner of the README"),
    ("keep <folder> [--out <folder>]", "puts the files of recent versions beside the website"),
];

/// "2/7" is the second of seven parts.
fn part(said: Option<String>) -> (usize, usize) {
    said.and_then(|v| v.split_once('/').and_then(|(k, n)| Some((k.parse().ok()?, n.parse().ok()?)))).unwrap_or_else(|| usage("--shard is a part, such as 2/7."))
}
fn usage(why: &str) -> ! {
    eprintln!("{why}\n");
    for (how, what) in COMMANDS {
        eprintln!("  speak {how}\n      {what}");
    }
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
                "--shard" => a.shard = Some(part(Some(value()))),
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
        let (mut a, mut rest) = (past::Asked { only: vec![], quick: false, show: false, shard: None }, false);
        let args: Vec<String> = args.collect();
        if let [save, id, words @ ..] = &args[..]
            && save == "--save"
        {
            return println!("{}", past::save_example(&root, id, words));
        }
        let mut args = args.into_iter();
        while let Some(x) = args.next() {
            match x.as_str() {
                "--shard" => a.shard = Some(part(args.next())),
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
    if what == "serve" {
        let port = args.next().map_or(8000, |p| p.parse().unwrap_or_else(|_| usage(&format!("{p} is not a number."))));
        return live::serve(&root, port);
    }
    if what == "app" || what == "live" {
        let mut some: Vec<String> = args.collect();
        let mut value = |name: &str| {
            let i = some.iter().position(|a| a == name && what == "app")?;
            let both: Vec<String> = some.drain(i..(i + 2).min(some.len())).collect();
            Some(both.get(1).cloned().unwrap_or_else(|| usage(&format!("{name} needs a value."))))
        };
        let (against, site) = (value("--against").unwrap_or_default(), value("--site").map(PathBuf::from));
        let all = ["webkit".to_string(), "chromium".to_string()];
        if let Some(x) = some.iter().find(|x| !all.contains(x) && !(what == "app" && *x == "firefox")) {
            usage(&format!("What is {x}?"));
        }
        let some = if some.is_empty() { &all[..] } else { &some };
        if std::env::var("TRY_OFF").is_ok() {
            screens::app::try_off(&root, &some[0]);
            return;
        }
        let good = if what == "app" { screens::app::run(&root, some, &against, site.as_deref()) } else { live::check(&root, some) };
        std::process::exit(!good as i32);
    }
    let (mut version, mut apkg, mut out, mut cache, mut view, mut frame, mut at) = (None, None, None, None, None, None, vec![]);
    let (mut some, mut count) = (vec![], false);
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
            ("previews", "--count") => {
                count = true;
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
        "previews" if count => return println!("{}", previews::run(&root, &some, &out.map_or_else(|| root.join("site/_previews"), PathBuf::from), cache.as_deref().map(AsRef::as_ref), count)), // a workflow reads this number
        "previews" => previews::run(&root, &some, &out.map_or_else(|| root.join("site/_previews"), PathBuf::from), cache.as_deref().map(AsRef::as_ref), count),
        "compare" => compare::build(&root),
        #[cfg(feature = "fonts")]
        "fonts" => fonts::cut(&root),
        #[cfg(feature = "fonts")]
        "banner" => banner::run(&root),
        #[cfg(not(feature = "fonts"))]
        "fonts" | "banner" => usage("This one needs more to compile: cargo run --release --features fonts -- fonts"),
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
