//! Step 5: the route of each edge in the gaps between the ranks of nodes, then the length of
//! each gap along the flow, which the routes ask for.
//!
//! In a gap, each edge is straight, 1 diagonal, or 1 step with 2 corners of radius `CORNER`.
//! A diagonal that meets a run along the flow joins it with a rounded corner of radius `CORNER`.
//! An edge that turns square anywhere takes no diagonal.
//! A gap holds a half gap after its upper rank, the row of the labels of the rank between, and a
//! half gap before its lower rank.
//! A half gap is half the rank spacing, more where steps need separate runs across.
//! An edge without a label drawn as 1 diagonal changes place in the half gap after its upper rank.
//! A gap grows past that when its routes and their labels need more.
//! Its length goes back to no step before this one.
//!
//! The frame of a group starts and ends its padding, and its title when the title lies along the
//! flow, before and after the gaps: the edges cross them straight.
//! A title takes the first free place across the top of its frame, chosen once.
//! A title without a free place widens its frame between its first place and the nearest rank of
//! its nodes.
//! The places of a title follow the reading order of the page: top left first.

use super::Graph;
use super::geom::{
    EPS, Mark, chord, crosses, first, last, off_pill, sample, segments, tangent, to_box, to_pill,
};
use super::place::{End, Fan, Placed};
use crate::mermaid::vector::chart::TITLE_TOP;
use crate::mermaid::vector::chart::rules::NEAR;
use crate::mermaid::vector::layered::{
    self, CORNER, FLATTEST, Input, Kind, LABEL_CUT, Layout, MIN_GAP, MIN_RUN, NodeIn, Outline,
    Output, P, STEEPEST_FAN, Seg, TitleSide, tracks,
};

/// The shape of an edge in a gap.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    Straight,
    /// 1 diagonal between its ends.
    Diagonal,
    /// A run across between 2 square corners.
    Step,
    /// A diagonal to a run along the flow at this position across, which holds the label, and
    /// a diagonal on from it.
    Via(f64),
}

/// The part of an edge in the gap between 2 neighbouring ranks of nodes.
#[derive(Clone, Debug)]
struct Leg {
    /// The gap: between the node ranks `gap` and `gap + 1`.
    gap: usize,
    /// The position across of its upper end and of its lower end.
    from: f64,
    to: f64,
    /// Whether each end is an end of the edge on a side of a node that faces the flow.
    node: [bool; 2],
    /// How far inside its band each such end lies: the outline of a node shorter than its band.
    inside: [f64; 2],
    /// The length of the head at each such end.
    head: [f64; 2],
    /// The straight run along the flow that each end may count on past the gap, before the
    /// next corner, cut or head.
    room: [f64; 2],
    shape: Shape,
    /// How far into the gap each rounded corner of a diagonal stands.
    ext: [f64; 2],
    /// The size of the label of the edge, across and along, when it sits on this leg.
    label: Option<(f64, f64)>,
    /// Whether the label sits near the lower end.
    low: bool,
    /// Whether the label leaves a decision: it stays near the exit, past the other labels only.
    decision: bool,
    /// Whether the leg is a diagonal of a fan of arrivals: it is no steeper than
    /// `STEEPEST_FAN`.
    fan: bool,
    /// The along position, in the gap, of the run across of a step.
    level: f64,
    /// The along position, in the gap, of the centre of the label of a step near its upper end.
    spot: f64,
    /// The along position, in the gap, of the row of its labels: past the half gap after the
    /// upper rank, at the middle of the labels of the rank between.
    row: f64,
}

/// Whether a step `dx` across holds its 2 corners and a run of `MIN_RUN` between them.
fn wide(dx: f64) -> bool {
    dx.abs() >= 2.0 * CORNER + MIN_RUN - EPS
}

/// The rounded corner that joins a diagonal to a run along the flow at the flattest diagonal.
fn most() -> f64 {
    tangent(FLATTEST.to_radians())
}

/// The least along extent of a diagonal `dx` across that holds a run of `MIN_RUN` between its
/// ends, each taking `cut` of it at the angle of the diagonal, no flatter than `FLATTEST`.
/// With `step`, its 2 rounded corners keep the room of 2 corners along the flow.
fn least_rise(dx: f64, cut: &dyn Fn(f64) -> [f64; 2], step: bool) -> f64 {
    let ok = |dy: f64| {
        let angle = dx.abs().atan2(dy);
        let c = cut(angle);
        angle.to_degrees() <= FLATTEST + EPS
            && dx.hypot(dy) - c[0] - c[1] >= MIN_RUN - EPS
            && (!step || dy + c[0] + c[1] >= 2.0 * CORNER - EPS)
    };
    let mut hi = MIN_RUN.max(dx.abs());
    while !ok(hi) {
        hi *= 2.0;
    }
    first(0.0, hi, &ok).unwrap_or(hi)
}

impl Leg {
    fn dx(&self) -> f64 {
        self.to - self.from
    }

    /// Whether end `i` runs on along the flow past the gap: a lane, a side across the flow, or
    /// an outline inside its band.
    fn runs(&self, i: usize) -> bool {
        !self.node[i] || self.inside[i] > EPS
    }

    /// The position across of the run of a leg that goes through its label.
    fn via(&self) -> Option<f64> {
        match self.shape {
            Shape::Via(x) => Some(x),
            _ => None,
        }
    }

    /// Whether end `i` turns with a rounded corner between a diagonal and a run along the flow.
    fn joint(&self, i: usize) -> bool {
        let other = self
            .via()
            .unwrap_or(if i == 0 { self.to } else { self.from });
        let at = if i == 0 { self.from } else { self.to };
        matches!(self.shape, Shape::Diagonal | Shape::Via(_))
            && self.runs(i)
            && (other - at).abs() > EPS
    }

    /// The along position of the end `i` of the piece in a gap `length` long, before any
    /// shortening for an angle.
    fn bound(&self, i: usize, length: f64) -> f64 {
        match (i, self.joint(i)) {
            (0, true) => self.ext[0],
            (0, false) => -if self.node[0] { self.inside[0] } else { 0.0 },
            (_, true) => length - self.ext[1],
            (_, false) => length + if self.node[1] { self.inside[1] } else { 0.0 },
        }
    }

    /// What each end takes off the straight piece of a diagonal at `angle`, or of a straight
    /// leg: its rounded corner, its head, or less the run it counts on past the gap.
    fn cuts(&self, angle: f64) -> [f64; 2] {
        [0, 1].map(|i| {
            if self.joint(i) {
                tangent(angle)
            } else if self.node[i] {
                self.head[i]
            } else {
                -self.room[i]
            }
        })
    }

    /// The straight piece of a straight leg or a diagonal in a gap `length` long: its start, its
    /// end, and whether its angle is the multiple of 15 degrees it was shortened to.
    ///
    /// A diagonal with a rounded corner takes the nearest multiple of 15 degrees flatter than
    /// its whole run when that holds its runs and its label: the run along the flow at that
    /// corner grows.
    fn piece(&self, length: f64) -> (P, P) {
        let (a, b) = (self.bound(0, length), self.bound(1, length));
        let natural = ((self.from, a), (self.to, b));
        if self.shape != Shape::Diagonal || !(self.joint(0) || self.joint(1)) {
            return natural;
        }
        let dx = self.dx().abs();
        let step = 15f64.to_radians();
        let angle = dx.atan2(b - a);
        let snapped = (angle / step - EPS).ceil() * step;
        if snapped.to_degrees() > FLATTEST + EPS || snapped <= EPS {
            return natural;
        }
        let rise = dx / snapped.tan();
        if rise >= b - a - EPS {
            return natural;
        }
        let shorter = if self.joint(1) {
            ((self.from, a), (self.to, a + rise))
        } else {
            ((self.from, b - rise), (self.to, b))
        };
        if self.holds(shorter, length) {
            shorter
        } else {
            natural
        }
    }

    /// Whether the straight piece from `p` to `q` holds its runs and its label in a gap
    /// `length` long.
    /// A diagonal too narrow for a step is no flatter than `FLATTEST`: a wider one steps.
    fn holds(&self, (p, q): (P, P), length: f64) -> bool {
        let d = (q.0 - p.0).hypot(q.1 - p.1);
        if q.1 - p.1 <= EPS {
            return false;
        }
        let angle = (q.0 - p.0).abs().atan2(q.1 - p.1);
        let cuts = self.cuts(angle);
        if self.shape == Shape::Diagonal {
            let both = self.joint(0) && self.joint(1);
            if d - cuts[0] - cuts[1] < MIN_RUN - EPS
                || both && q.1 - p.1 + cuts[0] + cuts[1] < 2.0 * CORNER - EPS
                || !wide(self.dx()) && angle.to_degrees() > FLATTEST + EPS
            {
                return false;
            }
        } else if self.label.is_none() && self.node[0] && self.node[1] {
            return d - cuts[0] - cuts[1] >= MIN_RUN - EPS;
        }
        self.label.is_none_or(|size| {
            let (lo, hi) = self.room_on((p, q), length, size);
            lo <= hi + EPS
        })
    }

