//! Checks what the website keeps on your device (site/sw.js): it works without a connection, in a browser tab and as an installed app, and never shows
//! an old version when there is a connection. And that no version of it can get stuck there: a faulty one is gone with the next visit.
//!
//!     speak app                            # WebKit and Chrome
//!     speak app chromium                   # when WebKit is not installed
//!     speak app --against origin/main      # also from the version of origin/main to this one, as visitors will go
//!
//! Serves the site the way GitHub Pages does (browsers may keep every file for 10 minutes), publishes a new version
//! halfway, and cuts the connection. For the installed app, the browser is told that it was opened from the home screen.
//! No visitor can be asked to clear a browser, so pages.yml runs this before it publishes anything.
use super::serve::{How, serve};
use crate::browser::{Browser, Page, attempt, stop};
use crate::obj;
use crate::site::{self, Options};
use crate::words::{save, version};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

type Edit<'a> = (&'a str, &'a (dyn Fn(String) -> String + Sync));
/// The site as it is, with some files changed.
fn build(root: &Path, tmp: &Path, name: &str, edits: &[Edit]) -> PathBuf {
    let (src, out) = (tmp.join(format!("{name}-src")), tmp.join(name));
    let mut from = root.to_path_buf();
    if !edits.is_empty() {
        from = src;
        for f in crate::check::git(root, &["ls-files", "-co", "--exclude-standard", "words", "templates", "media", "notes", "site", "history", "src", "VERSION", "changelog.yaml"]).lines() {
            if let Ok(data) = std::fs::read(root.join(f)) {
                save(from.join(f), &data);
            }
        }
        for (f, how) in edits {
            let path = from.join(f);
            save(path.clone(), how(std::fs::read_to_string(&path).unwrap()).as_bytes());
        }
    }
    site::build(&from, &Options { version: version(root), apkg: String::new(), out: out.clone() });
    out
}

/// What gets published, one after the other.
struct Sites {
    /// As it is now
    old: PathBuf,
    /// A later version, whose library has another title and another script
    new: PathBuf,
    /// With the off switch (site/offline.yaml)
    off: PathBuf,
    /// The worst that can go wrong: a service worker that answers everything with an error
    bad: PathBuf,
    /// What visitors have now
    live: Option<PathBuf>,
}
impl Sites {
    fn build(root: &Path, tmp: &Path, against: &str) -> Sites {
        let on = |_: String| "offline: on\n".to_string(); // also when it is off right now
        let switch: Edit = ("site/offline.yaml", &on);
        let title = |s: String| s.replacen("<title>", "<title>New: ", 1).replacen("data-title=\"", "data-title=\"New: ", 1);
        let script = |s: String| s + "\ndocument.documentElement.dataset.newScript = 1;\n";
        std::thread::scope(|s| {
            let old = s.spawn(|| build(root, tmp, "old", &[switch]));
            let new = s.spawn(|| build(root, tmp, "new", &[switch, ("site/words/index.html", &title), ("site/library.js", &script)]));
            let off = s.spawn(|| build(root, tmp, "off", &[("site/offline.yaml", &|_| "offline: off\n".into())]));
            let bad = s.spawn(|| build(root, tmp, "bad", &[switch, ("site/sw.js", &|_| BAD.into())]));
            let live = (!against.is_empty()).then(|| {
                let tree = tmp.join("tree");
                crate::check::git(root, &["worktree", "add", "--quiet", "--detach", tree.to_str().unwrap(), against]);
                crate::publish::complete(root, &tree);
                let site = attempt(|| build(&tree, tmp, "live", &[]));
                crate::check::git(root, &["worktree", "remove", "--force", tree.to_str().unwrap()]);
                site.unwrap_or_else(|e| panic!("{e}"))
            });
            Sites { old: old.join().unwrap(), new: new.join().unwrap(), off: off.join().unwrap(), bad: bad.join().unwrap(), live }
        })
    }
}
const BAD: &str = r#"addEventListener("install", () => skipWaiting());
addEventListener("activate", e => e.waitUntil(clients.claim()));
addEventListener("fetch", e => e.respondWith(Response.error()));
"#;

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
    stop(format!("this version was not saved, there is only: {}", p.text(SAVED)));
}

