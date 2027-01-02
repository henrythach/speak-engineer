//! What is done on each screen of the website, and what has to be true there. Add a screen to SCREENS when the site gets one.
use crate::browser::{Page, Rect, Route};
use crate::val::Val;
use crate::words::note;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const PHONE: &str = "Phone";
pub const TABLET: &str = "Tablet";
pub const DESKTOP: &str = "Desktop";

/// An open screen.
pub struct At<'a> {
    pub page: &'a Page,
    pub size: &'static str,
    pub base: &'a str,
    pub root: &'a Path,
}
type Said = Vec<String>;
pub type Visit = fn(&At) -> Said;

/// A script from js/, without the comment above it.
macro_rules! js {
    ($name:literal) => {
        bare(include_str!(concat!("js/", $name, ".js")))
    };
}
fn bare(mut js: &str) -> &str {
    while js.starts_with("//") {
        js = js.split_once('\n').unwrap().1;
    }
    js.trim()
}
macro_rules! say {
    ($out:expr, $bad:expr, $($what:tt)*) => { if $bad { $out.push(format!($($what)*)); } };
}

impl At<'_> {
    fn is(&self, size: &str) -> bool {
        self.size == size
    }
    /// Runs a script that returns a list of texts.
    fn list(&self, js: &str) -> Said {
        self.page.eval(js).list().iter().map(Val::to_string).collect()
    }
    fn scroll(&self, y: i64) {
        self.page.eval(&format!("scrollTo(0, {y})"));
        self.page.pause(if y == 6000 { 400 } else { 200 });
    }
    fn path(&self) -> String {
        self.page.text("location.pathname")
    }
    /// The word in the address.
    fn open_word(&self) -> String {
        self.page.text("location.pathname.split('/')[2] || ''")
    }
    fn y(&self) -> f64 {
        self.page.num("scrollY")
    }
    fn settle(&self) {
        settle(self.page);
    }
    fn word(&self) -> Said {
        word(self)
    }
    /// Clicks on the first card that is well under the toolbar.
    fn click_a_card(&self) {
        self.page.on_all("#l-list .it", "l => l.find(i => i.getBoundingClientRect().top > 200).click()");
        self.settle();
    }
}

/// Waits until fonts and the pictures on screen are there, and everything that moves once has finished moving.
pub fn settle(page: &Page) {
    page.until(js!("settled")); // asked on every frame. Asked by the clock, WebKit on a busy computer says that a movement is over before it has drawn its end
    page.pause(150);
}
/// Waits for a slide to end: the page has been still for ten frames. Counted in frames, because a computer without a graphics card draws only a few a second.
fn landed(page: &Page) {
    page.eval("() => new Promise(done => { let last = -1, still = 0; const f = () => { still = scrollY === last ? still + 1 : 0; last = scrollY; still < 10 ? requestAnimationFrame(f) : done(); }; requestAnimationFrame(f); })");
}

fn scrolled(at: &At) -> Said {
    at.page.eval("scrollTo(0, 1500)");
    vec![]
}

fn search(at: &At) -> Said {
    let p = at.page;
    at.scroll(1500);
    p.eval(js!("watch"));
    p.fill("#l-q", "cache");
    p.until("window.watched");
    let moved = p.num("window.moved");
    if moved > 1.0 { vec![format!("the toolbar jumps by {moved:.0}px when you search")] } else { vec![] }
}

/// The X in the search box is there only with something to clear. It brings back the list where it was and keeps the cursor.
fn cleared(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    say!(out, !p.is("document.querySelector('#l-q').matches('form[role=search] input[type=search][name*=search]')"), "nothing tells Safari the search box is a search, so an iPhone offers contacts in it");
    say!(out, p.visible(".wipe"), "the empty search box has an X");
    out.extend(search(at));
    p.blur("#l-q"); // as after scrolling through the results
    p.click(".wipe");
    p.pause(300);
    let state = p.text("[document.querySelector('#l-q').value, document.activeElement.id, scrollY, document.body.classList.contains('searching')].join()");
    say!(out, state != ",l-q,1500,false" || p.visible(".wipe"), "the X did not clear the search: {state}");
    out
}

/// While you type a search, the bar at the bottom is out of the way: an iPhone lifts it above the keyboard. It is back as soon as the keyboard is gone.
fn typing(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let shown = || [".acts", ".acts [data-lucky]", "#l-top"].map(|s| p.visible(s));
    // On a busy computer the page can need longer than usual. What never comes still fails
    let soon = |want: [bool; 3]| {
        (0..30).any(|_| {
            p.pause(100);
            shown() == want
        })
    };
    at.scroll(6000);
    say!(out, !soon([true; 3]), "the bar or the way back to the top is missing before you search");
    p.click("#l-q");
    say!(out, !soon([false; 3]), "the bar or the way back to the top stays above the keyboard while you type");
    p.blur("#l-q");
    say!(out, !soon([true; 3]), "the bar does not come back after you type");
    // Android's Back puts the keyboard away and leaves the cursor in the box. No keyboard here, so say that what you can see gets smaller and larger.
    p.click("#l-q");
    for height in ["innerHeight - 300", "innerHeight"] {
        p.eval(&format!("() => {{ Object.defineProperty(visualViewport, 'height', {{ value: {height}, configurable: true }}); visualViewport.dispatchEvent(new Event('resize')); }}"));
    }
    p.pause(400);
    say!(out, !shown()[0], "the bar does not come back when Android puts the keyboard away");
    p.click("#l-q");
    p.fill("#l-q", "cache");
    p.until("document.body.classList.contains('searching')");
    out
}

/// On a desktop the only result opens beside the list while you type. Elsewhere it waits for Enter, the Go key on a phone.
fn one_result(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.types("#l-q", "hunk", 40);
    p.until("document.querySelector('#l-list section').dataset.k === 'found'");
    at.settle();
    say!(out, !p.is("document.activeElement.id === 'l-q'"), "the search box lost the cursor while typing");
    if at.is(DESKTOP) {
        say!(out, p.text("document.querySelector('#l-pane').dataset.id") != "hunk", "the only result did not open beside the list");
        p.press("Enter");
        at.settle();
        say!(out, p.url().contains('?'), "Enter in the search box reloads the page");
        return out;
    }
    say!(out, p.count("dialog[open]") > 0, "a word opened over the list while typing");
    p.press("Enter");
    at.settle();
    out.extend(at.word());
    out
}

/// Presses keys one after another. Each step is (key, where the cursor should be): a word whose card has it and is open beside the list, "search", or "" for nowhere.
fn keys(at: &At, start: &str, steps: &[(&str, &str)]) -> Said {
    let p = at.page;
    if !start.is_empty() {
        p.types("#l-q", start, 30);
        p.until_with("q => document.querySelector('#l-list section').dataset.k === 'found' && document.querySelector('#l-q').value === q", start);
        at.settle();
    }
    for (key, want) in steps {
        p.press(key);
        p.pause(250);
        at.settle();
        let now = p.eval(
            r##"() => { const a = document.activeElement, c = a.closest(".it"), r = c?.getBoundingClientRect();
            return [c ? c.dataset.id : a.id === "l-q" ? "search" : "", document.querySelector("#l-pane").dataset.id || "", !r || r.top >= document.querySelector("#l-tools").offsetHeight && r.bottom <= innerHeight]; }"##,
        );
        let now = now.list();
        let (here, opened, seen) = (now[0].s(), now[1].s(), now[2].truthy());
        if here != *want || !matches!(*want, "search" | "") && (opened != *want || !seen) {
            return vec![format!("{key} leads to “{here}” with “{opened}” open{}, and not to “{want}”", if seen { "" } else { ", out of sight" })];
        }
    }
    vec![]
}

/// Down goes from the search to the cards. There the arrows, or H J K L, move by position and open each card. /, Escape, or Up from the first row goes back.
fn card_keys(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.focus("#l-q");
    p.until("heard"); // the search phrases, which can change the order of the results
    let steps = [
        ("ArrowDown", "database-index"),
        ("ArrowRight", "index-selectivity"),
        ("ArrowDown", "covering-index"),
        ("ArrowDown", "composite-index"),
        ("ArrowUp", "covering-index"),
        ("h", "partial-index"),
        ("k", "database-index"),
        ("l", "index-selectivity"),
        ("j", "covering-index"),
        ("/", "search"),
        ("Enter", "database-index"),
        ("ArrowUp", "search"),
        ("ArrowDown", "database-index"),
    ];
    out.extend(keys(at, "index", &steps));
    p.press("Tab");
    p.pause(300);
    say!(out, p.text("document.querySelector('#l-pane').dataset.id") != "database-index", "Tab opens a word, and it should only move on to the next link");
    p.focus("#l-q");
    p.keyboard("jk");
    say!(out, p.value("#l-q") != "indexjk", "H, J, K and L do not type in the search box");
    p.fill("#l-q", "index");
    p.until("document.querySelectorAll('#l-list .it').length === 5");
    out.extend(keys(at, "", &[("ArrowDown", "database-index"), ("ArrowRight", "index-selectivity")]));
    out
}

