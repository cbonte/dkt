//! Geometry shared by the routes: rounded corners, pills of labels, searches on a line.

use crate::mermaid::vector::layered::{CORNER, P, Seg};

/// Offset across under which 2 positions are one, and slack of a length computed from others.
pub(super) const EPS: f64 = 1e-6;

/// The length that a rounded corner of radius `CORNER` takes from each line it joins, when
/// they meet at `angle` radians.
pub(super) fn tangent(angle: f64) -> f64 {
    CORNER * (angle / 2.0).tan()
}

/// The first `s` from `lo` to `hi` where `ok`, which holds from some point on.
pub(super) fn first(lo: f64, hi: f64, ok: &dyn Fn(f64) -> bool) -> Option<f64> {
    if ok(lo) {
        return Some(lo);
    }
    if !ok(hi) {
        return None;
    }
    let (mut a, mut b) = (lo, hi);
    while b - a > EPS {
        let mid = (a + b) / 2.0;
        if ok(mid) {
            b = mid;
        } else {
            a = mid;
        }
    }
    Some(b)
}

/// The last `s` from `lo` to `hi` where `ok`, which holds up to some point.
pub(super) fn last(lo: f64, hi: f64, ok: &dyn Fn(f64) -> bool) -> Option<f64> {
    first(-hi, -lo, &|s| ok(-s)).map(|s| -s)
}

/// The distance from `p` to the outline of the pill of `size`, across and along, centred at
/// `c`, negative inside.
/// The pill is a run between 2 half circles of the radius of its smaller half.
pub(super) fn off_pill(p: P, c: P, size: (f64, f64)) -> f64 {
    let radius = size.0.min(size.1) / 2.0;
    let core = (size.0 / 2.0 - radius, size.1 / 2.0 - radius);
    let q = (
        ((p.0 - c.0).abs() - core.0).max(0.0),
        ((p.1 - c.1).abs() - core.1).max(0.0),
    );
    q.0.hypot(q.1) - radius
}

/// The distance from the centre of a pill of `size` to its outline along the unit heading `u`.
pub(super) fn chord(u: P, size: (f64, f64)) -> f64 {
    let (mut a, mut b) = (0.0, size.0 + size.1);
    while b - a > EPS {
        let mid = (a + b) / 2.0;
        if off_pill((u.0 * mid, u.1 * mid), (0.0, 0.0), size) < 0.0 {
            a = mid;
        } else {
            b = mid;
        }
    }
    b
}

/// A point of a path, and what the path does there.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mark {
    /// The path passes on.
    Plain,
    /// The path turns with a rounded corner.
    Round,
    /// The path stops at the outline of its label.
    CutIn,
    /// The path starts again at the outline of its label.
    CutOut,
}

/// The distance from the line `a`-`b` to the outline of the pill of `size` centred at `c`, 0
/// when they meet.
pub(super) fn to_pill(a: P, b: P, c: P, size: (f64, f64)) -> f64 {
    let radius = size.0.min(size.1) / 2.0;
    let core = [
        c.0 - size.0 / 2.0 + radius,
        c.1 - size.1 / 2.0 + radius,
        c.0 + size.0 / 2.0 - radius,
        c.1 + size.1 / 2.0 - radius,
    ];
    (to_box(a, b, core) - radius).max(0.0)
}

/// The distance from the line `a`-`b` to the box `r`: low across, low along, high across, high
/// along. 0 when the line enters the box.
pub(super) fn to_box(a: P, b: P, r: [f64; 4]) -> f64 {
    let point = |p: P| {
        let dx = (r[0] - p.0).max(p.0 - r[2]).max(0.0);
        let dy = (r[1] - p.1).max(p.1 - r[3]).max(0.0);
        dx.hypot(dy)
    };
    let corners = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])];
    let cross = |o: P, p: P, q: P| (p.0 - o.0) * (q.1 - o.1) - (p.1 - o.1) * (q.0 - o.0);
    // A line of no length, or one along a side of the box, meets it only where its points do.
    let proper = (b.0 - a.0).hypot(b.1 - a.1) > EPS;
    let meets = proper
        && (0..4).any(|i| {
            let (c, d) = (corners[i], corners[(i + 1) % 4]);
            let (p, q) = (cross(a, b, c), cross(a, b, d));
            p.abs() + q.abs() > EPS && p * q <= 0.0 && cross(c, d, a) * cross(c, d, b) <= 0.0
        });
    if meets || point(a) == 0.0 || point(b) == 0.0 {
        return 0.0;
    }
    let to_line = |p: P| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx * dx + dy * dy;
        let t = if len < EPS {
            0.0
        } else {
            (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0)
        };
        (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
    };
    corners
        .iter()
        .map(|&c| to_line(c))
        .fold(point(a).min(point(b)), f64::min)
}