/// How many bytes a visitor may download to save the site. More than this needs a reason, because most of them never asked for it.
const MOST: usize = 2_500_000;
/// What sw.js saves, compressed the way GitHub sends it.
fn weight(site: &Path) -> usize {
    use std::io::Write;
    let sw = std::fs::read_to_string(site.join("sw.js")).unwrap();
    let list = sw.split_once("FILES = ").and_then(|s| s.1.split_once(']')).unwrap_or_else(|| stop("sw.js has no list of files")).0;
    let size = |f: &str| {
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
        z.write_all(&std::fs::read(site.join(f)).unwrap()).unwrap();
        z.finish().unwrap().len()
    };
    list.split('"').skip(1).step_by(2).map(size).sum()
}

/// What this browser keeps of the site.
const LEFT: &str = "async () => (await navigator.serviceWorker.getRegistrations()).length + (await caches.keys()).length";
const PHONE: (i64, i64) = (390, 844);
const DESKTOP: (i64, i64) = (1280, 800);
fn window(browser: &Browser, (w, h): (i64, i64)) -> Page {
    browser.page(obj! {"viewport": obj! {"width": w, "height": h}})
}
fn errors(p: &Page) -> Arc<Mutex<Vec<String>>> {
    let errors: Arc<Mutex<Vec<String>>> = Default::default();
    let hear = errors.clone();
    p.listen(move |what, said| {
        if what == "pageError" {
            hear.lock().unwrap().push(said.at("error").at("error").text("message", "unknown").into());
        }
    });
    errors
}
fn is_new(p: &Page) -> bool {
    p.is("document.title.startsWith('New: ') && document.documentElement.dataset.newScript === '1'")
}

/// Everything that has to be there without a connection.
fn offline(p: &Page, url: &str, who: &str, says: &mut dyn FnMut(&str, bool)) {
    let library = format!("{url}words/");
    p.goto(&library);
    ready(p);
    p.eval("document.querySelector('#l-list [data-k=visual-design]').scrollIntoView()");
    p.until("(() => { const s = document.querySelector('#l-list [data-k=visual-design] .pic'); return s && s.querySelector('svg'); })()");
    says(&format!("offline, {who}: every word is there, with its picture"), p.count("#l-list .it") > 1000);
    p.goto(&format!("{library}?q=sends+the+form+twice"));
    p.until("document.querySelector('#l-list .it')?.dataset.id === 'debounce'");
    says(&format!("offline, {who}: search still knows the search phrases"), true);
    p.goto(&format!("{library}debounce/"));
    p.until("document.querySelector('.entry .pic svg')");
    says(&format!("offline, {who}: the page of a word opens that word"), p.is("[...document.querySelectorAll('.entry .term')].some(t => t.textContent === 'debounce')") && p.url().ends_with("/words/debounce/"));
    p.goto(url);
    says(&format!("offline, {who}: the front page opens"), p.count(".hero h1") == 1);
    p.goto(&format!("{url}changes/"));
    p.on("a[data-id=event-sourcing]", "a => a.click()");
    p.until("document.querySelector('.entry .pic svg')");
    says(&format!("offline, {who}: what's new opens, and a word on it opens in the library"), p.url().ends_with("/words/event-sourcing/"));
}

