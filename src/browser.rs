//! Drives Chrome, Safari's engine (WebKit), and Firefox for the checks and for everything that has to be photographed.
//!
//! Playwright does the real work: it starts the browsers and knows phones and tablets. It comes with a program that takes its commands as JSON over a pipe,
//! which is how its Python version works too. This file speaks that language, and has only the commands that are used here.
//! A command that fails or takes too long stops the work with a `Stop`; `attempt` catches it.
//!
//! It needs Node and `npm install -g playwright@<VERSION>`. `CHROMIUM_PATH` is another Chrome to use than the one that Playwright installs.
use crate::val::{Num, Val, parse_json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// What a failed command stops with.
pub struct Stop(pub String);
pub fn attempt<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|e| match e.downcast::<Stop>() {
        Ok(stop) => stop.0,
        Err(e) => resume_unwind(e),
    })
}
pub fn stop(why: impl Into<String>) -> ! {
    resume_unwind(Box::new(Stop(why.into())))
}

/// `{key: value, ...}` for a command.
#[macro_export]
macro_rules! obj {
    ($($k:literal : $v:expr),* $(,)?) => { $crate::val::Val::Map(vec![$(($k.to_string(), $crate::browser::v($v))),*]) };
}
pub fn v(x: impl Into<Arg>) -> Val {
    x.into().0
}
pub struct Arg(pub Val);
macro_rules! args {
    ($($t:ty => |$x:ident| $e:expr),* $(,)?) => { $(impl From<$t> for Arg { fn from($x: $t) -> Arg { Arg($e) } })* };
}
args! {
    () => |_x| Val::Null, bool => |x| Val::Bool(x), i32 => |x| Val::Num(Num::I(x as i64)), i64 => |x| Val::Num(Num::I(x)), usize => |x| Val::Num(Num::I(x as i64)),
    f64 => |x| Val::Num(Num::F(x)), &str => |x| Val::Str(x.into()), String => |x| Val::Str(x), &String => |x| Val::Str(x.clone()), Val => |x| x, &Val => |x| x.clone(),
}
impl<T: Into<Arg>> From<Vec<T>> for Arg {
    fn from(x: Vec<T>) -> Arg {
        Arg(Val::List(x.into_iter().map(v).collect()))
    }
}

/// A value as it goes to a page, and comes back from it.
fn pack(x: &Val) -> Val {
    match x {
        Val::Null => obj! {"v": "null"},
        Val::Bool(b) => obj! {"b": *b},
        Val::Num(n) => obj! {"n": Val::Num(*n)},
        Val::Str(s) => obj! {"s": s},
        Val::List(l) => obj! {"a": Val::List(l.iter().map(pack).collect()), "id": 1},
        Val::Map(m) => obj! {"o": Val::List(m.iter().map(|(k, x)| obj! {"k": k, "v": pack(x)}).collect()), "id": 1},
    }
}
fn unpack(x: &Val) -> Val {
    let Some((k, x)) = x.map().iter().find(|(k, _)| k != "id") else { return Val::Null };
    match k.as_str() {
        "v" => match x.s() {
            "Infinity" => v(f64::INFINITY),
            "-Infinity" => v(f64::NEG_INFINITY),
            "NaN" => v(f64::NAN),
            "-0" => v(0),
            _ => Val::Null,
        },
        "a" => Val::List(x.list().iter().map(unpack).collect()),
        "o" => Val::Map(x.list().iter().map(|e| (e.at("k").s().into(), unpack(e.at("v")))).collect()),
        "ref" => stop("a page gave the same thing twice"),
        _ => x.clone(),
    }
}

type Answer = Result<Val, String>;
type Listener = Arc<dyn Fn(&str, &Val) + Send + Sync>;
struct Driver {
    to: Mutex<ChildStdin>,
    next: AtomicI64,
    wait: Mutex<HashMap<i64, Sender<Answer>>>,
    /// What Playwright made: its first facts, by its name
    made: Mutex<HashMap<String, Val>>,
    hear: Mutex<HashMap<String, Listener>>,
    _child: Child,
}
const SLOW: i64 = 30_000; // ms

