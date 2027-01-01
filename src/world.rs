//! The coastlines behind `{p: map}`. coastlines.txt has one outline per line, as "longitude,latitude" points.
//! They come from Natural Earth (public domain, naturalearthdata.com), the 1:110m land outlines in the npm package world-atlas 2, made simpler: small islands and
//! Antarctica are left out, and points closer than 0.3 degrees to the line between their neighbors too. The far east of Russia goes past 180 degrees, so no country is
//! cut in two.
use crate::art::dist;
use crate::val::Num;
use std::sync::LazyLock;

pub const WORLD: [f64; 4] = [-169.0, -56.0, 191.0, 84.0]; // west, south, east, north
const STRETCH: f64 = 1.25;

static LAND: LazyLock<Vec<Vec<(f64, f64)>>> = LazyLock::new(|| {
    let point = |c: &str| c.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
    include_str!("coastlines.txt").lines().map(|l| l.split_whitespace().map(point).collect()).collect()
});

pub fn height(view: &[f64; 4], w: Num) -> Num {
    w * (view[3] - view[1]) * STRETCH / (view[2] - view[0])
}

/// Where a place on earth is in the picture.
pub fn place((lon, lat): (f64, f64), view: &[f64; 4], x: f64, y: f64, w: f64) -> (f64, f64) {
    let k = w / (view[2] - view[0]);
    (x + (lon - view[0]) * k, y + (view[3] - lat) * k * STRETCH)
}

/// The same line without the corners that are less than `e` off it.
fn simpler(p: &[(f64, f64)], e: f64, out: &mut Vec<(f64, f64)>) {
    if p.len() < 3 {
        out.extend(p);
        return;
    }
    let ((ax, ay), (bx, by)) = (p[0], p[p.len() - 1]);
    let long = dist((ax, ay), (bx, by));
    let off = |(x, y): (f64, f64)| if long != 0.0 { ((bx - ax) * (ay - y) - (ax - x) * (by - ay)).abs() / long } else { dist(p[0], (x, y)) };
    let (mut i, mut far) = (0, f64::NEG_INFINITY);
    for (k, &q) in p.iter().enumerate() {
        let o = off(q);
        if o > far {
            (i, far) = (k, o);
        }
    }
    if far > e {
        simpler(&p[..=i], e, out);
        out.pop();
        simpler(&p[i..], e, out);
    } else {
        out.extend([p[0], p[p.len() - 1]]);
    }
}

/// The path of all land that shows in this view. Outlines run on past its edge, so clip it there.
pub fn outline(view: &[f64; 4], x: f64, y: f64, w: f64) -> String {
    let detail = 0.5;
    let mut out: Vec<String> = vec![];
    let h = height(view, Num::F(w)).f();
    for line in LAND.iter() {
        let p: Vec<(f64, f64)> = line.iter().map(|&p| place(p, view, x, y, w)).collect();
        let most = |f: fn(&(f64, f64)) -> f64| p.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        if most(|q| q.0) < x || -most(|q| -q.0) > x + w || most(|q| q.1) < y || -most(|q| -q.1) > y + h {
            continue;
        }
        let half = p.len() / 2;
        let mut q = vec![];
        simpler(&p[..=half], detail, &mut q);
        q.pop();
        let mut rest = p[half..].to_vec();
        rest.push(p[0]);
        simpler(&rest, detail, &mut q);
        q.pop();
        if q.len() > 3 {
            out.push(format!("M{} Z", q.iter().map(|(a, b)| format!("{a:.1} {b:.1}")).collect::<Vec<_>>().join(" L")));
        }
    }
    out.join(" ")
}