    /// Where the centre of the label may stand on the straight piece from `p` to `q`, as
    /// distances from `p`, in a gap `length` long.
    /// The label keeps a run of `MIN_RUN` before and after it, keeps `LABEL_CUT` from the
    /// rounded corners, and stays within the gap, `LABEL_CUT` off its ends.
    fn room_on(&self, (p, q): (P, P), length: f64, size: (f64, f64)) -> (f64, f64) {
        let d = (q.0 - p.0).hypot(q.1 - p.1);
        let u = ((q.0 - p.0) / d, (q.1 - p.1) / d);
        let cuts = self.cuts(u.0.abs().atan2(u.1));
        let h = chord(u, size);
        let mut lo = cuts[0] + MIN_RUN + h;
        let mut hi = d - cuts[1] - MIN_RUN - h;
        // The label keeps `LABEL_CUT` off the bands of nodes at both ends of the gap.
        if u.1 > EPS {
            lo = lo.max((size.1 / 2.0 + LABEL_CUT - p.1) / u.1);
            hi = hi.min((length - size.1 / 2.0 - LABEL_CUT - p.1) / u.1);
        }
        let at = |s: f64| (p.0 + u.0 * s, p.1 + u.1 * s);
        if self.joint(0) {
            let corner = at(cuts[0]);
            lo = first(lo, hi, &|s| off_pill(corner, at(s), size) >= LABEL_CUT).unwrap_or(hi + 1.0);
        }
        if self.joint(1) {
            let corner = at(d - cuts[1]);
            hi = last(lo, hi, &|s| off_pill(corner, at(s), size) >= LABEL_CUT).unwrap_or(lo - 1.0);
        }
        (lo, hi)
    }

    /// The least along position of the run across of a step.
    fn least_level(&self) -> f64 {
        let mut level = CORNER + (MIN_RUN - self.room[0]).max(0.0);
        if let Some((_, l)) = self.label.filter(|_| !self.low) {
            level = level.max(self.spot.max(self.first_spot()) + l / 2.0 + MIN_RUN + CORNER);
        }
        level
    }

    /// The nearest centre of a label on the first run of a step to its upper end.
    fn first_spot(&self) -> f64 {
        let (_, l) = self.label.unwrap_or_default();
        (l / 2.0).max(MIN_RUN - self.room[0] + l / 2.0)
    }

    /// The along positions, in a gap `length` long, where a leg through its label starts and
    /// ends its run along the flow, and the centre of the label.
    fn via_run(&self, length: f64) -> Option<(f64, f64, f64)> {
        let x = self.via()?;
        let (_, l) = self.label?;
        let a = self.bound(0, length);
        let (dx1, dx2) = (x - self.from, self.to - x);
        let (y1, before) = if dx1.abs() > EPS {
            let start = |angle: f64| {
                let c = if self.joint(0) {
                    tangent(angle)
                } else {
                    self.head[0]
                };
                [c, tangent(angle)]
            };
            let rise = least_rise(dx1, &start, self.joint(0));
            (
                a + rise,
                a + rise + tangent(dx1.abs().atan2(rise)) + MIN_RUN,
            )
        } else {
            (a, MIN_RUN - self.room[0])
        };
        let centre = (before + l / 2.0).max(l / 2.0);
        let y2 = centre + l / 2.0 + MIN_RUN + if dx2.abs() > EPS { most() } else { 0.0 };
        Some((y1, y2, centre))
    }

    /// The angle from the flow of a straight leg or a diagonal in a gap `length` long, in
    /// degrees.
    fn angle(&self, length: f64) -> f64 {
        let (p, q) = self.piece(length);
        (q.0 - p.0).abs().atan2(q.1 - p.1).to_degrees()
    }

    /// Whether the leg holds in a gap `length` long, its shape kept.
    fn fits(&self, length: f64) -> bool {
        match self.shape {
            Shape::Diagonal if self.fan && self.angle(length) > STEEPEST_FAN + EPS => false,
            Shape::Straight | Shape::Diagonal => self.holds(self.piece(length), length),
            Shape::Step => {
                let mut need = self.level + CORNER + (MIN_RUN - self.room[1]).max(0.0);
                if let Some((_, l)) = self.label.filter(|_| self.low) {
                    need = need.max(self.level + CORNER + MIN_RUN + l + MIN_RUN - self.room[1]);
                    need = need.max(self.level + CORNER + MIN_RUN + l);
                }
                length >= need - EPS
            }
            Shape::Via(x) => {
                let Some((_, y2, centre)) = self.via_run(length) else {
                    return false;
                };
                let b = self.bound(1, length);
                let dx2 = self.to - x;
                if dx2.abs() <= EPS {
                    let (_, l) = self.label.unwrap_or_default();
                    return centre + l / 2.0 <= length + EPS
                        && centre + l / 2.0 + MIN_RUN - self.room[1] <= length + EPS;
                }
                let end = |angle: f64| {
                    let c = if self.joint(1) {
                        tangent(angle)
                    } else {
                        self.head[1]
                    };
                    [tangent(angle), c]
                };
                b - y2 >= least_rise(dx2, &end, self.joint(1)) - EPS
            }
        }
    }

    /// The least gap length from `length` up that holds the leg.
    fn need(&self, length: f64) -> f64 {
        if self.fits(length) {
            return length;
        }
        let mut hi = length.max(MIN_RUN);
        while !self.fits(hi) {
            hi *= 2.0;
            if !hi.is_finite() {
                return length;
            }
        }
        first(length, hi, &|l| self.fits(l)).unwrap_or(hi)
    }

    /// The points of the leg in a gap `length` long, from its upper end, along positions from
    /// the end of the upper band.
    fn polyline(&self, length: f64) -> Vec<P> {
        let (a, b) = (self.bound(0, length), self.bound(1, length));
        match self.shape {
            Shape::Straight => vec![(self.from, a), (self.to, b)],
            Shape::Diagonal => {
                let (p, q) = self.piece(length);
                vec![(self.from, a.min(0.0)), p, q, (self.to, b.max(length))]
            }
            Shape::Step => vec![
                (self.from, a),
                (self.from, self.level),
                (self.to, self.level),
                (self.to, b),
            ],
            Shape::Via(x) => {
                let (y1, y2, _) = self.via_run(length).unwrap_or((a, b, a));
                vec![(self.from, a), (x, y1), (x, y2), (self.to, b)]
            }
        }
    }
}