/// Escape takes one step at a time: from a card to the search, then it clears it, then it leaves the box.
fn escape(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let first = p.text("document.querySelector('#l-list .it').dataset.id");
    out.extend(keys(at, "index", &[("ArrowDown", "database-index"), ("Escape", "search")]));
    say!(out, p.value("#l-q") != "index", "Escape on a card clears the search");
    out.extend(keys(at, "", &[("Escape", "search")]));
    say!(out, !p.value("#l-q").is_empty() || p.is("document.body.classList.contains('searching')"), "Escape in the search box does not clear it");
    out.extend(keys(at, "", &[("Escape", "")]));
    p.reload();
    at.settle();
    out.extend(keys(at, "", &[("/", "search"), ("Escape", &first), ("Escape", ""), ("j", "")]));
    out
}

/// The arrows go on through the topics, and Back returns to the list in one step.
fn long_way(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.click("#l-list .it >> nth=1");
    let mut seen: Vec<String> = vec![];
    for _ in 0..24 {
        p.press("ArrowDown");
        p.pause(40);
        seen.push(p.text("(c => { const r = c?.getBoundingClientRect(); return r && r.top >= document.querySelector('#l-tools').offsetHeight && r.bottom <= innerHeight ? c.dataset.id : ''; })(document.activeElement.closest('.it'))"));
    }
    let mut each = seen.clone();
    each.sort();
    each.dedup();
    say!(out, each.len() < 24 || seen.iter().any(String::is_empty), "24 times Down does not show 24 different cards: {seen:?}");
    at.settle();
    p.back();
    p.pause(300);
    say!(out, at.path() != "/words/", "Back after the arrows leads to {} and not to the list", at.path());
    p.forward();
    p.pause(300);
    at.settle();
    out
}

/// A slip still finds the word, and says so. What is spelled right is left alone.
fn misspelled(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let all = [
        ("debounse", "debounce"),
        ("race conditon", "race condition"),
        ("back pressure", "backpressure"),
        ("rubberduck", "rubber duck debugging"),
        ("retry", ""),
        ("slow query", ""),
        ("xyzzyq", ""),
    ];
    for (typed, meant) in all {
        let js = "async t => { window.all ||= (await (await fetch(performance.getEntriesByType('resource').find(e => e.name.includes('/words.')).name)).json()).words; return guess(window.all, t); }";
        let got = p.with(js, typed);
        let got = if got.truthy() { got.to_string() } else { String::new() };
        say!(out, got != meant, "“{typed}” is read as “{got}” and not as “{meant}”");
    }
    p.fill("#l-q", "constructor"); // every JavaScript object has something by this name
    p.pause(500);
    say!(out, p.count("#l-list .it") > 80, "a search for constructor still shows every word");
    p.fill("#l-q", "debounse");
    p.until("document.querySelector('#l-list h2').textContent.includes('“debounce”')");
    say!(out, p.text("document.querySelector('#l-list .it').dataset.id") != "debounce", "the search for debounse does not find debounce");
    out
}

/// What people call a word finds it (site/phrases), also from a shared link, but a word with that name always comes first.
fn by_phrase(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.until("document.querySelector('#l-list .it')?.dataset.id === 'debounce'");
    say!(out, at.is(DESKTOP) && p.text("document.querySelector('#l-pane').dataset.id") != "debounce", "the panel does not show the top result");
    let said = p.eval(js!("phrases"));
    let why = [
        "phrases push another word above these names",
        "these phrases, typed in full, do not find their word",
        "these other names, typed in full, do not find their word first",
        "these short names from a title do not find their word first",
        "these abbreviations find none of the cards that use them, because a longer word in a title starts the same",
    ];
    for (why, some) in why.iter().zip(said.list()) {
        say!(out, some.truthy(), "{why}: {}", some.list().iter().take(5).map(Val::to_string).collect::<Vec<_>>().join(", "));
    }
    out
}

/// The way back to the top is there after a long scroll, works, and is gone again at the top.
fn far_down(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    at.scroll(6000);
    p.click("#l-top");
    landed(p);
    p.pause(300);
    say!(out, at.y() != 0.0 || p.visible("#l-top"), "back to top did not go all the way to the top");
    at.scroll(6000);
    let own = p.num("document.querySelectorAll('#l-list .pic style').length");
    say!(out, own > 0.0, "{own} pictures that came into view brought their own <style>: Safari then works out the look of the whole page again for each one, and scrolling stutters");
    out
}

/// With every word on one page, the browser only works on those around the screen, and what you look at stays where it is.
fn smooth(at: &At) -> Said {
    let mut out = vec![];
    for view in ["pictures", "rest", "words", "rest", "both", "rest", ""] {
        if view == "rest" {
            at.page.until("!document.querySelector('.items.rough')");
        }
        let wrong = at.page.with(js!("smooth"), view);
        say!(out, wrong.truthy(), "{wrong}");
    }
    out
}

/// A click on a topic slides to its heading and lands right under the toolbar.
fn topic(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    for k in ["security", "agent-collaboration", "visual-design"] {
        p.click(&format!("#l-index [data-k={k}]"));
        landed(p);
        let off = p.num(&format!("document.querySelector(`#l-list [data-k={k}]`).getBoundingClientRect().top - document.querySelector('#l-tools').offsetHeight"));
        say!(out, off.abs() > 1.0, "the jump to {k} lands {off:.0}px off");
        say!(out, p.text("document.querySelector('#l-index [aria-current]')?.dataset.k") != k, "{k} is not marked in the topic list after the jump");
    }
    out
}

/// Puts a long note in place of the one of the owner, who may write anything there, at any time, without running these checks first.
fn any_note(p: &Page) {
    p.eval(r#"document.querySelectorAll('.note').forEach(n => n.innerHTML = '<p>👋 Hello! I made this as an Anki deck first, after I read <a href="https://example.com">a post</a> about words.</p>'.repeat(8))"#);
}

/// Each place shows its own text: the personal note of the owner is for the library only.
fn own_note(at: &At, name: &str) -> Said {
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let here: Said = at.list("[...document.querySelectorAll('.note')].map(n => n.textContent)").iter().map(|s| plain(s)).collect();
    let tags = regex::Regex::new("<[^>]+>").unwrap();
    let want = plain(&crate::text::unescape(&tags.replace_all(&note(at.root, name), "")));
    if here == [want] { vec![] } else { vec![format!("this page does not show its own note (notes/{name}.md), and only that one")] }
}

/// The short note is about all the words, so it stands apart from the flashcards, under a hairline of its own.
fn front_note(at: &At) -> Said {
    let (p, mut out) = (at.page, own_note(at, "front-page-and-deck"));
    say!(out, p.count("#get .note") > 0 || p.text("getComputedStyle(document.querySelector('.note')).borderTopWidth") == "0px", "the note reads as if it were about the flashcards only");
    out
}

/// The library does not advertise the deck, but the note of the owner may name it. The search box shows its key on a computer only, and only while the key works.
fn quiet(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    any_note(p);
    // a word may name it, the page around the words does not
    let named = r##"[...document.querySelectorAll('body *:not(.note, .note *, #l-list *, #l-pane *, #l-word *)')].some(e => [...e.childNodes].some(n => n.nodeType === 3 && /anki/i.test(n.data)) && !e.matches('script, style') || /anki/i.test(e.ariaLabel) || e.matches('a[href$="#get"]'))"##;
    say!(out, p.is(named), "the library page mentions the Anki deck");
    let key = || p.visible(".find kbd");
    say!(out, key() != at.is(DESKTOP), "the / in the search box is {}", if key() { "there" } else { "missing" });
    p.focus("#l-q");
    say!(out, key(), "the / stays in the search box while you are in it");
    p.fill("#l-q", "cache");
    p.blur("#l-q");
    say!(out, key(), "the / lies under the X of the search box");
    p.fill("#l-q", "");
    p.blur("#l-q");
    at.settle();
    out
}

const ABOUT: &str = ":is(.info, .who):visible"; // the button that opens About: in the toolbar on a phone, under the topics on a wide screen

/// A click beside an open panel closes it and does nothing else. A click on its own edge, or a drag that starts inside, leaves it open.
fn beside(at: &At, sel: &str, opener: &str) -> Said {
    let p = at.page;
    let is_open = format!("document.querySelector('{sel}').matches('[open]')");
    // where something waits behind the panel for a click that comes through
    let spots = p.eval(
        r#"() => { const l = []; for (let y = 5; y < innerHeight; y += 12) for (let x = 5; x < innerWidth; x += 12)
        if (document.elementFromPoint(x, y)?.closest("a, button, summary, input")) l.push([x, y]); return l; }"#,
    );
    p.click(opener);
    p.until(&is_open);
    at.settle();
    let r = p.with("s => { const d = document.querySelector(s), r = (d.querySelector('.sheet') || d).getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]; }", sel);
    let r: Vec<f64> = r.list().iter().map(Val::f).collect();
    let mut free: Vec<(f64, f64)> = spots.list().iter().map(|s| (s.list()[0].f(), s.list()[1].f())).filter(|(x, y)| *x < r[0] - 3.0 || *x > r[2] + 3.0 || *y < r[1] - 3.0 || *y > r[3] + 3.0).collect();
    if free.is_empty() {
        free.push((3.0, 200.0)); // on a phone the word of "What's new" leaves only an edge
    }
    p.mouse_click(r[0] + 5.0, (r[1] + r[3]) / 2.0);
    at.settle();
    if !p.is(&is_open) {
        return vec![format!("a click inside {sel}, on its edge, closes it")];
    }
    let title = p.rect(&format!("{sel} h2 >> nth=0")); // text, and not a link: dragging a link is a different thing, and Safari then skips the next click
    p.mouse(title.x + 5.0, title.y + title.h / 2.0);
    p.mouse_down();
    p.mouse(free[0].0, free[0].1);
    p.mouse_up();
    at.settle();
    if !p.is(&is_open) {
        return vec![format!("selecting text in {sel} and letting go beside it closes it")];
    }
    p.with("s => addEventListener('click', e => { if (!e.target.closest(s)) window.through = e.target.localName; }, true)", sel);
    let (was, (x, y)) = (p.url(), free[free.len() / 2]);
    if at.is(DESKTOP) { p.mouse_click(x, y) } else { p.tap(x, y) }
    at.settle();
    let mut out = vec![];
    say!(out, p.is(&is_open), "a click beside {sel} does not close it");
    say!(out, p.is("window.through") || p.url() != was && !sel.contains("l-word"), "a click beside {sel} also presses what lies behind it");
    out
}
fn beside_about(at: &At) -> Said {
    beside(at, "#l-about", ABOUT)
}
/// On a tablet the word covers only the right side.
fn beside_word(at: &At) -> Said {
    beside(at, "#l-word", "#l-list .it >> nth=2")
}
fn beside_change(at: &At) -> Said {
    at.page.show("#v1-7 .rows, #v1-7 details");
    beside(at, "#one", "[data-id]:visible >> nth=0")
}

