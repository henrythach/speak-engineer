//! Checks what the website keeps on your device (site/sw.js): it works without a connection, in a browser tab and as an installed app, and never shows
//! an old version when there is a connection. And that no version of it can get stuck there: a faulty one is gone with the next visit.
//!
//!     speak app                            # WebKit and Chrome
//!     speak app chromium                   # when WebKit is not installed
//!     speak app --against origin/main      # also from the version of origin/main to this one, as visitors will go
//!     speak app --site site/_site          # tries this finished website, and not one that is built for it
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
    fn build(root: &Path, tmp: &Path, against: &str, site: Option<&Path>) -> Sites {
        let on = |_: String| "offline: on\n".to_string(); // also when it is off right now
        let switch: Edit = ("site/offline.yaml", &on);
        let title = |s: String| s.replacen("<title>", "<title>New: ", 1).replacen("data-title=\"", "data-title=\"New: ", 1);
        let script = |s: String| s + "\ndocument.documentElement.dataset.newScript = 1;\n";
        std::thread::scope(|s| {
            let old = s.spawn(|| site.map_or_else(|| build(root, tmp, "old", &[switch]), PathBuf::from));
            let new = s.spawn(|| build(root, tmp, "new", &[switch, ("site/words/index.html", &title), ("site/library.js", &script)]));
            let off = s.spawn(|| build(root, tmp, "off", &[("site/offline.yaml", &|_| "offline: off\n".into())]));
            let bad = s.spawn(|| build(root, tmp, "bad", &[switch, ("site/sw.js", &|_| BAD.into())]));
            let old = old.join().unwrap();
            // something outside the list of sw.js, which it has to leave alone
            for (folder, name) in [("download", "deck.apkg"), ("previews", "word.png")] {
                if site.is_none() {
                    save(old.join(folder).join(name), b"Not a real file.");
                }
            }
            let (new, off, bad) = (new.join().unwrap(), off.join().unwrap(), bad.join().unwrap());
            // after the others, because it keeps quiet about what goes wrong
            let live = (!against.is_empty()).then(|| before(root, tmp, against)).flatten();
            Sites { old, new, off, bad, live }
        })
    }
}
/// The newest version, from `against` back, that has a website. One that does not build never went live, and may not hold up the version that repairs it.
fn before(root: &Path, tmp: &Path, against: &str) -> Option<PathBuf> {
    let loud = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let found = (0..5).find_map(|n| {
        let tree = tmp.join(format!("tree-{n}"));
        let at = tree.to_str().unwrap();
        let quiet = |args: &[&str]| std::process::Command::new("git").arg("-C").arg(root).args(args).output().is_ok_and(|o| o.status.success());
        if !quiet(&["worktree", "add", "--quiet", "--detach", at, &format!("{against}~{n}")]) {
            return None;
        }
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::publish::complete(root, &tree);
            build(&tree, tmp, "live", &[])
        }));
        quiet(&["worktree", "remove", "--force", at]);
        made.ok()
    });
    std::panic::set_hook(loud);
    if found.is_none() {
        println!("::warning::No version from {against} back could be built, so nobody tried to go from there to this one");
    }
    found
}
const BAD: &str = r#"addEventListener("install", () => skipWaiting());
addEventListener("activate", e => e.waitUntil(caches.open("speak-engineer-0000000000").then(() => clients.claim())));
addEventListener("fetch", e => e.respondWith(Response.error()));
"#;

const READY: &str = "document.querySelector('#l-list:not([aria-busy])') && !document.querySelector('.settling')";
const SAVED: &str = "async () => { const n = 'speak-engineer-' + document.querySelector('meta[name=build]').content, r = await navigator.serviceWorker.getRegistration(), k = (await caches.keys()).filter(k => /-[0-9a-f]{10}$/.test(k));
  return r && !r.installing && !r.waiting && r.active?.state === 'activated' && navigator.serviceWorker.controller === r.active && k.includes(n) && k.length < 3 ? '' : k.join() || 'nothing'; }";
/// Puts the app away and opens it again `minutes` later. `hidden` is deleted, so that a page that is really going away says so.
const SLEEP: &str = r#"minutes => { const real = Date.now, set = h => { Object.defineProperty(document, "hidden", { value: h, configurable: true }); document.dispatchEvent(new Event("visibilitychange")); };
  set(true); Date.now = () => real() + minutes * 60e3; set(false);
  delete document.hidden; }"#;

