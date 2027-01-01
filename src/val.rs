//! Values as the YAML files hold them, and numbers that behave and print as in Python: 8 stays "8", 8.0 is "8.0", and a division always gives a fraction.
//! The pictures print most numbers as they come out of a sum, so this is what makes them the same to the last digit.
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[derive(Clone, Copy, Debug)]
pub enum Num {
    I(i64),
    F(f64),
}
use Num::{F, I};

impl Num {
    pub fn f(self) -> f64 {
        match self {
            I(i) => i as f64,
            F(f) => f,
        }
    }
    pub fn int(self) -> i64 {
        match self {
            I(i) => i,
            F(f) => f.trunc() as i64,
        }
    }
    pub fn is_zero(self) -> bool {
        self.f() == 0.0
    }
    /// As Python's max(): the first one wins when they are equal.
    pub fn max(self, o: impl Into<Num>) -> Num {
        let o = o.into();
        if o > self { o } else { self }
    }
    pub fn min(self, o: impl Into<Num>) -> Num {
        let o = o.into();
        if o < self { o } else { self }
    }
}
impl From<i32> for Num {
    fn from(v: i32) -> Num {
        I(v as i64)
    }
}
impl From<i64> for Num {
    fn from(v: i64) -> Num {
        I(v)
    }
}
impl From<usize> for Num {
    fn from(v: usize) -> Num {
        I(v as i64)
    }
}
impl From<f64> for Num {
    fn from(v: f64) -> Num {
        F(v)
    }
}
macro_rules! arithmetic {
    ($tr:ident, $f:ident, $op:tt) => {
        impl<T: Into<Num>> $tr<T> for Num {
            type Output = Num;
            fn $f(self, o: T) -> Num {
                match (self, o.into()) {
                    (I(a), I(b)) => I(a $op b),
                    (a, b) => F(a.f() $op b.f()),
                }
            }
        }
        impl $tr<Num> for f64 {
            type Output = Num;
            fn $f(self, o: Num) -> Num {
                F(self $op o.f())
            }
        }
        impl $tr<Num> for i32 {
            type Output = Num;
            fn $f(self, o: Num) -> Num {
                Num::from(self) $op o
            }
        }
    };
}
arithmetic!(Add, add, +);
arithmetic!(Sub, sub, -);
arithmetic!(Mul, mul, *);
impl<T: Into<Num>> Div<T> for Num {
    type Output = Num;
    fn div(self, o: T) -> Num {
        F(self.f() / o.into().f())
    }
}
impl Neg for Num {
    type Output = Num;
    fn neg(self) -> Num {
        match self {
            I(a) => I(-a),
            F(a) => F(-a),
        }
    }
}
impl PartialEq for Num {
    fn eq(&self, o: &Num) -> bool {
        self.f() == o.f()
    }
}
impl PartialOrd for Num {
    fn partial_cmp(&self, o: &Num) -> Option<Ordering> {
        self.f().partial_cmp(&o.f())
    }
}
impl PartialEq<f64> for Num {
    fn eq(&self, o: &f64) -> bool {
        self.f() == *o
    }
}
impl PartialOrd<f64> for Num {
    fn partial_cmp(&self, o: &f64) -> Option<Ordering> {
        self.f().partial_cmp(o)
    }
}

impl fmt::Display for Num {
    /// `{}` is Python's str(), and `{:.1}` its `:.1f`.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (*self, f.precision()) {
            (n, Some(p)) => write!(f, "{:.p$}", n.f()),
            (I(i), None) => write!(f, "{i}"),
            (F(x), None) => {
                let a = x.abs();
                if a != 0.0 && !(1e-4..1e16).contains(&a) {
                    let s = format!("{x:e}"); // 1.5e-7 is 1.5e-07 in Python
                    let (m, e) = s.split_once('e').unwrap();
                    let (sign, e) = e.strip_prefix('-').map_or(('+', e), |e| ('-', e));
                    write!(f, "{m}e{sign}{e:0>2}")
                } else if x.fract() == 0.0 {
                    write!(f, "{x:.1}")
                } else {
                    write!(f, "{x}")
                }
            }
        }
    }
}

