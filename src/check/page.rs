//! Tries the before-and-after page in a browser, the way the owner uses it, on a desktop and on a phone.
//!
//!   menu      every category with its number of cards; it follows the page and says how many are left; behind a button on a phone
//!   first     the cards to look at first are a category of their own, at the top: whole cards, each with its reason, and not a second time further down
//!   slider    off at the start; then both pictures lie on top of each other, and dragging moves the line. None where nothing changed in the picture
//!   comments  a box on every card. A comment is saved, comes back, and is removed when the box is empty again; without the database it can be copied
//!   yes       an empty box is never a yes on a card that needs one
//!   fit       nothing is wider than the screen, and the floating buttons do not cover each other
//!
//! It tries a page with every kind of card on it, so it also finds what goes wrong with a kind that the coming version does not have.
//! The database of a published page is played by js/store.js, so this can't see whether the real one lets the owner write: try that after publishing.
use super::*;
use crate::browser::{Browser, Page, VERSION};
use crate::compare::{self, Side, Words};
use crate::text::hex;
use crate::{map, obj};
use sha2::Digest;
use std::sync::{Arc, Mutex};

const STORE: &str = include_str!("js/store.js");
const ADDRESS: &str = "http://review.test/"; // a page from a file sometimes forgets what it stored when it is loaded again

/// A plan with every kind of card: a new picture, the same picture with another text, a new card, a screen of the website, and a question.
fn example(d: &Deck) -> (Val, Words, Words) {
    let some: Vec<String> = d.topics.iter().flat_map(|t| &t.words).map(|w| w.at("id").to_string()).step_by(97).take(15).collect();
    let new = compare::now(&d.topics, "now", |i| some.iter().any(|s| s == i));
    let mut old: Words = compare::now(&d.topics, "then", |i| some.iter().any(|s| s == i));
    for k in 0..10 {
        old.get_mut(&some[k]).unwrap().svg = new[&some[k + 1]].svg.replace("@now", "@then");
    }
    let same: &mut Side = old.get_mut(&some[11]).unwrap();
    same.word = same.word.with("def", "Another meaning.".into()).with("catch", Val::Null);
    old.remove(&some[12]);
    let why = Val::from("This is the reason why you should look at it first.");
    let group = |k: usize| {
        let mut all: Vec<(String, Val)> = some[5 * k..5 * k + 5].iter().map(|i| (i.clone(), Val::from("What is different on this card, in a sentence or two."))).collect();
        if k == 1 {
            let icon = Val::from("site/icons/icon-512.png");
            all.push(("screen".into(), map!["title" => "A screen", "note" => "Not a card.", "before" => icon.clone(), "after" => map!["light" => icon.clone(), "dark" => icon]]));
        }
        map!["title" => format!("Category {}", k + 1), "intro" => "An introduction.", "cards" => Val::Map(all)]
    };
    let first = [7, 0, 12].iter().map(|k| (some[*k].clone(), why.clone())).collect();
    let approve = [7, 0].iter().map(|k| (some[*k].clone(), Val::from("Do you want this?"))).collect();
    (map!["version" => "99.0", "title" => "An example", "first" => Val::Map(first), "approve" => Val::Map(approve), "groups" => Val::List((0..3).map(group).collect())], old, new)
}