impl Driver {
    fn post(&self, who: &str, what: &str, params: Val, timeout: i64) -> i64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let said = obj! {"id": id, "guid": who, "method": what, "params": params, "metadata": obj! {"wallTime": 0, "apiName": "", "internal": true, "timeout": timeout}}.json();
        let mut to = self.to.lock().unwrap();
        let sent = to.write_all(&(said.len() as u32).to_le_bytes()).and_then(|_| to.write_all(said.as_bytes())).and_then(|_| to.flush());
        drop(to);
        sent.unwrap_or_else(|e| stop(format!("Playwright is gone: {e}")));
        id
    }
    /// Sends a command without waiting for what it gives.
    fn tell(&self, who: &str, what: &str, params: Val) {
        self.post(who, what, params, SLOW);
    }
    fn ask(&self, who: &str, what: &str, params: Val, timeout: i64) -> Val {
        let (tx, rx) = channel();
        // the answer can't come before its place is ready
        let id = {
            let mut wait = self.wait.lock().unwrap();
            let id = self.post(who, what, params, timeout);
            wait.insert(id, tx);
            id
        };
        match rx.recv_timeout(Duration::from_millis(timeout as u64 + 60_000)) {
            Ok(Ok(said)) => said,
            Ok(Err(why)) => stop(format!("{why} ({what})")),
            Err(_) => {
                self.wait.lock().unwrap().remove(&id);
                stop(format!("{what}: no answer"))
            }
        }
    }
    fn facts(&self, guid: &str) -> Val {
        self.made.lock().unwrap().get(guid).cloned().unwrap_or(Val::Null)
    }
    fn listen(&'static self, mut from: impl Read) {
        let mut size = [0; 4];
        while from.read_exact(&mut size).is_ok() {
            let mut all = vec![0; u32::from_le_bytes(size) as usize];
            if from.read_exact(&mut all).is_err() {
                break;
            }
            // a page can show half a character, which is not text
            let said = parse_json(&String::from_utf8_lossy(&all));
            if let Some(id) = said.get("id") {
                let answer = match said.some("error") {
                    Some(e) => Err(e.at("error").text("message", "unknown").to_string() + &said.at("log").list().iter().take(3).map(|l| format!("\n{l}")).collect::<String>()),
                    None => Ok(said.at("result").clone()),
                };
                if let Some(tx) = self.wait.lock().unwrap().remove(&id.n().int()) {
                    drop(tx.send(answer));
                }
                continue;
            }
            let (who, what, params) = (said.at("guid").s(), said.at("method").s(), said.at("params"));
            match what {
                "__create__" => drop(self.made.lock().unwrap().insert(params.at("guid").s().into(), params.at("initializer").clone())),
                "__dispose__" => drop(self.made.lock().unwrap().remove(who)),
                _ => {
                    let heard = self.hear.lock().unwrap().get(who).cloned();
                    if let Some(f) = heard {
                        f(what, params)
                    }
                }
            }
        }
        self.wait.lock().unwrap().clear();
    }
}

/// Playwright itself, started once.
fn driver() -> &'static Driver {
    static ONE: OnceLock<&'static Driver> = OnceLock::new();
    ONE.get_or_init(|| {
        let find = "const at = p => require.resolve(p); let m; try { m = at('playwright-core/package.json'); } catch { m = require.resolve('playwright-core/package.json', {paths: [at('playwright/package.json')]}); } console.log(require('path').dirname(m));";
        let mut node = Command::new("node");
        if let Ok(all) = Command::new("npm").args(["root", "-g"]).output()
            && std::env::var_os("NODE_PATH").is_none()
        {
            node.env("NODE_PATH", String::from_utf8_lossy(&all.stdout).trim());
        }
        let at = node.args(["-e", find]).output().expect("This needs Node and Playwright: see src/browser.rs");
        assert!(at.status.success(), "Playwright is not installed: npm install -g playwright@{VERSION}\n{}", String::from_utf8_lossy(&at.stderr));
        let folder = String::from_utf8_lossy(&at.stdout).trim().to_string();
        let mut child = Command::new("node").arg(format!("{folder}/cli.js")).arg("run-driver").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (to, from) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let d: &'static Driver = Box::leak(Box::new(Driver { to: Mutex::new(to), next: AtomicI64::new(1), wait: Default::default(), made: Default::default(), hear: Default::default(), _child: child }));
        std::thread::spawn(move || d.listen(std::io::BufReader::with_capacity(1 << 16, from)));
        let started = d.ask("", "initialize", obj! {"sdkLanguage": "python"}, SLOW);
        let facts = d.facts(started.at("playwright").at("guid").s());
        d.made.lock().unwrap().insert("playwright".into(), facts);
        d
    })
}
/// The version of Playwright that the checks are made for. Another one brings other browsers, which draw letters a little differently.
pub const VERSION: &str = "1.63.0";