/// Python's `:.{p}g`, and `:g` with p = 6.
pub fn g(x: impl Into<Num>, p: usize) -> String {
    let x = x.into().f();
    if x == 0.0 {
        return if x.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let s = format!("{:.*e}", p - 1, x);
    let (m, e) = s.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap();
    let trim = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
    if e < -4 || e >= p as i32 {
        return format!("{}e{}{:02}", trim(m), if e < 0 { '-' } else { '+' }, e.abs());
    }
    trim(&format!("{:.*}", (p as i32 - 1 - e) as usize, x))
}

/// Python's round(x, digits).
pub fn round(x: f64, digits: usize) -> f64 {
    format!("{x:.digits$}").parse().unwrap()
}

/// Python's sum() of fractions, which corrects for what gets lost in rounding.
pub fn sum(items: impl IntoIterator<Item = f64>) -> f64 {
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for v in items {
        let t = s + v;
        c += if s.abs() >= v.abs() { (s - t) + v } else { (v - t) + s };
        s = t;
    }
    if c != 0.0 && c.is_finite() { s + c } else { s }
}

/// Python's `a % b` for fractions.
pub fn modulo(a: f64, b: f64) -> f64 {
    let m = a % b;
    if m != 0.0 && (m < 0.0) != (b < 0.0) { m + b } else { m }
}

#[derive(Clone, Debug)]
pub enum Val {
    Null,
    Bool(bool),
    Num(Num),
    Str(String),
    List(Vec<Val>),
    Map(Vec<(String, Val)>),
}

pub static NULL: Val = Val::Null;

/// For check_recipe.py, which finds keys in a recipe that nothing reads. Every part of a watched recipe has a number under this key, which its copies keep.
const PART: &str = "\u{1}part";
static WATCHED: AtomicBool = AtomicBool::new(false);
static READ: Mutex<BTreeSet<(i64, String)>> = Mutex::new(BTreeSet::new());

fn note_read(m: &[(String, Val)], k: &str) {
    if let Some((_, Val::Num(n))) = m.iter().find(|(q, _)| q == PART) {
        READ.lock().unwrap().insert((n.int(), k.into()));
    }
}
/// What `f` gives, and which keys of which part it read.
pub fn watch<T>(f: impl FnOnce() -> T) -> (T, BTreeSet<(i64, String)>) {
    READ.lock().unwrap().clear();
    WATCHED.store(true, Relaxed);
    let out = f();
    WATCHED.store(false, Relaxed);
    (out, std::mem::take(&mut READ.lock().unwrap()))
}
/// What a bare yes, no, on or off turns into as a key. It is no text, so it never matches one.
const TRUE_KEY: &str = "\u{1}True";
const FALSE_KEY: &str = "\u{1}False";

impl Val {
    pub fn get(&self, k: &str) -> Option<&Val> {
        match self {
            Val::Map(m) => {
                let found = m.iter().find(|(q, _)| q == k).map(|(_, v)| v);
                if WATCHED.load(Relaxed) && found.is_some() {
                    note_read(m, k);
                }
                found
            }
            _ => None,
        }
    }
    pub fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    /// The value, or Null. Panics never: a missing key is as good as an empty one almost everywhere.
    pub fn at(&self, k: &str) -> &Val {
        self.get(k).unwrap_or(&NULL)
    }
    /// The value only when it counts as true in Python: not empty, not 0, not false.
    pub fn some(&self, k: &str) -> Option<&Val> {
        self.get(k).filter(|v| v.truthy())
    }
    pub fn yes(&self, k: &str) -> bool {
        self.some(k).is_some()
    }
    pub fn flag(&self, k: &str, default: bool) -> bool {
        self.get(k).map_or(default, Val::truthy)
    }
    pub fn truthy(&self) -> bool {
        match self {
            Val::Null => false,
            Val::Bool(b) => *b,
            Val::Num(n) => !n.is_zero(),
            Val::Str(s) => !s.is_empty(),
            Val::List(l) => !l.is_empty(),
            Val::Map(m) => !m.is_empty(),
        }
    }
    pub fn n(&self) -> Num {
        match self {
            Val::Num(n) => *n,
            Val::Bool(b) => I(*b as i64),
            v => panic!("expected a number, got {v:?}"),
        }
    }
    pub fn f(&self) -> f64 {
        self.n().f()
    }
    pub fn s(&self) -> &str {
        match self {
            Val::Str(s) => s,
            v => panic!("expected a text, got {v:?}"),
        }
    }
    pub fn list(&self) -> &[Val] {
        match self {
            Val::List(l) => l,
            Val::Null => &[],
            v => panic!("expected a list, got {v:?}"),
        }
    }
    pub fn map(&self) -> &[(String, Val)] {
        match self {
            Val::Map(m) => m,
            Val::Null => &[],
            v => panic!("expected keys and values, got {v:?}"),
        }
    }
    /// `{**self, k: v}`
    pub fn with(&self, k: &str, v: Val) -> Val {
        let mut m = self.map().to_vec();
        match m.iter_mut().find(|(q, _)| q == k) {
            Some(e) => e.1 = v,
            None => m.push((k.into(), v)),
        }
        Val::Map(m)
    }
    pub fn num(&self, k: &str, default: impl Into<Num>) -> Num {
        self.get(k).map_or_else(|| default.into(), Val::n)
    }
    pub fn text<'a>(&'a self, k: &str, default: &'a str) -> &'a str {
        self.get(k).map_or(default, Val::s)
    }
    pub fn strs(&self, k: &str) -> Vec<&str> {
        self.at(k).list().iter().map(Val::s).collect()
    }
    pub fn is(&self, k: &str, s: &str) -> bool {
        matches!(self.get(k), Some(Val::Str(v)) if v == s)
    }

    /// Equal as in Python: the order of the keys does not matter, and 1 is 1.0.
    pub fn same(&self, o: &Val) -> bool {
        match (self, o) {
            (Val::Null, Val::Null) => true,
            (Val::Str(a), Val::Str(b)) => a == b,
            (Val::Bool(_) | Val::Num(_), Val::Bool(_) | Val::Num(_)) => self.n() == o.n(),
            (Val::List(a), Val::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y)),
            (Val::Map(a), Val::Map(b)) => a.len() == b.len() && a.iter().all(|(k, v)| o.get(k).is_some_and(|w| v.same(w))),
            _ => false,
        }
    }

    pub fn json(&self) -> String {
        let mut out = String::new();
        self.write_json(&mut out);
        out
    }
    pub fn write_json(&self, out: &mut String) {
        match self {
            Val::Null => out.push_str("null"),
            Val::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Val::Num(n) => out.push_str(&n.to_string()),
            Val::Str(s) => quote(s, out),
            Val::List(l) => {
                out.push('[');
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        out.push(',')
                    }
                    v.write_json(out);
                }
                out.push(']');
            }
            Val::Map(m) => {
                out.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',')
                    }
                    quote(
                        if k == TRUE_KEY {
                            "true"
                        } else if k == FALSE_KEY {
                            "false"
                        } else {
                            k
                        },
                        out,
                    );
                    out.push(':');
                    v.write_json(out);
                }
                out.push('}');
            }
        }
    }
}
impl fmt::Display for Val {
    /// Python's str().
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Val::Null => f.write_str("None"),
            Val::Bool(b) => f.write_str(if *b { "True" } else { "False" }),
            Val::Num(n) => n.fmt(f),
            Val::Str(s) => f.write_str(s),
            v => panic!("a list or a map where a text should be: {}", v.json()),
        }
    }
}
impl From<&str> for Val {
    fn from(s: &str) -> Val {
        Val::Str(s.into())
    }
}
impl From<String> for Val {
    fn from(s: String) -> Val {
        Val::Str(s)
    }
}
impl From<Num> for Val {
    fn from(n: Num) -> Val {
        Val::Num(n)
    }
}
impl From<bool> for Val {
    fn from(b: bool) -> Val {
        Val::Bool(b)
    }
}
/// `map![ "p" => "person", "x" => x ]`
#[macro_export]
macro_rules! map {
    ($($k:expr => $v:expr),* $(,)?) => { $crate::val::Val::Map(vec![$(($k.to_string(), $crate::val::Val::from($v))),*]) };
}

