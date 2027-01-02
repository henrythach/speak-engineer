//! Checks what could get stuck on the device of a visitor. A service worker (site/sw.js) stays in a browser until that browser fetches the next one, and
//! nobody can take it back. `speak app` tries all this in a browser; here are the rules that keep the way back open.
//!
//!   address   every browser asks for the next one at the address of the last one, so it is always sw.js, for the whole site, and never from a cache
//!   way out   sw-off.js is the one that was tried, and it knows every name under which the site saves something
//!   gate      one workflow publishes the website, and only after `speak app` has tried what it publishes. Turning it off needs no browser
use super::*;
use crate::rx;
use crate::val::Val;

/// Where the site is. A browser looks there for the next service worker, and does not follow when it moves.
const PLACE: [(&str, &str); 3] = [("src/site.rs", r#"const SITE_URL: &str = "https://henrythach.com/speak-engineer/";"#), ("src/site.rs", r#"const BASE: &str = "/speak-engineer/";"#), ("src/site.rs", r#""id" => "/speak-engineer/","#)];
/// The off switch as `speak app` has tried it. After a change, run `speak app` in both browsers, and then put the new one here.
const OFF: &str = "ea1358ff7f";

fn code(d: &Deck, f: &str) -> String {
    rx!(r"(?s)/\*.*?\*/|(?m)(?<!:)//[^\n]*$").replace_all(&d.read(&format!("site/{f}")).unwrap(), "").into_owned()
}
/// The scripts and pages of the site.
fn scripts(d: &Deck) -> Vec<(String, String)> {
    let mut all: Vec<String> = git(&d.root, &["ls-files", "-co", "--exclude-standard", "site/*.js", "site/*.html"]).lines().filter(|f| d.root.join(f).exists()).map(|f| f.trim_start_matches("site/").into()).collect();
    all.sort();
    all.dedup();
    all.into_iter().map(|f| (f.clone(), code(d, &f))).collect()
}

fn address(d: &Deck, put: &mut dyn FnMut(String)) {
    let mut n = 0;
    for (f, text) in scripts(d) {
        let known = rx!(r#""serviceWorker" in navigator|navigator\.serviceWorker\.getRegistration\(root\)|navigator\.serviceWorker\.controller\?\.scriptURL === |navigator\.serviceWorker\??\.register\((?:ROOT \+ "sw\.js"|new URL\("sw\.js", root\)), \{ updateViaCache: "none" \}\)"#);
        n += known.find_iter(&text).filter(|m| m.as_ref().unwrap().as_str().contains("register")).count();
        if known.replace_all(&text, "").contains("serviceWorker") {
            put(format!("site/{f} uses serviceWorker in another way than to start sw.js, at the top of the site, with only updateViaCache: \"none\""));
        }
    }
    if n == 0 {
        put("nothing starts sw.js any more. Turn it off in site/offline.yaml instead, or everybody keeps the last one".into());
    }
    if !d.read("src/site.rs").unwrap().contains("files.todo.push((\"sw.js\".into(), sw.") {
        put("src/site.rs no longer publishes sw.js at its own address: every browser would keep the last one".into());
    }
    for (f, line) in PLACE {
        if !d.read(f).unwrap().contains(line) {
            put(format!("{f} no longer has {line} A service worker does not move along with the site: first publish `offline: off` at the old address, and leave it there for some months"));
        }
    }
}

fn way_out(d: &Deck, put: &mut dyn FnMut(String)) {
    let off = d.read("site/sw-off.js").unwrap();
    let now = text::fingerprint(off.as_bytes());
    if now != OFF {
        put(format!("site/sw-off.js changed. Run `speak app` in both browsers, and then write {now} in src/check/offline.rs"));
    }
    for (f, text) in scripts(d) {
        for m in rx!(r"caches\.open\(([^)]*)\)").captures_iter(&text) {
            let name = m.unwrap()[1].trim().to_string();
            let name = if has(rx!(r"^\w+$"), &name) { re(&format!(r#"\b{name} = ("[^"]*")"#)).captures(&text).unwrap().map_or(name, |m| m[1].to_string()) } else { name };
            if !["\"speak-engineer-__BUILD__\"", "\"speak-engineer-app\""].contains(&name.as_str()) {
                put(format!("site/{f} saves something under {name}, which sw-off.js does not delete"));
            }
        }
    }
}

const TRY: &str = "target/release/speak check offline\nif grep -qx \"offline: off\" site/offline.yaml; then exit 0; fi\ntarget/release/speak app webkit chromium --against HEAD^1 --site site/_site\n";
fn gate(d: &Deck, put: &mut dyn FnMut(String)) {
    let mut who = vec![];
    for f in git(&d.root, &["ls-files", "-co", "--exclude-standard", ".github"]).lines().filter(|f| f.ends_with(".yml") || f.ends_with(".yaml")) {
        let Some(text) = d.read(f) else { continue };
        let text = rx!(r"(?m)^\s*#.*$").replace_all(&text, "").into_owned();
        who.extend(text.matches("deploy-pages@").map(|_| f.to_string()));
        if has(rx!(r"gh-pages|pages/deployments|pages/builds"), &text) {
            put(format!("{f} publishes a website in another way than pages.yml, which tries it first"));
        }
    }
    if who != [".github/workflows/pages.yml"] {
        put(format!("only .github/workflows/pages.yml may publish the website, once, and not: {}", who.join(", ")));
        return;
    }
    let all = crate::val::parse_yaml(&d.read(".github/workflows/pages.yml").unwrap(), "pages.yml");
    let only = |s: &Val, keys: &[&str]| s.map().iter().all(|(k, _)| keys.contains(&k.as_str()));
    for (_, job) in all.at("jobs").map() {
        let steps = job.at("steps").list();
        let Some(out) = steps.iter().position(|s| s.text("uses", "").contains("deploy-pages@")) else { continue };
        let tried = steps[..out].iter().any(|s| only(s, &["name", "run"]) && s.text("run", "").trim() == TRY.trim());
        let bound = !all.has("defaults") && only(&steps[out], &["id", "uses", "with"]) && !job.has("continue-on-error") && !job.has("defaults");
        if !tried || !bound {
            put(format!("pages.yml has to run exactly this before it publishes, and stop when it fails, without an `if` on either step:\n{TRY}"));
        }
    }
    let all = crate::val::parse_yaml(&d.read(".github/workflows/check.yml").unwrap(), "check.yml");
    if all.at("jobs").at("app").has("if") || all.at("jobs").at("app").has("continue-on-error") || !all.at("jobs").at("app").at("steps").list().iter().any(|s| only(s, &["name", "run"]) && s.text("run", "") == "target/release/speak app ${{ matrix.browser }} --against \"$AGAINST\"") {
        put("the job app in check.yml has to run `speak app` in each browser, and nothing else in that step".into());
    }
    let browsers = all.at("jobs").at("app").at("strategy").at("matrix").strs("browser");
    for b in ["webkit", "chromium", "firefox"] {
        if !browsers.iter().any(|x| *x == b) {
            put(format!("check.yml no longer tries the service worker in {b}"));
        }
    }
}

pub fn check(d: &Deck) -> Said {
    let mut wrong = vec![];
    // when it is off, nothing but a broken off switch may be in the way
    let off = d.read("site/offline.yaml").unwrap().lines().any(|l| l == "offline: off");
    let rules = [("way out", way_out as fn(&Deck, &mut dyn FnMut(String))), ("address", address), ("gate", gate)];
    for (name, rule) in &rules[..if off { 1 } else { 3 }] {
        rule(d, &mut |what| wrong.push(format!("{name}: {what}")));
    }
    Said { sum: if wrong.is_empty() { "nothing can get stuck on a visitor's device".into() } else { format!("{} things could get stuck on a visitor's device", wrong.len()) }, wrong }
}
