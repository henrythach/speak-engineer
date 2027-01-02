//! Checks the layout of the website at phone, tablet, and desktop size, and photographs every screen.
//!
//!     speak screens                            # rules only, plus pictures of every screen
//!     speak screens --against origin/main      # also shows which screens look different from main
//!     speak screens --only "Library, words"    # one screen
//!     speak screens --shard 2/7                # a seventh of it, for one of seven computers; then, with all their results:
//!     speak screens --merge <folder>           # one report
//!
//! Two parts:
//! - Rules that a computer can judge (js/rules.js and the steps in visits.rs). Any broken rule makes this exit with 1.
//! - site/_check/report.html and report.png: every screen at every size, changed ones first, for a person to judge.
//!
//! A changed screen is not a failure. It is there so that a change you did not mean to make gets seen.
//!
//! What a screen looks like depends on the files it asks for, on this check, and on the browser. All three are written down with its picture in
//! target/screens/, so a screen is only opened again when one of them changed. That also gives the picture of the old site, most of the time.
pub mod app;
pub mod serve;
pub mod visits;

use crate::browser::{Browser, Page, attempt, device};
use crate::obj;
use crate::site::{self, Options};
use crate::text::{esc, hex};
use crate::val::{Val, parse_json};
use crate::words::{names, save, version};
use image::RgbImage;
use sha2::Digest;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use visits::{At, DESKTOP, PHONE, SCREENS, Screen, TABLET, rules, settle};

const SIZES: [&str; 3] = [PHONE, TABLET, DESKTOP];
/// WebKit is the engine inside Safari, and the only one iPhones use.
const ENGINES: [(&str, &str); 3] = [("firefox", "Firefox"), ("webkit", "Safari"), ("chromium", "Chrome")];
const CLEAR: f64 = 0.02; // a picture with more than this part changed really is different: what the browser draws differently by chance is smaller
const MOST: usize = 4; // one mistake can break a rule for everything on a screen, so list only the first few

/// Each size is a different layout: one column, list beside topics, and three columns.
fn looks(engine: &str, size: &str, dark: bool) -> Val {
    let name = match (size, engine) {
        (PHONE, "webkit") => "iPhone 15",
        (PHONE, _) => "Pixel 7",
        (TABLET, _) => "iPad (gen 7) landscape",
        (_, "webkit") => "Desktop Safari",
        (_, "firefox") => "Desktop Firefox",
        _ => "Desktop Chrome",
    };
    let mut d = device(name).with("colorScheme", Val::Str(if dark { "dark" } else { "light" }.into())).with("serviceWorkers", Val::Str("block".into())); // `speak app` checks what is saved
    if size == DESKTOP {
        let wide = obj! {"width": 1440, "height": 900};
        d = d.with("viewport", wide.clone()).with("screen", wide);
    }
    d
}
/// The same "random" word and die on every run, so two runs can be compared.
const SEED: &str = "{ let s = 7; Math.random = () => (s = s * 16807 % 2147483647) / 2147483647; }";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Job {
    engine: &'static str,
    size: &'static str,
    k: usize,
}
impl Job {
    fn screen(self) -> &'static Screen {
        &SCREENS[self.k]
    }
    fn said(self) -> String {
        format!("{}, {}, {}", self.screen().name, self.size.to_lowercase(), ENGINES.iter().find(|e| e.0 == self.engine).unwrap().1)
    }
    fn file(self) -> String {
        crate::text::slug(&format!("{} {} {}", self.engine, self.size, self.screen().name))
    }
    /// One set of pictures for the report: phone and tablet as Safari draws them, desktop as Chrome does.
    fn shown(self) -> bool {
        self.engine == if self.size == DESKTOP { "chromium" } else { "webkit" }
    }
}
fn every_job() -> Vec<Job> {
    let all = ENGINES.iter().flat_map(|e| SIZES.iter().flat_map(move |size| (0..SCREENS.len()).map(move |k| Job { engine: e.0, size, k })));
    all.filter(|j| {
        let o = &j.screen().opt;
        o.skip != j.size && (o.only.is_empty() || o.only == j.size) && (j.engine != "firefox" || j.size == DESKTOP && o.firefox)
    })
    .collect()
}

