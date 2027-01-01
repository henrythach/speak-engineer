//! The website on your own computer, which follows every file that you save.
//!
//!     speak serve          # http://localhost:8000
//!     speak serve 9000     # at another port
//!     speak live           # checks all this in WebKit and Chrome, in a copy of the project
//!     speak live chromium  # when WebKit is not installed
//!
//! It looks ten times a second whether a file changed that the website is made from, builds the site again, and tells the open pages (js/live.js) to load
//! again, at the same place. When a file has a mistake in it, the page stays and shows what is wrong. After a change in src/ it compiles the program,
//! and starts the new one in its own place.
//!
//! Every build goes into the folder that is not being shown (target/live/1 or 2), so a page never finds half a website. Another copy of this program
//! makes it: a build that stops doesn't take the server with it, and doesn't leave its memory behind (`site::build` never cleans up).
use crate::browser::{Browser, Page, attempt};
use crate::obj;
use crate::screens::serve::{How, at};
use crate::words::{names, read, save};
use std::collections::BTreeMap;
use std::io::Write;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// What the website is made from, and what the program is made from.
const SITE: [&str; 8] = ["words", "site", "templates", "media", "notes", "history", "changelog.yaml", "VERSION"];
const PROGRAM: [&str; 3] = ["src", "Cargo.toml", "Cargo.lock"];

#[derive(Clone, Default, PartialEq)]
struct Now {
    /// The name of the build on show (`<meta name="build">`).
    build: String,
    /// What the page has to say, and whether that is a mistake.
    said: String,
    bad: bool,
}
/// What the open pages are told.
#[derive(Default)]
pub struct Live {
    now: Mutex<Now>,
    changed: Condvar,
}
impl Live {
    fn tell(&self, how: impl FnOnce(&mut Now)) {
        how(&mut self.now.lock().unwrap());
        self.changed.notify_all();
    }
    /// Keeps talking to one page until it is gone.
    pub fn talk(&self, to: &mut TcpStream) -> std::io::Result<()> {
        write!(to, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nretry: 200\n\n")?;
        let mut told = None;
        loop {
            let now = {
                let now = self.now.lock().unwrap();
                let (now, _) = self.changed.wait_timeout_while(now, Duration::from_secs(5), |n| told.as_ref() == Some(n)).unwrap();
                now.clone()
            };
            if told.as_ref() == Some(&now) {
                write!(to, ": still here\n\n")?; // fails when the page is gone
                continue;
            }
            write!(to, "data: {}\n\n", obj! {"build": &now.build, "said": &now.said, "bad": now.bad}.json())?;
            told = Some(now);
        }
    }
    /// A page, with the script that listens.
    pub fn page(body: Vec<u8>) -> Vec<u8> {
        [&body[..], b"<script>", include_bytes!("js/live.js"), b"</script>"].concat()
    }
}

type Files = BTreeMap<PathBuf, (SystemTime, u64)>;
fn look(at: &Path, all: &mut Files) {
    // a file can be gone by the time we look at it: editors put a new one in its place
    let Ok(m) = std::fs::metadata(at) else { return };
    if !m.is_dir() {
        all.insert(at.into(), (m.modified().unwrap(), m.len()));
        return;
    }
    for f in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let name = f.file_name().into_string().unwrap_or_default();
        let made = at.ends_with("site") && name.starts_with('_'); // site/_site, site/_check
        if !(name.is_empty() || name.starts_with(['.', '#']) || name.ends_with('~') || made) {
            look(&f.path(), all);
        }
    }
}
fn files(root: &Path, some: &[&str]) -> Files {
    let mut all = Files::new();
    some.iter().for_each(|s| look(&root.join(s), &mut all));
    all
}
/// The name of what changed: "words/33-data.yaml", or that and how many more.
fn differ(root: &Path, a: &Files, b: &Files) -> String {
    let mut all: Vec<&PathBuf> = a.iter().filter(|(f, m)| b.get(*f) != Some(m)).map(|f| f.0).chain(b.keys().filter(|f| !a.contains_key(*f))).collect();
    all.sort();
    let first = all[0].strip_prefix(root).unwrap_or(all[0]).display().to_string();
    if all.len() == 1 { first } else { format!("{first} and {} more", all.len() - 1) }
}

/// What a program that stopped had to say, without where in our code that was.
fn why(said: &str) -> String {
    let lines: Vec<&str> = said.lines().filter(|l| !l.starts_with("note: run with") && !(l.starts_with("thread '") && l.contains("panicked at")) && !l.trim().is_empty()).collect();
    let all = lines.join("\n");
    if all.is_empty() { "The build stopped, and did not say why.".into() } else { crate::check::start(&all, 3000).to_string() }
}