/// A JSON string, with everything but quotes, backslashes, and control characters as it is.
pub fn quote(s: &str, out: &mut String) {
    out.reserve(s.len() + 2);
    out.push('"');
    let (b, mut done) = (s.as_bytes(), 0);
    for (i, &c) in b.iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' {
            continue;
        }
        out.push_str(&s[done..i]);
        done = i + 1;
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            8 => out.push_str("\\b"),
            12 => out.push_str("\\f"),
            c => out.push_str(&format!("\\u{c:04x}")),
        }
    }
    out.push_str(&s[done..]);
    out.push('"');
}

pub fn quoted(s: &str) -> String {
    let mut out = String::new();
    quote(s, &mut out);
    out
}

/// Reads JSON that this repo wrote itself (history/).
pub fn parse_json(s: &str) -> Val {
    let mut p = Json { s, i: 0 };
    p.value()
}
struct Json<'a> {
    s: &'a str,
    i: usize,
}
impl Json<'_> {
    fn peek(&mut self) -> u8 {
        let b = self.s.as_bytes();
        while b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
        b[self.i]
    }
    fn items(&mut self, end: u8, mut f: impl FnMut(&mut Self)) {
        self.i += 1;
        while self.peek() != end {
            f(self);
            if self.peek() == b',' {
                self.i += 1;
            }
        }
        self.i += 1;
    }
    fn string(&mut self) -> String {
        self.peek();
        self.i += 1;
        let (b, mut out) = (self.s.as_bytes(), String::new());
        loop {
            let n = memchr::memchr2(b'"', b'\\', &b[self.i..]).expect("JSON: a string does not end");
            out.push_str(&self.s[self.i..self.i + n]);
            self.i += n + 1;
            if b[self.i - 1] == b'"' {
                return out;
            }
            self.i += 1;
            match b[self.i - 1] {
                b'n' => out.push('\n'),
                b't' => out.push('\t'),
                b'r' => out.push('\r'),
                b'b' => out.push('\u{8}'),
                b'f' => out.push('\u{c}'),
                b'u' => {
                    out.push(char::from_u32(u32::from_str_radix(&self.s[self.i..self.i + 4], 16).unwrap()).expect("JSON: half a character"));
                    self.i += 4;
                }
                c => out.push(c as char),
            }
        }
    }
    fn value(&mut self) -> Val {
        match self.peek() {
            b'{' => {
                let mut m = vec![];
                self.items(b'}', |p| {
                    let k = p.string();
                    assert!(p.peek() == b':');
                    p.i += 1;
                    m.push((k, p.value()));
                });
                Val::Map(m)
            }
            b'[' => {
                let mut l = vec![];
                self.items(b']', |p| l.push(p.value()));
                Val::List(l)
            }
            b'"' => Val::Str(self.string()),
            _ => {
                let rest = &self.s[self.i..];
                let word = &rest[..rest.find([',', '}', ']', ' ', '\n']).unwrap_or(rest.len())];
                self.i += word.len();
                match word {
                    "null" => Val::Null,
                    "true" => Val::Bool(true),
                    "false" => Val::Bool(false),
                    w => w.parse().map(I).or_else(|_| w.parse().map(F)).map(Val::Num).unwrap_or_else(|_| panic!("JSON: what is {w}?")),
                }
            }
        }
    }
}

