//! Small things done to text: escaping, fingerprints, and CSS and JavaScript without comments.
use md5::Digest;

/// As Python's html.escape.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            c => out.push(c),
        }
    }
    out
}

/// As Python's html.unescape, for the names that the deck uses. Another one stops the build, so it can't show up as it is.
pub fn unescape(s: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let n = rest[1..].bytes().take_while(|c| c.is_ascii_alphanumeric() || *c == b'#').count();
        let name = &rest[1..1 + n];
        if n == 0 || !rest[1 + n..].starts_with(';') {
            out.push('&');
            rest = &rest[1..];
            continue;
        }
        let code = |h: &str| h.strip_prefix(['x', 'X']).map_or_else(|| h.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
        out.push(match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" => '\u{a0}',
            "hellip" => '…',
            "ndash" => '–',
            "mdash" => '—',
            "rarr" => '→',
            "larr" => '←',
            "times" => '×',
            "middot" => '·',
            "copy" => '©',
            _ => name.strip_prefix('#').and_then(code).and_then(char::from_u32).unwrap_or_else(|| panic!("&{name}; is not in the list in src/text.rs")),
        });
        rest = &rest[n + 2..];
    }
    out + rest
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn md5(s: &str) -> String {
    hex(&md5::Md5::digest(s.as_bytes()))
}
/// The first ten characters of the SHA-256.
pub fn fingerprint(b: &[u8]) -> String {
    hex(&sha2::Sha256::digest(b)[..5])
}

/// "Code smells & more" is code-smells-more.
pub fn slug(s: &str) -> String {
    let low = s.to_lowercase();
    low.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}