/// A built site: its address, and the fingerprint of every file in it.
struct Site {
    base: String,
    folder: PathBuf,
    prints: Mutex<HashMap<String, String>>,
}
impl Site {
    fn of(folder: &Path) -> Arc<Site> {
        Arc::new(Site { base: serve::folder(folder), folder: folder.into(), prints: Default::default() })
    }
    /// The fingerprint of the file at an address. The number of the build is left out: it changes with every word, and no screen shows it.
    fn print(&self, url: &str) -> String {
        self.prints
            .lock()
            .unwrap()
            .entry(url.into())
            .or_insert_with(|| {
                let Ok(data) = std::fs::read(serve::file(&self.folder, url)) else { return "none".into() };
                let build = regex::bytes::Regex::new(r#"<meta name="?build"? content="?[^">]*"?"#).unwrap();
                hex(&sha2::Sha256::digest(build.replace(&data, &b""[..]))[..8])
            })
            .clone()
    }
}

/// What a screen looked like, and what was wrong there.
#[derive(Clone)]
struct Seen {
    shots: Vec<Arc<RgbImage>>,
    wrong: Vec<String>,
    files: BTreeSet<String>,
}

pub fn picture(png: &[u8]) -> RgbImage {
    image::load_from_memory_with_format(png, image::ImageFormat::Png).unwrap().to_rgb8()
}
fn png(shot: &RgbImage) -> Vec<u8> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut out = vec![];
    shot.write_with_encoder(PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Up)).unwrap();
    out
}
/// Whether two dots differ in a way that an eye could see.
fn off(a: &[u8], b: &[u8]) -> bool {
    let d = |i: usize| a[i].abs_diff(b[i]) as u32;
    (d(0) * 299 + d(1) * 587 + d(2) * 114) / 1000 > 16
}
/// Left, top, right, and bottom of everything that differs between two pictures.
pub fn changed(a: &RgbImage, b: &RgbImage) -> Option<(u32, u32, u32, u32)> {
    if a.dimensions() != b.dimensions() {
        return Some((0, 0, b.width(), b.height()));
    }
    let wide = a.width() as usize * 3;
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for (y, (p, q)) in a.as_raw().chunks(wide).zip(b.as_raw().chunks(wide)).enumerate().filter(|(_, (p, q))| p != q) {
        for (x, _) in p.chunks(3).zip(q.chunks(3)).enumerate().filter(|(_, (p, q))| off(p, q)) {
            let (x, y) = (x as u32, y as u32);
            let f = found.get_or_insert((x, y, x, y));
            *f = (f.0.min(x), f.1, f.2.max(x), y);
        }
    }
    found.map(|f| (f.0, f.1, f.2 + 1, f.3 + 1))
}
/// How much of a picture is different, from 0 to 1.
pub fn share_changed(a: &RgbImage, b: &RgbImage) -> f64 {
    if a.dimensions() != b.dimensions() {
        return 1.0;
    }
    a.as_raw().chunks(3).zip(b.as_raw().chunks(3)).filter(|(p, q)| p != q && off(p, q)).count() as f64 / (a.width() * a.height()) as f64
}