// ---------------------------------------------------------------- YAML
use saphyr_parser::{Event, Parser, ScalarStyle};

/// Reads YAML with the rules that PyYAML has (YAML 1.1), because the files were written for it: yes, no, on, and off without quotes are true and false.
pub fn parse_yaml(text: &str, name: &str) -> Val {
    enum Open {
        List(Vec<Val>),
        Map(Vec<(String, Val)>, Option<String>),
    }
    let mut stack: Vec<Open> = vec![];
    for e in Parser::new_from_str(text) {
        let (e, at) = e.unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut v = match e {
            Event::Scalar(s, style, ..) => {
                if style == ScalarStyle::Plain {
                    plain(&s)
                } else {
                    Val::Str(s.into_owned())
                }
            }
            Event::SequenceStart(..) => {
                stack.push(Open::List(vec![]));
                continue;
            }
            Event::MappingStart(..) => {
                stack.push(Open::Map(vec![], None));
                continue;
            }
            Event::SequenceEnd | Event::MappingEnd => match stack.pop().unwrap() {
                Open::List(l) => Val::List(l),
                Open::Map(m, _) => Val::Map(m),
            },
            Event::Alias(_) => panic!("{name}, line {}: write it out, without * and &", at.start.line()),
            _ => continue,
        };
        match stack.last_mut() {
            None => return v,
            Some(Open::List(l)) => l.push(v),
            Some(Open::Map(m, key)) => match key.take() {
                None => {
                    *key = Some(match &mut v {
                        Val::Str(s) => std::mem::take(s),
                        Val::Bool(b) => if *b { TRUE_KEY } else { FALSE_KEY }.into(),
                        v => v.to_string(),
                    })
                }
                Some(k) => match m.iter_mut().find(|(q, _)| *q == k) {
                    Some(e) => e.1 = v, // the last one wins, as in PyYAML
                    None => m.push((k, v)),
                },
            },
        }
    }
    Val::Null
}