/// About opens from its button, closes with Escape and with its X, and shows every link. The menu is short: the note of the owner is a page of its own in it (`about_note`).
fn about(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    if p.count(ABOUT) == 0 {
        return vec!["nothing on this screen opens About, so nobody reads the note there".into()];
    }
    let open = || {
        p.click(ABOUT);
        at.settle();
    };
    let is_open = || p.is("document.querySelector('#l-about').matches('[open]')");
    open();
    p.press("Escape");
    at.settle();
    say!(out, is_open(), "Escape does not close the about sheet");
    open();
    p.click("#l-about .shut");
    at.settle();
    say!(out, is_open(), "the X does not close the about sheet");
    open();
    for note in ["the note", "a long note"] {
        if note != "the note" {
            any_note(p);
        }
        let more = p.num("(a => a.scrollHeight - a.clientHeight)(document.querySelector('#l-about'))");
        say!(out, more > 1.0, "with {note}, the about menu does not fit on the screen: {more:.0}px of it is out of sight");
        let off = p.num("Math.max(...[...document.querySelectorAll('#l-about a')].map(a => { a.scrollIntoView({ block: 'nearest' }); const r = a.getBoundingClientRect(); return Math.max(-r.top, r.bottom - innerHeight); }))");
        say!(out, off > 1.0, "with {note}, a link in the about sheet is {off:.1}px off the screen, also after scrolling to it"); // browsers round where they scroll to, by less than a pixel
    }
    p.press("r");
    at.settle();
    say!(out, !is_open() || at.path() != "/words/", "R opens a random word behind the about sheet");
    let text = p.text("[document.querySelector('#l-about'), ...document.querySelectorAll('#l-side footer')].filter(e => e.checkVisibility()).map(e => e.innerText).join(' ')");
    let lost: Vec<&str> = ["words for engineers", "Use offline", "What's new", "GitHub", "A note from Henry"].into_iter().filter(|w| !text.contains(w)).collect();
    say!(out, !lost.is_empty(), "About no longer has {}", lost.join(", "));
    say!(out, !at.is(PHONE) && p.is("document.querySelector('#l-about').getBoundingClientRect().bottom > document.querySelector('.who').getBoundingClientRect().top"), "About covers the row it opens from");
    out
}

/// The note of the owner opens in the about menu, as a page of its own. Back and Escape lead to the menu again, and the next time About opens, it starts with the menu.
fn about_note(at: &At) -> Said {
    let (p, mut out) = (at.page, own_note(at, "library"));
    let (note, menu) = ("#l-about .note", "#l-about nav");
    let open = || {
        p.click(ABOUT);
        at.settle();
        p.click("#l-letter");
        at.settle();
    };
    let back_at_menu = |out: &mut Said, how: &str| {
        at.settle();
        if !p.is("document.querySelector('#l-about').open") {
            out.push(format!("{how} closes About, instead of going back from the note to the menu"));
            return p.click(ABOUT);
        }
        say!(out, p.visible(note) || !p.visible(menu), "{how} does not lead from the note back to the menu");
        say!(out, !p.is("document.activeElement.id === 'l-letter'"), "after {how}, the focus is not on the row of the note");
    };
    p.click(ABOUT);
    at.settle();
    if p.visible(note) {
        out.push("the note makes the about menu long: it has to open from its row".into());
        return out;
    }
    p.press("Escape");
    at.settle();
    open();
    say!(out, !p.visible(note) || p.visible(menu), "the note does not get the about menu to itself");
    p.click("#l-about .back");
    back_at_menu(&mut out, "Back");
    p.click("#l-letter");
    at.settle();
    p.press("Escape");
    back_at_menu(&mut out, "Escape");
    p.click("#l-letter");
    at.settle();
    p.click("#l-about .shut");
    at.settle();
    say!(out, p.is("document.querySelector('#l-about').open"), "the X does not close the about sheet from the note");
    p.click(ABOUT);
    at.settle();
    say!(out, p.visible(note), "About opens on the note, and not on its menu");
    any_note(p);
    p.click("#l-letter");
    at.settle();
    for sel in ["#l-about .note p >> nth=-1", "#l-about .back"] {
        p.show(sel);
        let r = p.rect(sel);
        say!(out, r.y < -1.0 || r.y + r.h > p.num("innerHeight") + 1.0, "with a long note, {sel} can't be scrolled to");
    }
    out
}

/// The offline switch says what it does, and what happens. What is really saved is for `speak app`: here the browser saves nothing, and offline.js only pretends.
fn offline(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.until("!document.body.classList.contains('settling')");
    p.eval("Object.assign(offline, { isOn: () => false, isSaved: async () => false, turnOff: async () => { window.off = (window.off || 0) + 1; return !window.app; }, turnOn: () => new Promise((yes, no) => { window.yes = yes; window.no = no; }) })");
    p.click(ABOUT);
    at.settle();
    let says = |out: &mut Said, when: &str, on: bool, want: &str| {
        at.settle();
        let now = p.words(".offline small");
        say!(out, !now.contains(want), "{when}, the offline switch says “{now}”, and nothing about “{want}”");
        say!(out, p.is("document.querySelector('#l-offline').checked") != on, "{when}, the offline switch is {}", if on { "off" } else { "on" });
    };
    let high = || p.rect("#l-about").h;
    let was = high();
    let gaps = p.num("Math.max(...[...document.querySelectorAll('.offline i')].map(i => i.getBoundingClientRect().top - document.querySelector('.offline b').getBoundingClientRect().bottom))");
    say!(out, gaps > 4.0, "what the offline switch says stands {gaps:.0}px under its name: the other texts take room too");
    says(&mut out, "at first", false, "on this device");
    p.click("#l-offline");
    says(&mut out, "while it saves", true, "Saving");
    let busy = high();
    p.eval("no(Error())");
    says(&mut out, "after it failed", false, "didn't work");
    let failed = high();
    p.click("#l-offline");
    p.eval("yes(true)");
    says(&mut out, "when all is saved", true, "Ready");
    let ready = high();
    say!(out, [busy, failed, ready].iter().any(|h| (h - was).abs() > 1.0), "the about menu changes its height with what the offline switch says: {was:.0}, {busy:.0}, {failed:.0}, {ready:.0}px");
    p.click("#l-offline");
    says(&mut out, "when it is off again", false, "on this device");
    say!(out, !p.is("window.off === 1"), "turning the offline switch off does not delete what was saved");
    // turned off while it saves: what comes of that no longer matters
    p.click("#l-offline");
    p.click("#l-offline");
    p.eval("yes(false)");
    says(&mut out, "when it is turned off while it saves", false, "on this device");
    p.eval("window.app = true");
    p.click("#l-offline");
    p.click("#l-offline");
    says(&mut out, "when the installed app keeps the copy", false, "installed app");
    // What is true can change without a press: in another tab, in the installed app, or because the browser threw the copy away
    let truth = |on: bool, saved: bool, saving: bool| {
        p.eval(&format!("Object.assign(offline, {{ isOn: () => {on}, isSaved: async () => {saved}, looked: true, saving: {saving} }})"));
    };
    let again = || {
        p.press("Escape");
        at.settle();
        p.click(ABOUT);
    };
    truth(true, false, true);
    again();
    says(&mut out, "when the menu opens while a visit saves", true, "Saving");
    truth(true, false, false);
    p.pause(1100); // it looks again every second
    says(&mut out, "when that did not work", true, "Not saved yet");
    truth(true, true, false);
    p.pause(1100);
    says(&mut out, "when it is saved after all", true, "Ready");
    for event in ["storage", "focus", "pageshow"] {
        truth(false, false, false);
        p.eval(&format!("() => {{ dispatchEvent(new Event('{event}')); }}"));
        says(&mut out, &format!("when another tab turned it off ({event})"), false, "on this device");
        truth(true, true, false);
        p.eval(&format!("() => {{ dispatchEvent(new Event('{event}')); }}"));
        says(&mut out, &format!("when another tab turned it on ({event})"), true, "Ready");
    }
    truth(true, false, false);
    again();
    says(&mut out, "when the browser threw the copy away", true, "Not saved yet");
    truth(false, true, false);
    again();
    says(&mut out, "when the copy of the installed app is there", false, "installed app");
    truth(false, false, false);
    again();
    says(&mut out, "in the end", false, "on this device");
    p.click("#l-offline");
    p.eval("no(Error())");
    at.settle();
    p.eval("() => { dispatchEvent(new Event('focus')); }");
    says(&mut out, "when you come back after it failed", false, "didn't work");
    out
}