/// Opens one screen, and looks at it.
fn visit(browser: &Browser, job: Job, site: &Site, root: &Path) -> Seen {
    let (screen, o) = (job.screen(), &job.screen().opt);
    let mut page: Page = browser.page(looks(job.engine, job.size, o.dark));
    page.first(SEED);
    let (wrong, files): (Arc<Mutex<Vec<String>>>, Arc<Mutex<BTreeSet<String>>>) = Default::default();
    let (w, f, base, missing) = (wrong.clone(), files.clone(), site.base.clone(), o.missing);
    page.listen(move |what, said| match what {
        "pageError" => {
            let why = said.at("error").at("error").text("message", "unknown");
            // Safari calls it an access error when you leave a page that is still loading a file. The files are all on this server, so it can't be a real one.
            if !(why.contains(base.trim_start_matches("http://").trim_end_matches('/')) && why.trim_end().ends_with("due to access control checks.")) {
                w.lock().unwrap().push(format!("script error: {why}"));
            }
        }
        "request" => {
            let request = Page::facts(said.at("request"));
            if let Some(path) = request.text("url", "").strip_prefix(&base) {
                f.lock().unwrap().insert(path.split(['?', '#']).next().unwrap().into());
            }
        }
        "response" => {
            let r = Page::facts(said.at("response"));
            let status = r.num("status", 0).int();
            if status >= 400 && !(missing && Page::facts(r.at("request")).yes("isNavigationRequest")) {
                w.lock().unwrap().push(format!("{status}: {}", r.text("url", "").trim_start_matches(&base)));
            }
        }
        _ => {}
    });
    page.wait(30_000); // sliding 1,700 words past takes WebKit on GitHub more than 10 seconds, and once took more than 15
    let done = attempt(|| {
        page.goto(&format!("{}{}", site.base, screen.path));
        settle(&page);
        let mut said = screen.visit.map_or(vec![], |f| f(&At { page: &page, size: job.size, base: &site.base, root }));
        settle(&page);
        said.extend(rules(&page));
        said
    });
    let shot = attempt(|| {
        page.still(); // the rules saw it moving; the picture holds still
        page.pause(if screen.name.contains("Front") { 700 } else { 100 });
        picture(&page.shot(o.full, ""))
    });
    drop(attempt(|| page.close()));
    let mut wrong = wrong.lock().unwrap().clone();
    match done {
        Ok(said) => wrong.extend(said),
        Err(why) => wrong.push(format!("could not finish: {}", why.lines().next().unwrap_or(""))),
    }
    let shot = shot.unwrap_or_else(|why| {
        wrong.push(format!("no picture: {}", why.lines().next().unwrap_or("")));
        RgbImage::new(10, 10)
    });
    let files = files.lock().unwrap().clone();
    Seen { shots: vec![Arc::new(shot)], wrong: crate::check::once(wrong), files }
}

/// Whether one screen of a site that is built says all of this is wrong, at some size, and what it did say.
pub fn finds(browser: &Browser, name: &str, folder: &Path, root: &Path, enough: impl Fn(&str) -> bool) -> String {
    let (site, mut said) = (Site::of(folder), String::new());
    let some: Vec<Job> = every_job().into_iter().filter(|j| j.engine == "chromium" && j.screen().name == name).collect();
    assert!(!some.is_empty(), "there is no screen {name}");
    for job in some {
        for w in visit(browser, job, &site, root).wrong {
            said += &format!("{}: {w}\n", job.said());
        }
        if enough(&said) {
            break;
        }
    }
    said
}