fn ready(p: &Page) {
    if let Err(why) = attempt(|| p.until(READY)) {
        // what there is, so that somebody can work out what it waited for
        let state = attempt(|| p.text("[location.href, document.readyState, navigator.serviceWorker.controller?.state || 'no service worker', document.querySelectorAll('#l-list .it').length + ' words', document.body.className, 'files: ' + performance.getEntriesByType('resource').map(r => r.name.split('/').pop() + ' ' + Math.round(r.startTime) + '-' + Math.round(r.responseEnd)).join(', ')].join('; ')"));
        stop(format!("{why}, and the library is not ready: {}", state.unwrap_or_else(|e| e)));
    }
}
/// Waits until the version on screen is saved. Only the one before it may still be there.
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
const MOST: usize = 2_000_000;
/// What sw.js saves.
fn files(site: &Path) -> Vec<String> {
    let sw = std::fs::read_to_string(site.join("sw.js")).unwrap();
    let list = sw.split_once("FILES = ").and_then(|s| s.1.split_once(']')).unwrap_or_else(|| stop("sw.js has no list of files")).0;
    list.split('"').skip(1).step_by(2).map(String::from).collect()
}
/// The same, compressed the way GitHub sends it.
fn weight(site: &Path) -> usize {
    files(site).iter().map(|f| site::zipped(&std::fs::read(site.join(f)).unwrap())).sum()
}