/// The offline switch before its scripts are there, and when one of them never comes.
fn offline_late(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    const LIBRARY: &str = r"/library\.[^/]*\.js$";
    const OFFLINE: &str = r"/offline\.[^/]*\.js$";
    let held: Arc<Mutex<Vec<Route>>> = Default::default();
    // Opens the page and the menu while library.js is still on its way
    let early = || {
        let keep = held.clone();
        p.route(LIBRARY, move |r| keep.lock().unwrap().push(r));
        p.reload_started();
        p.until("!document.documentElement.classList.contains('hold') && typeof offline !== 'undefined'");
        p.click(ABOUT);
        p.pause(300);
    };
    let arrives = || {
        held.lock().unwrap().drain(..).for_each(|r| r.go_on());
        p.unroute(LIBRARY);
        p.until("document.querySelector('#l-list:not([aria-busy])') && !document.body.classList.contains('settling')");
        at.settle();
    };
    early();
    p.eval("() => { offline.turnOn = () => { window.pressed = true; return new Promise(() => { }); }; }");
    p.click("#l-offline");
    arrives();
    say!(out, !p.is("!!window.pressed") || !p.words(".offline small").contains("Saving"), "a press on the offline switch before library.js is there gets lost");

    // Chosen before, and the browser threw the copy away
    p.eval("localStorage.setItem('se-offline', 'on')");
    early();
    p.eval("() => { Object.assign(offline, { isSaved: async () => false, keep: () => { } }); }");
    arrives();
    say!(out, p.words(".offline small").contains("Ready"), "the offline switch says “Ready” with nothing saved, when the menu was open before library.js was there");
    p.eval("localStorage.removeItem('se-offline')");

    p.route(OFFLINE, |r| r.abort());
    p.reload();
    let whole = (0..30).any(|_| {
        p.pause(100);
        p.count("#l-list .it") > 1000
    });
    if !whole {
        out.push(format!("when offline.js does not arrive, the library has only {} words", p.count("#l-list .it")));
        return out;
    }
    p.click(ABOUT);
    at.settle();
    say!(out, p.visible("#l-offline"), "when offline.js does not arrive, there is an offline switch that can't work");
    p.unroute(OFFLINE);
    out
}

/// The bar at the top starts at the very top, and on a phone the toggles end at the very bottom, also after a scroll.
fn bars(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    for y in [0, 3000] {
        at.scroll(y);
        let n = p.eval("[document.querySelector('#l-tools').getBoundingClientRect().top, innerHeight - (document.querySelector('.acts').getBoundingClientRect().bottom || innerHeight)]");
        let (top, bottom) = (n.list()[0].f(), n.list()[1].f());
        say!(out, top.abs() > 1.0 || bottom.abs() > 1.0, "at {y}px the top bar is {top:.0}px from the top and the bottom bar {bottom:.0}px from the bottom");
    }
    out
}

/// Pointing at an icon in the bar shows its name, on the screen and whole. A click puts it away.
fn names(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let shown = r#"b => { const s = getComputedStyle(b, "::after"); if (s.display === "none") return null;
      const r = b.getBoundingClientRect(), x = r.left + parseFloat(s.left), y = r.top + parseFloat(s.top), w = parseFloat(s.width), h = parseFloat(s.height), dx = s.translate === "none" ? 0 : -w / 2;
      return { text: s.content.replace(/^"|"$/g, ""), in: x + dx >= 0 && x + dx + w <= document.documentElement.clientWidth && y >= 0 && y + h <= innerHeight }; }"#;
    let n = p.count("#l-tools [data-tip]");
    say!(out, n != 6, "{n} buttons in the bar have a name to show, not 6");
    for k in 0..n {
        let b = format!("#l-tools [data-tip] >> nth={k}");
        let label = p.on(&b, "b => b.ariaLabel").to_string();
        p.hover(&b);
        let tip = p.on(&b, shown);
        if !tip.truthy() || !tip.is("text", &label) {
            out.push(format!("pointing at “{label}” shows {}", if tip.truthy() { tip.at("text").s() } else { "nothing" }));
        } else if !tip.yes("in") {
            out.push(format!("the name “{label}” runs off the screen"));
        }
    }
    let b = "[data-view-to=both]";
    p.click(b);
    say!(out, p.on(b, shown).truthy(), "the name of a button stays after a click");
    p.mouse(0.0, 400.0);
    p.hover(b);
    p.pause(700);
    out
}

fn pictures(at: &At) -> Said {
    at.page.click("[data-view-to=pictures]");
    vec![]
}
fn only_words(at: &At) -> Said {
    at.page.click("[data-view-to=words]");
    vec![]
}

// From the top, and from far down: two screens, because this takes long.
fn switching(at: &At) -> Said {
    switches(at, 0)
}
fn switching_far_down(at: &At) -> Said {
    switches(at, 3000)
}
/// Every switch of the view or the order puts the words in their final place at once. In Safari the columns of the Words view once divided again when the words had faded in.
fn switches(at: &At, y: i64) -> Said {
    let (p, mut out) = (at.page, vec![]);
    for b in ["view-to=words", "view-to=pictures", "view-to=words", "view-to=both", "view-to=words", "sort=az", "sort=topic", "view-to=both"] {
        if b == "view-to=words" {
            p.eval(&format!("scrollTo(0, {y})"));
            p.pause(100);
        }
        let wrong = p.with(js!("switch"), format!("[data-{b}]"));
        say!(out, wrong.truthy(), "[data-{b}] from {y}px down: {wrong}");
    }
    // A browser that scrolls along by itself picks a word to hold on to, and loses it when the words fade in. That happens on some runs only, so ask for the cause.
    let may = p.is("CSS.supports('overflow-anchor', 'none') && getComputedStyle(document.querySelector('#l-list')).overflowAnchor !== 'none'");
    say!(out, may, "the browser may scroll the list by itself, on top of the page keeping your word in place");
    let wrong = p.with(js!("rises"), "[data-view-to=words]");
    say!(out, wrong.truthy(), "{wrong}");
    at.settle();
    p.click("[data-view-to=words]");
    out
}

fn word(at: &At) -> Said {
    let mut out: Said = at.page.with(js!("word"), at.is(PHONE)).list().iter().map(Val::to_string).collect();
    let same = "document.querySelector('#l-list .it[aria-current]')?.closest('section').dataset.k === document.querySelector('#l-index [aria-current]')?.dataset.k";
    say!(out, at.is(DESKTOP) && !at.page.is(same), "the topic marked at the side is not the open word's");
    out
}

/// The page of a word shows the same before library.js arrives as after. Otherwise it jumps while it opens.
fn own_page(at: &At) -> Said {
    let p = at.page;
    let parts = "[...document.querySelectorAll('dialog[open] .bar span, dialog[open] .entry, dialog[open] .turn, #l-pane .entry')].filter(e => e.checkVisibility()).map(e => { const r = e.getBoundingClientRect(); return [e.textContent.replace(/\\s+/g, '').trim(), ...[r.x, r.y, r.width, r.height].map(Math.round)].join('|'); })";
    let after = at.list(parts);
    const SCRIPT: &str = r"/library\.[^/]*\.js$";
    p.route(SCRIPT, |r| r.abort());
    p.reload();
    p.until("document.fonts.status === 'loaded' && document.querySelector('.entry .pic svg')");
    p.pause(300);
    let mut out: Said = p.with(js!("word"), at.is(PHONE)).list().iter().map(Val::to_string).collect();
    let before = at.list(parts);
    say!(out, before != after, "the page of a word jumps while it opens: {before:?} becomes {after:?}");
    p.unroute(SCRIPT);
    p.reload();
    out
}