/// The screens that were opened before: a small file for each time, and its pictures beside it.
struct Kept {
    folder: PathBuf,
    how: String,
    used: Mutex<HashSet<String>>,
}
impl Kept {
    fn name(&self, job: Job, files: &BTreeMap<String, String>) -> String {
        let mut h = sha2::Sha256::new();
        h.update(&self.how);
        files.iter().for_each(|(f, p)| h.update(format!("{f} {p}\n")));
        format!("{}.{}", job.file(), hex(&h.finalize()[..6]))
    }
    /// What this screen of this site looked like, when all its files are still the same.
    fn find(&self, job: Job, site: &Site, pictures: bool) -> Option<Seen> {
        let start = job.file() + ".";
        let all = std::fs::read_dir(&self.folder).ok()?;
        for name in all.flatten().filter_map(|f| f.file_name().into_string().ok()).filter(|n| n.starts_with(&start) && n.ends_with(".json")) {
            let said = parse_json(&std::fs::read_to_string(self.folder.join(&name)).ok()?);
            let files: BTreeMap<String, String> = said.at("files").map().iter().map(|(f, p)| (f.clone(), p.s().into())).collect();
            if !said.is("how", &self.how) || files.is_empty() || files.iter().any(|(f, p)| site.print(f) != *p) {
                continue;
            }
            let base = name.trim_end_matches(".json");
            let shots: Vec<_> = (1..=2).filter_map(|k| std::fs::read(self.folder.join(format!("{base}.{k}.png"))).ok()).map(|p| Arc::new(picture(&p))).collect();
            if pictures && shots.is_empty() {
                continue;
            }
            self.used.lock().unwrap().insert(base.into());
            return Some(Seen { shots, wrong: vec![], files: files.into_keys().collect() });
        }
        None
    }
    /// A screen with something wrong is not kept: it is opened again the next time.
    fn save(&self, job: Job, site: &Site, seen: &Seen, pictures: bool) {
        if !seen.wrong.is_empty() {
            return;
        }
        let files: BTreeMap<String, String> = seen.files.iter().map(|f| (f.clone(), site.print(f))).collect();
        let base = self.name(job, &files);
        for (k, shot) in seen.shots.iter().enumerate().filter(|_| pictures) {
            save(self.folder.join(format!("{base}.{}.png", k + 1)), &png(shot));
        }
        let said = obj! {"how": &self.how, "files": Val::Map(files.into_iter().map(|(f, p)| (f, Val::Str(p))).collect())};
        save(self.folder.join(format!("{base}.json")), said.json().as_bytes());
        self.used.lock().unwrap().insert(base);
    }
    /// Takes away what this run did not need.
    fn tidy(&self) {
        let used = self.used.lock().unwrap();
        for f in names(&self.folder, "") {
            if !used.contains(f.split('.').take(2).collect::<Vec<_>>().join(".").as_str()) {
                drop(std::fs::remove_file(self.folder.join(f)));
            }
        }
    }
}

struct Looked {
    job: Job,
    shot: Option<Arc<RgbImage>>,
    before: Option<Arc<RgbImage>>,
    wrong: Vec<String>,
}

/// Looks at one screen now and, given the old site, as it was before.
fn look(browser: &Browser, job: Job, new: &Site, old: Option<&Site>, kept: &Kept, root: &Path, pictures: bool) -> Looked {
    let (t, mut opened) = (Instant::now(), 0);
    let mut open = |site: &Site| {
        opened += 1;
        visit(browser, job, site, root)
    };
    let fresh = |seen: &Seen, site: &Site| kept.save(job, site, seen, pictures);
    let (known, mut now) = match kept.find(job, new, pictures) {
        Some(seen) => (true, seen),
        None => (false, open(new)),
    };
    let mut before = None;
    if let Some(old) = old.filter(|_| pictures) {
        let (had, mut was) = match kept.find(job, old, true) {
            Some(seen) => (true, seen),
            None => (false, open(old)),
        };
        let same = |a: &[Arc<RgbImage>], b: &[Arc<RgbImage>]| a.iter().any(|x| b.iter().any(|y| changed(x, y).is_none()));
        let differ = |a: &[Arc<RgbImage>], b: &[Arc<RgbImage>]| a.iter().all(|x| b.iter().all(|y| share_changed(x, y) > CLEAR));
        if !same(&was.shots, &now.shots) && !differ(&was.shots, &now.shots) {
            // The browser now and then draws the same page slightly differently. A real change shows up every time, so look again.
            if now.shots.len() < 2 {
                now.shots.push(open(new).shots[0].clone());
            }
            if was.shots.len() < 2 && !same(&was.shots, &now.shots) {
                was.shots.push(open(old).shots[0].clone());
            }
        }
        before = Some(if same(&was.shots, &now.shots) { now.shots[0].clone() } else { was.shots[0].clone() });
        if !had || was.shots.len() > 1 {
            was.wrong.clear(); // what was wrong on the old site is no news
            fresh(&was, old);
        }
    }
    if !known || now.shots.len() > 1 {
        fresh(&now, new);
    }
    if opened > 0 {
        println!("{:5.1} s  {}{}", t.elapsed().as_secs_f64(), job.said(), if opened > 1 { format!(", {opened} times") } else { String::new() });
    }
    Looked { job, shot: now.shots.into_iter().next().filter(|_| pictures), before, wrong: now.wrong }
}

