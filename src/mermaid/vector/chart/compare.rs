//! The drawing of the new layout measured against the drawing of the layered layout.
//!
//! The test prints each node, edge, label and frame in both drawings and counts where they part.

use super::*;

/// The distance within which 2 drawings put a point at one place.
const MATCH: f64 = 2.0;

/// The points of a path: its start, the vertex of each corner, and its end.
///
/// A move inside a path is the cut of a label: the path runs on through it.
/// A rounded corner stands at the meeting of its 2 tangents.
/// A point in line with its neighbours is no corner.
fn vertices(path: &[Seg]) -> Vec<P> {
    let mut points: Vec<P> = Vec::new();
    let mut at = (0.0, 0.0);
    for (k, s) in path.iter().enumerate() {
        match *s {
            Seg::Move(p) if k == 0 => points.push(p),
            Seg::Move(p) | Seg::Line(p) => points.push(p),
            Seg::Curve(c1, c2, p) => {
                let d1 = (c1.0 - at.0, c1.1 - at.1);
                let d2 = (p.0 - c2.0, p.1 - c2.1);
                let det = d1.0 * d2.1 - d1.1 * d2.0;
                if det.abs() < 1e-9 {
                    points.push(p);
                } else {
                    let t = ((c2.0 - at.0) * d2.1 - (c2.1 - at.1) * d2.0) / det;
                    points.push((at.0 + d1.0 * t, at.1 + d1.1 * t));
                }
            }
        }
        at = end_point(s);
    }
    if let Some(&p) = path.last().map(end_point).as_ref()
        && points
            .last()
            .is_none_or(|q| (q.0 - p.0).hypot(q.1 - p.1) > 1e-6)
    {
        points.push(p);
    }
    points.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6);
    let mut out: Vec<P> = Vec::new();
    for (k, &p) in points.iter().enumerate() {
        if k > 0 && k + 1 < points.len() {
            let (a, b) = (out[out.len() - 1], points[k + 1]);
            let cross = (p.0 - a.0) * (b.1 - p.1) - (p.1 - a.1) * (b.0 - p.0);
            let len = (p.0 - a.0).hypot(p.1 - a.1) * (b.0 - p.0).hypot(b.1 - p.1);
            if len > 0.0 && cross.abs() / len < 1e-3 {
                continue;
            }
        }
        out.push(p);
    }
    out
}

/// The side of a node of centre `c`, width `w` and height `h` that point `p` touches.
fn side(p: P, (c, w, h): (P, f64, f64)) -> &'static str {
    let (dx, dy) = ((p.0 - c.0) / (w / 2.0), (p.1 - c.1) / (h / 2.0));
    if dy.abs() >= dx.abs() {
        if dy < 0.0 { "top" } else { "bottom" }
    } else if dx < 0.0 {
        "left"
    } else {
        "right"
    }
}

fn far(a: P, b: P) -> bool {
    (a.0 - b.0).abs() > MATCH || (a.1 - b.1).abs() > MATCH
}

fn rect_far(a: [f64; 4], b: [f64; 4]) -> bool {
    (0..4).any(|i| (a[i] - b[i]).abs() > MATCH)
}

fn show(p: P) -> String {
    format!("({:.1},{:.1})", p.0, p.1)
}

fn show_rect(r: [f64; 4]) -> String {
    format!("[{:.1} {:.1} {:.1} {:.1}]", r[0], r[1], r[2], r[3])
}