/// What you see first stays as it is: the page appears with its own fonts, looks the same before any script or data arrives as after, and nothing moves.
fn first_screen(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.still(); // so the two pictures can be compared: everything holds still in its finished state
    p.first(js!("first"));
    // Two things may come later, with a fade: the wall behind the headline, and on the page of a word the pictures in the list. The last pixels at the side are half ones on some phones.
    let look = || {
        let shot = super::picture(&p.shot(false, ".wall, .own #l-list .pic svg { visibility: hidden }"));
        image::imageops::crop_imm(&shot, 0, 0, shot.width() - 2, shot.height()).to_image()
    };
    const LATE: &str = r"\.(js|json|svg)$";
    const FONTS: &str = r"\.woff2$";
    p.route(LATE, |r| r.abort());
    let fonts: Arc<Mutex<Vec<Route>>> = Default::default();
    let held = fonts.clone();
    p.route(FONTS, move |r| held.lock().unwrap().push(r)); // the fonts come a little later than the page
    p.reload_started();
    p.pause(400);
    let mut some = fonts.lock().unwrap().clone();
    some.sort_by(|a, b| a.url.cmp(&b.url));
    for r in some {
        // and one after the other, so that a page that waits for only one is found out
        r.go_on();
        p.pause(200);
    }
    p.unroute(FONTS);
    p.until("window.shown");
    p.pause(300);
    say!(out, p.text("window.shown") != "with its fonts", "the page appears before its fonts are there");
    let card = || p.eval("document.querySelector('#l-list .it[aria-current]')?.getBoundingClientRect().top");
    let (before, was) = (look(), card());
    p.unroute(LATE);
    p.reload();
    at.settle();
    let after = look();
    if let Some(at) = super::changed(&before, &after)
        && super::share_changed(&before, &after) > 0.0002
    {
        let more = if was.truthy() { format!(". The open word's card was at {:.2}px and is at {:.2}px", was.f(), card().f()) } else { String::new() };
        out.push(format!("the first screen changes while it loads, inside {at:?} of {}x{}{more}", after.width(), after.height()));
    }
    let jumps = p.eval("window.jumps");
    say!(out, jumps.truthy(), "something moves while the page loads: {}", jumps.list().iter().take(3).map(Val::to_string).collect::<Vec<_>>().join("; "));
    out
}