/// What a value without quotes means.
fn plain(s: &str) -> Val {
    match s {
        "" | "~" | "null" | "Null" | "NULL" => return Val::Null,
        "yes" | "Yes" | "YES" | "true" | "True" | "TRUE" | "on" | "On" | "ON" => return Val::Bool(true),
        "no" | "No" | "NO" | "false" | "False" | "FALSE" | "off" | "Off" | "OFF" => return Val::Bool(false),
        _ => {}
    }
    let first = s.as_bytes()[0];
    if first.is_ascii_digit() || matches!(first, b'-' | b'+' | b'.') { number(s).map_or_else(|| Val::Str(s.into()), Val::Num) } else { Val::Str(s.into()) }
}

/// Int and float as PyYAML sees them: 010 is octal, 1_000 is a thousand, 1:30 is ninety, and 1e5 is no number without a dot and a sign.
fn number(s: &str) -> Option<Num> {
    let (neg, body) = match s.as_bytes()[0] {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    if !body.bytes().any(|c| c.is_ascii_digit()) || body.starts_with('_') {
        return None;
    }
    let clean = body.replace('_', "");
    let sign = |i: i64| I(if neg { -i } else { i });
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
    if digits(&clean) {
        return if clean.len() > 1 && clean.starts_with('0') { i64::from_str_radix(&clean, 8).ok().map(sign) } else { clean.parse().ok().map(sign) };
    }
    if let Some(h) = clean.strip_prefix("0x") {
        return i64::from_str_radix(h, 16).ok().map(sign);
    }
    if let Some(b) = clean.strip_prefix("0b") {
        return i64::from_str_radix(b, 2).ok().map(sign);
    }
    if clean.contains(':') {
        let parts: Vec<&str> = clean.split(':').collect();
        let (last, rest) = parts.split_last()?;
        let sixty = |t: &str| digits(t) && t.len() <= 2 && t.parse::<u8>().unwrap() < 60;
        if !digits(rest[0]) || !rest[1..].iter().all(|t| sixty(t)) {
            return None;
        }
        let high = rest.iter().fold(0i64, |a, t| a * 60 + t.parse::<i64>().unwrap());
        if sixty(last) {
            return if rest[0].starts_with('0') { None } else { Some(sign(high * 60 + last.parse::<i64>().unwrap())) };
        }
        let (a, b) = last.split_once('.')?;
        if !sixty(a) || !(b.is_empty() || digits(b)) {
            return None;
        }
        let v = (high * 60) as f64 + last.parse::<f64>().ok()?;
        return Some(F(if neg { -v } else { v }));
    }
    let (mantissa, exponent) = match clean.find(['e', 'E']) {
        Some(i) => (&clean[..i], Some(&clean[i + 1..])),
        None => (&clean[..], None),
    };
    let (a, b) = mantissa.split_once('.')?;
    if !(a.is_empty() || digits(a)) || !(b.is_empty() || digits(b)) || a.is_empty() && b.is_empty() {
        return None;
    }
    if let Some(e) = exponent {
        if !e.starts_with(['-', '+']) || !digits(&e[1..]) {
            return None;
        }
    }
    clean.parse::<f64>().ok().map(|v| F(if neg { -v } else { v }))
}