/// The comparison of the drawing `new` with the drawing `old` of `flow`: 1 line per item, then
/// the deviations by kind, nodes, edges, labels and frames.
fn compare(flow: &Flow, old: &Drawing, new: &Drawing) -> (String, [usize; 4]) {
    use std::fmt::Write;
    let mut out = String::new();
    let mut count = [0usize; 4];
    // The drawings move so that the box of the first node stands at one place.
    let corner = |d: &Drawing| {
        d.boxes
            .first()
            .map_or((0.0, 0.0), |&(c, w, h, _)| (c.0 - w / 2.0, c.1 - h / 2.0))
    };
    let (a, b) = (corner(old), corner(new));
    let shift = (a.0 - b.0, a.1 - b.1);
    let moved = |p: P| (p.0 + shift.0, p.1 + shift.1);
    let moved_rect = |r: [f64; 4]| {
        [
            r[0] + shift.0,
            r[1] + shift.1,
            r[2] + shift.0,
            r[3] + shift.1,
        ]
    };
    let rect = |(c, w, h, _): (P, f64, f64, bool)| {
        [c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0]
    };
    let mark = |bad: bool| if bad { "DEVIATES" } else { "ok" };
    let _ = writeln!(out, "nodes");
    for (v, (&o, &n)) in old.boxes.iter().zip(&new.boxes).enumerate() {
        let (ro, rn) = (rect(o), moved_rect(rect(n)));
        let bad = rect_far(ro, rn);
        count[0] += usize::from(bad);
        let _ = writeln!(
            out,
            "  {} {} old {} new {}",
            mark(bad),
            super::rules::node_name(flow, v),
            show_rect(ro),
            show_rect(rn)
        );
    }
    let _ = writeln!(out, "edges");
    // The edges between 2 nodes, then each loop as the drawing reads it back.
    let laid: Vec<usize> = (0..flow.edges.len())
        .filter(|&e| flow.edges[e].from != flow.edges[e].to)
        .collect();
    let mut pairs: Vec<(usize, Vec<Seg>, Vec<Seg>)> = laid
        .iter()
        .zip(old.paths.iter().zip(&new.paths))
        .map(|(&e, (po, pn))| (e, po.clone(), pn.clone()))
        .collect();
    let (lo, ln) = (
        super::rules::loops_of(flow, old),
        super::rules::loops_of(flow, new),
    );
    for ((e, po), (_, pn)) in lo.into_iter().zip(ln) {
        match (po, pn) {
            (Some(po), Some(pn)) => pairs.push((e, po, pn)),
            (po, pn) => {
                count[1] += 1;
                let _ = writeln!(
                    out,
                    "  DEVIATES loop of {}: read back old {} new {}",
                    super::rules::node_name(flow, flow.edges[e].from),
                    po.is_some(),
                    pn.is_some()
                );
            }
        }
    }
    for (e, po, pn) in &pairs {
        let (e, po, pn) = (*e, po, pn);
        let vo = vertices(po);
        let vn: Vec<P> = vertices(pn).into_iter().map(moved).collect();
        let node = |d: &Drawing, v: usize, shift: P| {
            let (c, w, h, _) = d.boxes[v];
            ((c.0 + shift.0, c.1 + shift.1), w, h)
        };
        let edge = &flow.edges[e];
        let ends = |pts: &[P], d: &Drawing, shift: P| {
            [
                side(pts[0], node(d, edge.from, shift)),
                side(pts[pts.len() - 1], node(d, edge.to, shift)),
            ]
        };
        let (so, sn) = (ends(&vo, old, (0.0, 0.0)), ends(&vn, new, shift));
        let mut why: Vec<String> = Vec::new();
        if so != sn {
            why.push(format!("sides {so:?} {sn:?}"));
        }
        if vo.len() != vn.len() {
            why.push(format!("corners {} {}", vo.len() - 2, vn.len() - 2));
        } else if let Some(i) = (0..vo.len()).find(|&i| far(vo[i], vn[i])) {
            why.push(format!("point {i} {} {}", show(vo[i]), show(vn[i])));
        }
        count[1] += usize::from(!why.is_empty());
        let line = |v: &[P]| v.iter().map(|&p| show(p)).collect::<Vec<_>>().join(" ");
        let _ = writeln!(
            out,
            "  {} {} -> {} {}\n    old {} {}\n    new {} {}",
            mark(!why.is_empty()),
            super::rules::node_name(flow, edge.from),
            super::rules::node_name(flow, edge.to),
            why.join(", "),
            so.join("/"),
            line(&vo),
            sn.join("/"),
            line(&vn)
        );
    }
    let _ = writeln!(out, "labels");
    for (k, (&o, &n)) in old.pills.iter().zip(&new.pills).enumerate() {
        let n = moved_rect(n);
        let bad = rect_far(o, n);
        count[2] += usize::from(bad);
        let _ = writeln!(
            out,
            "  {} {k} old {} new {}",
            mark(bad),
            show_rect(o),
            show_rect(n)
        );
    }
    if old.pills.len() != new.pills.len() {
        count[2] += 1;
        let _ = writeln!(
            out,
            "  DEVIATES pills {} {}",
            old.pills.len(),
            new.pills.len()
        );
    }
    let _ = writeln!(out, "frames");
    let pairs = old
        .frames
        .iter()
        .zip(&new.frames)
        .map(|p| ("frame", p))
        .chain(old.titles.iter().zip(&new.titles).map(|p| ("title", p)));
    for (k, (what, (o, n))) in pairs.enumerate() {
        let bad = match (o, n) {
            (Some(o), Some(n)) => rect_far(*o, moved_rect(*n)),
            (None, None) => false,
            _ => true,
        };
        count[3] += usize::from(bad);
        let r = |x: &Option<[f64; 4]>, m: bool| {
            x.map_or("none".to_string(), |r| {
                show_rect(if m { moved_rect(r) } else { r })
            })
        };
        let _ = writeln!(
            out,
            "  {} {what} {k} old {} new {}",
            mark(bad),
            r(o, false),
            r(n, true)
        );
    }
    let total: usize = count.iter().sum();
    let _ = writeln!(
        out,
        "kinds: nodes {} edges {} labels {} frames {}",
        count[0], count[1], count[2], count[3]
    );
    let _ = writeln!(out, "deviations: {total}");
    (out, count)
}

/// Prints the comparison of the drawing of the diagram that the standard input reads, by the new
/// layout, with its drawing by the layered layout.
#[test]
#[ignore]
fn compare_the_new_engine_with_the_old_one() {
    let Some((_, code)) = super::rules::given() else {
        return;
    };
    let (flow, kind) = super::rules::read(&code).expect("a diagram");
    let old = choose_with(&flow, kind, layered::layout).expect("drawn by the old layout");
    let new = choose_with(&flow, kind, crate::mermaid::vector::engine::layout)
        .expect("drawn by the new layout");
    let (text, _) = compare(&flow, &old, &new);
    println!("{text}");
}