struct Server {
    root: PathBuf,
    /// This program. Its path is asked for at the start, because it can be replaced while it runs.
    me: PathBuf,
    live: Arc<Live>,
    how: Arc<Mutex<How>>,
    turn: usize,
}
impl Server {
    fn start(root: &Path, port: u16) -> std::io::Result<(String, Server)> {
        let live: Arc<Live> = Default::default();
        let made = root.join("target/live");
        let (url, how) = at(How { live: Some(live.clone()), ..How::of(&made.join("none")) }, port)?;
        Ok((url, Server { root: root.into(), me: std::env::current_exe().unwrap(), live, how, turn: 0 }))
    }
    /// Builds the site, and shows it. Gives what is wrong when that does not work.
    fn build(&mut self) -> Result<(), String> {
        self.turn = self.turn % 2 + 1;
        let out = self.root.join(format!("target/live/{}", self.turn));
        let done = Command::new(&self.me).args(["site", "--out"]).arg(&out).env("SPEAK_ENGINEER", &self.root).output().map_err(|e| format!("{}: {e}", self.me.display()));
        let wrong = match done {
            Ok(done) if done.status.success() => {
                let page = read(&out, "index.html");
                let build = page.split_once(r#"<meta name="build" content=""#).and_then(|(_, b)| b.split_once('"')).expect("the front page does not name its build").0.to_string();
                self.how.lock().unwrap().folder = out;
                self.live.tell(|n| *n = Now { build, ..Now::default() });
                return Ok(());
            }
            Ok(done) => why(&String::from_utf8_lossy(&done.stderr)),
            Err(e) => e,
        };
        self.turn = self.turn % 2 + 1; // the other folder is still on show
        self.live.tell(|n| (n.said, n.bad) = (wrong.clone(), true));
        Err(wrong)
    }
    /// Compiles the program after a change in src/, and goes on as the new one. Comes back when there is nothing new, or a mistake.
    fn compile(&self) -> Result<(), String> {
        println!("Compiling the program");
        self.live.tell(|n| (n.said, n.bad) = ("Compiling the program. This takes about half a minute.".into(), false));
        let old = std::fs::metadata(&self.me).and_then(|m| m.modified()).ok();
        let done = Command::new("cargo").args(["build", "--release", "--quiet"]).current_dir(&self.root).output();
        let wrong = match done {
            Ok(done) if done.status.success() => {
                if std::fs::metadata(&self.me).and_then(|m| m.modified()).ok() != old {
                    use std::os::unix::process::CommandExt;
                    let e = Command::new(&self.me).args(std::env::args_os().skip(1)).exec(); // the open pages find the new one by themselves
                    panic!("{}: {e}", self.me.display());
                }
                self.live.tell(|n| (n.said, n.bad) = (String::new(), false));
                return Ok(());
            }
            Ok(done) => crate::check::start(&String::from_utf8_lossy(&done.stderr), 3000).to_string(),
            Err(e) => format!("cargo: {e}"),
        };
        self.live.tell(|n| (n.said, n.bad) = (wrong.clone(), true));
        Err(wrong)
    }
    /// Follows the files for as long as `on` says so.
    fn follow(&mut self, mut site: Files, mut program: Files, on: impl Fn() -> bool) {
        while on() {
            std::thread::sleep(Duration::from_millis(100));
            let (mut s, mut p) = (files(&self.root, &SITE), files(&self.root, &PROGRAM));
            if (&s, &p) == (&site, &program) {
                continue;
            }
            // several files can be saved at once, and a large one in parts
            loop {
                std::thread::sleep(Duration::from_millis(20));
                let (s2, p2) = (files(&self.root, &SITE), files(&self.root, &PROGRAM));
                if (&s2, &p2) == (&s, &p) {
                    break;
                }
                (s, p) = (s2, p2);
            }
            let start = Instant::now();
            let (what, compile) = if p != program { (differ(&self.root, &program, &p), true) } else { (differ(&self.root, &site, &s), false) };
            (site, program) = (s, p);
            let done = if compile { self.compile() } else { Ok(()) };
            match done.and_then(|()| self.build()) {
                Ok(()) => println!("{what}: on show after {} ms", start.elapsed().as_millis()),
                Err(wrong) => println!("{wrong}"),
            }
        }
    }
}

/// Serves until you press Ctrl+C.
pub fn serve(root: &Path, port: u16) {
    let root = root.canonicalize().unwrap();
    let (site, program) = (files(&root, &SITE), files(&root, &PROGRAM));
    let (url, mut server) = Server::start(&root, port).unwrap_or_else(|e| {
        eprintln!("Port {port}: {e}. Try another one: speak serve {}", port.saturating_add(1));
        std::process::exit(2);
    });
    // after a git pull, this program can be older than what it is made from
    let mine = std::fs::metadata(&server.me).and_then(|m| m.modified()).unwrap();
    let old = program.values().any(|f| f.0 > mine);
    let done = if old { server.compile() } else { Ok(()) };
    println!("{} follows every file that you save. Ctrl+C stops it.", url.replace("127.0.0.1", "localhost"));
    if let Err(wrong) = done.and_then(|()| server.build()) {
        println!("{wrong}");
    }
    server.follow(site, program, || true);
}

const READY: &str = "document.querySelector('#l-list:not([aria-busy])') && !document.querySelector('.settling')";
/// Changes files in a copy of the project, and sees what an open page does.
fn tries(root: &Path, url: &str, browser: &Browser, says: &mut dyn FnMut(&str, bool)) {
    let edit = |file: &str, find: &str, to: &str| {
        let text = read(root, file);
        assert!(text.contains(find), "{file} no longer has “{find}”");
        save(root.join(file), text.replacen(find, to, 1).as_bytes());
    };
    let p: Page = browser.page(obj! {"viewport": obj! {"width": 1280, "height": 800}});
    let fresh = |p: &Page| p.eval("() => { window.same = 1; }");
    let same = |p: &Page| p.is("window.same === 1");

    p.goto(&format!("{url}words/"));
    p.until(READY);
    fresh(&p);
    p.pause(700);
    says("a page stays as it is when nothing changes", same(&p));
    p.eval("() => scrollTo(0, 5000)");
    p.pause(300);

    let file = "words/01-interaction-feel.yaml";
    let text = read(root, file);
    let def = text.lines().find_map(|l| l.trim().strip_prefix("def: ")).unwrap().to_string();
    let start = Instant::now();
    edit(file, &format!("def: {def}"), "def: Something that was just saved.");
    p.until("window.same !== 1");
    let took = start.elapsed().as_millis();
    p.until(READY);
    says(&format!("a saved word is on the page by itself ({took} ms)"), p.is("fetch(performance.getEntriesByType('resource').find(r => /words\\.\\w+\\.json/.test(r.name)).name).then(r => r.text()).then(t => t.includes('Something that was just saved.'))"));
    p.until("Math.abs(scrollY - 5000) < 5");
    says("and you are still at the same place in the list", true);

    fresh(&p);
    edit(file, "def: Something that was just saved.", "def: \"A quote that never ends.");
    p.until("document.querySelector('#speak-live[role=alert]')");
    let wrong = p.text("document.querySelector('#speak-live').textContent");
    says(&format!("a mistake is on the page, with its file: {}", wrong.lines().next().unwrap_or("")), wrong.contains(file) && !wrong.contains("panicked"));
    says("and the page is still there", same(&p) && p.count("#l-list .it") > 1000);
    edit(file, "def: \"A quote that never ends.", "def: Something that was just saved.");
    p.until("!document.querySelector('#speak-live')");
    says("it is gone when the mistake is", same(&p));

    edit("site/site.css", "body{", "body{outline:3px solid red;");
    p.until("window.same !== 1 && getComputedStyle(document.body).outlineWidth === '3px'");
    says("a saved style shows too", true);
    p.close();
}

/// Checks live reload.
pub fn check(root: &Path, engines: &[String]) -> bool {
    engines.iter().fold(true, |good, engine| one(root, engine) && good)
}
fn one(root: &Path, engine: &str) -> bool {
    let tmp = std::env::temp_dir().join(format!("speak-live-{engine}-{}", std::process::id()));
    for f in crate::check::git(root, &["ls-files", "-co", "--exclude-standard", "--", "words", "site", "templates", "media", "notes", "history", "changelog.yaml", "VERSION"]).lines() {
        if let Ok(data) = std::fs::read(root.join(f)) {
            save(tmp.join(f), &data);
        }
    }
    let tmp = tmp.canonicalize().unwrap();
    let mut good = true;
    let mut says = |name: &str, ok: bool| {
        good &= ok;
        println!("{} {name} ({engine})", if ok { "ok  " } else { "FAIL" });
    };
    let (url, mut server) = Server::start(&tmp, 0).unwrap();
    let before = (files(&tmp, &SITE), files(&tmp, &PROGRAM));
    server.build().unwrap_or_else(|e| panic!("{e}"));
    let on = std::sync::atomic::AtomicBool::new(true);
    std::thread::scope(|s| {
        s.spawn(|| server.follow(before.0, before.1, || on.load(std::sync::atomic::Ordering::Relaxed)));
        let done = attempt(|| {
            let browser = Browser::launch(engine, &[]);
            tries(&tmp, &url, &browser, &mut says);
            browser.close();
        });
        if let Err(why) = done {
            says(&format!("could not finish: {why}"), false);
        }
        on.store(false, std::sync::atomic::Ordering::Relaxed);
    });
    let pages = names(&tmp.join("target/live/1"), ".html");
    says("the website itself has nothing of this", !pages.is_empty() && pages.iter().all(|f| !read(&tmp.join("target/live/1"), f).contains("__live")));
    drop(std::fs::remove_dir_all(&tmp));
    good
}
