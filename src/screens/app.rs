//! Checks the installed app: it works without a connection, and never shows an old version when there is one.
//!
//!     speak app            # WebKit and Chrome
//!     speak app chromium   # when WebKit is not installed
//!
//! Serves the site the way GitHub Pages does (browsers may keep every file for 10 minutes), publishes a new version
//! halfway, and cuts the connection. The browser is told that it was opened from the home screen.
use super::serve::{How, serve};
use crate::browser::{Browser, Page, attempt};
use crate::obj;
use crate::site::{self, Options};
use crate::words::{save, version};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The site as it is, or as a later version whose library has another title and another script.
fn build(root: &Path, tmp: &Path, change: bool) -> PathBuf {
    let (src, out) = (tmp.join("src"), tmp.join(if change { "new" } else { "old" }));
    let mut from = root.to_path_buf();
    if change {
        from = src;
        for f in crate::check::git(root, &["ls-files", "-co", "--exclude-standard", "words", "templates", "media", "notes", "site", "history", "src", "VERSION", "changelog.yaml"]).lines() {
            if let Ok(data) = std::fs::read(root.join(f)) {
                save(from.join(f), &data);
            }
        }
        let edit = |f: &str, how: &dyn Fn(String) -> String| {
            let path = from.join(f);
            save(path.clone(), how(std::fs::read_to_string(&path).unwrap()).as_bytes());
        };
        edit("site/words/index.html", &|s| s.replacen("<title>", "<title>New: ", 1).replacen("data-title=\"", "data-title=\"New: ", 1));
        edit("site/library.js", &|s| s + "\ndocument.documentElement.dataset.newScript = 1;\n");
    }
    site::build(&from, &Options { version: version(root), apkg: String::new(), out: out.clone() });
    out
}

const READY: &str = "document.querySelector('#l-list:not([aria-busy])') && !document.querySelector('.settling')";
const SAVED: &str = "async () => { const n = document.querySelector('meta[name=build]').content, k = (await caches.keys()).filter(k => k.startsWith('se-')); return k.length === 1 && k[0] === 'se-' + n && navigator.serviceWorker.controller?.state === 'activated' ? '' : k.join() || 'nothing'; }";
/// Puts the app away and opens it again `minutes` later. `hidden` is deleted, so that a page that is really going away says so.
const SLEEP: &str = r#"minutes => { const real = Date.now, set = h => { Object.defineProperty(document, "hidden", { value: h, configurable: true }); document.dispatchEvent(new Event("visibilitychange")); };
  set(true); Date.now = () => real() + minutes * 60e3; set(false);
  delete document.hidden; }"#;

fn ready(p: &Page) {
    p.until(READY);
}
/// Waits until the version on screen is saved, and older ones are gone.
fn saved(p: &Page) {
    for _ in 0..100 {
        if p.text(SAVED).is_empty() {
            return;
        }
        p.pause(100);
    }
    panic!("this version was not saved, there is only: {}", p.text(SAVED));
}