/// A normal tab, on a phone or a desktop.
fn tab(browser: &Browser, size: (i64, i64), who: &str, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let set = |online: bool, folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (online, folder.into());
    };
    let asked = |what: &str| how.lock().unwrap().asked.iter().position(|a| a.contains(what));
    let library = format!("{url}words/");
    set(true, &sites.old);

    // Somebody who pays for every megabyte, and says so.
    let p = window(browser, size);
    p.first("Object.defineProperty(navigator, 'connection', { value: { saveData: true }, configurable: true })");
    p.goto(&library);
    ready(&p);
    p.pause(1000);
    says(&format!("{who}: nothing is saved when the browser has to save data"), p.num(LEFT) == 0.0);
    p.close();

    let p = window(browser, size);
    let errors = errors(&p);
    p.goto(url);
    p.pause(1000);
    says(&format!("{who}: the front page alone saves nothing"), p.num(LEFT) == 0.0);
    how.lock().unwrap().asked.clear();
    p.goto(&library);
    ready(&p);
    saved(&p);
    says(&format!("{who}: the library is saved after everything else is there"), asked("/sw.js") > asked("/phrases.") && asked("/phrases.").is_some());
    says(&format!("{who}: a tab does not get what is only for the installed app"), asked("/app.").is_none_or(|a| Some(a) > asked("/sw.js")) && p.count("script[src*='/app.']") == 0);

    // GitHub lets a browser keep a page for 10 minutes. A click within that time must not wait for the internet, as before.
    how.lock().unwrap().asked.clear();
    for to in [url, &library, url] {
        p.eval(&format!("() => {{ const a = document.createElement('a'); a.href = '{to}'; document.body.append(a); a.click(); }}"));
        p.pause(700);
    }
    says(&format!("{who}: a page from a minute ago opens without asking the server again"), !how.lock().unwrap().asked.iter().any(|a| a.ends_with("/words/")));

    set(false, &sites.old);
    offline(&p, url, who, says);

    set(true, &sites.new);
    p.goto(&library);
    p.reload();
    ready(&p);
    says(&format!("{who}: a new version shows, not the saved one"), is_new(&p));
    saved(&p);
    set(false, &sites.new);
    p.reload();
    ready(&p);
    says(&format!("{who}: offline, the new version is the saved one"), is_new(&p));
    let errors = errors.lock().unwrap().join("\n       ");
    says(&format!("{who}: no script errors {errors}"), errors.is_empty());
    p.close();
}

/// The off switch: how many visits does a saved copy last?
fn switched_off(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let publish = |folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (true, folder.into());
    };
    let library = format!("{url}words/");
    let gone = |p: &Page| (0..50).any(|_| {
        p.pause(100);
        attempt(|| p.num(LEFT)) == Ok(0.0)
    });
    let p = window(browser, DESKTOP);
    publish(&sites.old);
    p.goto(&library);
    ready(&p);
    saved(&p);
    publish(&sites.off);
    p.goto(url);
    says("off switch: one visit to any page, and nothing is left on the device", gone(&p));
    p.goto(&library);
    ready(&p);
    says("off switch: the library still works, and nothing comes back", p.count("#l-list .it") > 1000 && gone(&p));
    publish(&sites.old);
    p.goto(&library);
    p.reload();
    ready(&p);
    saved(&p);
    says("off switch: it can be turned on again", true);
    p.close();
}

/// The fix for the worst mistake arrives by itself, also where no page opens any more.
fn repaired(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let publish = |folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (true, folder.into());
    };
    let library = format!("{url}words/");
    let opens = |p: &Page| attempt(|| p.goto(&library)).is_ok() && p.count("#l-list") == 1;
    for (fix, name) in [(&sites.new, "the next version"), (&sites.off, "the off switch")] {
        let p = window(browser, DESKTOP);
        publish(&sites.old);
        p.goto(&library);
        ready(&p);
        saved(&p);
        publish(&sites.bad);
        let broken = (0..10).any(|_| {
            let bad = !opens(&p);
            p.pause(1500); // a browser looks for a new service worker when the page has been open for a moment
            bad
        });
        publish(fix);
        // the first visit still gets the error, and brings the fix
        let visits = (1..=10).find(|_| {
            let good = opens(&p);
            p.pause(2500);
            good
        });
        says(&format!("a service worker that breaks every page is replaced by {name}: it opens at visit {visits:?}, broken before: {broken}"), broken && visits.is_some_and(|n| n <= 2));
        p.close();
    }
}

