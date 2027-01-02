//! Checks what could get stuck on the device of a visitor. A service worker (site/sw.js) stays in a browser until that browser fetches the next one, and
//! nobody can take it back. `speak app` tries all this in a browser; here are the rules that keep the way back open.
//!
//!   address   every browser asks for the next one at the address of the last one, so it is always sw.js, for the whole site, and never from a cache
//!   way out   sw-off.js deletes everything that sw.js and app.js save, then itself, and answers no requests
//!   gate      no workflow publishes the website before `speak app` has passed. Only turning it off needs no permission
use super::*;
use crate::rx;

fn address(d: &Deck, put: &mut dyn FnMut(String)) {
    let mut n = 0;
    for f in crate::words::names(&d.root.join("site"), "") {
        let Some(text) = [".js", ".html"].iter().any(|e| f.ends_with(e)).then(|| d.read(&format!("site/{f}"))).flatten() else { continue };
        for m in rx!(r"serviceWorker(?:\?)?\.register\((.*)").captures_iter(&text) {
            n += 1;
            let how = m.unwrap()[1].to_string();
            if !has(rx!(r#"^(?:ROOT \+ "sw\.js"|new URL\("sw\.js", root\)), \{ updateViaCache: "none" \}\)"#), &how) {
                put(format!("site/{f} starts a service worker in another way than sw.js at the top of the site, with only updateViaCache: \"none\": {}", start(&how, 80)));
            }
        }
    }
    if n == 0 {
        put("nothing starts sw.js any more. Turn it off in site/offline.yaml instead, or everybody keeps the last one".into());
    }
    let build = d.read("src/site.rs").unwrap();
    if !build.contains("files.todo.push((\"sw.js\".into(), sw.") {
        put("src/site.rs no longer publishes sw.js at its own address: every browser would keep the last one".into());
    }
}

fn way_out(d: &Deck, put: &mut dyn FnMut(String)) {
    let code = |f: &str| rx!(r"(?s)/\*.*?\*/|(?m)//[^\n]*$").replace_all(&d.read(&format!("site/{f}")).unwrap(), "").into_owned();
    let off = code("sw-off.js");
    if has(rx!(r"fetch|importScripts|respondWith"), &off) {
        put("sw-off.js answers requests or needs another file: it has to work when everything else is broken".into());
    }
    for part in ["skipWaiting()", "caches.delete(", "registration.unregister()"] {
        if !off.contains(part) {
            put(format!("sw-off.js no longer does {part}"));
        }
    }
    // what is saved has a name that the off switch knows
    for f in ["sw.js", "app.js", "library.js", "changes.js"] {
        let text = code(f);
        for m in rx!(r"caches\.open\(([^)]*)\)").captures_iter(&text) {
            let name = m.unwrap()[1].trim().to_string();
            let name = match rx!(r"^\w+$").is_match(&name).unwrap() {
                true => re(&format!(r#"\b{name} = ("[^"]*")"#)).captures(&text).unwrap().map_or(String::new(), |m| m[1].to_string()),
                false => name,
            };
            if !name.starts_with("\"se-") && !(name.len() > 2 && off.contains(&name)) {
                put(format!("site/{f} saves something under {name}, which sw-off.js does not delete"));
            }
        }
    }
}

fn gate(d: &Deck, put: &mut dyn FnMut(String)) {
    for f in crate::words::names(&d.root.join(".github/workflows"), ".yml") {
        let text = d.read(&format!(".github/workflows/{f}")).unwrap();
        let text = rx!(r"(?m)^\s*#.*$").replace_all(&text, "").into_owned();
        let Some(at) = text.find("actions/deploy-pages@") else { continue };
        let step = re(r#"(?m)^      - name: [^\n]+\n        run: \|\n          if grep -qx "offline: off" site/offline\.yaml; then exit 0; fi\n          target/release/speak app chromium --against HEAD\^1$"#);
        if !has(&step, &text[..at]) || text.contains("continue-on-error") {
            put(format!("{f} publishes the website without `speak app` right before it, which stops a faulty service worker"));
        }
    }
}

pub fn check(d: &Deck) -> Said {
    let mut wrong = vec![];
    for (name, rule) in [("address", address as fn(&Deck, &mut dyn FnMut(String))), ("way out", way_out), ("gate", gate)] {
        rule(d, &mut |what| wrong.push(format!("{name}: {what}")));
    }
    Said { sum: if wrong.is_empty() { "nothing can get stuck on a visitor's device".into() } else { format!("{} things could get stuck on a visitor's device", wrong.len()) }, wrong }
}