/// The routes of the edges on the positions `placed`, and the gaps that hold them, then the
/// fans whose arrivals step into 1 shared run.
pub(super) fn route(g: &Graph, lay: &Layout, placed: &Placed) -> (Output, Vec<Fan>) {
    let input = g.input;
    let n = input.nodes.len();
    let x = &placed.x;
    let ranks = lay.order.len().div_ceil(2);
    let node_rank: Vec<usize> = (0..n).map(|v| lay.items[g.node_item[v]].rank / 2).collect();
    // The boxes of one rank share their length along the flow.
    let mut boxes = vec![0.0f64; ranks];
    for (v, node) in input.nodes.iter().enumerate() {
        if node.boxy {
            boxes[node_rank[v]] = boxes[node_rank[v]].max(node.along);
        }
    }
    let along: Vec<f64> = input
        .nodes
        .iter()
        .enumerate()
        .map(|(v, node)| {
            if node.boxy {
                boxes[node_rank[v]]
            } else {
                node.along
            }
        })
        .collect();
    let mut band = vec![0.0f64; ranks];
    for v in 0..n {
        band[node_rank[v]] = band[node_rank[v]].max(along[v]);
    }
    // The ranks of nodes that each group spans, and the room its frame keeps before and after
    // them.
    let spans: Vec<Option<(usize, usize)>> = lay
        .spans
        .iter()
        .map(|s| s.map(|(lo, hi)| (lo / 2, hi / 2)))
        .collect();
    let (low_stack, high_stack) = stacks(input, &spans, &vec![0.0; input.groups.len()]);
    let (pre, post) = needs(&spans, (&low_stack, &high_stack), ranks);
    // Each node as placed: its centre across and its half width.
    let shape: Vec<NodeIn> = input
        .nodes
        .iter()
        .zip(&placed.boxes)
        .map(|(node, &(lo, hi))| NodeIn {
            lo: (hi - lo) / 2.0,
            ..node.clone()
        })
        .collect();
    let centre: Vec<f64> = placed
        .boxes
        .iter()
        .map(|&(lo, hi)| (lo + hi) / 2.0)
        .collect();
    // Where an edge meets its node on a side that faces the flow, from its centre along the
    // flow, at port `p`.
    let meet = |v: usize, p: f64| {
        let s = &shape[v];
        layered::reach(s.outline, 2.0 * s.lo, along[v], p - centre[v])
    };
    let heads = |e: usize| {
        let h = input.edges[e].heads;
        if g.back[e] { [h.1, h.0] } else { [h.0, h.1] }
    };
    // The position across of each edge at each rank of nodes it reaches: its port, the lane
    // beside a side across the flow, or its bend.
    let lanes: Vec<Vec<f64>> = (0..g.edge_items.len())
        .map(|e| {
            let list = &g.edge_items[e];
            if g.flat[e].is_some() {
                return Vec::new();
            }
            let (u, v) = g.oriented[e];
            (node_rank[u]..=node_rank[v])
                .map(|k| {
                    if k == node_rank[u] {
                        match placed.ends[e][0] {
                            End::Front => placed.port[e][0],
                            End::Side(_) => x[list[1]],
                        }
                    } else if k == node_rank[v] {
                        match placed.ends[e][1] {
                            End::Front => placed.port[e][1],
                            End::Side(_) => x[list[list.len() - 2]],
                        }
                    } else {
                        list.iter()
                            .find(|&&i| lay.items[i].rank == 2 * k)
                            .map_or(0.0, |&i| x[i])
                    }
                })
                .collect()
        })
        .collect();
    // The ends on the sides across the flow, spread along their sides: the arrivals first,
    // nearest lane first, then the departures, furthest lane first, so that none crosses.
    let mut offset = vec![[0.0f64; 2]; g.edge_items.len()];
    for (v, &length) in along.iter().enumerate() {
        for high in [false, true] {
            let side = if high {
                placed.boxes[v].1
            } else {
                placed.boxes[v].0
            };
            let mut at: Vec<(usize, usize, f64)> = Vec::new();
            for (e, lane) in lanes.iter().enumerate() {
                for k in 0..2 {
                    let w = if k == 0 {
                        g.oriented[e].0
                    } else {
                        g.oriented[e].1
                    };
                    if w == v && placed.ends[e][k] == End::Side(high) && g.flat[e].is_none() {
                        let lane = if k == 0 {
                            lane[0]
                        } else {
                            lane[lane.len() - 1]
                        };
                        at.push((e, k, (lane - side).abs()));
                    }
                }
            }
            at.sort_by(|a, b| {
                (1 - a.1)
                    .cmp(&(1 - b.1))
                    .then(if a.1 == 1 {
                        a.2.total_cmp(&b.2)
                    } else {
                        b.2.total_cmp(&a.2)
                    })
                    .then(a.0.cmp(&b.0))
            });
            let m = at.len() as f64;
            for (i, &(e, k, _)) in at.iter().enumerate() {
                offset[e][k] = -length / 2.0 + length * (i as f64 + 1.0) / (m + 1.0);
            }
        }
    }
    // Each gap between 2 ranks of nodes holds the half gap after the upper rank, the labels of
    // the rank between, and the half gap before the lower rank.
    // A half gap is half the rank spacing, more where steps need separate runs across.
    // An edge without a label between 2 neighbouring ranks of nodes drawn as 1 diagonal changes
    // place in the half gap after its upper rank: its bend counts at the place of its lower node.
    // The bend of an edge with a label holds the label, and counts where it stands.
    // The labels of a gap stand in 1 row, at the middle of the labels of the rank between.
    let mut labels_along = vec![0.0f64; lay.order.len()];
    for item in &lay.items {
        labels_along[item.rank] = labels_along[item.rank].max(item.along);
    }
    let halves = |legs: &[Vec<Leg>]| -> (Vec<f64>, Vec<f64>) {
        let mut at = x.clone();
        for (e, mine) in legs.iter().enumerate() {
            let list = &g.edge_items[e];
            let bare = input.edges[e].label.is_none();
            if list.len() == 3 && matches!(mine[..], [ref leg] if leg.shape == Shape::Diagonal) {
                at[list[1]] = if bare { x[list[2]] } else { mine[0].from };
            }
        }
        let half = layered::gaps(lay, &at);
        let base = (0..ranks.saturating_sub(1))
            .map(|k| half[2 * k] + labels_along[2 * k + 1] + half[2 * k + 1])
            .collect();
        let row = (0..ranks.saturating_sub(1))
            .map(|k| half[2 * k] + labels_along[2 * k + 1] / 2.0)
            .collect();
        (base, row)
    };
    let (_, row) = halves(&[]);
    // The label of an edge that leaves its source by a side across the flow sits on that run,
    // near the exit, when the placement kept it room there, or when the run holds it: a run of
    // `MIN_RUN` and the cut of its line on each side of it, and the corner.
    // Any other label sits at its item, in the row of the labels of its gap.
    let side_label = |e: usize| -> Option<(f64, f64)> {
        if let Some(size) = placed.side_room[e] {
            return Some(size);
        }
        let size = input.edges[e].label?;
        let End::Side(high) = placed.ends[e][0] else {
            return None;
        };
        let u = g.oriented[e].0;
        let side = if high {
            placed.boxes[u].1
        } else {
            placed.boxes[u].0
        };
        let run = (lanes[e].first()? - side).abs() - CORNER - heads(e)[0];
        (!g.back[e] && run >= size.0 + 2.0 * (LABEL_CUT + MIN_RUN) - EPS).then_some(size)
    };
    // The legs of each edge, from its upper end.
    let mut legs: Vec<Vec<Leg>> = Vec::new();
    for (e, lane) in lanes.iter().enumerate() {
        if g.flat[e].is_some() {
            legs.push(Vec::new());
            continue;
        }
        let (u, v) = g.oriented[e];
        let (first, last) = (node_rank[u], node_rank[v]);
        let h = heads(e);
        let mut mine = Vec::new();
        for k in first..last {
            let (from, to) = (lane[k - first], lane[k + 1 - first]);
            let upper = k == first && placed.ends[e][0] == End::Front;
            let lower = k + 1 == last && placed.ends[e][1] == End::Front;
            let inside = [
                if upper {
                    band[k] / 2.0 + post[k] - meet(u, from)
                } else {
                    0.0
                },
                if lower {
                    band[k + 1] / 2.0 + pre[k + 1] - meet(v, to)
                } else {
                    0.0
                },
            ];
            let dx = to - from;
            mine.push(Leg {
                gap: k,
                from,
                to,
                node: [upper, lower],
                inside,
                head: [
                    if upper { h[0] } else { 0.0 },
                    if lower { h[1] } else { 0.0 },
                ],
                room: [0.0; 2],
                shape: if dx.abs() > EPS {
                    Shape::Diagonal
                } else {
                    Shape::Straight
                },
                ext: [0.0; 2],
                label: None,
                low: false,
                decision: false,
                fan: false,
                level: 0.0,
                spot: 0.0,
                row: row[k],
            });
        }
        // A label off the run out of a side sits on the leg of the gap that the order gave it.
        if let Some(size) = input.edges[e].label.filter(|_| side_label(e).is_none()) {
            let j = g.edge_items[e]
                .iter()
                .find(|&&i| lay.items[i].label)
                .and_then(|&i| mine.iter().position(|l| l.gap == lay.items[i].rank / 2))
                .unwrap_or(if g.back[e] { mine.len() - 1 } else { 0 });
            mine[j].label = Some(size);
            mine[j].low = g.back[e];
            mine[j].decision = !g.back[e] && input.nodes[u].outline == Outline::Diamond;
        }
        legs.push(mine);
    }
    let diamond = |v: usize| input.nodes[v].outline == Outline::Diamond;
    let mut port_start: Vec<f64> = placed.port.iter().map(|p| p[0]).collect();
    let mut port_end: Vec<f64> = placed.port.iter().map(|p| p[1]).collect();
    // The arrivals of the fans that the placement shares step into their shared port.
    for (v, members, _) in &placed.fans {
        for &e in members.iter().filter(|&&e| placed.ends[e][1] == End::Front) {
            let Some(leg) = legs[e].last_mut() else {
                continue;
            };
            leg.inside[1] = band[leg.gap + 1] / 2.0 + pre[leg.gap + 1] - meet(*v, leg.to);
            leg.shape = if (leg.from - leg.to).abs() <= EPS {
                Shape::Straight
            } else {
                Shape::Step
            };
        }
    }
    let mut fans: Vec<Fan> = placed.fans.clone();
    let (mut base, _) = halves(&[]);
    let mut gap = base.clone();
    let mut spots: Vec<Vec<f64>> = legs.iter().map(|m| vec![0.0; m.len()]).collect();
    let total: usize = legs.iter().map(Vec::len).sum();
    for _ in 0..=total {
        square(g, &mut legs, &placed.ends, &diamond);
        let row;
        (base, row) = halves(&legs);
        for leg in legs.iter_mut().flatten() {
            leg.row = row[leg.gap];
        }
        rooms(&mut legs, (&band, &pre, &post), &offset, input.spacing.rank);
        gap = base.clone();
        // A gap grows for the diagonals of a node to reach the middles of its 2 targets.
        for &(p, u, need) in &placed.longer {
            let k = node_rank[p];
            if k + 1 < ranks {
                let have = post[k]
                    + pre[k + 1]
                    + (band[k] - along[p]) / 2.0
                    + (band[k + 1] - along[u]) / 2.0;
                gap[k] = gap[k].max(need - have);
            }
        }
        // The label of a diagonal starts in the middle of its gap.
        for leg in legs.iter_mut().flatten() {
            if leg.label.is_some() && leg.shape == Shape::Diagonal {
                leg.row = gap[leg.gap] / 2.0;
            }
        }
        stagger(&mut legs, gap.len());
        levels(&mut legs, gap.len());
        for leg in legs.iter().flatten() {
            gap[leg.gap] = gap[leg.gap].max(leg.need(gap[leg.gap]));
        }
        // The gaps grow by what their labels lack, round after round.
        // A round whose lack does not halve the lack of the round before stalls: a label that
        // moves with the gap converges on its place, and a label that no length holds stalls.
        // After a stall per label, a label that its room cannot hold stays at the end of it.
        let labelled = legs.iter().flatten().filter(|l| l.label.is_some()).count();
        let failed: Vec<(usize, usize)>;
        let mut before = f64::INFINITY;
        let mut stalls = 0;
        loop {
            let (s, lack, stuck) = spread(&legs, &gap, false);
            let most = lack.iter().copied().fold(0.0, f64::max);
            if most <= EPS {
                (spots, failed) = (s, stuck);
                break;
            }
            if most > before / 2.0 {
                stalls += 1;
            }
            if stalls > labelled {
                let (s, _, stuck) = spread(&legs, &gap, true);
                (spots, failed) = (s, stuck);
                break;
            }
            // A gap grows past its lack by the slack of the search that found it.
            for (k, &l) in lack.iter().enumerate() {
                if l > EPS {
                    gap[k] += l + EPS;
                }
            }
            before = most;
        }
        let mut changed = false;
        // The label of a straight leg that no length of its gap clears of the other legs runs
        // through the place of its bend, which the placement kept apart.
        // A diagonal keeps its label on it.
        for (e, j) in failed {
            let list = &g.edge_items[e];
            let leg = &legs[e][j];
            let bend = list
                .iter()
                .find(|&&i| lay.items[i].rank == 2 * leg.gap + 1)
                .map(|&i| x[i]);
            let square_edge = legs[e].iter().any(|l| l.shape == Shape::Step)
                || placed.ends[e].iter().any(|&end| end != End::Front);
            if let Some(b) = bend
                && !square_edge
                && leg.shape == Shape::Straight
                && ((b - leg.from).abs() > EPS || (b - leg.to).abs() > EPS)
            {
                legs[e][j].shape = Shape::Via(b);
                changed = true;
            }
        }
        // 3 or more arrivals of one kind at a node are a fan.
        // Its diagonals stay no steeper than `STEEPEST_FAN`, and its gap grows for that.
        // When no gap holds them, they step into 1 shared run that ends at the middle of the
        // side.
        //
        // In a drawing with square turns, arrivals of one kind without labels in their last gap,
        // 1 of them straight, take the others square into its run: a T join and its head.
        let squared = legs.iter().flatten().any(|l| l.shape == Shape::Step)
            || placed.ends.iter().flatten().any(|&end| end != End::Front);
        for (v, &mid) in centre.iter().enumerate() {
            let mut groups: Vec<Vec<usize>> = Vec::new();
            for (e, mine) in legs.iter().enumerate() {
                if g.oriented[e].1 != v || placed.ends[e][1] != End::Front || mine.is_empty() {
                    continue;
                }
                match groups.iter_mut().find(|grp| super::same_kind(g, grp[0], e)) {
                    Some(grp) => grp.push(e),
                    None => groups.push(vec![e]),
                }
            }
            for grp in groups {
                let last = |e: usize| legs[e].last().expect("an edge that is not flat has a leg");
                let forced = placed
                    .fans
                    .iter()
                    .any(|f| grp.iter().all(|e| f.1.contains(e)));
                let straight: Vec<usize> = grp
                    .iter()
                    .copied()
                    .filter(|&e| last(e).shape == Shape::Straight)
                    .collect();
                let bare = grp.iter().all(|&e| last(e).label.is_none());
                if let [run] = straight[..]
                    && squared
                    && bare
                    && grp.len() >= 2
                    && !forced
                {
                    let at = last(run).to;
                    let mut joined = false;
                    for &e in &grp {
                        let leg = legs[e]
                            .last_mut()
                            .expect("an edge that is not flat has a leg");
                        if e == run
                            || (leg.to - at).abs() <= EPS
                            || leg.via().is_some()
                            || !wide(leg.from - at)
                        {
                            continue;
                        }
                        leg.to = at;
                        leg.inside[1] = band[leg.gap + 1] / 2.0 + pre[leg.gap + 1] - meet(v, at);
                        leg.shape = Shape::Step;
                        port_end[e] = at;
                        changed = true;
                        joined = true;
                    }
                    // The placement shares the port and keeps the run straight.
                    if joined {
                        fans.push((v, grp.clone(), Some(run)));
                    }
                    continue;
                }
                if grp.len() < 3 || forced || grp.iter().all(|&e| port_end[e] == mid) {
                    continue;
                }
                let k = last(grp[0]).gap;
                // The gap that holds the diagonals of the fan.
                let fanned = grp
                    .iter()
                    .filter(|&&e| last(e).shape == Shape::Diagonal)
                    .map(|&e| {
                        let mut leg = last(e).clone();
                        leg.fan = true;
                        leg.need(gap[k])
                    })
                    .fold(gap[k], f64::max);
                // A source too near the middle for a step stands a step wide from it once the
                // placement knows the fan.
                let members: Vec<usize> = grp
                    .iter()
                    .copied()
                    .filter(|&e| last(e).via().is_none())
                    .collect();
                // The gap that holds the steps of the shared run.
                let mut steps: Vec<(usize, Leg)> = Vec::new();
                for &e in &members {
                    let mut leg = last(e).clone();
                    leg.to = mid;
                    leg.inside[1] = band[leg.gap + 1] / 2.0 + pre[leg.gap + 1] - meet(v, mid);
                    leg.shape = if (leg.from - mid).abs() <= EPS {
                        Shape::Straight
                    } else {
                        Shape::Step
                    };
                    leg.level = leg.least_level();
                    steps.push((e, leg));
                }
                // A fan comes before a shared run: the arrivals step into 1 run only when no gap
                // holds their diagonals.
                if members.len() < 3 || fanned.is_finite() {
                    for &e in &grp {
                        let leg = legs[e]
                            .last_mut()
                            .expect("an edge that is not flat has a leg");
                        if leg.shape == Shape::Diagonal && !leg.fan {
                            leg.fan = true;
                            changed = true;
                        }
                    }
                    continue;
                }
                fans.push((v, members.clone(), None));
                for (e, step) in steps {
                    *legs[e]
                        .last_mut()
                        .expect("an edge that is not flat has a leg") = step;
                    port_end[e] = mid;
                    changed = true;
                }
            }
        }
        // A diagonal flatter than `FLATTEST`, or that crosses more than a step would, steps.
        let pills = pill_boxes(&legs, &gap, &spots);
        for e in 0..legs.len() {
            for j in 0..legs[e].len() {
                let leg = &legs[e][j];
                if leg.shape != Shape::Diagonal || !wide(leg.dx()) {
                    continue;
                }
                // A diagonal of a fan is judged in the gap that holds it.
                let length = if leg.fan {
                    leg.need(gap[leg.gap])
                } else {
                    gap[leg.gap]
                };
                let (a, b) = (leg.bound(0, length), leg.bound(1, length));
                let flat = leg.dx().abs().atan2(b - a).to_degrees() > FLATTEST + EPS;
                let mut step = leg.clone();
                step.shape = Shape::Step;
                step.level = step.least_level();
                let at = (e, leg.gap);
                let busier = hits(&legs, at, &leg.polyline(length), length, &pills)
                    > hits(&legs, at, &step.polyline(length), length, &pills);
                if flat || busier {
                    legs[e][j].shape = Shape::Step;
                    changed = true;
                }
            }
        }
        // A diagonal that leaves a port alone on its side of a box takes the multiple of 15
        // degrees nearest its angle that its port reaches along that side.
        // The port keeps a port gap from the corners.
        // The diagonal crosses no more than before.
        // A pair of diagonals of one kind into a box keeps the angle that its sources give it.
        let pills = pill_boxes(&legs, &gap, &spots);
        for e in 0..legs.len() {
            let Some(leg) = legs[e].first() else {
                continue;
            };
            let (u, v) = g.oriented[e];
            let kin: Vec<usize> = (0..legs.len())
                .filter(|&f| {
                    g.flat[f].is_none()
                        && g.oriented[f].1 == v
                        && placed.ends[f][1] == End::Front
                        && super::same_kind(g, e, f)
                })
                .collect();
            let diagonal = |f: usize| legs[f].last().is_some_and(|l| l.shape == Shape::Diagonal);
            if kin.len() == 2 && kin.iter().all(|&f| diagonal(f)) {
                continue;
            }
            let alone = (0..legs.len())
                .filter(|&f| {
                    g.flat[f].is_none() && g.oriented[f].0 == u && placed.ends[f][0] == End::Front
                })
                .count()
                == 1;
            let boxy = matches!(input.nodes[u].outline, Outline::Rect | Outline::Cylinder(_));
            if leg.shape != Shape::Diagonal || !leg.node[0] || leg.joint(0) || !alone || !boxy {
                continue;
            }
            let length = if leg.fan {
                leg.need(gap[leg.gap])
            } else {
                gap[leg.gap]
            };
            let (p, q) = leg.piece(length);
            let rise = q.1 - p.1;
            let sign = if q.0 > p.0 { 1.0 } else { -1.0 };
            let reach = shape[u].lo - MIN_GAP;
            let to = (1..)
                .map(|k| f64::from(k) * 15.0)
                .take_while(|&a| a <= FLATTEST + EPS)
                .map(|a| q.0 - sign * rise * a.to_radians().tan())
                .filter(|&x| (x - centre[u]).abs() <= reach + EPS)
                .min_by(|a, b| (a - leg.from).abs().total_cmp(&(b - leg.from).abs()));
            let Some(to) = to.filter(|&x| (x - leg.from).abs() > EPS) else {
                continue;
            };
            let mut slid = leg.clone();
            slid.from = to;
            let at = (e, leg.gap);
            if hits(&legs, at, &slid.polyline(length), length, &pills)
                > hits(&legs, at, &leg.polyline(length), length, &pills)
            {
                continue;
            }
            legs[e][0].from = to;
            port_start[e] = to;
            changed = true;
        }
        if !changed {
            break;
        }
    }
    // The drawing with `pre` before each rank of nodes and `post` after it: the positions of the
    // ranks along the flow, the nodes, the paths of the edges and the centres of their labels.
    let build = |pre: &[f64], post: &[f64]| {
        let mut pos = vec![0.0f64; ranks];
        for k in 0..ranks {
            pos[k] = if k == 0 {
                pre[0] + band[0] / 2.0
            } else {
                pos[k - 1] + band[k - 1] / 2.0 + post[k - 1] + gap[k - 1] + pre[k] + band[k] / 2.0
            };
        }
        let nodes: Vec<P> = (0..n).map(|v| (centre[v], pos[node_rank[v]])).collect();
        // Where an edge meets a side across the flow of node `v`, at `off` along from its centre.
        let side_point = |v: usize, high: bool, off: f64| {
            let reach = layered::side_across(&shape[v], along[v], off);
            let sign = if high { 1.0 } else { -1.0 };
            (centre[v] + sign * reach, pos[node_rank[v]] + off)
        };
        let mut edges: Vec<Vec<Seg>> = Vec::new();
        let mut labels: Vec<Option<P>> = vec![None; input.edges.len()];
        for (e, mine) in legs.iter().enumerate() {
            let (u, v) = g.oriented[e];
            if g.flat[e].is_some() {
                let (path, label) = flat_path(g, e, &nodes, &placed.boxes, placed.walls[e]);
                labels[e] = label;
                edges.push(path);
                continue;
            }
            let mut points: Vec<(P, Mark)> = Vec::new();
            match placed.ends[e][0] {
                End::Front => {
                    let p = port_start[e];
                    points.push(((p, pos[node_rank[u]] + meet(u, p)), Mark::Plain));
                }
                End::Side(high) => {
                    let (sx, y) = side_point(u, high, offset[e][0]);
                    points.push(((sx, y), Mark::Plain));
                    // The label stands a run of `MIN_RUN` past the box of the node.
                    if let Some(size) = side_label(e) {
                        let sign = if high { 1.0 } else { -1.0 };
                        let side = if high {
                            placed.boxes[u].1
                        } else {
                            placed.boxes[u].0
                        };
                        let c = side + sign * (MIN_RUN + size.0 / 2.0);
                        points.push(((c - sign * size.0 / 2.0, y), Mark::CutIn));
                        points.push(((c + sign * size.0 / 2.0, y), Mark::CutOut));
                        labels[e] = Some((c, y));
                    }
                    points.push(((lanes[e][0], y), Mark::Round));
                }
            }
            for (j, leg) in mine.iter().enumerate() {
                let k = leg.gap;
                let top = pos[k] + band[k] / 2.0 + post[k];
                let length = gap[k];
                let abs = |p: P| (p.0, top + p.1);
                let mut cut = |p: P, u: P, size: (f64, f64), points: &mut Vec<(P, Mark)>| {
                    let h = chord(u, size);
                    points.push(((p.0 - u.0 * h, p.1 - u.1 * h), Mark::CutIn));
                    points.push(((p.0 + u.0 * h, p.1 + u.1 * h), Mark::CutOut));
                    labels[e] = Some(p);
                };
                let s = spots[e][j];
                match leg.shape {
                    Shape::Straight | Shape::Diagonal => {
                        let (p, q) = leg.piece(length);
                        let (p, q) = (abs(p), abs(q));
                        if leg.joint(0) {
                            points.push((p, Mark::Round));
                        }
                        if let Some(size) = leg.label {
                            let u = geom_unit(p, q);
                            cut((p.0 + u.0 * s, p.1 + u.1 * s), u, size, &mut points);
                        }
                        if leg.joint(1) {
                            points.push((q, Mark::Round));
                        }
                    }
                    Shape::Step => {
                        let (c1, c2) = (abs((leg.from, leg.level)), abs((leg.to, leg.level)));
                        let label = leg.label.map(|size| (size, abs(step_label(leg, length))));
                        if let Some((size, c)) = label.filter(|_| !leg.low) {
                            cut(c, (0.0, 1.0), size, &mut points);
                        }
                        points.push((c1, Mark::Round));
                        points.push((c2, Mark::Round));
                        if let Some((size, c)) = label.filter(|_| leg.low) {
                            cut(c, (0.0, 1.0), size, &mut points);
                        }
                    }
                    Shape::Via(xv) => {
                        let (y1, y2, c) = leg.via_run(length).unwrap_or((0.0, length, 0.0));
                        let (a, b) = (leg.bound(0, length), leg.bound(1, length));
                        if leg.joint(0) {
                            points.push((abs((leg.from, a)), Mark::Round));
                        }
                        points.push((abs((xv, y1)), Mark::Round));
                        if let Some(size) = leg.label {
                            cut(abs((xv, c)), (0.0, 1.0), size, &mut points);
                        }
                        points.push((abs((xv, y2)), Mark::Round));
                        if leg.joint(1) {
                            points.push((abs((leg.to, b)), Mark::Round));
                        }
                    }
                }
            }
            match placed.ends[e][1] {
                End::Front => {
                    let p = port_end[e];
                    points.push(((p, pos[node_rank[v]] - meet(v, p)), Mark::Plain));
                }
                End::Side(high) => {
                    let (sx, y) = side_point(v, high, offset[e][1]);
                    points.push(((lanes[e][lanes[e].len() - 1], y), Mark::Round));
                    points.push(((sx, y), Mark::Plain));
                }
            }
            let path = segments(&points);
            edges.push(if g.back[e] {
                layered::reverse(&path)
            } else {
                path
            });
        }
        (pos, nodes, edges, labels)
    };
    let (mut pos, mut nodes, mut edges, mut labels) = build(&pre, &post);
    // The frame of each group: its borders across, and along the ends of its ranks and the room
    // it keeps past them.
    let wall = |grp: usize, high: bool| {
        lay.items
            .iter()
            .position(|i| i.kind == Kind::Border(grp, high))
            .map(|i| x[i])
    };
    let frame = |grp: usize, pos: &[f64], low: &[f64], high: &[f64]| -> Option<[f64; 4]> {
        let (lo, hi) = spans[grp]?;
        Some([
            wall(grp, false)?,
            pos[lo] - band[lo] / 2.0 - low[grp],
            wall(grp, true)?,
            pos[hi] + band[hi] / 2.0 + high[grp],
        ])
    };
    let pills = |labels: &[Option<P>]| -> Vec<[f64; 4]> {
        labels
            .iter()
            .zip(&input.edges)
            .filter_map(|(c, edge)| {
                let (c, size) = ((*c)?, edge.label?);
                Some([
                    c.0 - size.0 / 2.0,
                    c.1 - size.1 / 2.0,
                    c.0 + size.0 / 2.0,
                    c.1 + size.1 / 2.0,
                ])
            })
            .collect()
    };
    // The first place of each title clear of the edges and labels by an edge gap, or its first
    // place and how near the nearest edge or label comes to it.
    let gap_ = input.spacing.edge;
    let place_titles =
        |pos: &[f64], (low, high): (&[f64], &[f64]), edges: &[Vec<Seg>], labels: &[Option<P>]| {
            let runs: Vec<Vec<P>> = edges.iter().flat_map(|p| sample(p)).collect();
            let pills = pills(labels);
            let nearest = |r: [f64; 4]| {
                let lines = runs
                    .iter()
                    .flat_map(|run| run.windows(2))
                    .map(|w| to_box(w[0], w[1], r));
                let labels = pills.iter().map(|p| {
                    let dx = (r[0] - p[2]).max(p[0] - r[2]).max(0.0);
                    let dy = (r[1] - p[3]).max(p[1] - r[3]).max(0.0);
                    dx.hypot(dy)
                });
                lines.chain(labels).fold(f64::INFINITY, f64::min)
            };
            let clear = |r: [f64; 4]| nearest(r) >= gap_ - EPS;
            (0..input.groups.len())
                .map(|grp| {
                    let b = frame(grp, pos, low, high)?;
                    let spots = title_spots(input, b, input.groups[grp].title);
                    // A place holds within the frame, the padding kept on the sides of the title.
                    let pad = input.spacing.pad;
                    let inset = match input.title_side {
                        TitleSide::AcrossLow => [0.0, pad],
                        _ => [pad, 0.0],
                    };
                    let within = |r: [f64; 4]| {
                        r[0] >= b[0] + inset[0] - EPS
                            && r[1] >= b[1] + inset[1] - EPS
                            && r[2] <= b[2] - inset[0] + EPS
                            && r[3] <= b[3] - inset[1] + EPS
                    };
                    Some(
                        spots
                            .into_iter()
                            .find(|&r| within(r) && clear(r))
                            .ok_or((spots[0], nearest(spots[0]))),
                    )
                })
                .collect::<Vec<_>>()
        };
    let mut titles = place_titles(&pos, (&low_stack, &high_stack), &edges, &labels);
    // A title without a free place widens its frame between the title and its nearest rank of
    // nodes: it takes its first place there.
    // Across the flow, by its length and an edge gap, at the end of the frame that holds its
    // first place.
    // Along the flow, by what keeps the edges and labels of that rank an edge gap from it.
    let more: Vec<f64> = titles
        .iter()
        .enumerate()
        .map(|(grp, t)| match t {
            Some(Err(_)) if input.title_side == TitleSide::AcrossLow => {
                input.groups[grp].title.1 + gap_
            }
            Some(Err((_, near))) => (gap_ - near).max(0.0),
            _ => 0.0,
        })
        .collect();
    let (mut low, mut high) = (low_stack.clone(), high_stack.clone());
    if more.iter().any(|&m| m > 0.0) {
        (low, high) = stacks(input, &spans, &more);
        let (wider, longer) = needs(&spans, (&low, &high), ranks);
        (pos, nodes, edges, labels) = build(&wider, &longer);
        titles = place_titles(&pos, (&low, &high), &edges, &labels);
    }
    let out = Output {
        nodes,
        edges,
        labels,
        groups: (0..input.groups.len())
            .map(|grp| frame(grp, &pos, &low, &high))
            .collect(),
        along,
        lo: shape.iter().map(|s| s.lo).collect(),
        main: g.main.clone(),
        cramped: Vec::new(),
        titles: titles
            .into_iter()
            .map(|t| t.map(|t| t.unwrap_or_else(|r| r.0)))
            .collect(),
    };
    (out, fans)
}