/// The jobs for one of several computers: the slowest first, each to the computer with the least to do.
fn share(mut jobs: Vec<Job>, which: usize, count: usize) -> Vec<Job> {
    jobs.sort_by_key(|j| std::cmp::Reverse(j.screen().opt.cost));
    let mut loads: Vec<(u32, Vec<Job>)> = vec![Default::default(); count];
    for j in jobs {
        let least = (0..count).min_by_key(|k| loads[*k].0).unwrap();
        loads[least].0 += j.screen().opt.cost;
        loads[least].1.push(j);
    }
    loads.swap_remove(which - 1).1
}

fn build(root: &Path, out: &Path) -> Arc<Site> {
    site::build(root, &Options { version: version(root), apkg: String::new(), out: out.into() });
    Site::of(out)
}

pub struct Asked {
    pub against: String,
    pub browsers: Vec<String>,
    pub only: Vec<String>,
    pub shard: Option<(usize, usize)>,
    pub merge: Option<PathBuf>,
    pub out: PathBuf,
    /// A site that is already built, instead of building one
    pub site: Option<PathBuf>,
}

fn open_all(root: &Path, a: &Asked, tmp: &Path) -> Vec<Looked> {
    let wanted: Vec<Job> = every_job().into_iter().filter(|j| a.browsers.iter().any(|b| b == j.engine) && (a.only.is_empty() || a.only.iter().any(|n| n == j.screen().name))).collect();
    assert!(!wanted.is_empty(), "there is no such screen: {:?}", a.only);
    let t = Instant::now();
    let (new, old) = std::thread::scope(|s| {
        let new = s.spawn(|| match &a.site {
            Some(folder) => Site::of(folder),
            None => build(root, &tmp.join("new")),
        });
        let old = s.spawn(|| {
            (!a.against.is_empty()).then(|| {
                let tree = tmp.join("tree");
                crate::check::git(root, &["worktree", "add", "--quiet", "--detach", tree.to_str().unwrap(), &a.against]);
                crate::publish::complete(root, &tree);
                let site = attempt(|| build(&tree, &tmp.join("old")));
                crate::check::git(root, &["worktree", "remove", "--force", tree.to_str().unwrap()]);
                site.unwrap_or_else(|e| panic!("{e}"))
            })
        });
        (new.join().unwrap(), old.join().unwrap())
    });
    println!("{:5.1} s  to build the site{}", t.elapsed().as_secs_f64(), if old.is_some() { " and the old one" } else { "" });
    let mut out = vec![];
    for (engine, _) in ENGINES.iter().filter(|e| wanted.iter().any(|j| j.engine == e.0)) {
        let (which, count) = a.shard.unwrap_or((1, 1));
        let jobs = share(wanted.iter().filter(|j| j.engine == *engine).copied().collect(), which, count);
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let workers = (if *engine == "chromium" { 3 * cores } else { cores }).min(jobs.len()); // Chrome mostly waits, while WebKit keeps a processor core busy
        let first = Browser::launch(engine, &[]);
        let fonts = std::process::Command::new("fc-list").output().map(|o| String::from_utf8_lossy(&o.stdout).lines().collect::<BTreeSet<_>>().into_iter().collect::<String>()).unwrap_or_default();
        let mut how = sha2::Sha256::new();
        for part in [&first.version(), std::env::consts::ARCH, &fonts, CODE] {
            how.update(part);
        }
        let kept = Kept { folder: root.join("target/screens"), how: hex(&how.finalize()[..8]), used: Default::default() };
        std::fs::create_dir_all(&kept.folder).unwrap();
        let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
        std::thread::scope(|s| {
            for k in 0..workers {
                let (next, done, kept, jobs, first, new, old) = (&next, &done, &kept, &jobs, &first, &new, &old);
                s.spawn(move || {
                    let mut own: Option<Browser> = (k == 0).then(|| first.clone());
                    while let Some(&job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let pictures = job.shown() || a.browsers.len() == 1 && a.shard.is_none();
                        // a browser is only started when something has to be opened
                        let ready = kept.find(job, new, pictures).is_some() && (old.is_none() || !pictures || kept.find(job, old.as_ref().unwrap(), true).is_some());
                        if own.is_none() && !ready {
                            own = Some(Browser::launch(engine, &[]));
                        }
                        let r = look(own.as_ref().unwrap_or(first), job, new, old.as_deref(), kept, root, pictures);
                        done.lock().unwrap().push(r);
                    }
                });
            }
        });
        if a.only.is_empty() && a.shard.is_some() {
            kept.tidy();
        }
        let done: Vec<Looked> = done.into_inner().unwrap();
        out.extend(done);
    }
    out
}
/// Everything that decides how a screen is looked at.
const CODE: &str = concat!(
    include_str!("mod.rs"),
    include_str!("visits.rs"),
    include_str!("../browser.rs"),
    include_str!("js/rules.js"),
    include_str!("js/word.js"),
    include_str!("js/watch.js"),
    include_str!("js/switch.js"),
    include_str!("js/rises.js"),
    include_str!("js/first.js"),
    include_str!("js/pull.js"),
    include_str!("js/slide.js"),
    include_str!("js/travelled.js"),
    include_str!("js/card.js"),
    include_str!("js/phrases.js"),
    include_str!("js/settled.js"),
);