/// The settings of a phone, a tablet, or a computer, by the name that Playwright has for it.
pub fn device(name: &str) -> Val {
    let d = driver();
    let all: Vec<Val> = d.made.lock().unwrap().values().filter(|x| x.has("deviceDescriptors")).cloned().collect();
    let found = all.iter().flat_map(|x| x.at("deviceDescriptors").list()).find(|x| x.is("name", name)).unwrap_or_else(|| panic!("Playwright has no {name}"));
    Val::Map(found.at("descriptor").map().iter().filter(|(k, _)| k != "defaultBrowserType").cloned().collect())
}

#[derive(Clone)]
pub struct Browser(String);
impl Browser {
    /// `engine`: chromium, webkit, or firefox.
    pub fn launch(engine: &str, args: &[&str]) -> Browser {
        let d = driver();
        let kind = d.facts("playwright").at(engine).at("guid").s().to_string();
        let mut how = obj! {"headless": true, "args": args.to_vec()};
        let own = match engine {
            "chromium" => std::env::var("CHROMIUM_PATH"),
            "webkit" => std::env::var("WEBKIT_PATH"),
            _ => std::env::var("FIREFOX_PATH"),
        };
        if let Ok(path) = own.as_deref().map(v) {
            how = how.with("executablePath", path);
        }
        Browser(d.ask(&kind, "launch", how, 180_000).at("browser").at("guid").s().into())
    }
    pub fn version(&self) -> String {
        driver().facts(&self.0).text("version", "").into()
    }
    /// A page in a window of its own, with nothing remembered. `how`: what Playwright calls the options of a context.
    pub fn page(&self, how: Val) -> Page {
        let d = driver();
        let context = d.ask(&self.0, "newContext", how, SLOW).at("context").at("guid").s().to_string();
        let page = d.ask(&context, "newPage", obj! {}, SLOW).at("page").at("guid").s().to_string();
        let frame = d.facts(&page).at("mainFrame").at("guid").s().to_string();
        Page { page, frame, context, wait: 15_000, routes: Default::default() }
    }
    pub fn close(&self) {
        driver().ask(&self.0, "close", obj! {}, SLOW);
    }
}

/// A request that a page made, which waits for an answer.
#[derive(Clone)]
pub struct Route {
    guid: String,
    pub url: String,
}
impl Route {
    pub fn go_on(&self) {
        driver().tell(&self.guid, "continue", obj! {"isFallback": false});
    }
    pub fn abort(&self) {
        driver().tell(&self.guid, "abort", obj! {"errorCode": "failed"});
    }
    pub fn give(&self, html: &str) {
        driver().tell(&self.guid, "fulfill", obj! {"status": 200, "headers": vec![obj! {"name": "content-type", "value": "text/html; charset=utf-8"}], "body": html, "isBase64": false});
    }
}
type Handler = Arc<dyn Fn(Route) + Send + Sync>;