/// The pieces of a path through `points`, each point marked `Round` turned with a rounded
/// corner of radius `CORNER`.
pub(super) fn segments(points: &[(P, Mark)]) -> Vec<Seg> {
    let mut out = vec![Seg::Move(points[0].0)];
    for k in 1..points.len() {
        let (p, mark) = points[k];
        match mark {
            Mark::CutOut => out.push(Seg::Move(p)),
            Mark::Round if k + 1 < points.len() => {
                let (a, c) = (points[k - 1].0, points[k + 1].0);
                let u1 = unit(a, p);
                let u2 = unit(p, c);
                let turn = (u1.0 * u2.0 + u1.1 * u2.1).clamp(-1.0, 1.0).acos();
                if turn < EPS {
                    out.push(Seg::Line(p));
                    continue;
                }
                let t = tangent(turn);
                let k = 4.0 / 3.0 * (turn / 4.0).tan() * CORNER;
                let s = (p.0 - u1.0 * t, p.1 - u1.1 * t);
                let e = (p.0 + u2.0 * t, p.1 + u2.1 * t);
                out.push(Seg::Line(s));
                out.push(Seg::Curve(
                    (s.0 + u1.0 * k, s.1 + u1.1 * k),
                    (e.0 - u2.0 * k, e.1 - u2.1 * k),
                    e,
                ));
            }
            _ => out.push(Seg::Line(p)),
        }
    }
    clean(out)
}

/// The path without lines of no length.
pub(super) fn clean(segs: Vec<Seg>) -> Vec<Seg> {
    let mut out: Vec<Seg> = Vec::with_capacity(segs.len());
    let mut at: P = (f64::NAN, f64::NAN);
    for s in segs {
        if let Seg::Line(p) = s
            && (p.0 - at.0).abs() < EPS
            && (p.1 - at.1).abs() < EPS
        {
            continue;
        }
        at = match s {
            Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
        };
        out.push(s);
    }
    out
}

pub(super) fn unit(a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dy);
    if d < EPS {
        (0.0, 1.0)
    } else {
        (dx / d, dy / d)
    }
}

/// Whether the lines `a`-`b` and `c`-`d` cross, each taken without its ends.
pub(super) fn crosses(a: P, b: P, c: P, d: P) -> bool {
    let den = (b.0 - a.0) * (d.1 - c.1) - (b.1 - a.1) * (d.0 - c.0);
    if den.abs() < EPS {
        return false;
    }
    let t = ((c.0 - a.0) * (d.1 - c.1) - (c.1 - a.1) * (d.0 - c.0)) / den;
    let u = ((c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)) / den;
    t > EPS && t < 1.0 - EPS && u > EPS && u < 1.0 - EPS
}

/// The points of the runs of `segs`, from each move, each curve cut into 8 lines.
pub(super) fn sample(segs: &[Seg]) -> Vec<Vec<P>> {
    let mut runs: Vec<Vec<P>> = Vec::new();
    let mut at: P = (0.0, 0.0);
    for s in segs {
        match *s {
            Seg::Move(p) => runs.push(vec![p]),
            Seg::Line(p) => runs.last_mut().into_iter().for_each(|r| r.push(p)),
            Seg::Curve(a, b, p) => {
                if let Some(r) = runs.last_mut() {
                    for k in 1..=8 {
                        let t = f64::from(k) / 8.0;
                        let u = 1.0 - t;
                        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                        r.push((
                            w[0] * at.0 + w[1] * a.0 + w[2] * b.0 + w[3] * p.0,
                            w[0] * at.1 + w[1] * a.1 + w[2] * b.1 + w[3] * p.1,
                        ));
                    }
                }
            }
        }
        at = match *s {
            Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
        };
    }
    runs
}