fn tries(plan: &Val, browser: &Browser, text: &str) -> Vec<String> {
    let groups: Vec<Vec<&str>> = plan.at("groups").list().iter().map(|g| g.at("cards").map().iter().map(|c| c.0.as_str()).collect()).collect();
    let first: Vec<&str> = plan.at("first").map().iter().map(|c| c.0.as_str()).collect();
    let number = groups.iter().flatten().position(|c| *c == first[0]).unwrap() + 1; // the numbers follow the categories
    let groups: Vec<Vec<&str>> = groups.into_iter().map(|g| g.into_iter().filter(|c| !first.contains(c)).collect()).collect();
    let cards: Vec<&str> = first.iter().chain(groups.iter().flatten()).copied().collect(); // as they stand on the page
    let out = Mutex::new(vec![]);
    let serve = |page: &Page| {
        let text = text.to_string();
        page.route(".*", move |r| r.give(&text));
    };
    for (screen, w, h) in [("desktop", 1200, 610), ("phone", 360, 740)] {
        let says = |ok: bool, what: &str| {
            if !ok {
                out.lock().unwrap().push(format!("{screen}: {what}"));
            }
        };
        let phone = screen == "phone";
        let page = browser.page(obj! {"viewport": obj! {"width": w, "height": h}, "hasTouch": phone});
        serve(&page);
        let errors: Arc<Mutex<Vec<String>>> = Default::default();
        let hear = errors.clone();
        page.listen(move |what, said| {
            if what == "pageError" {
                hear.lock().unwrap().push(said.at("error").at("error").text("message", "unknown").into());
            }
        });
        page.first(STORE);
        page.goto(ADDRESS);
        let settle = || page.pause(120);

        // menu
        let counts = page.text("[...document.querySelectorAll('.menu a[data-cards] b')].map(b => b.textContent).filter(Boolean).join()");
        let want = std::iter::once(first.len()).chain(groups.iter().map(Vec::len)).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        says(counts == want, &format!("the numbers in the menu are {counts}, not {want}"));
        says(page.visible("#menu") != phone, "the menu is not where it belongs");
        for k in 1..=groups.len() {
            page.with("k => document.querySelector('#g' + k).scrollIntoView({behavior: 'instant'})", k);
            settle();
            let (at, left) = (page.text("document.querySelector('.menu [aria-current]').getAttribute('href')"), page.text("document.querySelector('.menu .at').textContent"));
            says(phone || page.is("document.querySelector('.menu .at').getBoundingClientRect().top >= 0"), &format!("at category {k}, how many cards are left has scrolled out of the menu"));
            says(at == format!("#g{k}"), &format!("at category {k}, the menu lights up {at}"));
            let before = first.len() + groups[..k - 1].iter().map(Vec::len).sum::<usize>();
            says((before..before + 3).any(|n| left == format!("Card {n} of {}, {} left", cards.len(), cards.len() - n)), &format!("at category {k}, the menu says “{left}”"));
        }
        // what to look at first is a category of its own, at the top, with the whole cards in it and the reason on each
        const TOPS: &str = "(() => { const end = document.querySelector('#g1').getBoundingClientRect().top, top = document.querySelector('#first').getBoundingClientRect().top; return [...document.querySelectorAll('section[data-id]')].filter(s => s.getBoundingClientRect().top > top && s.getBoundingClientRect().bottom <= end && s.querySelector('.why')?.textContent.includes('This is the reason')).map(s => s.dataset.id).join(); })()";
        says(page.text(TOPS) == first.join(","), "the cards to look at first are not at the top themselves, each with its reason");
        if phone {
            page.click("#open");
            says(page.visible("#menu"), "the button does not open the menu");
            page.click(".menu a[href='#g1']");
            settle();
            says(!page.visible("#menu") && page.rect("#g1").y.abs() < 80.0, "a category in the menu does not lead there");
        }
        const FIT: &str = "document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('main *')].every(e => e.closest('svg') || e.getBoundingClientRect().right <= innerWidth + 1)";
        says(page.is(FIT), "something is wider than the screen");
        says(page.is("(() => { const a = document.querySelector('#open'), b = document.querySelector('.sw').getBoundingClientRect(); return b.right <= innerWidth && (!a.offsetWidth || a.getBoundingClientRect().right < b.left && a.getBoundingClientRect().left >= 0); })()"), "the floating buttons cover each other");

        // slider
        says(!page.is("document.body.classList.contains('slide')"), "the slider is on at the start");
        says(page.count(".pics") == cards.len() - 1 && page.count(".pics.differ") + 4 == page.count(".pics"), "a card whose picture did not change has a slider, or one that changed has none");
        const PLACES: &str = "new Set([...document.querySelector('.pics.differ').querySelectorAll('.pic')].map(e => Math.round(e.getBoundingClientRect().top) + ' ' + Math.round(e.getBoundingClientRect().left))).size";
        const TOP: &str = "document.querySelector('.pics.differ').closest('section').getBoundingClientRect().top";
        page.show(".pics.differ");
        says(page.num(PLACES) == 2.0, "the pictures are not beside each other at the start");
        let was = page.num(TOP);
        page.click("#slide");
        settle();
        says(page.num(PLACES) == 1.0, "the slider does not lay the pictures on top of each other");
        let moved = page.num(TOP) - was;
        says(moved.abs() < 3.0 || page.num("scrollY") == 0.0, &format!("the page jumps {moved:.0} when the slider goes on"));
        page.show(".pics.differ");
        let r = page.rect(".pics.differ");
        page.mouse(r.x + r.w / 2.0, r.y + 90.0);
        page.mouse_down();
        page.mouse(r.x + r.w / 4.0, r.y + 90.0);
        page.mouse_up();
        says(page.text("document.querySelector('.grip').getAttribute('aria-valuenow')") == "25", "dragging does not move the line");
        let cuts = page.text("['.was', '.is'].map(q => getComputedStyle(document.querySelector('.pics.differ ' + q + ' .pic')).clipPath).join(' and ')");
        says(cuts.split(" and ").zip(["75%", "25%"]).all(|(c, x)| c.contains(x)), &format!("the pictures are not cut off at the line: {cuts}"));
        says(page.is(FIT), "with the slider, something is wider than the screen");
        page.click("#slide");

        // comments
        let boxes = page.text("[...document.querySelectorAll('section[data-id]')].filter(s => s.querySelectorAll('textarea').length === 1).map(s => s.dataset.id).join()");
        says(boxes == cards.join(","), "not every card has one comment box");
        says(page.is("[...document.querySelectorAll('section[data-id]')].every(s => ['textarea', '.verdict'].every(q => !s.querySelector(q) || Math.abs(s.querySelector(q).getBoundingClientRect().left - s.getBoundingClientRect().left) < 1))"), "a box is not in line with its card: does the page use a class name of style.css?");
        let one = format!("section[data-id='{}'] textarea", cards[0]);
        const SAID: &str = "The arrow is <b>wrong</b>";
        page.fill(&one, SAID);
        page.blur(&one);
        settle();
        let kept = page.eval("saved");
        let mine = kept.at(cards[0]);
        says(kept.map().len() == 1 && mine.is("comment", SAID) && mine.num("number", 0).int() == number as i64, &format!("a comment is saved as {}", kept.json()));
        says(page.text("window.path") == "releases/99.0/comments", "the comments are saved somewhere else than CLAUDE.md says");
        says(page.words(".menu a[href='#first'] em").contains("1 comment"), "the menu does not say where the comment is");
        says(page.words("#sum").starts_with("1 comment."), "the comment is not in the list at the end");
        page.reload();
        settle();
        says(page.value(&one) == SAID, "the comment is gone after a reload");
        page.fill(&one, "");
        page.blur(&one);
        settle();
        says(page.eval("saved").map().is_empty(), "an empty box still counts as a comment");

        // yes
        let mut asked: Vec<&str> = plan.at("approve").map().iter().map(|a| a.0.as_str()).collect();
        asked.sort_by_key(|i| cards.iter().position(|c| c == i));
        says(page.text("[...document.querySelectorAll('.verdict')].map(a => a.closest('section').dataset.id).join()") == asked.join(","), "the question is not on the cards that need a yes");
        let open = |q: &str| page.text(&format!("document.querySelector('{q}').textContent")).contains("needs your yes or no");
        says(open("#sum") && open("#menu"), "nothing says that a yes is still needed");
        page.click(&format!("section[data-id='{}'] .verdict [value=yes]", asked[0]));
        settle();
        says(page.eval("saved").at(asked[0]).is("answer", "yes"), "a yes is not saved");
        errors.lock().unwrap().iter().for_each(|e| says(false, e));
        page.close();
    }

    // without the database: the browser keeps the comment, and the page says to copy it
    let page = browser.page(obj! {});
    serve(&page);
    page.goto(ADDRESS);
    page.fill("section textarea", "Too small");
    page.pause(800);
    page.reload();
    if page.value("section textarea") != "Too small" || !page.words("#sum").contains("Copy them") {
        out.lock().unwrap().push("without the database, a comment is lost or nobody is told to copy it".into());
    }
    page.close();
    out.into_inner().unwrap()
}

pub fn check(d: &Deck) -> Said {
    let (plan, old, new) = example(d);
    let text = compare::page(&d.root, &plan, &old, &new);
    let mut key = sha2::Sha256::new();
    for part in [&d.read("templates/compare.html").unwrap(), &d.read("templates/style.css").unwrap(), include_str!("page.rs"), include_str!("../compare.rs"), STORE, VERSION] {
        key.update(part);
    }
    let (key, file) = (hex(&key.finalize()[..16]), d.root.join("target/measured").join(format!("{}page", d.label)));
    let known = std::fs::read_to_string(&file).is_ok_and(|k| k == key);
    let wrong = if known {
        vec![]
    } else {
        let browser = Browser::launch("chromium", &[]);
        let wrong = tries(&plan, &browser, &text);
        browser.close();
        wrong
    };
    if wrong.is_empty() && !known {
        crate::words::save(file, key.as_bytes());
    }
    let sum = if wrong.is_empty() { "the before-and-after page works on a desktop and on a phone" } else { "the before-and-after page does not work" };
    Said { wrong, sum: sum.into() }
}