/// The room that the frame of each group keeps before its first rank of nodes and after its
/// last one, along the flow, with the frames of the groups inside it that start or end there:
/// its padding, its title when the title lies along the flow, and `more` beside its title.
fn stacks(input: &Input, spans: &[Option<(usize, usize)>], more: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let groups = &input.groups;
    let pad = input.spacing.pad;
    let depth = |grp: usize| {
        let mut d = 0;
        let mut at = groups[grp].parent;
        while let Some(p) = at {
            d += 1;
            at = groups[p].parent;
        }
        d
    };
    // The inner groups first.
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by_key(|&grp| std::cmp::Reverse(depth(grp)));
    let mut low = vec![0.0f64; groups.len()];
    let mut high = vec![0.0f64; groups.len()];
    for grp in order {
        let Some((lo, hi)) = spans[grp] else { continue };
        let title = groups[grp].title.1;
        let (own_low, own_high) = match input.title_side {
            TitleSide::AlongLow => (pad + title + more[grp], pad),
            TitleSide::AlongHigh => (pad, pad + title + more[grp]),
            TitleSide::AcrossLow if input.reversed => (pad, pad + more[grp]),
            TitleSide::AcrossLow => (pad + more[grp], pad),
        };
        let (mut inner_low, mut inner_high) = (0.0f64, 0.0f64);
        for c in (0..groups.len()).filter(|&c| groups[c].parent == Some(grp)) {
            if let Some((clo, chi)) = spans[c] {
                if clo == lo {
                    inner_low = inner_low.max(low[c]);
                }
                if chi == hi {
                    inner_high = inner_high.max(high[c]);
                }
            }
        }
        low[grp] = own_low + inner_low;
        high[grp] = own_high + inner_high;
    }
    (low, high)
}