/// The same with everything you can choose set to something else.
fn chosen(at: &At) -> Said {
    at.page.eval(r#"() => { localStorage.setItem("se-view", "pictures"); localStorage.setItem("se-theme", "dark"); localStorage.setItem("se-panels", '{"side":300,"pane":500}'); }"#);
    let mut out = first_screen(at);
    let kept = at.page.text("[document.body.dataset.view, document.querySelector('#l-side')?.offsetWidth > 290 || innerWidth < 1240].join()");
    say!(out, kept != "pictures,true", "the view and the panels you chose are not kept: {kept}");
    out
}

/// What the address asks for shows as gray bars until it is there, never as other words first. What you press meanwhile happens afterwards.
fn gray_bars(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let held: Arc<Mutex<Vec<Route>>> = Default::default();
    let keep = held.clone();
    const WORDS: &str = r"/words\.[^/]*\.json$";
    p.route(WORDS, move |r| keep.lock().unwrap().push(r));
    p.reload();
    p.until("!document.documentElement.classList.contains('hold')");
    say!(out, p.text("getComputedStyle(document.querySelector('#l-list .it b')).color") != "rgba(0, 0, 0, 0)", "words that the address does not ask for show first");
    say!(out, p.words("#l-list h2") != "Security", "the topic of the address is not named from the start");
    p.click("[data-view-to=pictures]");
    p.pause(200);
    held.lock().unwrap().iter().for_each(Route::go_on);
    p.unroute(WORDS);
    p.there("body[data-view=pictures]");
    at.settle();
    landed(p);
    say!(out, p.count(".waiting") > 0, "the gray bars stay");
    let top = p.num("document.querySelector('#l-list [data-k=security]').getBoundingClientRect().top - document.querySelector('#l-tools').offsetHeight");
    say!(out, top.abs() > 60.0, "the topic of the address lands {top:.0}px off"); // the view changed meanwhile, which keeps the card at the top in place and not the heading
    out
}

/// Links from before each word had a page of its own still open the word, and turn into its new address.
fn old_link(at: &At) -> Said {
    let mut out = at.word();
    say!(out, at.page.text("location.pathname + location.hash") != "/words/debounce/", "the old link did not turn into the new address: {}", at.page.url());
    out
}

/// A topic that got another name: its old link leads to the new one.
fn old_topic(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    landed(p);
    say!(out, p.text("location.pathname + location.hash") != "/words/#topic-interaction", "the old link did not turn into the new address: {}", p.url());
    let top = p.num("document.querySelector('#l-list [data-k=interaction]').getBoundingClientRect().top - document.querySelector('#l-tools').offsetHeight");
    say!(out, top.abs() > 60.0, "the topic of the old link lands {top:.0}px off");
    out
}

/// The address follows the word that is open, together with what the Share button sends. The links that came with the page keep leading to the right place.
fn links(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    for want in ["throttle", "input-buffering"] {
        let here = if at.is(DESKTOP) { "#l-pane" } else { "dialog[open]" };
        p.click(&format!("{here} .entry a[href$='/{want}/'], dialog[open] .turn a[href$='/{want}/']"));
        at.settle();
        let shared = p.text("new URL(document.querySelector('link[rel=canonical]').href).pathname");
        say!(out, at.path() != format!("/words/{want}/") || !shared.ends_with(&format!("/{want}/")), "after a click on {want}, the page is at {}, and Share sends {shared}", at.path());
        p.back();
        at.settle();
        say!(out, at.path() != "/words/debounce/", "Back from {want} leads to {}", p.url());
    }
    p.reload();
    at.settle();
    out.extend(at.word());
    say!(out, p.text("new URL(document.querySelector('#l-tools .logo').href).pathname") != "/", "the logo does not lead to the front page");
    out
}

/// Every kind of linked word shows under its own heading, once, and never without words.
fn linked_words(at: &At) -> Said {
    let end = "document.querySelector('#l-pane .rel, dialog[open] .rel')";
    at.page.eval(&format!("{end}.scrollIntoView({{ block: 'end' }})"));
    at.settle();
    let heads = at.page.text(&format!("[...{end}.querySelectorAll('h3')].map(h => h.textContent + (h.nextElementSibling.querySelector('a') ? '' : ' (empty)')).join()"));
    let mut out = vec![];
    say!(out, heads != "Easily confused with,Similar,Part of,Goes with", "the words linked to debounce are under: {heads}");
    out
}

/// A word with every extra shows its other name, "Details to give", and "The catch", in that order and with their icons.
fn extras(at: &At) -> Said {
    let got = at.list("[...document.querySelectorAll('#l-pane .entry .aka, #l-pane .entry h3, dialog[open] .entry .aka, dialog[open] .entry h3')].filter(e => e.checkVisibility()).map(e => e.matches('.aka') ? 'Also called' : (e.querySelector('svg') ? '' : 'no icon: ') + e.textContent.trim())");
    let want = ["Also called", "Details to give", "The catch"];
    if got.iter().filter(|g| want.iter().any(|w| g.contains(w))).ne(want.iter()) {
        return vec![format!("the extras are not all there, in order and with icons: {got:?}")];
    }
    at.page.eval("[...document.querySelectorAll('#l-pane .entry h3, dialog[open] .entry h3')].find(h => h.checkVisibility() && h.textContent.trim() === 'The catch').scrollIntoView({ block: 'center' })");
    at.settle();
    vec![]
}

/// The other name of a word, "Also called", finds that word first.
fn other_name(at: &At) -> Said {
    let first = at.page.text("[...document.querySelectorAll('#l-list .it')].find(e => e.checkVisibility())?.dataset.id");
    let mut out = vec![];
    say!(out, first != "soft-delete", "“logical deletion” finds {first} first, not soft delete");
    out
}

/// The word's story, or its "when to use which", is there with a heading and, for a story, a link to the source.
fn story(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let part = "[...document.querySelectorAll('#l-pane .entry h3, dialog[open] .entry h3')].find(h => h.checkVisibility() && ['Where the word comes from', 'Did you know?', 'When to use which'].includes(h.textContent))?.parentNode";
    if !p.is(&format!("!!{part}")) {
        return vec!["no story or “when to use which” on this word".into()];
    }
    say!(out, p.is(&format!("{part}.matches('.story') && !{part}.querySelector('.src a[href^=https]')")), "the story has no link to its source");
    say!(out, p.is(&format!("{part}.matches('.story') && !!{part}.nextElementSibling")), "the story is not the last thing on the word");
    let bare = p.text("[...document.querySelectorAll('#l-pane .entry h3, dialog[open] .entry h3')].filter(h => h.checkVisibility() && !h.closest('.rel') && !h.querySelector('svg')).map(h => h.textContent).join()");
    say!(out, !bare.is_empty(), "no icon beside: {bare}");
    p.eval(&format!("{part}.scrollIntoView({{ block: 'center' }})"));
    at.settle();
    out
}

/// The topic above an open word leads to that topic in the list.
fn to_topic(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.click(".in-topic a >> nth=0");
    at.settle();
    landed(p);
    say!(out, p.text("location.pathname + location.hash") != "/words/#topic-interaction" || p.count("dialog[open]") > 0, "the link to the topic leads to {}", p.url());
    out
}

/// From word to word is one step, so Back returns to where you were before the first one. The X does too.
fn next_word(at: &At) -> Said {
    let p = at.page;
    p.goto(&format!("{}words/", at.base));
    p.there("#l-list:not([aria-busy]) .it");
    p.click("#l-list .it >> nth=0");
    at.settle();
    for _ in 0..3 {
        p.click("dialog[open] [data-turn='1']");
        at.settle();
    }
    let mut out = at.word();
    p.back();
    p.pause(300);
    say!(out, at.path() != "/words/", "Back after going from word to word leads to {} and not to the list", p.url());
    p.forward();
    at.settle();
    out
}

/// Closing a word brings back the list where it was, even when the X is tapped twice, and Back does not open the word again.
fn closed(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    at.scroll(1500);
    at.click_a_card();
    // Safari can report the end of the fade twice
    p.eval("() => { const w = document.querySelector('#l-word'); w.addEventListener('animationend', e => e.isTrusted && e.target === w && w.dispatchEvent(new AnimationEvent('animationend')), { once: true }); }");
    p.eval("() => { const x = document.querySelector('[data-x]'); x.click(); x.click(); }");
    p.until("!document.querySelector('#l-word').open");
    p.pause(300);
    let now = p.text("[location.pathname, scrollY].join()");
    say!(out, now != "/words/,1500", "closing a word does not bring back the list as it was: {now}");
    p.back();
    say!(out, p.url().contains("/words/"), "Back after closing a word leads to {} and not to the page before the library", p.url());
    p.forward();
    p.there("#l-list .it");
    out
}

/// After a word is closed, the list shows that word's card, and does not move on the way. `was` is the word that was open.
fn in_place(at: &At, what: &str, was: &str) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.until("!document.querySelector('#l-word').open");
    let y = at.y();
    p.pause(600);
    say!(out, at.y() != y, "{what}: the list moves from {y} to {} after the word is closed", at.y());
    let seen = p.with(r##"id => { const r = document.querySelector(`#l-list [data-id="${id}"]`)?.getBoundingClientRect(), y = r && (r.top + r.bottom) / 2; return !!r && y > document.querySelector("#l-tools").getBoundingClientRect().bottom && y < innerHeight; }"##, was);
    say!(out, !seen.truthy(), "{what}: the card of {was} is not on screen");
    out
}

/// The list is at the card of the last word you saw, however you got there and however you close it.
fn closed_elsewhere(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    at.scroll(1500);
    for (what, back) in [("Surprise me, then the X", false), ("Surprise me, then Back", true)] {
        p.click("#l-tools [data-lucky]");
        at.settle();
        p.click("dialog[open] [data-lucky]");
        at.settle();
        let was = at.open_word();
        if back { p.back() } else { p.click("[data-x]") }
        out.extend(in_place(at, what, &was));
    }
    p.forward();
    at.settle();
    p.click("dialog[open] .rel a >> nth=0"); // one step further: the X still leads to the list
    at.settle();
    let was = at.open_word();
    p.click("[data-x]");
    out.extend(in_place(at, "A linked word, then the X", &was));
    say!(out, at.path() != "/words/", "closing a linked word leads to {}", p.url());
    out
}

// Two screens, because this takes long: one for the X and Back, and one for the other ways.
fn closed_by_hand(at: &At) -> Said {
    no_keyboard(at, &["the X", "Back"])
}
fn closed_by_key(at: &At) -> Said {
    no_keyboard(at, &["Escape", "a click beside it"])
}
/// Nothing that closes puts the cursor back in the search box: that brings up the keyboard of a phone. With keys you are at the word's card, and you see it.
fn no_keyboard(at: &At, hows: &[&str]) -> Said {
    let (p, mut out) = (at.page, vec![]);
    // An iPhone leaves the cursor in the box when you tap a link or a button. A click by script does the same in every browser.
    let tap = |sel: &str| p.with("sel => [...document.querySelectorAll(sel)].find(e => e.checkVisibility()).click()", sel);
    let type_in = |text: &str| {
        p.eval("scrollTo(0, 0)");
        p.click("#l-q");
        p.fill("#l-q", text);
        p.until_with("t => document.body.classList.contains('searching') === !!t", text);
        at.settle();
        p.eval("() => { window.typing = 0; document.querySelector('#l-q').addEventListener('focus', () => typing++); }");
    };
    let look = |out: &mut Said, what: &str, sel: &str| {
        p.until_with("sel => !document.querySelector(sel).open", sel);
        p.pause(400);
        say!(out, p.is("typing || document.activeElement.id === 'l-q'"), "{what}: the search box has the cursor again, so the keyboard of a phone comes up");
    };
    if !at.is(DESKTOP) {
        // there a word opens beside the list
        for how in hows.iter().filter(|h| **h != "a click beside it" || at.is(TABLET)) {
            for (what, text, sel) in [("a word you found", "cache", "#l-list .it"), ("a random word", "", "#l-tools [data-lucky]")] {
                type_in(text);
                tap(sel);
                at.settle();
                if what == "a random word" {
                    p.click("#l-word [data-lucky]");
                    at.settle();
                }
                let was = at.open_word();
                match *how {
                    "the X" => p.click("#l-word [data-x]"),
                    "Back" => p.back(),
                    "Escape" => p.press("Escape"),
                    _ => p.mouse_click(20.0, 400.0),
                }
                look(&mut out, &format!("{what}, closed with {how}"), "#l-word");
                let now = p.eval("[document.activeElement.dataset.id || '', getComputedStyle(document.activeElement).outlineStyle !== 'none']");
                let (here, ring) = (now.list()[0].s(), now.list()[1].truthy());
                if here != was {
                    out.push(format!("{what}, closed with {how}: the focus is not on the card of {was}"));
                } else if ring != (*how == "Escape") && *how != "Back" {
                    out.push(format!("{what}, closed with {how}: the card has {} ring around it", if ring { "a" } else { "no" }));
                }
            }
        }
    }
    if hows.contains(&"the X") {
        type_in("");
        tap(".info, .who");
        at.settle();
        p.press("Escape");
        look(&mut out, "About", "#l-about");
    }
    out
}

/// A word opened by its own link has no list to go back to. Closing it still shows the list, at the word's card, and does not lead off the site.
fn closed_link(at: &At) -> Said {
    at.page.click("[data-x]");
    let mut out = in_place(at, "A word opened by its link", "debounce");
    at.settle();
    say!(out, at.path() != "/words/", "closing a word that was opened by its link leads to {}", at.page.url());
    out
}

/// Closing a word opened from a link to a topic keeps the list where it was, instead of at the start of the topic.
fn closed_in_topic(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.eval("scrollBy(0, 700)");
    p.pause(200);
    let was = at.y();
    at.click_a_card();
    p.click("[data-x]");
    p.until("!document.querySelector('#l-word').open");
    p.pause(300);
    say!(out, (at.y() - was).abs() > 1.0 || !p.url().contains("#topic-security"), "the list was at {was} and is at {}, {}", at.y(), p.url());
    out
}

/// A search is in the address, survives a reload, and is one step: Back from a word returns to the results, and Back again to the whole list where it was.
fn back_to_results(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    at.scroll(1500);
    let state = || p.text("[location.pathname + location.search, document.querySelector('#l-q').value, document.querySelector('#l-list h2').textContent.includes('“'), Math.round(scrollY)].join()");
    p.types("#l-q", "slow", 250);
    p.until("location.search === '?q=slow'");
    at.settle();
    say!(out, !p.text("document.querySelector('link[rel=canonical]').href").contains("?q=slow"), "an iPhone's Share button leaves out the search");
    p.click("#l-list .it >> nth=2");
    at.settle();
    p.back();
    p.pause(300);
    say!(out, !state().starts_with("/words/?q=slow,slow,true"), "Back from a word does not return to the results: {}", state());
    p.back();
    p.pause(300);
    say!(out, state() != "/words/,,false,1500", "Back from the results does not return to the list as it was: {}", state());
    p.forward();
    p.pause(300);
    p.reload();
    at.settle();
    say!(out, !state().starts_with("/words/?q=slow,slow,true"), "a reload loses the search: {}", state());
    if !at.is(PHONE) {
        p.click("#l-index button >> nth=3");
        landed(p);
        say!(out, p.url().contains('?'), "the address keeps the search after a jump to a topic");
        p.back();
        p.forward();
        p.goto(&format!("{}?q=slow", p.url().split('?').next().unwrap()));
        at.settle();
    }
    out
}

/// The search box on the front page leads to the results in the library, and Back returns to the front page.
fn from_front(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.fill("#ask", "two people edit");
    p.press("Enter");
    p.there("#l-list .it");
    at.settle();
    say!(
        out,
        p.text("document.querySelector('#l-q').value") != "two people edit" || !p.is("document.querySelector('#l-list h2').textContent.includes('“two people edit”')"),
        "the front page search does not show its results: {}",
        p.url()
    );
    p.back();
    say!(out, p.count("#ask") == 0, "Back from the results leads to {} and not to the front page", p.url());
    p.forward();
    p.there("#l-list .it");
    out
}

/// An address that doesn't exist, however deep, shows our own page. It searches for the mistyped word.
fn not_found(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    if p.count(".lost h1") != 1 || p.value("#ask") != "debouncing" {
        return vec!["a wrong address does not show our own page with the word in the search box".into()];
    }
    p.click(".ask button");
    p.there("#l-list .it");
    at.settle();
    say!(out, p.text("document.querySelector('#l-list .it').dataset.id") != "debounce", "the search for debouncing does not find debounce");
    p.back();
    p.there(".lost");
    out
}

/// A word that opens by itself during a search is one step: Back returns to the whole list, where it was before the search.
fn back_from_search(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    at.scroll(1500);
    p.types("#l-q", "retry", 250); // slow enough to open more than one word on the way
    p.until("location.pathname === '/words/retry/'");
    at.settle();
    p.back();
    p.pause(300);
    at.settle();
    let state = p.text("[location.pathname, document.querySelector('#l-q').value, document.body.classList.contains('searching'), scrollY].join()");
    say!(out, state != "/words/,,false,1500", "Back after a search does not return to the list as it was: {state}");
    out
}

/// A short pull springs back, a pull inside a scrolled word does nothing, and a long pull from the top closes it.
fn pulled(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let pull = |by: i64| {
        p.with(js!("pull"), by);
        at.settle();
    };
    let still_open = || p.is("document.querySelector('#l-word').open && location.pathname === '/words/debounce/'");
    pull(60);
    say!(out, !still_open() || p.num("document.querySelector('#l-word').getBoundingClientRect().top") != 0.0, "a short pull does not spring back");
    p.eval("document.querySelector('#l-word').scrollTop = 40");
    pull(240);
    say!(out, !still_open(), "scrolling up inside a word closes it");
    p.eval("document.querySelector('#l-word').scrollTop = 0");
    pull(240);
    say!(out, p.is("document.querySelector('#l-word').open || location.pathname !== '/words/'"), "a long pull does not close the word");
    out
}

fn surprise(at: &At) -> Said {
    at.page.click("#l-tools [data-lucky]");
    landed(at.page); // the topic at the side is marked when the slide ends, which takes longer on a busy computer
    at.settle();
    at.word()
}

/// Does one thing and follows the list on its way to the word's card, or back to where it was (`home`).
fn slides(at: &At, what: &str, act: &dyn Fn(), home: Option<f64>) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.eval(js!("slide"));
    act();
    p.pause(250); // Back and Forward take a moment to start
    landed(p);
    at.settle();
    say!(out, p.num("window.places.size") < 4.0, "{what}: the list jumps instead of sliding");
    let side = p.text(js!("travelled"));
    say!(out, !side.is_empty(), "{what}: {side}");
    match home {
        Some(home) => say!(out, (at.y() - home).abs() > 1.0, "{what}: the list is at {:.0}px and was at {home}px", at.y()),
        None => {
            let card = p.eval(js!("card"));
            say!(out, !card.yes("seen") || !card.is("id", &at.open_word()), "{what}: the word's card is not on screen: {}", card.json());
        }
    }
    out
}
/// The list slides to the card of a random word, to the next one, and to the right place again on Back.
fn follows(at: &At) -> Said {
    let p = at.page;
    let press = || p.click("#l-tools [data-lucky]");
    at.scroll(1500);
    let mut out = slides(at, "Surprise me", &press, None);
    out.extend(slides(at, "Surprise me again", &press, None));
    out.extend(slides(at, "Back", &|| p.back(), None));
    out
}
/// The same back to the list itself, on Forward, and during a search. Two screens, because this is the slowest thing to check.
fn follows_back(at: &At) -> Said {
    let p = at.page;
    let press = || p.click("#l-tools [data-lucky]");
    at.scroll(1500);
    let mut out = slides(at, "Surprise me", &press, None);
    out.extend(slides(at, "Back to the list", &|| p.back(), Some(1500.0)));
    out.extend(slides(at, "Forward", &|| p.forward(), None));
    p.fill("#l-q", "cache");
    p.until("document.querySelector('#l-list section').dataset.k === 'found'");
    out.extend(slides(at, "Surprise me during a search", &press, None));
    out
}

