//! Dots that leave one box, or go into one box, arrive at the same moment. Read from the animation itself, so no browser is needed.
use super::motion::loops;
use super::*;
use crate::art::{order_of, sample_path, strokes, tower};
use crate::rx;
use crate::val::Num;

const LATE: f64 = 0.08; // seconds between two dots that nobody sees

/// Left, top, right, bottom.
type Area = (f64, f64, f64, f64);
type Pt = (f64, f64);
struct Trip {
    stops: Vec<(f64, f64, f64, f64)>, // seconds, x, y, opacity
    long: f64,
    wait: f64,
}
impl Trip {
    /// The seconds at which the dot gets to this box, one for every trip. A dot that stops in front of it arrives when it stops.
    fn reach(&self, b: Area) -> Vec<f64> {
        #[derive(PartialEq)]
        enum Is {
            Gone,
            Outside,
            Away,
            In,
        }
        let (mut out, mut is) = (vec![], Is::Gone);
        for w in self.stops.windows(2) {
            let ((t, x, y, o), (u, x2, y2, o2)) = (w[0], w[1]);
            if o < 0.5 && 0.5 <= o2 {
                is = Is::Outside;
            }
            for k in 0..=400 {
                let f = k as f64;
                let (px, py) = (x + (x2 - x) * f / 400.0, y + (y2 - y) * f / 400.0);
                let inside = b.0 <= px && px <= b.2 && b.1 <= py && py <= b.3;
                if is == Is::Away && o >= 0.5 && o2 >= 0.5 && inside {
                    out.push(t + (u - t) * f / 400.0);
                    is = Is::In;
                } else if is == Is::Outside && !inside {
                    is = Is::Away;
                }
            }
            if o >= 0.5 && 0.5 > o2 {
                if is == Is::Away {
                    out.push(if (x2 - x).hypot(y2 - y) > 1.0 { u } else { t });
                }
                is = Is::Gone;
            }
        }
        out
    }
}

