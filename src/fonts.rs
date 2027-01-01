//! Cuts the two bundled fonts down to the characters that the site uses: site/fonts/.
//!
//!     cargo run --release --features fonts -- fonts
//!
//! The site needs this only when a text uses a character for the first time. The build stops and says so.
//! characters.json says which characters the full fonts have, and which ones are in the site's copy.
use crate::map;
use crate::text::unescape;
use crate::words::{names, save};
use hb_subset::{Blob, FontFace, SubsetInput, Tag};
use std::collections::BTreeSet;
use std::path::Path;

pub fn full(root: &Path, name: &str) -> Vec<u8> {
    let file = root.join(format!("media/_{name}.woff2"));
    woofwoof::decompress(&std::fs::read(&file).unwrap()).unwrap_or_else(|| panic!("{} is no font", file.display()))
}
fn known(font: &[u8]) -> BTreeSet<char> {
    FontFace::new(Blob::from_bytes(font).unwrap()).unwrap().covered_codepoints().unwrap().iter().collect()
}

/// Every character that a page may show, with more than enough (and the build says when one is missing).
fn used(root: &Path) -> BTreeSet<char> {
    let mut files = vec![root.join("changelog.yaml")];
    for (folder, end) in [("site", ".html"), ("site", ".js"), ("words", ".yaml")] {
        files.extend(names(&root.join(folder), end).into_iter().map(|f| root.join(folder).join(f)));
    }
    for f in names(&root.join("site"), "").iter().map(|f| root.join("site").join(f)).filter(|f| f.is_dir() && !f.ends_with("_site")) {
        files.extend(names(&f, ".html").into_iter().map(|p| f.join(p)));
    }
    let mut out: BTreeSet<char> = (' '..='~').chain(['—']).collect();
    files.iter().for_each(|f| out.extend(unescape(&std::fs::read_to_string(f).unwrap()).chars().filter(|c| !c.is_control())));
    out
}

pub fn cut(root: &Path) -> String {
    let (chars, mut all, mut said) = (used(root), vec![], vec![]);
    for name in ["inter", "bricolage"] {
        let font = full(root, name);
        let mut how = SubsetInput::new().unwrap();
        let mut keep = how.unicode_set();
        chars.iter().for_each(|c| keep.insert(*c));
        how.layout_feature_tag_set().insert(Tag::new(*b"tnum")); // digits of one width (font-variant-numeric in library.css)
        let small = how.subset_font(&FontFace::new(Blob::from_bytes(&font).unwrap()).unwrap()).unwrap();
        let small = small.underlying_blob().to_vec();
        let data = woofwoof::compress(&small, &[], 11, true).unwrap();
        let (has, kept) = (known(&font), known(&small));
        said.push(format!("{name}: {} characters, {} KB", kept.len(), data.len() / 1024));
        save(root.join(format!("site/fonts/{name}.woff2")), &data);
        all.push((name, map!["has" => has.into_iter().collect::<String>(), "kept" => kept.into_iter().collect::<String>()]));
    }
    // as Python writes it with one space per level, so that only what changed shows up in git
    let list = all.iter().map(|(n, v)| format!(" \"{n}\": {{\n  \"has\": {},\n  \"kept\": {}\n }}", v.at("has").json(), v.at("kept").json())).collect::<Vec<_>>().join(",\n");
    save(root.join("site/fonts/characters.json"), format!("{{\n{list}\n}}\n").as_bytes());
    said.join("\n")
}