/// Surprise me sits in the middle under an open word, a second tap in the same place gives another word, and Previous leads back to where you were.
fn surprise_from_word(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let middle = |r: Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let (x, y) = middle(p.rect("dialog[open] [data-lucky]"));
    say!(out, (x - middle(p.rect("dialog[open] .turn")).0).abs() > 1.0, "Surprise me is not in the middle between Previous and Next");
    let mut seen = vec![at.path()];
    for _ in 0..2 {
        p.mouse_click(x, y);
        at.settle();
        seen.push(at.path());
    }
    say!(out, seen[0] == seen[1] || seen[1] == seen[2] || seen[0] == seen[2], "two taps on Surprise me in the same place do not give two new words: {seen:?}");
    out.extend(at.word());
    for was in seen[..2].iter().rev() {
        p.click("dialog[open] [data-turn='-1']");
        at.settle();
        say!(out, at.path() != *was, "Previous leads to {} and not back to {was}", at.path());
    }
    say!(out, p.count("dialog[open] [data-turn='1']") == 0, "back at the first word, there is no Next");
    p.mouse_click(x, y);
    at.settle();
    out
}

/// Every version has its words: a tap shows one, with before and now when it was redrawn. Next goes on, and Escape closes it.
fn changes(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let tall = at.list("[...document.querySelectorAll('.log>section')].filter(s => s.getBoundingClientRect().height > 10 * innerHeight).map(s => s.id)");
    say!(out, !tall.is_empty(), "{} take more than ten screens each: fold the long lists", tall.join(", ")); // v1.8 once took 51 phone screens to get past
    p.click("#v1-7 details summary");
    p.click("#v1-7 .rows a >> nth=1");
    p.until("document.querySelector('#one[open] .ba')");
    let first = p.text("document.querySelector('#one h2').textContent");
    p.click("#one [data-to] >> nth=1");
    p.until_with("t => document.querySelector('#one h2').textContent !== t", first);
    say!(out, p.count("#one .ba svg.art") != 2 || !p.is("document.activeElement.textContent.startsWith('Next')"), "Next does not show the next word before and now, with the cursor still on Next");
    p.press("Escape");
    say!(out, p.count("#one[open]") > 0, "Escape does not close the word");
    p.click("[data-show=site]");
    say!(
        out,
        p.on_all(".log>section:not(.site)", "l => l.some(s => s.checkVisibility())").truthy() || !p.visible(".log>.site >> nth=0"),
        "Website does not show only the website's changes"
    );
    p.click("[data-show=all]");
    p.click("#v1-7 .rows a >> nth=1");
    p.until("document.querySelector('#one[open] .ba')");
    out
}

/// A link to one version lands on it, and every new word is there.
fn new_words(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    let top = p.num("document.querySelector('#v1-4').getBoundingClientRect().top");
    say!(out, top.abs() > 2.0, "the link to v1.4 lands {top:.0}px off");
    let n = p.count("#v1-4 a[data-id]");
    say!(out, n != 80, "v1.4 shows {n} of its 80 new words");
    out
}

/// In the Words view, moving across the list shows no pictures on the way, resting on a word shows it, and a random word stays when the list slides under the mouse.
fn pointing(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.click("[data-view-to=words]");
    at.settle();
    let open_now = "document.querySelector('#l-pane').dataset.id";
    let spots = p.eval("() => [...document.querySelectorAll('#l-list .items:not(.off) .it')].map(i => [i.dataset.id, i.getBoundingClientRect()]).filter(([, r]) => r.top > 200 && r.bottom < innerHeight - 40).slice(0, 7).map(([id, r]) => [id, r.x + 20, r.y + r.height / 2])");
    let spots: Vec<(&str, f64, f64)> = spots.list().iter().map(|s| (s.list()[0].s(), s.list()[1].f(), s.list()[2].f())).collect();
    let start = p.text(open_now);
    p.eval(&format!("() => {{ window.shows = []; new MutationObserver(() => window.shows.push({open_now})).observe(document.querySelector('#l-pane'), {{ attributeFilter: ['data-id'] }}); }}"));
    // On a busy computer the mouse can stand still on a word for so long that it counts as resting. That says nothing, so then it moves again
    let mut passed: Said = vec![];
    for _ in 0..5 {
        p.eval("() => { window.shows = []; }");
        let (mut sent, mut slowest) = (std::time::Instant::now(), 0);
        for (x, y) in spots.iter().map(|s| (s.1, s.2)).chain([(700.0, 5.0)]) {
            let now = std::time::Instant::now();
            p.mouse(x, y);
            slowest = slowest.max(sent.elapsed().as_millis());  // from before the last move, because the page can be busy with that one while it already counts
            sent = now;
            p.pause(150);
        }
        passed = at.list("window.shows").into_iter().filter(|i| *i != start).collect();
        if passed.is_empty() || slowest < 280 {
            break;
        }
    }
    say!(out, !passed.is_empty(), "moving across the list shows words on the way: {}", passed.join(", "));
    let (id, x, y) = spots.iter().rev().find(|s| s.0 != start).unwrap();
    p.mouse(*x, *y);
    p.pause(700);
    say!(out, p.text(open_now) != *id, "resting on {id} does not show it");
    p.press("r");
    p.pause(1500);
    say!(out, p.text(open_now) != at.open_word(), "Surprise me opens {}, and the panel shows {}", p.url(), p.text(open_now));
    out
}

/// Nothing pushes the page around while you read it, however long that takes.
fn left_alone(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.first("window.pushed = []; try { new PerformanceObserver(l => l.getEntries().forEach(e => window.pushed.push(e.value.toFixed(4)))).observe({ type: 'layout-shift', buffered: true }); } catch { }");
    p.reload();
    p.pause(7000);
    let pushed = at.list("window.pushed");
    say!(out, !pushed.is_empty(), "the page moves by itself: {}", pushed[..pushed.len().min(4)].join(", "));
    out
}

/// On a low window, the button under the headline is on screen without scrolling.
fn small_laptop(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.size(1280, 650);
    p.pause(200);
    let low = at.list("[...document.querySelectorAll('.hero .btn')].map(b => Math.round(b.getBoundingClientRect().bottom)).filter(y => y > innerHeight)");
    say!(out, !low.is_empty() || p.count(".hero .btn") == 0, "a button under the headline is below the edge of a small laptop: {}", low.join(", "));
    out
}