/// The trips of these dots, in the order in which they are drawn.
fn trips(svg: &str, dots: &[String]) -> Vec<Trip> {
    let css: HashMap<&str, _> = loops(svg).into_iter().map(|l| (l.name, l)).collect();
    let wait: HashMap<String, f64> = rx!(r"animation:(\w+) [^}]*?animation-delay:(-?[\d.]+)s").captures_iter(svg).map(|m| m.unwrap()).map(|m| (m[1].to_string(), m[2].parse().unwrap())).collect();
    dots.iter()
        .map(|name| {
            let l = &css[name.as_str()];
            let at = svg.find(&format!(r#"class="{name}""#)).unwrap();
            let m = rx!(r#"\Aclass="\w+"(?: data-mark="")?(?: cx="([-\d.]+)" cy="([-\d.]+)")?(?:><rect x="([-\d.]+)" y="([-\d.]+)" width="([\d.]+)" height="([\d.]+)")?"#).captures(&svg[at..]).unwrap().unwrap();
            let n = |k: usize| m.get(k).unwrap().as_str().parse::<f64>().unwrap();
            let (x0, y0) = if m.get(1).is_some() { (n(1), n(2)) } else { (n(3) + n(5) / 2.0, n(4) + n(6) / 2.0) };
            let stops = l.frames.iter().map(|(p, q)| (p / 100.0 * l.seconds, x0 + q.at().0, y0 + q.at().1, q.seen())).collect();
            Trip { stops, long: l.seconds, wait: wait.get(name).copied().unwrap_or(0.0) }
        })
        .collect()
}

/// Two dots that belong together, with the seconds between their arrivals.
type Pair = (String, String, f64);

fn in_flow(recipe: &Val, svg: &str) -> Vec<Pair> {
    let edges = recipe.at("edges").list();
    let order = order_of(edges);
    let by_hand: HashMap<usize, Vec<i64>> =
        edges.iter().enumerate().filter(|(_, e)| e.yes("step")).map(|(i, e)| (i, if let Val::List(l) = e.at("step") { l.iter().map(|s| s.n().int()).collect() } else { vec![e.at("step").n().int()] })).collect();
    let steps = if !by_hand.is_empty() { by_hand } else if recipe.yes("order") { order.iter().map(|(i, s)| (*i, vec![*s])).collect() } else { HashMap::new() };
    let live: Vec<usize> = (0..edges.len()).filter(|i| steps.contains_key(i) || steps.is_empty() && edges[*i].yes("dots")).collect();
    let names: Vec<String> = rx!(r#"<(?:circle|g) class="(\w+)"(?: data-mark="")?(?: cx="[-\d.]+" cy="[-\d.]+" r="4\.5"|><rect)"#).captures_iter(svg).map(|m| m.unwrap()[1].to_string()).collect();
    let count: Vec<usize> = live.iter().map(|&i| if steps.is_empty() { edges[i].at("dots").f() as usize } else { 1 }).collect();
    let total = count.iter().sum();
    assert!(names.len() >= total, "cannot find every dot");
    let all = trips(svg, &names[..total]);
    let mut first = HashMap::new(); // the first dot of each line
    let mut k = 0;
    for (&i, n) in live.iter().zip(&count) {
        first.insert(i, &all[k]);
        k += n;
    }
    let side = |i: usize, end: &str| edges[i].at(end).to_string();
    let frame = |name: &str| -> Area {
        let n = recipe.at("nodes").list().iter().find(|n| n.at("id").to_string() == name).unwrap();
        let (x, y, w, h) = (n.at("x").n(), n.at("y").f(), n.num("w", 80), n.num("h", 40));
        let (x, w): (Num, Num) = if n.is("shape", "server") { tower(x, w, h) } else { (x, w) };
        (x.f(), y, x.f() + w.f(), y + h.f())
    };
    let rate = |i: usize| (if edges[i].yes("dots") { edges[i].at("dots").f() } else { 1.0 }) / edges[i].num("dur", 1).f();
    let nth = |i: usize| order.get(&i).copied().unwrap_or(0);
    // Traffic that is shared out: this line gets less than comes in, so its dots take turns with the ones of the other lines.
    fn turns(e: usize, seen: &[usize], live: &[usize], edges: &[Val], rate: &dyn Fn(usize) -> f64, nth: &dyn Fn(usize) -> i64) -> bool {
        live.iter().filter(|&&c| edges[c].at("to").same(edges[e].at("from")) && !seen.contains(&c) && nth(c) < nth(e)).any(|&c| {
            let mut seen = seen.to_vec();
            seen.push(e);
            rate(c) > 1.4 * rate(e) || turns(c, &seen, live, edges, rate, nth)
        })
    }
    let shared = |i| turns(i, &[], &live, edges, &rate, &nth);
    let mut out = vec![];
    for (k, &a) in live.iter().enumerate() {
        for &b in &live[k + 1..] {
            if edges[a].yes("blocked") || edges[b].yes("blocked") {
                continue;
            }
            let name = |i| format!("{} to {}", side(i, "from"), side(i, "to"));
            if !steps.is_empty() {
                let sorted = |i: usize| {
                    let mut s = steps[&i].clone();
                    s.sort_by_key(|s| s.abs());
                    s
                };
                let (sa, sb) = (sorted(a), sorted(b));
                for (m, &s) in sa.iter().enumerate() {
                    for (n, &t) in sb.iter().enumerate() {
                        let ends = |i, s: i64| if s < 0 { (side(i, "to"), side(i, "from")) } else { (side(i, "from"), side(i, "to")) };
                        let (p, q) = (ends(a, s), ends(b, t));
                        if s.abs() != t.abs() || p.0 != q.0 && p.1 != q.1 {
                            continue;
                        }
                        // which of its trips in this direction
                        let trip = |all: &[i64], s: i64, j: usize| all[..j].iter().filter(|k| *k * s > 0).count();
                        let (x, y) = (first[&a].reach(frame(&p.1))[trip(&sa, s, m)], first[&b].reach(frame(&q.1))[trip(&sb, t, n)]);
                        out.push((name(a), name(b), (x - y).abs()));
                    }
                }
            } else if order[&a] == order[&b] && rate(a) == rate(b) && (side(a, "from") == side(b, "from") || side(a, "to") == side(b, "to")) && !shared(a) && !shared(b) {
                let (p, q) = (first[&a], first[&b]);
                let (x, y) = (p.reach(frame(&side(a, "to")))[0] + p.wait, q.reach(frame(&side(b, "to")))[0] + q.wait);
                let every = p.long / edges[a].at("dots").f();
                out.push((name(a), name(b), ((x - y + every / 2.0).rem_euclid(every) - every / 2.0).abs()));
            }
        }
    }
    out
}

fn in_scene(recipe: &Val, svg: &str) -> Vec<Pair> {
    let els = drawing::flat(recipe.at("els"));
    let lines: Vec<String> = els.iter().filter(|e| e.yes("dot")).flat_map(|e| strokes(e)).collect();
    let n = lines.len();
    if n < 2 {
        return vec![];
    }
    let names: Vec<String> = rx!(r#"<circle data-mark="" class="(\w+)" cx="0" cy="0"|<g class="(\w+)" data-mark=""><rect"#).captures_iter(svg).map(|m| m.unwrap()).map(|m| m.get(1).or(m.get(2)).unwrap().as_str().to_string()).collect();
    let all = trips(svg, &names[names.len() - n..]);
    let ends: Vec<(Pt, Pt)> = lines.iter().map(|d| sample_path(d)).map(|p| (p[0], p[p.len() - 1])).collect();
    let boxes: Vec<Area> = els
        .iter()
        .filter(|e| e.has("w") && e.has("x") && e.at("w").f() < 200.0 && !matches!(e.at("p").s(), "bars" | "gradient"))
        .map(|e| (e.at("x").f(), e.at("y").f(), e.at("x").f() + e.at("w").f(), e.at("y").f() + e.num("h", 20).f()))
        .collect();
    let away = |b: &Area, q: Pt| (b.0 - q.0).max(0.0).max(q.0 - b.2).hypot((b.1 - q.1).max(0.0).max(q.1 - b.3));
    // the box that a line ends at, or else the spot
    #[derive(PartialEq, Clone, Copy)]
    enum Place {
        Box(Area),
        Spot(f64, f64),
    }
    let place = |q: Pt| {
        let near = boxes.iter().fold(None, |best: Option<&Area>, b| if best.is_none_or(|o| away(b, q) < away(o, q)) { Some(b) } else { best });
        match near {
            Some(b) if away(b, q) <= 24.0 => Place::Box(*b),
            _ => Place::Spot((q.0 / 12.0).round_ties_even(), (q.1 / 12.0).round_ties_even()),
        }
    };
    let places: Vec<(Place, Place)> = ends.iter().map(|e| (place(e.0), place(e.1))).collect();
    fn turn(k: usize, seen: &[usize], places: &[(Place, Place)]) -> usize {
        let before = (0..places.len()).filter(|j| !seen.contains(j) && places[*j].1 == places[k].0);
        1 + before.map(|j| turn(j, &[seen, &[j]].concat(), places)).max().unwrap_or(0)
    }
    let turns: Vec<usize> = (0..n).map(|k| turn(k, &[k], &places)).collect();
    let mut out = vec![];
    for i in 0..n {
        for j in i + 1..n {
            if turns[i] != turns[j] || places[i].0 != places[j].0 && places[i].1 != places[j].1 {
                continue;
            }
            // a line that ends inside a window: where it stops
            let there = |k: usize| all[k].reach(if let Place::Box(b) = places[k].1 && away(&b, ends[k].1) > 0.0 { b } else { (0.0, 0.0, 0.0, 0.0) })[0];
            out.push((format!("line {}", i + 1), format!("line {}", j + 1), (there(i) - there(j)).abs()));
        }
    }
    out
}

/// The dots of a picture that should arrive together, and do not.
pub fn late(d: &Deck, c: &Card) -> Option<Found> {
    let recipe = c.w.at("art");
    let mut late: Vec<Pair> = vec![];
    let moves = |p: &Val| p.is("kind", "flow") || p.is("kind", "scene");
    let mut look = |p: &Val, svg: &str| {
        let all = if p.is("kind", "flow") { in_flow(p, svg) } else if p.is("kind", "scene") { in_scene(p, svg) } else { vec![] };
        late.extend(all.into_iter().filter(|a| a.2 > LATE));
    };
    if !recipe.is("kind", "split") {
        look(recipe, d.plain(c));
    } else {
        let halves = recipe.at("panels").list();
        let alone = halves.iter().filter(|p| moves(p)).count() > 1; // each half on its own, so its dots can be told apart
        for p in halves {
            if alone { look(p, &art::render(c.id, p, "", None)) } else { look(p, d.plain(c)) }
        }
    }
    let worst = late.iter().max_by(|a, b| a.2.total_cmp(&b.2))?;
    Some(found(c.id, "arrive", format!("{} pairs of dots arrive apart, at most {:.2} s ({}, and {})", late.len(), worst.2, worst.0, worst.1)))
}