/// The room before and after each of `ranks` ranks of nodes that the frames starting and ending
/// there keep.
fn needs(
    spans: &[Option<(usize, usize)>],
    (low, high): (&[f64], &[f64]),
    ranks: usize,
) -> (Vec<f64>, Vec<f64>) {
    let mut pre = vec![0.0f64; ranks];
    let mut post = vec![0.0f64; ranks];
    for (grp, span) in spans.iter().enumerate() {
        if let Some((lo, hi)) = *span {
            pre[lo] = pre[lo].max(low[grp]);
            post[hi] = post[hi].max(high[grp]);
        }
    }
    (pre, post)
}

/// The 3 places of a title of `size`, across and along, in the frame `b`, in the order it takes
/// them: the top left, the top right and the top middle of the page.
/// Each is a box across low, along low, across high, along high, `TITLE_TOP` in from the top of
/// the frame and its padding in from its sides.
fn title_spots(input: &Input, b: [f64; 4], size: (f64, f64)) -> [[f64; 4]; 3] {
    let pad = input.spacing.pad;
    match input.title_side {
        TitleSide::AlongLow | TitleSide::AlongHigh => {
            let top = if input.title_side == TitleSide::AlongLow {
                b[1] + TITLE_TOP
            } else {
                b[3] - TITLE_TOP - size.1
            };
            [
                b[0] + pad,
                b[2] - pad - size.0,
                (b[0] + b[2] - size.0) / 2.0,
            ]
            .map(|s| [s, top, s + size.0, top + size.1])
        }
        TitleSide::AcrossLow => {
            let top = b[0] + TITLE_TOP;
            // Along a flow that runs right to left, the left of the page is the high end.
            let (left, right) = (b[1] + pad, b[3] - pad - size.1);
            let (left, right) = if input.reversed {
                (right, left)
            } else {
                (left, right)
            };
            [left, right, (b[1] + b[3] - size.1) / 2.0].map(|s| [top, s, top + size.0, s + size.1])
        }
    }
}