fn tries(browser: &Browser, url: &str, how: &Mutex<How>, old: &Path, new: &Path, says: &mut dyn FnMut(&str, bool)) {
    let set = |online: bool, folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (online, folder.into());
    };
    set(true, old);
    how.lock().unwrap().asked.clear();
    let library = format!("{url}words/");
    let phone = || obj! {"viewport": obj! {"width": 390, "height": 844}};
    let is_new = |p: &Page| p.is("document.title.startsWith('New: ') && document.documentElement.dataset.newScript === '1'");

    // In a normal tab nothing is saved and nothing extra is loaded.
    let p = browser.page(phone());
    p.goto(&library);
    ready(&p);
    p.pause(500);
    let none = !p.is("navigator.serviceWorker.getRegistrations().then(r => r.length)");
    says("a normal browser tab is left alone", none && !how.lock().unwrap().asked.iter().any(|a| a.contains("/app.") || a.contains("sw.js")));
    p.close();

    let p = browser.page(phone());
    p.first("Object.defineProperty(navigator, 'standalone', { value: true })");
    let errors: Arc<Mutex<Vec<String>>> = Default::default();
    let hear = errors.clone();
    p.listen(move |what, said| {
        if what == "pageError" {
            hear.lock().unwrap().push(said.at("error").at("error").text("message", "unknown").into());
        }
    });
    p.goto(&library);
    ready(&p);
    saved(&p);
    let color = || p.is("document.querySelector('meta[name=theme-color]').content === getComputedStyle(document.body).backgroundColor");
    let first = color();
    p.click(".theme");
    p.pause(1500);
    says("the strip behind the clock follows light and dark", first && color());

    set(false, old);
    p.goto(&library);
    ready(&p);
    p.eval("document.querySelector('#l-list [data-k=visual-design]').scrollIntoView()");
    p.until("(() => { const s = document.querySelector('#l-list [data-k=visual-design] .pic'); return s && s.querySelector('svg'); })()");
    says("offline: every word is there, with its picture", p.count("#l-list .it") > 1000);
    p.goto(&format!("{library}?q=sends+the+form+twice"));
    p.until("document.querySelector('#l-list .it')?.dataset.id === 'debounce'");
    says("offline: search still knows the search phrases", true);
    p.goto(&format!("{library}debounce/"));
    p.until("document.querySelector('dialog[open] .entry .pic svg')");
    says("offline: the page of a word opens that word", p.words("dialog[open] .term") == "debounce" && p.url().ends_with("/words/debounce/"));
    p.goto(url);
    says("offline: the front page opens", p.count(".hero h1") == 1);
    p.goto(&format!("{url}changes/"));
    p.on("a[data-id=event-sourcing]", "a => a.click()");
    p.until("document.querySelector('dialog[open] .entry .pic svg')");
    says("offline: what's new opens, and a word on it opens in the library", p.url().ends_with("/words/event-sourcing/"));
    // app.js finds sw.js from its own address, which must stay right when the library changes the one of the page.
    let app = p.text("[...document.scripts].map(s => s.src).find(s => /\\/app\\.\\w+\\.js$/.test(s))");
    says("app.js keeps its address when the page changes its own", app.rsplit_once('/').is_some_and(|(a, _)| format!("{a}/") == url));

    set(true, new);
    p.goto(&library);
    ready(&p);
    says("a new version shows the first time you open the app", is_new(&p));
    saved(&p);
    set(false, new);
    p.reload();
    ready(&p);
    says("offline: the new version is the saved one", is_new(&p));

    set(true, old); // any other version is a newer one
    p.eval("scrollTo(0, 5000)");
    p.pause(300);
    p.with(SLEEP, 0.5);
    p.pause(700);
    says("a short look at another app changes nothing", is_new(&p));
    p.with(&format!("minutes => {{ ({SLEEP})(minutes); dispatchEvent(new Event('touchstart')); }}"), 5); // at once, before the answer can arrive
    p.pause(700);
    says("it does not reload while you are doing something", is_new(&p));
    p.with(SLEEP, 5);
    p.until("!document.title.startsWith('New: ')");
    ready(&p);
    p.pause(300);
    says("an app left open picks up a new version when you come back", !is_new(&p));
    says("and you are still at the same place in the list", (p.num("scrollY") - 5000.0).abs() < 5.0);
    let errors = errors.lock().unwrap().join("\n       ");
    says(&format!("no script errors {errors}"), errors.is_empty());
    p.close();
}

pub fn run(root: &Path, engines: &[String]) -> bool {
    look(root, engines, &std::env::temp_dir().join(format!("speak-app-{}", std::process::id())), &|line| println!("{line}"))
}
pub fn look(root: &Path, engines: &[String], tmp: &Path, tell: &dyn Fn(String)) -> bool {
    let (old, new) = std::thread::scope(|s| {
        let new = s.spawn(|| build(root, tmp, true));
        (build(root, tmp, false), new.join().unwrap())
    });
    let (url, how) = serve(How { folder: old.clone(), under: "speak-engineer/", keep: 600, online: true, asked: vec![] });
    let mut good = true;
    for engine in engines {
        let browser = Browser::launch(engine, &[]);
        let done = attempt(|| {
            tries(&browser, &url, &how, &old, &new, &mut |name, ok| {
                good &= ok;
                tell(format!("{} {name} ({engine})", if ok { "ok  " } else { "FAIL" }));
            })
        });
        if let Err(why) = done {
            good = false;
            tell(format!("FAIL could not finish ({engine}): {why}"));
        }
        browser.close();
    }
    drop(std::fs::remove_dir_all(tmp));
    good
}
