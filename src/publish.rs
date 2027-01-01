//! What the deploy needs beside the website itself: the link previews that are still good, and the files of recent versions.
use crate::art;
use crate::site::{self, Options};
use crate::words::{self, save};
use rayon::prelude::*;
use sha2::Digest;
use std::collections::HashSet;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;

fn files(folder: &Path) -> HashSet<String> {
    fs::read_dir(folder).map(|all| all.map(|f| f.unwrap().file_name().into_string().unwrap()).collect()).unwrap_or_default()
}

/// Copies every link preview that is in `cache` already to `out`, and takes old ones away there. Returns a line for each word that still has to be
/// drawn: its id, and the name that its picture gets in `cache`. That name changes when anything the picture is made from does.
pub fn previews(root: &Path, cache: &Path, out: &Path) -> String {
    let mut same = sha2::Sha256::new();
    for f in ["site/make_previews.py", "site/logo.py", "site/check-requirements.txt", "media/_inter.woff2", "media/_bricolage.woff2"] {
        same.update(fs::read(root.join(f)).unwrap_or_else(|e| panic!("{f}: {e}")));
    }
    let topics = words::topics(root);
    let all: Vec<_> = topics.iter().flat_map(|t| &t.words).collect();
    let names: Vec<(&str, String)> = all
        .par_iter()
        .map(|w| {
            let (id, term, mut h) = (w.at("id").s(), w.at("term").s(), same.clone());
            h.update(term);
            h.update(art::render(id, w.at("art"), w.text("alt", term), None));
            (id, h.finalize().iter().take(10).map(|b| format!("{b:02x}")).collect::<String>() + ".png")
        })
        .collect();
    fs::create_dir_all(cache).unwrap();
    fs::create_dir_all(out).unwrap();
    let kept = files(cache);
    names.par_iter().filter(|n| kept.contains(&n.1)).for_each(|(id, name)| {
        fs::copy(cache.join(name), out.join(format!("{id}.png"))).unwrap();
    });
    let used: HashSet<&String> = names.iter().map(|n| &n.1).collect();
    kept.iter().filter(|f| !used.contains(f)).for_each(|f| fs::remove_file(cache.join(f)).unwrap());
    names.iter().filter(|n| !kept.contains(&n.1)).map(|(id, name)| format!("{id} {name}\n")).collect()
}

/// The files with a fingerprint in their name, such as library.3f9a1c2b4d.js.
fn stamped(folder: &Path, at: &str, out: &mut Vec<String>) {
    for f in files(&folder.join(at)) {
        let name = if at.is_empty() { f.clone() } else { format!("{at}/{f}") };
        if folder.join(&name).is_dir() {
            stamped(folder, &name, out);
        } else if f.split('.').rev().nth(1).is_some_and(|p| p.len() == 10 && p.bytes().all(|b| b.is_ascii_hexdigit())) {
            out.push(name);
        }
    }
}
fn bring(from: &Path, to: &Path) -> usize {
    let mut all = vec![];
    stamped(from, "", &mut all);
    all.iter().filter(|f| !to.join(f).exists()).map(|f| save(to.join(f), &fs::read(from.join(f)).unwrap())).count()
}

/// Adds the files of the last few versions of the site to `out`, next to the current ones.
///
/// File names change with their content, and a phone or the CDN can hold on to an older page for about ten minutes.
/// That older page still asks for the older names, so they have to exist or it shows up without styles.
/// `kept` holds them, one folder per commit. A version that is not there is built again from git.
pub fn keep(root: &Path, out: &Path, kept: &Path) -> String {
    let git = |args: &[&str]| {
        let done = Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
        assert!(done.status.success(), "git {}: {}", args.join(" "), String::from_utf8_lossy(&done.stderr));
        String::from_utf8(done.stdout).unwrap().trim().to_string()
    };
    let now = git(&["rev-parse", "HEAD"]);
    let recent = git(&["log", "-n", "6", "--first-parent", "--format=%H", "--", "site", "words", "src", "templates/style.css", "media", "changelog.yaml", "notes", "history"]);
    let recent: Vec<&str> = recent.lines().filter(|c| *c != now).collect();
    fs::create_dir_all(kept).unwrap();
    for old in files(kept).iter().filter(|f| !recent.contains(&f.as_str()) && **f != now) {
        fs::remove_dir_all(kept.join(old)).unwrap();
    }
    let mut mine = vec![];
    stamped(out, "", &mut mine);
    let mine = mine.iter().map(|f| save(kept.join(&now).join(f), &fs::read(out.join(f)).unwrap())).count();
    let (mut more, mut said) = (0, String::new());
    let loud = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {})); // an old version that does not build is skipped
    for commit in recent {
        let folder = kept.join(commit);
        if !folder.is_dir() {
            let old: PathBuf = std::env::temp_dir().join(format!("speak-{}-{commit}", std::process::id()));
            git(&["worktree", "add", "--quiet", "--detach", old.to_str().unwrap(), commit]);
            for part in ["history", "site/fonts"] {
                if !old.join(part).is_dir() {
                    // Python made the site then. It did not need these.
                    files(&root.join(part)).iter().for_each(|f| save(old.join(part).join(f), &fs::read(root.join(part).join(f)).unwrap()));
                }
            }
            let made = old.join("_out");
            let o = Options { version: words::version(&old), apkg: String::new(), out: made.clone() };
            match catch_unwind(AssertUnwindSafe(|| site::build(&old, &o))) {
                Ok(_) => drop(bring(&made, &folder)),
                Err(_) => {
                    fs::create_dir_all(&folder).unwrap(); // and not tried again
                    said += &format!("Skipped {commit}: its site does not build.\n");
                }
            }
            git(&["worktree", "remove", "--force", old.to_str().unwrap()]);
        }
        more += bring(&folder, out); // newest first, so the newest copy of a file wins
    }
    std::panic::set_hook(loud);
    format!("{said}{}: {mine} files with a name of their own, and {more} of recent versions", out.display())
}