/// Results on their way to the computer that makes the report: a line of JSON, and then all the pictures.
fn pack(all: &[Looked]) -> Vec<u8> {
    let (mut list, mut data) = (vec![], vec![]);
    let mut put = |shot: &Option<Arc<RgbImage>>| {
        let p = shot.as_ref().map_or(vec![], |s| png(s));
        data.extend(&p);
        p.len()
    };
    for r in all {
        let same = matches!((&r.shot, &r.before), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
        let (shot, before) = (put(&r.shot), if same { 0 } else { put(&r.before) });
        list.push(obj! {"engine": r.job.engine, "size": r.job.size, "screen": r.job.screen().name, "wrong": r.wrong.clone(), "shot": shot, "before": before, "same": same});
    }
    [Val::List(list).json().into_bytes(), vec![b'\n'], data].concat()
}
fn unpack(file: &[u8]) -> Vec<Looked> {
    let end = file.iter().position(|b| *b == b'\n').unwrap();
    let (list, mut data) = (parse_json(std::str::from_utf8(&file[..end]).unwrap()), &file[end + 1..]);
    let mut get = |n: usize| {
        let (p, rest) = data.split_at(n);
        data = rest;
        (n > 0).then(|| Arc::new(picture(p)))
    };
    let jobs = every_job();
    list.list()
        .iter()
        .map(|r| {
            let job = *jobs.iter().find(|j| r.is("engine", j.engine) && r.is("size", j.size) && r.is("screen", j.screen().name)).unwrap();
            let (shot, before) = (get(r.at("shot").f() as usize), get(r.at("before").f() as usize));
            Looked { job, before: if r.yes("same") { shot.clone() } else { before }, shot, wrong: r.strs("wrong").into_iter().map(String::from).collect() }
        })
        .collect()
}

fn data_uri(shot: &RgbImage) -> String {
    let (w, h) = shot.dimensions();
    let scale = (1440.0 / w as f64).min(20_000.0 / h as f64).min(1.0);
    let small = if scale < 1.0 { Some(image::imageops::thumbnail(shot, (w as f64 * scale) as u32, (h as f64 * scale) as u32)) } else { None };
    let mut jpeg = vec![];
    small.as_ref().unwrap_or(shot).write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)).unwrap();
    format!("data:image/jpeg;base64,{}", base64(&jpeg))
}
pub fn base64(data: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { SIGNS[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
/// The new picture, with a red line around what changed.
fn marked(shot: &RgbImage, at: (u32, u32, u32, u32)) -> RgbImage {
    let mut out = shot.clone();
    let (w, h) = out.dimensions();
    let (x0, y0, x1, y1) = (at.0.saturating_sub(6), at.1.saturating_sub(6), (at.2 + 6).min(w - 1), (at.3 + 6).min(h - 1));
    let thick = (w / 200).max(3);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if x < x0 + thick || x + thick > x1 || y < y0 + thick || y + thick > y1 {
                out.put_pixel(x, y, image::Rgb([0xdc, 0x26, 0x26]));
            }
        }
    }
    out
}

const CSS: &str = "body{margin:0;padding:20px;background:#f3efe8;color:#1c1917;font:16px/1.5 system-ui,sans-serif}h1{margin:0;font-size:26px}h2{margin:36px 0 10px;font-size:21px}h3{margin:20px 0 8px;font-size:17px}
.bad{padding:12px 16px;border-radius:10px;background:#fde2dd}.row{display:flex;flex-wrap:wrap;gap:16px;align-items:flex-start}figure{margin:0}figcaption{font-size:14px;color:#57534e}
img{display:block;max-width:100%;border:1px solid #dcd4c6;border-radius:8px}.Phone{width:230px}.Tablet{width:440px}.Desktop{width:620px}figure{max-width:100%}.tall{max-height:900px;overflow:auto}";

/// The report, and a line for every screen that changed.
fn report(all: &[Looked], faults: &[(String, Vec<String>)], against: bool) -> (String, Vec<String>) {
    use rayon::prelude::*;
    let fig = |size: &str, label: &str, uri: &str| format!(r#"<figure class="{size}"><figcaption>{label}</figcaption><div class="tall"><img src="{uri}" alt=""></div></figure>"#);
    let mut shown: Vec<&Looked> = all.iter().filter(|r| r.shot.is_some()).collect();
    shown.sort_by_key(|r| (r.job.k, SIZES.iter().position(|s| *s == r.job.size)));
    let small: Vec<(String, Option<((u32, u32, u32, u32), String, String)>)> = shown
        .par_iter()
        .map(|r| {
            let shot = r.shot.as_ref().unwrap();
            let at = r.before.as_ref().filter(|b| !Arc::ptr_eq(b, shot)).and_then(|b| changed(b, shot));
            (data_uri(shot), at.map(|at| (at, data_uri(r.before.as_ref().unwrap()), data_uri(&marked(shot, at)))))
        })
        .collect();
    let mut out = vec![format!("<h1>{}</h1>", if faults.is_empty() { "Every layout rule passed".into() } else { format!("Layout problems on {} screens", faults.len()) })];
    if !faults.is_empty() {
        out.push(format!(r#"<ul class="bad">{}</ul>"#, faults.iter().map(|(w, m)| format!("<li><b>{}</b>: {}</li>", esc(w), esc(&m.join("; ")))).collect::<String>()));
    }
    let diffs: Vec<_> = shown.iter().zip(&small).filter_map(|(r, s)| s.1.as_ref().map(|d| (r.job, d))).collect();
    if against {
        out.push(format!("<p>{} of {} pictures look different from before this change.</p>", diffs.len(), shown.len()));
    }
    if !diffs.is_empty() {
        out.push("<h2>Changed: before, then after</h2><p>The red box is around what changed.</p>".into());
    }
    for (job, (_, old, new)) in &diffs {
        out.push(format!("<h3>{}, {}</h3><div class='row'>{}{}</div>", job.screen().name, job.size.to_lowercase(), fig(job.size, "Before", old), fig(job.size, "After", new)));
    }
    out.push("<section><h2>Every screen</h2>".into());
    for (k, s) in SCREENS.iter().enumerate() {
        let row: String = shown.iter().zip(&small).filter(|(r, _)| r.job.k == k).map(|(r, s)| fig(r.job.size, r.job.size, &s.0)).collect();
        if !row.is_empty() {
            out.push(format!("<h3>{}</h3><div class='row'>{row}</div>", s.name));
        }
    }
    let html = format!(r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Site check</title><style>{CSS}</style>{}</section>"#, out.join("\n"));
    let lines = diffs.iter().map(|(j, ((x0, y0, x1, y1), ..))| format!("{}, {} (from {x0},{y0} to {x1},{y1})", j.screen().name, j.size.to_lowercase())).collect();
    (html, lines)
}

/// Opens every screen that is asked for, and makes the report. False when a rule is broken.
pub fn run(root: &Path, a: &Asked) -> bool {
    std::fs::create_dir_all(&a.out).unwrap();
    for name in &a.only {
        assert!(SCREENS.iter().any(|s| s.name == name), "there is no screen {name}. There are:\n{}", SCREENS.iter().map(|s| s.name).collect::<Vec<_>>().join("\n"));
    }
    let tmp = std::env::temp_dir().join(format!("speak-screens-{}", std::process::id()));
    let mut all = match &a.merge {
        Some(folder) => parts(folder).iter().flat_map(|f| unpack(&std::fs::read(f).unwrap())).collect(),
        None => open_all(root, a, &tmp),
    };
    drop(std::fs::remove_dir_all(&tmp));
    if let Some((which, _)) = a.shard {
        save(a.out.join(format!("{}-{which}.part", a.browsers[0])), &pack(&all));
    }
    let order = every_job();
    all.sort_by_key(|r| order.iter().position(|j| *j == r.job));
    let mut faults: Vec<(String, Vec<String>)> = vec![];
    for r in all.iter().filter(|r| !r.wrong.is_empty()) {
        let mut wrong: Vec<String> = r.wrong.iter().take(MOST).cloned().collect();
        if r.wrong.len() > MOST {
            wrong.push(format!("and {} more", r.wrong.len() - MOST));
        }
        println!("FAIL {}{}", r.job.said(), wrong.iter().map(|w| format!("\n       {w}")).collect::<String>());
        faults.push((r.job.said(), wrong));
    }
    if a.shard.is_some() {
        println!("{} screens, {} with something wrong", all.len(), faults.len());
        return faults.is_empty();
    }
    if a.merge.is_some() {
        // a computer that never finished must not look like a pass
        let seen: HashSet<Job> = all.iter().map(|r| r.job).collect();
        faults.extend(order.iter().filter(|j| !seen.contains(j)).map(|j| (j.said(), vec!["was not checked".into()])));
    }
    let against = !a.against.is_empty() || a.merge.is_some();
    let (html, diffs) = report(&all, &faults, against);
    let path = a.out.join("report.html");
    save(path.clone(), html.as_bytes());
    // The report as one picture, to post where a person will see it. With changes to show, it leaves out the rest.
    let browser = Browser::launch("chromium", &[]);
    let page = browser.page(obj! {"viewport": obj! {"width": 1400, "height": 900}});
    page.goto(&format!("file://{}", path.canonicalize().unwrap().display()));
    if !diffs.is_empty() {
        page.style("section{display:none}");
    }
    save(a.out.join("report.png"), &page.shot(true, ""));
    browser.close();
    let mut lines = vec![if faults.is_empty() { "Every layout rule passed.".into() } else { format!("Layout problems on {} screens.", faults.len()) }];
    lines.extend(faults.iter().map(|(w, m)| format!("- {w}: {}", m.join("; "))));
    if against {
        lines.push(format!("\n{} of {} pictures look different from before this change.", diffs.len(), all.iter().filter(|r| r.shot.is_some()).count()));
        lines.extend(diffs.iter().map(|d| format!("- {d}")));
    }
    println!("\n{}\nPictures: {}", lines.join("\n"), path.display());
    if let Some(f) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        use std::io::Write;
        writeln!(std::fs::OpenOptions::new().append(true).create(true).open(f).unwrap(), "{}", lines.join("\n").replace('<', "&lt;")).unwrap();
    }
    faults.is_empty()
}

/// Every .part in a folder, however deep.
fn parts(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())).map(|f| f.unwrap().path());
    all.flat_map(|p| if p.is_dir() { parts(&p) } else if p.extension().is_some_and(|e| e == "part") { vec![p] } else { vec![] }).collect()
}