/// Safari's engine, WebKit.
const SAFARI: &str = "/AppleWebKit/.test(navigator.userAgent) && !/Chrome/.test(navigator.userAgent)";
/// What this browser keeps of the site.
const LEFT: &str = "async () => (await navigator.serviceWorker.getRegistrations()).length + (await caches.keys()).length";
const PHONE: (i64, i64) = (390, 844);
const DESKTOP: (i64, i64) = (1280, 800);
fn window(browser: &Browser, (w, h): (i64, i64)) -> Page {
    browser.page(obj! {"viewport": obj! {"width": w, "height": h}})
}
/// Somebody who turned it on.
const CHOSEN: &str = "try { localStorage.setItem('se-offline', 'on'); } catch { }";
fn chosen(browser: &Browser, size: (i64, i64)) -> Page {
    let p = window(browser, size);
    p.first(CHOSEN);
    p
}
fn errors(p: &Page) -> Arc<Mutex<Vec<String>>> {
    let errors: Arc<Mutex<Vec<String>>> = Default::default();
    let hear = errors.clone();
    p.listen(move |what, said| {
        if what == "pageError" {
            let why = said.at("error").at("error").text("message", "unknown");
            // Safari says this when you leave a page that is still loading something
            if !(why.contains("127.0.0.1") && why.trim_end().ends_with("due to access control checks.")) {
                hear.lock().unwrap().push(why.into());
            }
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
    let open = |id: &str| attempt(|| p.until_with("id => location.pathname.endsWith(`/words/${id}/`) && document.title.toLowerCase().startsWith(id.replace(/-/g, ' ')) && [...document.querySelectorAll('.entry')].some(e => e.querySelector('.term')?.textContent.toLowerCase() === id.replace(/-/g, ' ') && e.querySelector('.pic svg'))", id)).is_ok();
    p.goto(&format!("{library}debounce/"));
    says(&format!("offline, {who}: the page of a word opens that word"), open("debounce"));
    p.goto(url);
    says(&format!("offline, {who}: the front page opens"), p.count(".hero h1") == 1);
    p.goto(&format!("{url}changes/"));
    let said = p.text("document.body.textContent").contains("What's new needs a connection");
    p.click("a");
    says(&format!("offline, {who}: what's new says that it needs a connection, and leads to the library"), said && attempt(|| ready(p)).is_ok() && p.url() == library);
}

/// Whether the server hears of somebody who goes back and forth between two pages that they have seen a minute ago.
fn asks(p: &Page, url: &str, how: &Mutex<How>) -> bool {
    how.lock().unwrap().asked.clear();
    for to in [url, &format!("{url}words/"), url] {
        p.eval(&format!("() => {{ const a = document.createElement('a'); a.href = '{to}'; document.body.append(a); setTimeout(() => a.click()); }}")); // not in the same breath: the answer would be lost with the page
        p.until_with("to => location.href === to && document.readyState === 'complete'", to);
        p.pause(300);
    }
    how.lock().unwrap().asked.iter().any(|a| a.ends_with("/words/"))
}

/// A normal tab, on a phone or a desktop.
fn tab(browser: &Browser, size: (i64, i64), who: &str, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let set = |online: bool, folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (online, folder.into());
    };
    let asked = |what: &str| how.lock().unwrap().asked.iter().any(|a| a.contains(what));
    let library = format!("{url}words/");
    set(true, &sites.old);

    // Somebody who only comes to look.
    let p = window(browser, size);
    let errors = errors(&p);
    how.lock().unwrap().asked.clear();
    p.goto(url);
    p.goto(&library);
    ready(&p);
    p.until("offline.looked"); // before that it would pass whatever offline.js does
    p.pause(1500);
    says(&format!("{who}: nothing is saved until you turn it on"), p.num(LEFT) == 0.0 && !asked("/sw.js") && !p.is("offline.isOn()"));
    let before = asks(&p, url, how);
    let safari = p.is(SAFARI); // it keeps no pages when Playwright runs it, so there it always asks

    p.goto(&library);
    ready(&p);
    let on = p.is("offline.turnOn().then(() => offline.isOn())");
    says(&format!("{who}: turning it on saves everything"), on && p.num("async () => { const k = await caches.keys(); return k.length === 1 ? (await (await caches.open(k[0])).keys()).length : 0; }") == files(&sites.old).len() as f64);
    p.eval("offline.turnOff().then(() => 0)");
    says(&format!("{who}: turning it off deletes everything"), p.num(LEFT) == 0.0 && !p.is("offline.isOn()"));
    says(&format!("{who}: on again, on the same page, saves it again"), p.is("offline.turnOn().then(() => offline.isOn())") && p.num("caches.keys().then(k => k.length)") == 1.0);
    p.eval("offline.turnOff().then(() => 0)");
    p.goto(&library);
    ready(&p);
    p.eval("async () => { const on = offline.turnOn().catch(() => {}); await new Promise(r => setTimeout(r, 30)); await offline.turnOff(); await on; }");
    p.pause(1000);
    says(&format!("{who}: turned off while it was still saving, nothing is left"), p.num(LEFT) == 0.0);
    p.goto(&library);
    ready(&p);
    p.until("offline.looked");
    p.pause(1000);
    says(&format!("{who}: it stays off, and the library works"), p.num(LEFT) == 0.0 && p.count("#l-list .it") > 1000);
    how.lock().unwrap().trouble = "/sw.js".into();
    let failed = p.is("offline.turnOn().then(() => false, () => true)");
    how.lock().unwrap().trouble.clear();
    says(&format!("{who}: when it can't be saved, it says so and is off"), failed && p.num(LEFT) == 0.0 && !p.is("offline.isOn()"));
    p.eval("offline.turnOn().then(() => 0)");
    p.goto(&library);
    ready(&p);
    saved(&p);
    says(&format!("{who}: a tab does not get what is only for the installed app"), p.count("script[src*='/app.']") == 0);

    // GitHub lets a browser keep a page for 10 minutes. A click within that time must not wait for the internet when it did not before.
    says(&format!("{who}: a page from a minute ago opens without asking the server again"), before && safari || !asks(&p, url, how));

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

/// With a connection, everything that sw.js does not save has to be just what the server gives.
fn online(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    how.lock().unwrap().keep = 0;
    let library = format!("{url}words/");
    let p = chosen(browser, DESKTOP);
    p.goto(&library);
    ready(&p);
    saved(&p);
    let title = |f: &str| {
        let page = std::fs::read_to_string(sites.old.join(f)).unwrap();
        crate::text::unescape(page.split_once("<title>").unwrap().1.split_once("</title>").unwrap().0)
    };
    for (at, file, what) in [("words/debounce/", "words/debounce/index.html", "the page of a word"), ("changes/", "changes/index.html", "what's new"), ("words/no-such-word/", "404.html", "a word that does not exist"), ("nowhere", "404.html", "an unknown address")] {
        how.lock().unwrap().asked.clear();
        p.goto(&format!("{url}{at}"));
        let asked = how.lock().unwrap().asked.iter().any(|a| a.ends_with(at));
        says(&format!("online: {what} is the one from the server"), asked && p.url() == format!("{url}{at}") && p.text("document.title") == title(file));
    }
    p.goto(&library);
    ready(&p);
    for folder in ["download", "previews"] {
        if !sites.old.join(folder).is_dir() {
            continue; // `--site` with a website that has none
        }
        let name = crate::words::names(&sites.old.join(folder), "").remove(0);
        let size = std::fs::metadata(sites.old.join(folder).join(&name)).unwrap().len();
        says(&format!("online: a file in {folder}/ is the one from the server"), p.num(&format!("fetch('{url}{folder}/{name}').then(async r => r.ok ? (await r.arrayBuffer()).byteLength : -1)")) == size as f64);
    }
    for id in ["retry-storm", "idempotent", "closure"] {
        p.goto(&format!("{library}{id}/"));
    }
    let list = p.num("async () => { let n = 0; for (const k of await caches.keys()) n += (await (await caches.open(k)).keys()).length; return n; }");
    says("online: no more is saved than what is on the list", list == files(&sites.old).len() as f64);
    for (at, what) in [("words/debounce/", "the page of a word"), ("words/", "the library")] {
        how.lock().unwrap().trouble = "/words/".into();
        p.goto(&format!("{url}{at}"));
        says(&format!("online: when the server has trouble with {what}, you see that"), p.text("document.body.textContent") == "Trouble");
        how.lock().unwrap().trouble.clear();
    }
    p.close();
}

/// Nothing wrong is ever saved, and when it is there all the same, the next version does not take it along.
fn damaged(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let library = format!("{url}words/");
    how.lock().unwrap().keep = 0;
    let p = chosen(browser, DESKTOP);
    how.lock().unwrap().trouble = files(&sites.old).into_iter().find(|f| f.starts_with("art/")).unwrap();
    p.goto(&library);
    ready(&p);
    p.pause(2500);
    says("when one file does not arrive, nothing is saved", p.num("caches.keys().then(k => k.length)") == 0.0);
    how.lock().unwrap().trouble.clear();
    p.goto(&library);
    ready(&p);
    saved(&p);
    says("and the next visit saves everything", true);
    p.eval("async () => { for (const k of await caches.keys()) { const c = await caches.open(k); for (const r of await c.keys()) if (/words\\.\\w+\\.json/.test(r.url)) await c.put(r, new Response('An error page')); } }");
    how.lock().unwrap().folder = sites.new.clone();
    p.goto(&format!("{url}changes/"));
    p.pause(3000);
    p.goto(&library);
    ready(&p);
    saved(&p);
    how.lock().unwrap().online = false;
    p.reload();
    says("a damaged file is not taken along into the next version", attempt(|| ready(&p)).is_ok() && is_new(&p) && p.count("#l-list .it") > 1000);
    p.close();

    // The browser kept the page of the last version for 10 minutes, and then the connection is gone.
    {
        let mut h = how.lock().unwrap();
        (h.online, h.keep, h.folder) = (true, 1, sites.old.clone());
    }
    let p = chosen(browser, DESKTOP);
    p.goto(url);
    p.eval("() => caches.open('se-other-project').then(() => 0)");
    p.goto(&library);
    ready(&p);
    saved(&p);
    p.pause(1500); // so that only sw.js still has the files of this page, as on a visit some days later
    how.lock().unwrap().keep = 600;
    p.goto(url);
    p.goto(&library);
    ready(&p);
    how.lock().unwrap().folder = sites.new.clone();
    p.goto(url);
    p.pause(3000);
    how.lock().unwrap().online = false;
    p.goto(&library);
    says("offline right after a new version: the page from before still has its files", attempt(|| ready(&p)).is_ok() && p.count("#l-list .it") > 1000);
    says("what another site on this domain saved is left alone", p.is("caches.has('se-other-project')"));
    p.close();
}

/// Whether everything is off the device within some seconds.
fn gone(p: &Page) -> bool {
    (0..50).any(|_| {
        p.pause(100);
        attempt(|| p.num(LEFT)) == Ok(0.0)
    })
}

/// Turning it on and off in every way that a button and a bad connection can.
fn choosing(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    const IS: &str = "async () => !!(await navigator.serviceWorker.getRegistration())?.active && (await caches.keys()).some(k => /-[0-9a-f]{10}$/.test(k)) && offline.isOn()";
    let library = format!("{url}words/");
    how.lock().unwrap().keep = 0;
    let open = || {
        let p = window(browser, DESKTOP);
        p.goto(&library);
        ready(&p);
        p
    };
    let p = open();
    let (said, real) = (p.text("offline.size"), weight(&sites.old) as f64 / 1e6);
    says(&format!("choosing: the size that it gives, {said}, is the real one"), said.trim_end_matches(" MB").parse::<f64>().is_ok_and(|n| (n - real).abs() < 0.1));
    p.eval("offline.turnOn().then(() => 0)");
    for (name, js) in [("off and on at once", "[offline.turnOff(), offline.turnOn()]"), ("off, on, off, and on", "[offline.turnOff(), offline.turnOn(), offline.turnOff(), offline.turnOn()]")] {
        p.eval(&format!("Promise.allSettled({js}).then(() => 0)"));
        says(&format!("choosing: {name}, and it is on, with everything saved"), p.is(IS));
    }
    let whole = p.is("offline.isSaved()");
    p.eval("async () => { for (const k of await caches.keys()) await caches.delete(k); }");
    let thrown_away = !p.is("offline.isSaved()") && p.is("offline.isOn()");
    p.goto(&library);
    ready(&p);
    saved(&p);
    says("choosing: when the browser threw the copy away, it says that it is not saved, and the next visit saves it again", whole && thrown_away && p.is("offline.isSaved()"));
    p.eval("Promise.allSettled([offline.turnOn(), offline.turnOff()]).then(() => 0)");
    says("choosing: on and off at once, and nothing is left", p.num(LEFT) == 0.0 && !p.is("offline.isOn()"));
    p.close();

    let p = open();
    p.eval("() => caches.open('speak-engineer-0000000000').then(() => 0)");
    how.lock().unwrap().trouble = "/phrases.".into();
    let failed = p.is("offline.turnOn().then(() => false, () => true)");
    how.lock().unwrap().trouble.clear();
    says("choosing: one file that does not arrive is no success, also with an old copy there", failed && !p.is("offline.isOn()") && p.num(LEFT) == 0.0);
    p.close();

    let p = open();
    how.lock().unwrap().stuck = "/art/security.".into();
    p.eval("() => { offline.limit = 1500; }");
    let gave_up = p.is("offline.turnOn().then(() => false, () => true)");
    how.lock().unwrap().stuck.clear();
    says("choosing: on a connection that hangs, turning it on gives up after a while, and nothing is left", gave_up && !p.is("offline.isOn()") && gone(&p));

    // The browser threw the copy away, and the next visit can't save it again.
    p.eval("offline.turnOn().then(() => 0)");
    p.eval("async () => { for (const k of await caches.keys()) await caches.delete(k); }");
    how.lock().unwrap().trouble = "/phrases.".into();
    p.eval("offline.keep()");
    let honest = p.is("offline.isOn() && !offline.saving") && !p.is("offline.isSaved()");
    how.lock().unwrap().trouble.clear();
    p.eval("() => { dispatchEvent(new Event('online')); }");
    says("choosing: what could not be saved is saved when the connection is back, and until then it says that it is not", honest && attempt(|| p.until("!offline.saving && offline.isSaved()")).is_ok() && p.is("offline.isSaved()"));
    p.eval("offline.turnOff().then(() => 0)");
    p.eval("() => localStorage.removeItem('se-offline')");
    p.eval("async () => { await navigator.serviceWorker.register('../sw.js', { updateViaCache: 'none' }); await navigator.serviceWorker.ready; }"); // as an app from before January 2027 left it
    p.eval("offline.turnOn().then(() => 0)");
    says("choosing: turning it off leaves the copy of an app alone that never said that it is one", !p.is("offline.turnOff()") && p.is("offline.isSaved()"));
    // Nothing tells us that somebody removed the app. An app that was not opened for 60 days may lose its copy.
    p.eval("() => caches.open('speak-engineer-app').then(c => c.put(new URL('../opened', location), new Response(Date.now() - 61 * 864e5)))");
    p.eval("() => localStorage.removeItem('se-offline')"); // also when this tab never chose anything
    p.eval("offline.turnOn().then(() => 0)");
    says("choosing: a copy of an app that was removed long ago can be deleted", p.is("offline.turnOff()") && p.num(LEFT) == 0.0);
    p.close();

    let p = window(browser, DESKTOP);
    how.lock().unwrap().trouble = "/offline.".into();
    p.goto(&library);
    ready(&p);
    p.pause(500);
    says("choosing: when offline.js does not arrive, the library works all the same", p.count("#l-list .it") > 1000);
    how.lock().unwrap().trouble.clear();
    p.close();

    // The connection hangs while it is saving, and the tab is closed.
    let p = open();
    how.lock().unwrap().stuck = "/art/security.".into();
    p.eval("() => { offline.turnOn().catch(() => { }); }");
    p.pause(700);
    says("choosing: while it is still saving, it says that it is not saved yet", p.is("offline.isOn()") && !p.is("offline.isSaved()"));
    let took = p.num("async () => { const t = performance.now(); await offline.turnOff(); return performance.now() - t; }");
    says(&format!("choosing: turning it off does not wait for a connection that hangs ({took:.0} ms)"), took < 5000.0);
    let other = p.beside();
    p.leave();
    how.lock().unwrap().stuck.clear();
    other.goto(url);
    other.pause(1500);
    other.goto(&library);
    ready(&other);
    says("choosing: what was still being saved is gone after the next visit", gone(&other));
    other.close();

    // In Chrome, the installed app and a tab share one copy.
    let app = window(browser, DESKTOP);
    app.first("Object.defineProperty(navigator, 'standalone', { value: true })");
    app.goto(&library);
    ready(&app);
    saved(&app);
    let p = app.beside();
    p.goto(&library);
    ready(&p);
    let before = p.is("offline.isOn()");
    p.eval("offline.turnOn().then(() => 0)");
    let deleted = p.is("offline.turnOff()");
    p.goto(&library);
    ready(&p);
    p.pause(700);
    how.lock().unwrap().online = false;
    let works = attempt(|| { app.reload(); ready(&app) }).is_ok() && app.count("#l-list .it") > 1000;
    says("choosing: turning it off in a tab leaves the copy of the installed app alone, and says so", !before && !deleted && !p.is("offline.isOn()") && works);
    app.close();

    how.lock().unwrap().online = true;
    how.lock().unwrap().folder = sites.off.clone();
    let p = window(browser, DESKTOP);
    p.first(CHOSEN);
    p.goto(&library);
    ready(&p);
    says("choosing: when it is off for everybody, no button shows", !p.is("offline.can || offline.isOn()"));
    p.close();
}

/// The switch in the about menu, pressed as a visitor does, with a connection, without one, and when the site has a new version.
fn switch(browser: &Browser, (size, who, about): ((i64, i64), &str, &str), url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let library = format!("{url}words/");
    how.lock().unwrap().keep = 0;
    let set = |online: bool, folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (online, folder.into());
    };
    let menu = |p: &Page| {
        p.goto(&library);
        ready(p);
        p.click(about);
    };
    let now = |p: &Page, what: &str| attempt(|| p.until_with("now => document.querySelector('.offline').dataset.now === now && document.querySelector('#l-offline').checked === (now === 'on')", what)).is_ok();
    set(true, &sites.old);
    let p = window(browser, size);
    menu(&p);
    says(&format!("switch, {who}: it is off at first, and nothing is saved"), now(&p, "off") && p.num(LEFT) == 0.0);

    how.lock().unwrap().trouble = "/phrases.".into();
    p.click("#l-offline");
    says(&format!("switch, {who}: when a file does not arrive, it says so, is off, and leaves nothing"), now(&p, "failed") && gone(&p));
    how.lock().unwrap().trouble.clear();

    p.click("#l-offline");
    says(&format!("switch, {who}: on, and everything is saved"), now(&p, "on") && p.is("offline.isSaved()"));
    menu(&p);
    says(&format!("switch, {who}: it is still on at the next visit"), now(&p, "on"));

    set(false, &sites.old);
    menu(&p);
    says(&format!("switch, {who}: without a connection, the library opens and the switch is still on"), now(&p, "on") && p.count("#l-list .it") > 1000);
    p.goto(&format!("{library}debounce/"));
    says(&format!("switch, {who}: without a connection, a word opens"), attempt(|| p.until("[...document.querySelectorAll('.entry .term')].some(t => t.textContent === 'debounce')")).is_ok());

    set(true, &sites.new);
    p.goto(&library);
    ready(&p);
    saved(&p);
    set(false, &sites.new);
    menu(&p);
    says(&format!("switch, {who}: a new version takes the place of the saved one, and the switch stays on"), is_new(&p) && now(&p, "on"));

    // The browser threw the copy away, and a file does not arrive. What the switch says then has to be true.
    set(true, &sites.new);
    let empty = || p.eval("async () => { for (const k of await caches.keys()) await caches.delete(k); }");
    empty();
    how.lock().unwrap().trouble = "/phrases.".into();
    menu(&p);
    let waits = attempt(|| p.until("document.querySelector('.offline').dataset.now === 'wait' && document.querySelector('#l-offline').checked")).is_ok();
    how.lock().unwrap().trouble.clear();
    p.eval("() => { dispatchEvent(new Event('online')); }");
    says(&format!("switch, {who}: when it can't be saved again, it says that it is not saved, and is on again with the connection"), waits && now(&p, "on") && p.is("offline.isSaved()"));

    // Pressed, or About opened, before library.js is there.
    empty();
    how.lock().unwrap().stuck = "/library.".into();
    p.goto_started(&library);
    p.until("document.readyState !== 'loading' || document.querySelector('#l-offline')");
    p.pause(500);
    p.click(about);
    let early = p.count("#l-list .it") < 1000;
    p.click("#l-offline");
    how.lock().unwrap().stuck.clear();
    says(&format!("switch, {who}: pressed before the library was ready, it is off, and nothing is left"), early && now(&p, "off") && gone(&p));

    // Another tab, with About open in both.
    menu(&p);
    let other = p.beside();
    menu(&other);
    p.click("#l-offline");
    now(&p, "on");
    let told = now(&other, "on");
    p.click("#l-offline");
    says(&format!("switch, {who}: what one tab turns on or off, the other tab says too"), told && now(&other, "off"));
    other.leave();
    p.click("#l-offline");

    set(true, &sites.new);
    menu(&p);
    now(&p, "on");
    p.click("#l-offline");
    says(&format!("switch, {who}: off, and the copies of both versions are gone"), now(&p, "off") && gone(&p));
    set(true, &sites.old);
    menu(&p);
    p.pause(700);
    says(&format!("switch, {who}: it stays off when the site has a new version, and nothing comes back"), now(&p, "off") && p.num(LEFT) == 0.0);
    p.close();
}

/// The switch where there is none: in the installed app, and when it is off for everybody.
fn no_switch(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let library = format!("{url}words/");
    how.lock().unwrap().keep = 0;
    // The installed app saves without a switch, and a tab beside it can't take its copy away.
    how.lock().unwrap().folder = sites.old.clone();
    let app = window(browser, DESKTOP);
    app.first("Object.defineProperty(navigator, 'standalone', { value: true })");
    app.goto(&library);
    ready(&app);
    saved(&app);
    app.click(".who");
    says("switch: the installed app has none, and says that it always works offline", !app.visible("#l-offline") && app.words(".offline").contains("Works offline"));
    let p = app.beside();
    p.goto(&library);
    ready(&p);
    p.click(".who");
    p.click("#l-offline");
    p.until("document.querySelector('.offline').dataset.now === 'on'");
    p.click("#l-offline");
    let kept = attempt(|| p.until("document.querySelector('.offline').dataset.now === 'kept'")).is_ok();
    says("switch: off in a tab, it says that the installed app keeps the copy", kept && app.num(LEFT) > 1.0);
    p.goto(&library);
    ready(&p);
    p.click(".who");
    says("switch: and it still says so at the next visit", attempt(|| p.until("document.querySelector('.offline').dataset.now === 'kept'")).is_ok());
    app.close();

    how.lock().unwrap().folder = sites.off.clone();
    let p = window(browser, DESKTOP);
    p.goto(&library);
    ready(&p);
    p.click(".who");
    says("switch: when it is off for everybody, the menu has none", p.count("#l-offline") == 0);
    p.close();
}

/// The off switch: how many visits does a saved copy last?
fn switched_off(browser: &Browser, url: &str, how: &Mutex<How>, sites: &Sites, says: &mut dyn FnMut(&str, bool)) {
    let publish = |folder: &Path| {
        let mut h = how.lock().unwrap();
        (h.online, h.folder) = (true, folder.into());
    };
    let library = format!("{url}words/");
    let p = chosen(browser, DESKTOP);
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
        let p = chosen(browser, DESKTOP);
        publish(&sites.old);
        p.goto(&library);
        ready(&p);
        saved(&p);
        publish(&sites.bad);
        let broken = (0..10).any(|_| {
            // Firefox goes around a service worker that fails, and opens the page without it. There it counts when the bad one is in place
            let bad = !opens(&p) || p.is("/Firefox/.test(navigator.userAgent) && caches.has('speak-engineer-0000000000')");
            p.pause(1500); // a browser looks for a new service worker when the page has been open for a moment
            bad
        });
        publish(fix);
        how.lock().unwrap().meddled = true; // also for somebody whose network changes the pages
        // the first visit still gets the error, and brings the fix
        let visits = (1..=10).find(|_| {
            let good = opens(&p);
            p.pause(2500);
            good
        });
        if name == "the next version" {
            p.reload(); // the browser still had the page of the version before
            saved(&p);
        } else {
            says("and nothing of it is left on the device", gone(&p));
        }
        how.lock().unwrap().meddled = false;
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
            } else {
                p.first(CHOSEN);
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
        // An app that was last opened before this version never said that it is one.
        let app = window(browser, DESKTOP);
        app.first("Object.defineProperty(navigator, 'standalone', { value: true })");
        publish(live);
        app.goto(&library);
        ready(&app);
        app.pause(3000);
        publish(&sites.new);
        let p = app.beside();
        p.goto(&library);
        ready(&p);
        p.eval("offline.turnOn().then(() => 0)");
        says("from the version that is live now: turning it off in a tab leaves the copy of the app alone", !p.is("offline.turnOff()"));
        how.lock().unwrap().online = false;
        says("from the version that is live now: and the app still works offline", attempt(|| { app.reload(); ready(&app) }).is_ok() && app.count("#l-list .it") > 1000);
        app.close();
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
    p.on("#l-list .it", "a => a.click()");
    p.until("/words\\/[\\w-]+\\/$/.test(location.pathname)");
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
    p.eval("() => caches.open('speak-engineer-app').then(c => c.put(new URL('../opened', location), new Response(0)))");
    p.with(SLEEP, 0.5);
    p.pause(700);
    says("a short look at another app changes nothing", is_new(&p));
    says("an app that stays open for months still counts as used", p.is("caches.match(new URL('../opened', location)).then(r => r.text()).then(t => t > 0)"));
    p.with(&format!("minutes => {{ ({SLEEP})(minutes); dispatchEvent(new Event('touchstart')); }}"), 5); // at once, before the answer can arrive
    p.pause(700);
    says("it does not reload while you are doing something", is_new(&p));
    how.lock().unwrap().asked.clear();
    p.with(&format!("minutes => {{ setTimeout({SLEEP}, 50, minutes); }}"), 5);
    // Ask the page nothing while it reloads: Playwright sometimes never answers that. The server hears of the question for a new version, and then of the page itself.
    for _ in 0..100 {
        if how.lock().unwrap().asked.iter().filter(|a| a.ends_with("/words/")).count() > 1 {
            break;
        }
        p.pause(100);
    }
    p.pause(1000);
    ready(&p);
    p.pause(300);
    says("an app left open picks up a new version when you come back", !is_new(&p));
    says("and you are still at the same place in the list", (p.num("scrollY") - 5000.0).abs() < 5.0);
    let errors = errors.lock().unwrap().join("\n       ");
    says(&format!("no script errors {errors}"), errors.is_empty());
    p.close();
}

/// TEMPORARY: how does a worker that stays "installing" in WebKit get going again?
pub fn try_off(root: &Path, engine: &str) {
    let tmp = std::env::temp_dir().join("speak-try");
    let sites = Sites::build(root, &tmp, "", None);
    let browser = Browser::launch(engine, &[]);
    const STATE: &str = "async () => { const r = await navigator.serviceWorker.getRegistration(); return [localStorage['se-offline'], offline.saving, r ? 'i:' + r.installing?.state + ' a:' + r.active?.state : 'none', (await caches.keys()).length + ' caches'].join(' | '); }";
    std::thread::scope(|s| {
        for name in ["visits", "again", "new tab", "off"] {
            let (browser, sites) = (&browser, &sites);
            s.spawn(move || {
                let (mut stuck, start) = (0, std::time::Instant::now());
                for round in 1..=30 {
                    if stuck == 3 || start.elapsed().as_secs() > 330 { break; }
                    let (url, how) = serve(How { under: "speak-engineer/", keep: 0, ..How::of(&sites.old) });
                    let library = format!("{url}words/");
                    let mut p = window(browser, DESKTOP);
                    let said = attempt(|| {
                        p.goto(&library);
                        ready(&p);
                        p.eval("() => { offline.turnOn().catch(() => { }); }");
                        p.pause(round * 20 % 100);
                        p.goto(&library);
                        ready(&p);
                        p.until("offline.looked");
                        p.pause(8000);
                        p.is("offline.isSaved()")
                    });
                    if said != Ok(false) { println!("TRY {name} {round}: fine {said:?}"); p.close(); continue; }
                    stuck += 1;
                    let asked = || how.lock().unwrap().asked.iter().filter(|a| a.contains("/art/")).count();
                    let say = |p: &Page, what: &str| println!("TRY {name} {round}: {what}: {:?} | {} art", attempt(|| p.text(STATE)), asked());
                    say(&p, "stuck");
                    for n in 1..=4 {
                        let done = attempt(|| match name {
                            "visits" => { p.goto(&library); ready(&p); p.pause(7000); }
                            "again" => {
                                let t = p.text("async () => { const slow = ms => new Promise(d => setTimeout(() => d('slow'), ms)); const r = await navigator.serviceWorker.getRegistration(); const un = r ? await Promise.race([r.unregister(), slow(4000)]) : 'none'; const re = await Promise.race([navigator.serviceWorker.register('../sw.js', { updateViaCache: 'none' }).then(() => 'registered', String), slow(4000)]); return un + ' ' + re; }");
                                println!("TRY {name} {round}:   {t}");
                                p.pause(5000);
                            }
                            "off" => { let t = p.text("offline.turnOff().then(String)"); println!("TRY {name} {round}:   off {t}"); p.goto(&library); ready(&p); p.pause(5000); }
                            _ => {}
                        });
                        if name == "new tab" {
                            let q = p.beside();
                            let old = std::mem::replace(&mut p, q);
                            old.leave();
                            let _ = attempt(|| { p.goto(&library); ready(&p); p.pause(7000); });
                        }
                        say(&p, &format!("after {n} {done:?}"));
                        if name != "off" && p.is("offline.isSaved()") { break; }
                    }
                    p.close();
                }
            });
        }
    });
    browser.close();
}

pub fn run(root: &Path, engines: &[String], against: &str, site: Option<&Path>) -> bool {
    look(root, engines, against, site, "", &std::env::temp_dir().join(format!("speak-app-{}", std::process::id())), &|line| println!("{line}"))
}
/// `only`: the name of one part, for `speak past`.
pub fn look(root: &Path, engines: &[String], against: &str, site: Option<&Path>, only: &str, tmp: &Path, tell: &(dyn Fn(String) + Sync)) -> bool {
    let sites = Sites::build(root, tmp, against, site);
    let good = AtomicBool::new(true);
    let size = weight(&sites.old);
    good.fetch_and(size <= MOST, Ordering::Relaxed);
    tell(format!("{} {:.1} MB is saved on each device, at most {:.1}", if size <= MOST { "ok  " } else { "FAIL" }, size as f64 / 1e6, MOST as f64 / 1e6));
    let extra = files(&sites.old).iter().any(|f| f.starts_with("changes"));
    good.fetch_and(!extra, Ordering::Relaxed);
    tell(format!("{} what's new is not saved", if extra { "FAIL" } else { "ok  " }));
    // A version that was live always builds. Only right before publishing, a repair of one that does not may go on (`--site`)
    if !against.is_empty() && site.is_none() && sites.live.is_none() {
        good.store(false, Ordering::Relaxed);
        tell(format!("FAIL the site of {against} no longer builds with this program, so its files would be gone for everybody who still has its pages"));
    }
    for engine in engines {
        let browser = Browser::launch(engine, &[]);
        type Part<'a> = &'a (dyn Fn(&str, &Mutex<How>, &mut dyn FnMut(&str, bool)) + Sync);
        let parts: [(&str, Part); 12] = [
            ("switch on a phone", &|url, how, says| switch(&browser, (PHONE, "phone", ".info"), url, how, &sites, says)),
            ("switch on a desktop", &|url, how, says| switch(&browser, (DESKTOP, "desktop", ".who"), url, how, &sites, says)),
            ("no switch", &|url, how, says| no_switch(&browser, url, how, &sites, says)),
            ("choosing", &|url, how, says| choosing(&browser, url, how, &sites, says)),
            ("online", &|url, how, says| online(&browser, url, how, &sites, says)),
            ("damaged files", &|url, how, says| damaged(&browser, url, how, &sites, says)),
            ("installed app", &|url, how, says| app(&browser, url, how, &sites, says)),
            ("desktop tab", &|url, how, says| tab(&browser, DESKTOP, "desktop tab", url, how, &sites, says)),
            ("phone tab", &|url, how, says| tab(&browser, PHONE, "phone tab", url, how, &sites, says)),
            ("off switch", &|url, how, says| switched_off(&browser, url, how, &sites, says)),
            ("faulty version", &|url, how, says| repaired(&browser, url, how, &sites, says)),
            ("from the live version", &|url, how, says| upgraded(&browser, url, how, &sites, says)),
        ];
        // Each part has a server of its own, because it publishes and cuts the connection when it wants.
        // Three at a time: with all at once, a page took 15 seconds to open in WebKit on GitHub, and then the checks gave up
        let todo = Mutex::new(parts.into_iter().filter(|p| only.is_empty() || p.0 == only).collect::<std::collections::VecDeque<_>>());
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| loop {
                    let Some((part, tries)) = todo.lock().unwrap().pop_front() else { break };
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