fn geom_unit(a: P, b: P) -> P {
    super::geom::unit(a, b)
}

/// The centre of the label of a step, in its gap `length` long: on its first run near its
/// upper end, or on its last run near its lower end.
fn step_label(leg: &Leg, length: f64) -> P {
    let (_, l) = leg.label.unwrap_or_default();
    if leg.low {
        let c = (length - l / 2.0).min(length + leg.room[1] - MIN_RUN - l / 2.0);
        (leg.to, c)
    } else {
        (leg.from, leg.spot.max(leg.first_spot()))
    }
}

/// The labels of the steps near their upper ends, each moved along its first run past the
/// labels before it in its gap that it would come within `LABEL_CUT` of.
fn stagger(legs: &mut [Vec<Leg>], gaps: usize) {
    for k in 0..gaps {
        let mut at: Vec<(usize, usize)> = legs
            .iter()
            .enumerate()
            .flat_map(|(e, m)| (0..m.len()).map(move |j| (e, j)))
            .filter(|&(e, j)| {
                let leg = &legs[e][j];
                leg.gap == k && leg.shape == Shape::Step && leg.label.is_some() && !leg.low
            })
            .collect();
        at.sort_by(|a, b| legs[a.0][a.1].from.total_cmp(&legs[b.0][b.1].from));
        let mut placed: Vec<[f64; 4]> = Vec::new();
        for (e, j) in at {
            let leg = &mut legs[e][j];
            let (a, l) = leg.label.unwrap_or_default();
            let mut c = leg.first_spot();
            for b in &placed {
                let across =
                    leg.from - a / 2.0 < b[2] + LABEL_CUT && leg.from + a / 2.0 > b[0] - LABEL_CUT;
                if across && c - l / 2.0 < b[3] + LABEL_CUT && c + l / 2.0 > b[1] - LABEL_CUT {
                    c = b[3] + LABEL_CUT + l / 2.0;
                }
            }
            leg.spot = c;
            placed.push([
                leg.from - a / 2.0,
                c - l / 2.0,
                leg.from + a / 2.0,
                c + l / 2.0,
            ]);
        }
    }
}

