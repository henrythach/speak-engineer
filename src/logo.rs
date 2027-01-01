//! The logo: a speech bubble holding a sentence, with one word lit up. The one place it is drawn.
//!
//! `speak icons` turns it into favicon.svg and the home screen icons, and the link previews show it. After a change here, run that and commit what it writes.
use crate::browser::Browser;
use crate::obj;
use crate::val::g;
use crate::words::save;
use std::path::Path;

const BLUE: &str = "#2563eb";
const LINE: &str = "#a9c4ff";

/// The bubble in a 64 x 64 box, white. `word` is the lit-up word: give it the color of the background, so it reads as cut out.
pub fn mark(word: &str) -> String {
    format!(
        r##"<path fill="#fff" d="M17 7H47A12 12 0 0 1 59 19V36A12 12 0 0 1 47 48H16.250L5 57V19A12 12 0 0 1 17 7Z"/><g fill="none" stroke-linecap="round"><path stroke="{LINE}" stroke-width="6" d="M18 20H46M18 35H20"/><path stroke="{word}" stroke-width="11" d="M33.500 35H43.500"/></g>"##
    )
}
/// A blue square with the logo. `corner` is the rounding, 0 to 1. Android may show only the middle circle, 80% wide: at .68 the tip of the tail is just inside it.
fn tile(size: i64, corner: f64) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" style="display:block" width="{size}" height="{size}" viewBox="0 0 64 64"><rect width="64" height="64" rx="{}" fill="{BLUE}"/><g transform="translate(10.240 10.240) scale(.68)">{}</g></svg>"##,
        g(corner * 64.0, 6),
        mark(BLUE)
    )
}
/// For browser tabs. Larger than on the tile, and nearly every edge sits on a multiple of 4, so it is sharp at 16 px.
fn favicon() -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="16" fill="{BLUE}"/><path fill="#fff" d="M20 12H44A8 8 0 0 1 52 20V36A8 8 0 0 1 44 44H22L12 53V20A8 8 0 0 1 20 12Z"/><rect x="20" y="20" width="24" height="4" rx="2" fill="{LINE}"/><rect x="20" y="30" width="4" height="4" rx="2" fill="{LINE}"/><rect x="28" y="28" width="16" height="8" rx="4" fill="{BLUE}"/></svg>"##
    ) + "\n"
}

/// Writes site/favicon.svg and site/icons/. Phones cut the corners themselves, so `apple` and `maskable` are full squares. `icon` has round corners of its own.
pub fn icons(root: &Path) -> String {
    save(root.join("site/favicon.svg"), favicon().as_bytes());
    let browser = Browser::launch("chromium", &[]);
    for (name, size, corner) in [("apple-180", 180, 0.0), ("icon-192", 192, 0.22), ("icon-512", 512, 0.22), ("maskable-512", 512, 0.0)] {
        let page = browser.page(obj! {"viewport": obj! {"width": size, "height": size}});
        page.html(&format!("<style>body{{margin:0;background:none}}</style>{}", tile(size, corner)));
        save(root.join(format!("site/icons/{name}.png")), &page.shot_clear());
        page.close();
    }
    browser.close();
    "site/favicon.svg and site/icons/: commit them.".into()
}