/// The word list is drawn bit by bit, because all at once freezes a phone, and every file has a fingerprint in its name, because browsers keep old ones.
fn in_parts(at: &At) -> Said {
    let (p, mut out) = (at.page, vec![]);
    p.first(r#"window.most = 0; new MutationObserver(l => { const n = l.flatMap(m => [...m.addedNodes]).reduce((k, e) => k + (e.querySelectorAll ? e.querySelectorAll(".it").length : 0), 0); window.most = Math.max(window.most, window.first ? n : 0); window.first = true; })
      .observe(document, { childList: true, subtree: true });"#);
    p.reload();
    at.settle();
    p.until("document.querySelectorAll('#l-list section').length > 50");
    let (n, most) = (p.count("#l-list .it"), p.num("window.most"));
    say!(out, most > n as f64 / 4.0, "{most} of {n} words are drawn all at once");
    let plain = at.list(r"[...new Set(performance.getEntriesByType('resource').map(e => e.name.split('/').pop()).filter(n => /\.(?:css|js|json|woff2)$/.test(n) && !/\.[0-9a-f]{10}\.\w+$/.test(n)))]");
    say!(out, !plain.is_empty(), "no fingerprint in the name of {}, so browsers keep showing the old one", plain.join(", "));
    out
}

/// How a screen differs from the others.
#[derive(Clone, Copy)]
pub struct Opt {
    pub dark: bool,
    /// Not on this size, or only on this one.
    pub skip: &'static str,
    pub only: &'static str,
    /// Browsers differ most in what keys do, so the screens about keys also run in Firefox.
    pub firefox: bool,
    /// The address does not exist, on purpose.
    pub missing: bool,
    /// A picture of the whole page, and not of what is on screen.
    pub full: bool,
    /// How many seconds it takes in WebKit on GitHub, to give every computer as much to do. A wrong guess only costs time.
    pub cost: u32,
}
const ALL: Opt = Opt { dark: false, skip: "", only: "", firefox: false, missing: false, full: false, cost: 4 };
const DARK: Opt = Opt { dark: true, ..ALL };
const SMALL: Opt = Opt { skip: DESKTOP, ..ALL };
const WIDE: Opt = Opt { only: DESKTOP, ..ALL };
const KEYS: Opt = Opt { only: DESKTOP, firefox: true, cost: 10, ..ALL };
const fn cost(o: Opt, cost: u32) -> Opt {
    Opt { cost, ..o }
}

pub struct Screen {
    pub name: &'static str,
    pub path: &'static str,
    pub visit: Option<Visit>,
    pub opt: Opt,
}
const fn s(name: &'static str, path: &'static str, visit: Visit, opt: Opt) -> Screen {
    Screen { name, path, visit: Some(visit), opt }
}
const fn plain(name: &'static str, path: &'static str, opt: Opt) -> Screen {
    Screen { name, path, visit: None, opt }
}
pub const SCREENS: &[Screen] = &[
    s("A word", "words/debounce/", word, ALL),
    s("A word, dark", "words/debounce/", word, DARK),
    s("A word with a story", "words/accordion/", story, ALL),
    s("A word with a story, dark", "words/accordion/", story, DARK),
    s("A word with every extra", "words/soft-delete/", extras, ALL),
    s("A word with every extra, dark", "words/soft-delete/", extras, DARK),
    s("A word, when to use which", "words/continuous-delivery-vs-deployment/", story, ALL),
    s("A word, before its script", "words/debounce/", own_page, cost(ALL, 7)),
    s("First screen, library", "words/", first_screen, cost(ALL, 8)),
    s("First screen, library as you left it", "words/", chosen, cost(ALL, 8)),
    s("First screen, a word", "words/debounce/", first_screen, cost(ALL, 8)),
    s("First screen, a word from the last topic", "words/working-agreement/", first_screen, cost(ALL, 8)),
    s("First screen, front page", "", first_screen, cost(ALL, 6)),
    s("First screen, what's new", "changes/", first_screen, cost(ALL, 6)),
    s("First screen, a link to a topic", "words/#topic-security", gray_bars, cost(ALL, 7)),
    s("A word, old link", "words/#debounce", old_link, ALL),
    s("A topic, its old link", "words/#topic-interaction-game-feel", old_topic, ALL),
    s("A word, its links", "words/debounce/", links, cost(ALL, 9)),
    s("A word, linked words", "words/debounce/", linked_words, ALL),
    s("A word, linked words, dark", "words/debounce/", linked_words, DARK),
    s("A word, to its topic", "words/debounce/", to_topic, ALL),
    s("The next word", "words/debounce/", next_word, cost(SMALL, 7)),
    s("A closed word", "words/", closed, cost(SMALL, 7)),
    s("A closed word, somewhere else in the list", "words/", closed_elsewhere, cost(SMALL, 14)),
    s("Closed, without the keyboard", "words/", closed_by_hand, cost(ALL, 14)),
    s("Closed with a key or beside it, without the keyboard", "words/", closed_by_key, cost(SMALL, 12)),
    s("A closed word, from its link", "words/debounce/", closed_link, SMALL),
    s("A closed word, from a topic", "words/#topic-security", closed_in_topic, SMALL),
    s("A search and back", "words/", back_to_results, cost(ALL, 9)),
    plain("A search, from its link", "words/?q=slow", ALL),
    s("A search, by another name", "words/?q=logical+deletion", other_name, ALL),
    s("A search, from the front page", "", from_front, ALL),
    s("Back after a search", "words/", back_from_search, WIDE),
    s("A word pulled down", "words/debounce/", pulled, Opt { only: PHONE, ..ALL }),
    s("A random word", "words/", surprise, cost(ALL, 7)),
    s("Random words, and back", "words/", follows, cost(WIDE, 18)),
    s("Random words, back to the list and forward", "words/", follows_back, cost(WIDE, 20)),
    s("A random word, from a word", "words/debounce/", surprise_from_word, cost(SMALL, 10)),
    plain("Library", "words/", ALL),
    s("Library, quiet", "words/", quiet, ALL),
    s("Library, about", "words/", about, cost(ALL, 6)),
    s("Library, about, its note", "words/", about_note, cost(ALL, 7)),
    s("Library, about, its note, dark", "words/", about_note, Opt { dark: true, ..cost(ALL, 7) }),
    s("Library, about, offline", "words/", offline, cost(ALL, 14)),
    s("Library, about, offline, late", "words/", offline_late, cost(ALL, 10)),
    s("Library, beside about", "words/", beside_about, ALL),
    s("Library, beside a word", "words/", beside_word, Opt { only: TABLET, ..ALL }),
    s("Library, both bars", "words/", bars, ALL),
    s("Library, scrolled", "words/", scrolled, ALL),
    s("Library, searching", "words/", search, ALL),
    s("Library, typing a search", "words/", typing, Opt { only: PHONE, ..ALL }),
    s("Library, search cleared", "words/", cleared, ALL),
    s("Library, one result", "words/", one_result, ALL),
    s("Library, a misspelled search", "words/", misspelled, ALL),
    s("Library, a search by phrase", "words/?q=sends+the+form+twice", by_phrase, ALL),
    s("Library, card keys", "words/", card_keys, KEYS),
    s("Library, card keys, dark", "words/", card_keys, Opt { dark: true, ..cost(WIDE, 10) }),
    s("Library, Escape", "words/", escape, KEYS),
    s("Library, arrows through the topics", "words/", long_way, KEYS),
    s("Library, far down", "words/", far_down, cost(ALL, 7)),
    s("Library, smooth", "words/", smooth, cost(ALL, 14)),
    s("Library, topic jump", "words/", topic, cost(Opt { skip: PHONE, ..ALL }, 9)),
    s("Library, pictures", "words/", pictures, ALL),
    s("Library, words", "words/", only_words, ALL),
    s("Library, switching", "words/", switching, cost(ALL, 14)),
    s("Library, switching far down", "words/", switching_far_down, cost(ALL, 14)),
    s("Library, names of the icons", "words/", names, WIDE),
    s("Library, names of the icons, dark", "words/", names, Opt { dark: true, ..WIDE }),
    s("Library, pointing at words", "words/", pointing, cost(WIDE, 7)),
    s("Library, drawn in parts", "words/", in_parts, Opt { only: PHONE, ..ALL }),
    plain("Library, dark", "words/", DARK),
    plain("What's new", "changes/", ALL),
    plain("What's new, dark", "changes/", DARK),
    s("What's new, new words", "changes/#v1-4", new_words, ALL),
    s("What's new, beside a word", "changes/", beside_change, ALL),
    s("What's new, a word", "changes/", changes, ALL),
    s("What's new, a word, dark", "changes/", changes, DARK),
    s("Not found", "words/debouncing/", not_found, Opt { missing: true, ..ALL }),
    s("Not found, dark", "words/debouncing/", not_found, Opt { missing: true, dark: true, ..ALL }),
    plain("Front page", "", Opt { full: true, ..ALL }),
    s("Front page, note", "", front_note, ALL),
    s("Front page, left alone", "", left_alone, cost(Opt { skip: TABLET, ..ALL }, 9)),
    s("Front page, small laptop", "", small_laptop, WIDE),
    plain("Front page, dark", "", DARK),
];

/// The rules for every screen.
pub fn rules(page: &Page) -> Said {
    page.eval(js!("rules")).list().iter().map(Val::to_string).collect()
}