/// Makes square every diagonal of an edge that turns square, and every diagonal at a decision
/// one of whose edges turns square, until none changes.
/// A diagonal too narrow for 2 corners and a run between them stays.
fn square(g: &Graph, legs: &mut [Vec<Leg>], ends: &[[End; 2]], diamond: &dyn Fn(usize) -> bool) {
    let wide = |l: &Leg| wide(l.dx());
    loop {
        let mut changed = false;
        for e in 0..legs.len() {
            let turns = ends[e].iter().any(|&end| end != End::Front)
                || legs[e].iter().any(|l| l.shape == Shape::Step);
            if !turns {
                continue;
            }
            for leg in &mut legs[e] {
                if matches!(leg.shape, Shape::Diagonal | Shape::Via(_)) && wide(leg) {
                    leg.shape = Shape::Step;
                    changed = true;
                }
            }
        }
        // The legs at each decision: the first leg of its edges out, the last of its edges in.
        let counts: Vec<usize> = legs.iter().map(Vec::len).collect();
        let at = |e: usize, v: usize| -> Option<usize> {
            let (u, w) = g.oriented[e];
            if u == v && ends[e][0] == End::Front {
                Some(0)
            } else if w == v && ends[e][1] == End::Front {
                Some(counts[e].checked_sub(1)?)
            } else {
                None
            }
        };
        for v in (0..g.input.nodes.len()).filter(|&v| diamond(v)) {
            let mine: Vec<(usize, usize)> = (0..counts.len())
                .filter(|&e| counts[e] > 0)
                .filter_map(|e| at(e, v).map(|j| (e, j)))
                .collect();
            let turns = mine.iter().any(|&(e, j)| legs[e][j].shape == Shape::Step);
            if !turns {
                continue;
            }
            for (e, j) in mine {
                let leg = &mut legs[e][j];
                if matches!(leg.shape, Shape::Diagonal | Shape::Via(_)) && wide(leg) {
                    leg.shape = Shape::Step;
                    changed = true;
                }
            }
        }
        if !changed {
            return;
        }
    }
}

/// The run along the flow that each end of each leg may count on past its gap, and how far
/// into the gap each rounded corner stands so that those runs hold `MIN_RUN`.
///
/// An end of the edge counts on the outline inside its band, less its head.
/// An end on a side across the flow counts on the band between its corner and the gap.
/// A lane between 2 corners shares its band with the other one.
/// A lane on into a straight leg counts on that leg too, at least the rank spacing long.
/// A rank of nodes holds its band, and the room of the frames before and after it.
fn rooms(
    legs: &mut [Vec<Leg>],
    (band, pre, post): (&[f64], &[f64], &[f64]),
    offset: &[[f64; 2]],
    spacing: f64,
) {
    let curved = |l: &Leg, i: usize| l.joint(i) || l.shape == Shape::Step || l.via().is_some();
    let through = |k: usize| band[k] + pre[k] + post[k];
    for (e, mine) in legs.iter_mut().enumerate() {
        let count = mine.len();
        for j in 0..count {
            for i in 0..2 {
                let room = if mine[j].node[i] {
                    mine[j].inside[i] - mine[j].head[i]
                } else if i == 0 && j == 0 {
                    let k = mine[j].gap;
                    band[k] / 2.0 + post[k] - offset[e][0] - CORNER
                } else if i == 1 && j + 1 == count {
                    let k = mine[j].gap + 1;
                    band[k] / 2.0 + pre[k] + offset[e][1] - CORNER
                } else {
                    let (k, other, o) = if i == 0 {
                        (mine[j].gap, j - 1, 1)
                    } else {
                        (mine[j].gap + 1, j + 1, 0)
                    };
                    if curved(&mine[other], o) {
                        (through(k) + MIN_RUN) / 2.0
                    } else {
                        through(k) + spacing + mine[other].room[1 - o].min(0.0)
                    }
                };
                mine[j].room[i] = room;
            }
        }
        for leg in mine.iter_mut() {
            for i in 0..2 {
                leg.ext[i] = if leg.joint(i) {
                    (MIN_RUN + most() - leg.room[i]).max(0.0)
                } else {
                    0.0
                };
            }
        }
    }
}

/// The level of each step: its run across stands at its least level, and steps that share a
/// stretch of a gap take separate levels, a port gap apart, all from 1 base in the gap.
fn levels(legs: &mut [Vec<Leg>], gaps: usize) {
    for k in 0..gaps {
        let at: Vec<(usize, usize)> = legs
            .iter()
            .enumerate()
            .flat_map(|(e, m)| (0..m.len()).map(move |j| (e, j)))
            .filter(|&(e, j)| legs[e][j].gap == k && legs[e][j].shape == Shape::Step)
            .collect();
        if at.is_empty() {
            continue;
        }
        let steps: Vec<tracks::Step> = at
            .iter()
            .map(|&(e, j)| tracks::Step {
                edge: e,
                step: j,
                from: legs[e][j].from,
                to: legs[e][j].to,
                z0: 0.0,
                z1: 1.0,
            })
            .collect();
        let found = tracks::square_levels(&steps);
        let base = at
            .iter()
            .zip(&found)
            .map(|(&(e, j), &(level, _))| legs[e][j].least_level() - level as f64 * MIN_GAP)
            .fold(f64::NEG_INFINITY, f64::max);
        for (&(e, j), &(level, _)) in at.iter().zip(&found) {
            legs[e][j].level = base + level as f64 * MIN_GAP;
        }
    }
}

/// The boxes of the labels of the legs placed at `spots`, by gap, in the coordinates of each
/// gap: low across, low along, high across, high along.
fn pill_boxes(legs: &[Vec<Leg>], gap: &[f64], spots: &[Vec<f64>]) -> Vec<Vec<(usize, [f64; 4])>> {
    let mut out = vec![Vec::new(); gap.len()];
    for (e, mine) in legs.iter().enumerate() {
        for (j, leg) in mine.iter().enumerate() {
            let Some(size) = leg.label else { continue };
            let length = gap[leg.gap];
            let c = centre_of(leg, length, spots[e][j]);
            out[leg.gap].push((
                e,
                [
                    c.0 - size.0 / 2.0,
                    c.1 - size.1 / 2.0,
                    c.0 + size.0 / 2.0,
                    c.1 + size.1 / 2.0,
                ],
            ));
        }
    }
    out
}

/// The centre of the label of `leg` in a gap `length` long, at `s` along a straight piece.
fn centre_of(leg: &Leg, length: f64, s: f64) -> P {
    match leg.shape {
        Shape::Step => step_label(leg, length),
        Shape::Via(x) => (x, leg.via_run(length).map_or(0.0, |r| r.2)),
        _ => {
            let (p, q) = leg.piece(length);
            let u = geom_unit(p, q);
            (p.0 + u.0 * s, p.1 + u.1 * s)
        }
    }
}

/// How many pieces of the other legs of its gap, and labels of other edges, the points `line`
/// of a leg of edge `e` cross.
fn hits(
    legs: &[Vec<Leg>],
    (e, k): (usize, usize),
    line: &[P],
    length: f64,
    pills: &[Vec<(usize, [f64; 4])>],
) -> usize {
    let mut count = 0;
    for (f, mine) in legs.iter().enumerate() {
        if f == e {
            continue;
        }
        for leg in mine.iter().filter(|l| l.gap == k) {
            let other = leg.polyline(length);
            for a in line.windows(2) {
                for b in other.windows(2) {
                    if crosses(a[0], a[1], b[0], b[1]) {
                        count += 1;
                    }
                }
            }
        }
    }
    for &(f, r) in &pills[k] {
        if f != e
            && line
                .windows(2)
                .any(|w| super::geom::to_box(w[0], w[1], r) <= 0.0)
        {
            count += 1;
        }
    }
    count
}

/// The place of each label on its leg, as the distance of its centre from the start of the
/// straight piece, by edge and leg, the length that each gap lacks to hold its labels, and the
/// legs whose labels no length clears of the other legs.
///
/// The labels take their places from the one with the least room on its leg.
/// A label starts at the row of the labels of its gap and moves along its leg past the labels
/// placed before it in its gap and past the other legs of the gap, `LABEL_CUT` kept from them.
/// When its room ends before the row, or before it passes them, the gap lacks the length that
/// lets it stand there, if a gap
/// longer by the labels placed before it, its own size and its 2 runs does.
/// Else the label passes the labels alone, and the gap lacks what that needs.
/// With `last`, a label that its room cannot hold stays at the end of its room.
/// The labels of steps and of legs through their labels stand where their legs put them.
type Spread = (Vec<Vec<f64>>, Vec<f64>, Vec<(usize, usize)>);