pub struct Page {
    page: String,
    frame: String,
    context: String,
    wait: i64,
    routes: Arc<Mutex<Vec<(String, regex::Regex, Handler)>>>,
}
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Page {
    /// For how many ms a command may take.
    pub fn wait(&mut self, ms: i64) {
        self.wait = ms;
    }
    fn frame(&self, what: &str, params: Val) -> Val {
        driver().ask(&self.frame, what, params, self.wait)
    }
    fn on_page(&self, what: &str, params: Val) -> Val {
        driver().ask(&self.page, what, params, self.wait)
    }
    /// What the page itself reports: an error in a script, and every file that it asked for (`"pageError"`, `"response"`, `"request"`).
    pub fn listen(&self, f: impl Fn(&str, &Val) + Send + Sync + 'static) {
        let d = driver();
        d.hear.lock().unwrap().insert(self.context.clone(), Arc::new(f));
        for event in ["request", "response"] {
            d.ask(&self.context, "updateSubscription", obj! {"event": event, "enabled": true}, SLOW);
        }
    }
    pub fn facts(guid: &Val) -> Val {
        driver().facts(guid.at("guid").s())
    }
    /// Another tab beside this one, which shares everything that the browser keeps.
    pub fn beside(&self) -> Page {
        let d = driver();
        let page = d.ask(&self.context, "newPage", obj! {}, SLOW).at("page").at("guid").s().to_string();
        let frame = d.facts(&page).at("mainFrame").at("guid").s().to_string();
        Page { page, frame, context: self.context.clone(), wait: 15_000, routes: Default::default() }
    }
    /// Closes only this tab.
    pub fn leave(self) {
        self.on_page("close", obj! {});
    }
    pub fn close(self) {
        let d = driver();
        d.ask(&self.context, "close", obj! {}, SLOW);
        let mut hear = d.hear.lock().unwrap();
        hear.remove(&self.context);
        hear.remove(&self.page);
    }

    // where it is
    pub fn goto(&self, url: &str) {
        self.frame("goto", obj! {"url": url, "waitUntil": "load"});
    }
    /// Does not wait for the files of the page.
    pub fn goto_started(&self, url: &str) {
        self.frame("goto", obj! {"url": url, "waitUntil": "commit"});
    }
    pub fn reload(&self) {
        self.on_page("reload", obj! {"waitUntil": "load"});
    }
    /// Reloads, and does not wait for the files of the page.
    pub fn reload_started(&self) {
        self.on_page("reload", obj! {"waitUntil": "commit"});
    }
    pub fn back(&self) {
        self.on_page("goBack", obj! {"waitUntil": "load"});
    }
    pub fn forward(&self) {
        self.on_page("goForward", obj! {"waitUntil": "load"});
    }
    pub fn url(&self) -> String {
        self.text("location.href")
    }
    pub fn html(&self, html: &str) {
        self.frame("setContent", obj! {"html": html, "waitUntil": "load"});
    }

    // what it says
    pub fn eval(&self, js: &str) -> Val {
        self.with(js, ())
    }
    pub fn with(&self, js: &str, arg: impl Into<Arg>) -> Val {
        unpack(self.frame("evaluateExpression", obj! {"expression": js, "arg": obj! {"value": pack(&v(arg)), "handles": Val::List(vec![])}}).at("value"))
    }
    pub fn is(&self, js: &str) -> bool {
        self.eval(js).truthy()
    }
    pub fn num(&self, js: &str) -> f64 {
        self.eval(js).f()
    }
    pub fn text(&self, js: &str) -> String {
        match self.eval(js) {
            Val::Null => String::new(),
            x => x.to_string(),
        }
    }
    pub fn until(&self, js: &str) {
        self.until_with(js, ())
    }
    pub fn until_with(&self, js: &str, arg: impl Into<Arg>) {
        self.frame("waitForFunction", obj! {"expression": js, "arg": obj! {"value": pack(&v(arg)), "handles": Val::List(vec![])}});
    }
    pub fn pause(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    // its parts
    pub fn count(&self, sel: &str) -> usize {
        self.frame("queryCount", obj! {"selector": sel}).at("value").f() as usize
    }
    pub fn visible(&self, sel: &str) -> bool {
        self.frame("isVisible", obj! {"selector": sel}).at("value").truthy()
    }
    pub fn there(&self, sel: &str) {
        self.frame("waitForSelector", obj! {"selector": sel, "state": "visible"});
    }
    /// Runs `js` with the first part that fits.
    pub fn on(&self, sel: &str, js: &str) -> Val {
        unpack(self.frame("evalOnSelector", obj! {"selector": sel, "strict": false, "expression": js, "arg": obj! {"value": pack(&Val::Null), "handles": Val::List(vec![])}}).at("value"))
    }
    /// Runs `js` with a list of all parts that fit.
    pub fn on_all(&self, sel: &str, js: &str) -> Val {
        unpack(self.frame("evalOnSelectorAll", obj! {"selector": sel, "expression": js, "arg": obj! {"value": pack(&Val::Null), "handles": Val::List(vec![])}}).at("value"))
    }
    pub fn words(&self, sel: &str) -> String {
        self.frame("innerText", obj! {"selector": sel}).at("value").s().into()
    }
    pub fn value(&self, sel: &str) -> String {
        self.frame("inputValue", obj! {"selector": sel}).at("value").s().into()
    }
    pub fn rect(&self, sel: &str) -> Rect {
        self.there(sel);
        let r = self.on(sel, "e => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }");
        let n: Vec<f64> = r.list().iter().map(Val::f).collect();
        Rect { x: n[0], y: n[1], w: n[2], h: n[3] }
    }
    pub fn show(&self, sel: &str) {
        let found = self.frame("waitForSelector", obj! {"selector": sel, "state": "attached"});
        driver().ask(found.at("element").at("guid").s(), "scrollIntoViewIfNeeded", obj! {}, self.wait);
    }

    // what you do there
    pub fn click(&self, sel: &str) {
        self.frame("click", obj! {"selector": sel});
    }
    pub fn hover(&self, sel: &str) {
        self.frame("hover", obj! {"selector": sel});
    }
    pub fn focus(&self, sel: &str) {
        self.frame("focus", obj! {"selector": sel});
    }
    pub fn blur(&self, sel: &str) {
        self.frame("blur", obj! {"selector": sel});
    }
    pub fn fill(&self, sel: &str, text: &str) {
        self.frame("fill", obj! {"selector": sel, "value": text});
    }
    /// Types letter by letter, with this many ms between them.
    pub fn types(&self, sel: &str, text: &str, delay: i64) {
        self.frame("type", obj! {"selector": sel, "text": text, "delay": delay});
    }
    pub fn press(&self, key: &str) {
        self.on_page("keyboardPress", obj! {"key": key});
    }
    pub fn keyboard(&self, text: &str) {
        self.on_page("keyboardType", obj! {"text": text});
    }
    pub fn mouse(&self, x: f64, y: f64) {
        self.on_page("mouseMove", obj! {"x": x, "y": y});
    }
    pub fn mouse_down(&self) {
        self.on_page("mouseDown", obj! {});
    }
    pub fn mouse_up(&self) {
        self.on_page("mouseUp", obj! {});
    }
    pub fn mouse_click(&self, x: f64, y: f64) {
        self.on_page("mouseClick", obj! {"x": x, "y": y});
    }
    pub fn tap(&self, x: f64, y: f64) {
        self.on_page("touchscreenTap", obj! {"x": x, "y": y});
    }

    // how it is
    /// A script that runs before those of the page, from the next page on.
    pub fn first(&self, js: &str) {
        self.on_page("addInitScript", obj! {"source": js});
    }
    pub fn still(&self) {
        self.on_page("emulateMedia", obj! {"reducedMotion": "reduce"});
    }
    pub fn size(&self, w: i64, h: i64) {
        self.on_page("setViewportSize", obj! {"viewportSize": obj! {"width": w, "height": h}});
    }
    pub fn style(&self, css: &str) {
        self.frame("addStyleTag", obj! {"content": css});
    }
    /// A PNG of what is on screen, or of the whole page. `css` counts only for the picture.
    pub fn shot(&self, full: bool, css: &str) -> Vec<u8> {
        let mut how = obj! {"type": "png", "fullPage": full};
        if !css.is_empty() {
            how = how.with("style", v(css));
        }
        unbase64(self.on_page("screenshot", how).at("binary").s())
    }

    /// The same, where the page has no background.
    pub fn shot_clear(&self) -> Vec<u8> {
        unbase64(self.on_page("screenshot", obj! {"type": "png", "omitBackground": true}).at("binary").s())
    }

    /// Lets `f` answer the requests whose address fits `pattern`. The newest one goes first.
    pub fn route(&self, pattern: &str, f: impl Fn(Route) + Send + Sync + 'static) {
        self.routes.lock().unwrap().insert(0, (pattern.into(), regex::Regex::new(pattern).unwrap(), Arc::new(f)));
        let routes = self.routes.clone();
        let hear = move |what: &str, params: &Val| {
            if what != "route" {
                return;
            }
            let guid = params.at("route").at("guid").s().to_string();
            let d = driver();
            let url = d.facts(d.facts(&guid).at("request").at("guid").s()).at("url").s().to_string();
            let found = routes.lock().unwrap().iter().find(|r| r.1.is_match(&url)).map(|r| r.2.clone());
            let route = Route { guid, url };
            match found {
                Some(f) => f(route),
                None => route.go_on(),
            }
        };
        driver().hear.lock().unwrap().insert(self.page.clone(), Arc::new(hear));
        self.patterns();
    }
    pub fn unroute(&self, pattern: &str) {
        self.routes.lock().unwrap().retain(|r| r.0 != pattern);
        self.patterns();
    }
    fn patterns(&self) {
        let all = self.routes.lock().unwrap().iter().map(|r| obj! {"regexSource": &r.0, "regexFlags": ""}).collect();
        self.on_page("setNetworkInterceptionPatterns", obj! {"patterns": Val::List(all)});
    }
}

pub fn unbase64(s: &str) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(s.len() / 4 * 3), 0u32, 0);
    for b in s.bytes() {
        let x = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = bits << 6 | x as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}