/// What visitors have on their devices today becomes this version.
fn upgraded(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let publish = |folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (true, folder.into());
    };
    let library = format!("{url}words/");
    if let Some(live) = &sites.live {
        for (app, who) in [(true, "installed app"), (false, "tab")] {
            let p = window(browser, PHONE);
            if app {
                p.first("Object.defineProperty(navigator, 'standalone', { value: true })");
            }
            publish(live);
            p.goto(&library);
            ready(&p);
            p.pause(3000);
            publish(&sites.new);
            p.goto(&library);
            p.reload();
            ready(&p);
            says(&format!("from the version that is live now, {who}: the new one shows"), is_new(&p));
            saved(&p);
            how.lock().unwrap().online = false;
            p.reload();
            ready(&p);
            says(&format!("from the version that is live now, {who}: and works offline"), is_new(&p));
            p.close();
        }
    }
}

/// The app that somebody installed: it also picks up a new version while it stays open.
fn app(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let (old, new) = (&sites.old, &sites.new);
    let set = |online: bool, folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (online, folder.into());
    };
    set(true, old);
    let library = format!("{url}words/");
    let p = window(browser, PHONE);
    p.first("Object.defineProperty(navigator, 'standalone', { value: true })");
    let errors = errors(&p);
    p.goto(&library);
    ready(&p);
    saved(&p);
    let color = || p.is("document.querySelector('meta[name=theme-color]').content === getComputedStyle(document.body).backgroundColor");
    let first = color();
    p.click(".theme");
    p.pause(1500);
    says("the strip behind the clock follows light and dark", first && color());

    set(false, old);
    offline(&p, url, "installed app", says);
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

pub fn run(root: &Path, engines: &[String], against: &str) -> bool {
    look(root, engines, against, &std::env::temp_dir().join(format!("speak-app-{}", std::process::id())), &|line| println!("{line}"))
}
pub fn look(root: &Path, engines: &[String], against: &str, tmp: &Path, tell: &(dyn Fn(String) + Sync)) -> bool {
    let sites = Sites::build(root, tmp, against);
    let good = AtomicBool::new(true);
    let size = weight(&sites.old);
    good.fetch_and(size <= MOST, Ordering::Relaxed);
    tell(format!("{} {:.1} MB is saved on each device, at most {:.1}", if size <= MOST { "ok  " } else { "FAIL" }, size as f64 / 1e6, MOST as f64 / 1e6));
    for engine in engines {
        let browser = Browser::launch(engine, &[]);
        type Part<'a> = &'a (dyn Fn(&str, &Mutex<How>, &mut dyn FnMut(&str, bool)) + Sync);
        let parts: [(&str, Part); 6] = [
            ("installed app", &|url, how, says| app(&browser, url, how, &sites, says)),
            ("desktop tab", &|url, how, says| tab(&browser, DESKTOP, "desktop tab", url, how, &sites, says)),
            ("phone tab", &|url, how, says| tab(&browser, PHONE, "phone tab", url, how, &sites, says)),
            ("off switch", &|url, how, says| switched_off(&browser, url, how, &sites, says)),
            ("faulty version", &|url, how, says| repaired(&browser, url, how, &sites, says)),
            ("from the live version", &|url, how, says| upgraded(&browser, url, how, &sites, says)),
        ];
        // each part has a server of its own, because it publishes and cuts the connection when it wants
        std::thread::scope(|s| {
            for (part, tries) in parts {
                let (good, sites) = (&good, &sites);
                s.spawn(move || {
                    let (url, how) = serve(How { under: "speak-engineer/", keep: 600, ..How::of(&sites.old) });
                    let done = attempt(|| {
                        tries(&url, &how, &mut |name, ok| {
                            good.fetch_and(ok, Ordering::Relaxed);
                            tell(format!("{} {name} ({engine})", if ok { "ok  " } else { "FAIL" }));
                        })
                    });
                    if let Err(why) = done {
                        good.store(false, Ordering::Relaxed);
                        tell(format!("FAIL could not finish: {part} ({engine}): {why}"));
                    }
                });
            }
        });
        browser.close();
    }
    drop(std::fs::remove_dir_all(tmp));
    good.into_inner()
}