fn spread(legs: &[Vec<Leg>], gap: &[f64], last: bool) -> Spread {
    let mut spots: Vec<Vec<f64>> = legs.iter().map(|m| vec![0.0; m.len()]).collect();
    let mut lack = vec![0.0f64; gap.len()];
    let mut stuck = Vec::new();
    let fixed: Vec<Vec<f64>> = spots.clone();
    let mut placed: Vec<Vec<[f64; 4]>> = pill_boxes(legs, gap, &fixed)
        .into_iter()
        .map(|list| {
            list.into_iter()
                .filter(|&(e, _)| {
                    legs[e].iter().any(|l| {
                        l.label.is_some() && matches!(l.shape, Shape::Step | Shape::Via(_))
                    })
                })
                .map(|(_, r)| r)
                .collect()
        })
        .collect();
    let mut order: Vec<(usize, usize)> = legs
        .iter()
        .enumerate()
        .flat_map(|(e, m)| (0..m.len()).map(move |j| (e, j)))
        .filter(|&(e, j)| {
            legs[e][j].label.is_some()
                && matches!(legs[e][j].shape, Shape::Straight | Shape::Diagonal)
        })
        .collect();
    // The label with the least room on its leg takes its place first.
    let room = |&(e, j): &(usize, usize)| {
        let leg: &Leg = &legs[e][j];
        let length = gap[leg.gap];
        let (lo, hi) = leg.room_on(leg.piece(length), length, leg.label.unwrap_or_default());
        hi - lo
    };
    order.sort_by(|a, b| {
        room(a)
            .total_cmp(&room(b))
            .then(legs[a.0][a.1].from.total_cmp(&legs[b.0][b.1].from))
    });
    for (e, j) in order {
        let leg = &legs[e][j];
        let size = leg.label.unwrap_or_default();
        let length = gap[leg.gap];
        let boxes = &placed[leg.gap];
        let at =
            |length: f64, lines: bool| clear(legs, e, j, length, boxes, lines && !leg.decision);
        let room = |length: f64| leg.room_on(leg.piece(length), length, size);
        let (lo, hi) = room(length);
        let beyond = |s: f64, (lo, hi): (f64, f64)| if leg.low { s < lo } else { s > hi };
        let mut s = at(length, true);
        if beyond(s, (lo, hi)) {
            let passed: f64 = boxes.iter().map(|b| b[3] - b[1]).sum();
            let wider = length + passed + size.0 + size.1 + 2.0 * MIN_RUN;
            let fits = |g: f64| !beyond(at(g, true), room(g));
            if fits(wider) {
                let need = first(length, wider, &fits).unwrap_or(wider);
                lack[leg.gap] = lack[leg.gap].max(need - length);
            } else {
                stuck.push((e, j));
                s = at(length, false);
                if beyond(s, (lo, hi)) && s.is_finite() {
                    let (p, q) = leg.piece(length);
                    let u = geom_unit(p, q);
                    let over = if leg.low { lo - s } else { s - hi };
                    lack[leg.gap] = lack[leg.gap].max(over * u.1);
                }
            }
            if (last || !s.is_finite()) && beyond(s, (lo, hi)) {
                s = if leg.low { lo.min(hi) } else { hi.max(lo) };
            }
        }
        let c = centre_of(leg, length, s);
        spots[e][j] = s;
        placed[leg.gap].push([
            c.0 - size.0 / 2.0,
            c.1 - size.1 / 2.0,
            c.0 + size.0 / 2.0,
            c.1 + size.1 / 2.0,
        ]);
    }
    (spots, lack, stuck)
}

/// The first place, from the row of the labels of its gap, of the label of leg `j` of edge `e`
/// in a gap `length` long, `LABEL_CUT` clear of the label `boxes`, and with `lines` of the other
/// legs of the gap.
///
/// The places where an obstacle comes too near form 1 stretch of the leg: each move passes 1
/// obstacle for good.
fn clear(
    legs: &[Vec<Leg>],
    e: usize,
    j: usize,
    length: f64,
    boxes: &[[f64; 4]],
    lines: bool,
) -> f64 {
    let leg = &legs[e][j];
    let size = leg.label.unwrap_or_default();
    let (p, q) = leg.piece(length);
    let u = geom_unit(p, q);
    let d = (q.0 - p.0).hypot(q.1 - p.1);
    let (lo, hi) = leg.room_on((p, q), length, size);
    let centre = |s: f64| (p.0 + u.0 * s, p.1 + u.1 * s);
    let rect = |s: f64| {
        let c = centre(s);
        [
            c.0 - size.0 / 2.0,
            c.1 - size.1 / 2.0,
            c.0 + size.0 / 2.0,
            c.1 + size.1 / 2.0,
        ]
    };
    let others: Vec<(P, P)> = if lines {
        legs.iter()
            .enumerate()
            .filter(|&(f, _)| f != e)
            .flat_map(|(_, m)| m.iter().filter(|l| l.gap == leg.gap))
            .flat_map(|l| {
                let points = l.polyline(length);
                points.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
            })
            .collect()
    } else {
        Vec::new()
    };
    // A pill stays clear of another, apart by more than 1 position on the page, and keeps
    // `LABEL_CUT` from a line.
    let hits = |k: usize, s: f64| -> bool {
        if k < boxes.len() {
            let (r, b) = (rect(s), boxes[k]);
            let room = NEAR + EPS;
            r[0] < b[2] + room && r[2] > b[0] - room && r[1] < b[3] + room && r[3] > b[1] - room
        } else {
            let (a, b) = others[k - boxes.len()];
            to_pill(a, b, centre(s), size) < LABEL_CUT - EPS
        }
    };
    let extent = |k: usize| {
        if k < boxes.len() {
            let b = boxes[k];
            b[2] - b[0] + b[3] - b[1]
        } else {
            let (a, b) = others[k - boxes.len()];
            (b.0 - a.0).hypot(b.1 - a.1)
        }
    };
    let count = boxes.len() + others.len();
    let reach = size.0 + size.1 + 2.0 * LABEL_CUT;
    let dir = if leg.low { -1.0 } else { 1.0 };
    // The first place from `s` on, moving by `dir`, clear of the obstacles.
    let search = |mut s: f64, dir: f64| -> f64 {
        for _ in 0..=count {
            let Some(k) = (0..count).find(|&k| hits(k, s)) else {
                break;
            };
            // The label passes the obstacle within its piece and a step beyond, or never.
            let step = dir * (reach + extent(k));
            let bound = d + reach + extent(k);
            let mut far = s + step;
            while hits(k, far) && far.abs() <= bound {
                far += step;
            }
            if hits(k, far) {
                return dir * f64::INFINITY;
            }
            s = if dir < 0.0 {
                last(far, s, &|t| !hits(k, t)).unwrap_or(far)
            } else {
                first(s, far, &|t| !hits(k, t)).unwrap_or(far)
            };
        }
        s
    };
    // The label starts at the row of the labels of its gap, or at the near end of its room
    // past it: a room that ends before the row makes the gap lack length.
    let at_row = if u.1 > EPS { (leg.row - p.1) / u.1 } else { lo };
    let start = if leg.low {
        at_row.min(hi)
    } else {
        at_row.max(lo)
    };
    // It moves on past the obstacles at the row, or back toward the near end of its room when
    // its room ends before it passes them.
    let on = search(start, dir);
    let within = |s: f64| s >= lo - EPS && s <= hi + EPS;
    if within(on) {
        return on;
    }
    let back = search(start, -dir);
    if within(back) { back } else { on }
}

/// The straight path of a side branch across the flow, from the side of its upper node to the
/// side of the other, cut at its label, and the centre of the label.
///
/// The label stands in the middle between the nodes, or between the `walls` of the gap between
/// their groups, `LABEL_CUT` off them and a run of `MIN_RUN` and the heads off the nodes.
fn flat_path(
    g: &Graph,
    e: usize,
    nodes: &[P],
    boxes: &[(f64, f64)],
    walls: Option<(f64, f64)>,
) -> (Vec<Seg>, Option<P>) {
    let edge = &g.input.edges[e];
    let (a, b) = (nodes[edge.from], nodes[edge.to]);
    let sign = (b.0 - a.0).signum();
    let half = |v: usize| (boxes[v].1 - boxes[v].0) / 2.0;
    let start = (a.0 + sign * half(edge.from), a.1);
    let end = (b.0 - sign * half(edge.to), b.1);
    let Some(size) = edge.label else {
        return (vec![Seg::Move(start), Seg::Line(end)], None);
    };
    let h = size.0 / 2.0;
    let middle = match walls {
        Some((lw, rw)) => {
            let (lo, hi) = (start.0.min(end.0), start.0.max(end.0));
            let run = h + LABEL_CUT + MIN_RUN + edge.heads.0.max(edge.heads.1);
            let low = (lw + h + LABEL_CUT).max(lo + run);
            let high = (rw - h - LABEL_CUT).min(hi - run);
            (low + high) / 2.0
        }
        None => (start.0 + end.0) / 2.0,
    };
    let c = (middle, a.1);
    (
        vec![
            Seg::Move(start),
            Seg::Line((c.0 - sign * h, c.1)),
            Seg::Move((c.0 + sign * h, c.1)),
            Seg::Line(end),
        ],
        Some(c),
    )
}
