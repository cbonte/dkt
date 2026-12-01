//! Layered layout of a graph with nested groups, in the space of the ranks: `across` runs along a
//! rank, `along` runs from one rank to the next.
//!
//! Ranks come from the longest path, with the edges that close a cycle turned around. Every edge
//! spans 2 ranks or more: the odd ranks hold the bends of the edges and their labels, so that an
//! edge never runs through a node or a label. The order inside a rank comes from barycenter
//! sweeps that keep the members of a group together, between 2 border items. Positions across the
//! ranks come from a projection on the separation constraints, repeated toward the neighbours of
//! each item.

use std::collections::BTreeMap;

mod order;
mod place;
mod route;
pub(super) mod tracks;

use tracks::{Step, square_levels, square_tracks};

/// How the outline of a node meets an edge that arrives along the flow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outline {
    Rect,
    Diamond,
    /// Half circles at the ends of the longer axis, a circle when both axes are equal.
    Round,
    /// Pointed at both ends along the flow, the points this far in at the corners.
    Hexagon(f64),
    /// Half ellipses of this height at both ends along the flow.
    Cylinder(f64),
    /// A rectangle whose sides along the flow are this much shorter at each end.
    Narrow(f64),
}

/// Distance along the flow from the centre of a node to its outline, at `dx` across from the
/// centre, for a node `across` wide and `along` long.
pub fn reach(outline: Outline, across: f64, along: f64, dx: f64) -> f64 {
    let (ha, hl) = (across / 2.0, along / 2.0);
    let dx = dx.abs().min(ha);
    match outline {
        Outline::Rect | Outline::Narrow(_) => hl,
        Outline::Diamond => hl * (1.0 - dx / ha.max(1e-9)),
        Outline::Hexagon(inset) => hl - inset * dx / ha.max(1e-9),
        Outline::Cylinder(ry) => hl - ry + ry * (1.0 - (dx / ha.max(1e-9)).powi(2)).max(0.0).sqrt(),
        Outline::Round => {
            let r = ha.min(hl);
            if ha >= hl {
                let flat = ha - r;
                if dx <= flat {
                    hl
                } else {
                    (r * r - (dx - flat).powi(2)).max(0.0).sqrt()
                }
            } else {
                hl - r + (r * r - dx * dx).max(0.0).sqrt()
            }
        }
    }
}

/// Distance across the flow from the centre of `node` to its outline, at `dy` along the flow from
/// the centre, for a node `along` long: where an edge meets a side across the flow.
pub(super) fn side_across(node: &NodeIn, along: f64, dy: f64) -> f64 {
    let half = along / 2.0;
    match node.outline {
        Outline::Diamond => node.lo * (1.0 - dy.abs() / half.max(1e-9)),
        Outline::Round => reach(Outline::Round, along, 2.0 * node.lo, dy),
        _ => node.lo,
    }
}

/// Distance along the flow from the centre of a node to a side branch, and to the edge back
/// beside it, between nodes `a` and `b`.
///
/// The 2 edges run on either side of the centre.
/// Their labels stand 2 cuts apart.
pub(super) fn twin_shift(input: &Input, a: usize, b: usize) -> f64 {
    let pair = |f: &EdgeIn| (f.from.min(f.to), f.from.max(f.to));
    let tallest = input
        .edges
        .iter()
        .filter(|f| pair(f) == (a.min(b), a.max(b)))
        .filter_map(|f| f.label)
        .map(|l| l.1)
        .fold(0.0f64, f64::max);
    (tallest + 2.0 * LABEL_CUT).max(MIN_GAP) / 2.0
}

/// The least distance across from the centre of `node` to a lane whose edge turns into a side
/// of the node across the flow, with a head of length `head` at that side.
///
/// The turn keeps its whole radius.
/// Without a head, it may start at the side.
/// An edge that closes a cycle may turn right into its head.
/// Another edge keeps a run of `MIN_RUN` and the head between the turn and the side.
fn side_room(node: &NodeIn, head: f64, back: bool) -> f64 {
    if head > 0.0 && !back {
        node.lo + CORNER + MIN_RUN + head
    } else {
        node.lo + CORNER + if back { head } else { 0.0 }
    }
}

/// How far across from its centre a port may move to keep its edge straight: half a diamond, so
/// that an edge meets it near its vertex, else the reach of the side.
fn port_room(node: &NodeIn) -> f64 {
    match node.outline {
        Outline::Diamond => node.lo * 0.5,
        _ => side_reach(node),
    }
}

/// How far across its side a node lets an edge attach, from its centre.
pub(in crate::mermaid::vector) fn side_reach(node: &NodeIn) -> f64 {
    match node.outline {
        Outline::Diamond => node.lo,
        Outline::Round | Outline::Hexagon(_) => node.lo * 0.5,
        Outline::Rect | Outline::Cylinder(_) => (node.lo - 8.0).max(0.0),
        Outline::Narrow(inset) => (node.lo - inset - 4.0).max(0.0),
    }
}

#[derive(Clone)]
pub struct NodeIn {
    /// Extent across the flow before and after the centre. The shape takes `lo` on both sides,
    /// and `hi` may keep more room after it.
    pub lo: f64,
    pub hi: f64,
    /// Extent along the flow.
    pub along: f64,
    pub outline: Outline,
    /// A box of text, which shares its length along the flow with the boxes of its rank.
    pub boxy: bool,
}

#[derive(Clone)]
pub struct EdgeIn {
    pub from: usize,
    pub to: usize,
    /// Size of the label across and along the flow.
    pub label: Option<(f64, f64)>,
    /// Length of the heads at the source and at the target, which arrive on a straight line.
    pub heads: (f64, f64),
    /// Edges of the same look are drawn alike and may share a run and a head.
    pub look: usize,
    /// Edges with the same label have the same `said`, and only they share a run and a head.
    pub said: usize,
    /// A dotted edge, which carries the main path only when no other edge leads as far.
    pub minor: bool,
}

#[derive(Clone)]
pub struct GroupIn {
    pub parent: Option<usize>,
    pub nodes: Vec<usize>,
    /// Size of the title across and along the flow.
    pub title: (f64, f64),
    /// Whether the edges keep off the title: they cross the border by the title away from it,
    /// and leave no node toward it by a side.
    pub clear: bool,
}

/// Side of a group box where its title goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleSide {
    AlongLow,
    AlongHigh,
    AcrossLow,
}

#[derive(Clone, Copy)]
pub struct Spacing {
    /// Between 2 nodes of a rank.
    pub node: f64,
    /// Between 2 ranks of nodes.
    pub rank: f64,
    /// Between an edge and its neighbour in a rank.
    pub edge: f64,
    /// Between a group border and what it holds.
    pub pad: f64,
    /// Between a group border and what is outside.
    pub outside: f64,
    /// Room for a turn past the side vertex of a fork.
    pub turn: f64,
}

#[derive(Clone)]
pub struct Input {
    /// Whether a layout may place each node under its parent, siblings around the parent's axis.
    pub under_parents: bool,
    pub nodes: Vec<NodeIn>,
    pub edges: Vec<EdgeIn>,
    pub groups: Vec<GroupIn>,
    pub title_side: TitleSide,
    /// Whether the flow runs against the axis of the page that holds it: bottom up or right to
    /// left.
    /// Only the test layout reads it.
    #[cfg(test)]
    pub reversed: bool,
    pub spacing: Spacing,
}

/// A piece of an edge path, in the space of the ranks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(P),
    Line(P),
    Curve(P, P, P),
}

/// A point: across, along.
pub type P = (f64, f64);

pub struct Output {
    pub nodes: Vec<P>,
    /// Each edge as pieces in the direction of the source edge. A label cuts it in 2 runs.
    pub edges: Vec<Vec<Seg>>,
    pub labels: Vec<Option<P>>,
    /// Box of each group: across low, along low, across high, along high. `None` when empty.
    pub groups: Vec<Option<[f64; 4]>>,
    /// Length of each node along the flow, grown where a side across holds many edges.
    pub along: Vec<f64>,
    /// Half width of each node across the flow, grown where it merges edges.
    pub lo: Vec<f64>,
    /// Whether each edge carries the main path.
    pub main: Vec<bool>,
    /// The nodes whose arrivals with labels stay square for lack of room between the labels.
    pub cramped: Vec<usize>,
    /// The box of the title of each group when the layout places it, in the space of the ranks:
    /// across low, along low, across high, along high.
    pub titles: Vec<Option<[f64; 4]>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Node(usize),
    Dummy(usize),
    Border(usize, bool),
}

pub(super) struct Item {
    pub(super) kind: Kind,
    pub(super) rank: usize,
    pub(super) lo: f64,
    pub(super) hi: f64,
    pub(super) along: f64,
    pub(super) group: Option<usize>,
    /// Label of an edge, carried by this dummy.
    pub(super) label: bool,
    /// A node, or a bend of an edge between 2 neighbouring ranks of nodes.
    short: bool,
}

/// For each edge, the side across the flow it leaves by and the one it arrives by, as the sign of
/// the side, when it uses one.
type Sides = (Vec<Option<f64>>, Vec<Option<f64>>);

/// The paths of the edges and the centres of their labels.
type Routes = (Vec<Vec<Seg>>, Vec<Option<P>>);

/// An order chosen among the candidates: its crossings, its bends, its size, its ranks and its
/// positions.
type Chosen = (usize, usize, f64, Vec<Vec<usize>>, Vec<f64>, (bool, bool));

/// Sweeps of the ordering without a better count of crossings before it stops.
const PATIENCE: usize = 6;
/// Sweeps of the ordering at most.
const SWEEPS: usize = 32;
/// Smallest gap between 2 edges side by side, and between 2 ports on one side of a node:
/// 3 strokes and the half width of an arrow head.
pub const MIN_GAP: f64 = 12.0;
/// Shortest straight run of an edge between 2 corners, or between a corner and a head or a node:
/// the gap of 2 edges side by side, so that a run reads as a line and not as a joint.
pub const MIN_RUN: f64 = MIN_GAP;
/// Placements at most that learn which links leave by a side across the flow.
const LATERAL_PASSES: usize = 3;
/// Weight of the pull that keeps a side branch next to its parent, against the pulls of links.
const TIE: f64 = 100.0;
/// Long edges up to which every assignment of their lanes to a side is tried.
const MAX_LANE_TRIES: usize = 6;
/// Sweeps of the placement under the parents, downward and upward, the last one downward.
const TOP_DOWN_ROUNDS: usize = 7;
/// Rounds of the positions across the ranks.
const ROUNDS: usize = 60;
/// Flattest angle from the flow of a straight diagonal, in degrees.
pub(super) const FLATTEST: f64 = 75.0;
/// Steepest diagonal, in degrees, at which the arrivals of a fan keep their own heads.
pub(super) const STEEPEST_FAN: f64 = 45.0;
/// Radius of the turn of an edge that leaves a node by its side.
pub(super) const CORNER: f64 = 10.0;
/// Smallest room between a side and a lane for a turn.
const MIN_CORNER: f64 = 4.0;
/// Share of the radius at which the control points of a quarter circle sit.
pub(super) const ARC: f64 = 0.5523;
/// Widening that an alignment may cost the compact layout.
const WIDER: f64 = 0.5;
/// Room kept between a label and its edge where the edge is cut.
pub(super) const LABEL_CUT: f64 = 3.0;

/// The constants of the layout that the tests of the drawings check against.
#[cfg(test)]
pub(super) mod rule {
    /// The radius of the turn of an edge.
    pub(in crate::mermaid::vector) const CORNER: f64 = super::CORNER;
    /// The room kept between a label and its edge.
    pub(in crate::mermaid::vector) const LABEL_CUT: f64 = super::LABEL_CUT;
}

/// The edges that close a cycle in a depth-first walk, sources first.
pub(super) fn back_edges(n: usize, edges: &[EdgeIn]) -> Vec<bool> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indegree = vec![0usize; n];
    for (i, e) in edges.iter().enumerate() {
        out[e.from].push(i);
        indegree[e.to] += 1;
    }
    let roots = (0..n)
        .filter(|&v| indegree[v] == 0)
        .chain((0..n).filter(|&v| indegree[v] != 0));
    let mut color = vec![0u8; n];
    let mut back = vec![false; edges.len()];
    for root in roots {
        if color[root] != 0 {
            continue;
        }
        color[root] = 1;
        let mut stack = vec![(root, 0usize)];
        while let Some(top) = stack.last_mut() {
            let (u, i) = *top;
            if i == out[u].len() {
                color[u] = 2;
                stack.pop();
                continue;
            }
            top.1 += 1;
            let e = out[u][i];
            let v = edges[e].to;
            match color[v] {
                0 => {
                    color[v] = 1;
                    stack.push((v, 0));
                }
                1 => back[e] = true,
                _ => {}
            }
        }
    }
    back
}

/// Side branches and the main path. For each node with several edges out, the edge toward the
/// longest chain below carries on, a solid edge before a dotted one. When that chain goes on
/// below, up to 2 others that lead to a leaf reached by nothing else stand beside the node, the
/// first after it in its rank and the second before it: `Some(after)` for each such edge.
/// With `returning`, when that chain stops, the others that lead to a node whose edges out all
/// close cycles stand beside the node the same way.
/// A leaf stands beside its node only when both belong to the same innermost group, `group`.
/// The main path is traced from the source with the longest chain, then the paths of the
/// branches, each stopping at a node that a path before it holds, and a branch path also at a
/// merge.
pub(super) fn main_path(
    n: usize,
    edges: &[EdgeIn],
    oriented: &[(usize, usize)],
    back: &[bool],
    decisions: &[bool],
    group: &[Option<usize>],
    returning: bool,
) -> (Vec<Option<bool>>, Vec<bool>) {
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    let (mut ins, mut outs) = (vec![0usize; n], vec![0usize; n]);
    for (e, &(u, v)) in oriented.iter().enumerate() {
        succ[u].push(v);
        ins[edges[e].to] += 1;
        outs[edges[e].from] += 1;
    }
    // Longest chain below each node, over the edges turned to break the cycles.
    let mut depth = vec![usize::MAX; n];
    fn walk(v: usize, succ: &[Vec<usize>], depth: &mut [usize]) -> usize {
        if depth[v] != usize::MAX {
            return depth[v];
        }
        depth[v] = 0;
        let d = succ[v]
            .iter()
            .map(|&w| walk(w, succ, depth) + 1)
            .max()
            .unwrap_or(0);
        depth[v] = d;
        d
    }
    for v in 0..n {
        walk(v, &succ, &mut depth);
    }
    let mut out = vec![None; oriented.len()];
    let forward = |u: usize| -> Vec<usize> {
        (0..oriented.len())
            .filter(|&e| !back[e] && oriented[e].0 == u)
            .collect()
    };
    // The label of the only edge that reaches each node forward, when it has one.
    let mut arrived: Vec<Option<usize>> = vec![None; n];
    let mut reached = vec![0usize; n];
    for (e, &(_, v)) in oriented.iter().enumerate() {
        if !back[e] {
            reached[v] += 1;
            arrived[v] = edges[e].label.map(|_| edges[e].said);
        }
    }
    // Among edges toward chains of the same length, the one that says what the edge in says
    // carries on.
    let deepest = |u: usize| {
        forward(u).into_iter().max_by_key(|&e| {
            let same =
                reached[u] == 1 && edges[e].label.is_some() && arrived[u] == Some(edges[e].said);
            (depth[oriented[e].1], !edges[e].minor, same, e)
        })
    };
    // A node whose edges out all close cycles, and that has some.
    let returns = |t: usize| outs[t] > 0 && (0..edges.len()).all(|f| edges[f].from != t || back[f]);
    for u in 0..n {
        let Some(spine) = deepest(u) else { continue };
        // Branches stand aside only from a path that goes on below, or when they return.
        let aside = returning
            && forward(u)
                .iter()
                .any(|&e| e != spine && returns(oriented[e].1));
        if forward(u).len() < 2 || depth[oriented[spine].1] == 0 && !aside {
            continue;
        }
        let mut given = 0;
        for e in forward(u) {
            let t = oriented[e].1;
            let leaf = outs[t] == 0 || returning && returns(t);
            if e == spine || given == 2 || ins[t] != 1 || !leaf || group[t] != group[u] {
                continue;
            }
            out[e] = Some(given == 0);
            given += 1;
        }
    }
    // The main path, traced from the source with the longest chain below, then the paths of the
    // other branches; a path stops at a node that one before it holds.
    let mut main = vec![false; oriented.len()];
    let mut held = vec![false; n];
    let mut has_pred = vec![false; n];
    for (e, &(_, v)) in oriented.iter().enumerate() {
        if !back[e] {
            has_pred[v] = true;
        }
    }
    let mut starts: Vec<usize> = (0..n).filter(|&v| !has_pred[v]).collect();
    starts.sort_by_key(|&v| (std::cmp::Reverse(depth[v]), v));
    // Sources of the same depth that meet in one node first are equals: the main path starts at
    // that node, and they stand around it.
    if let Some(&top) = starts.first()
        && let Some(e) = deepest(top)
    {
        let meet = oriented[e].1;
        let equals = starts
            .iter()
            .filter(|&&s| {
                depth[s] == depth[top] && deepest(s).is_some_and(|f| oriented[f].1 == meet)
            })
            .count();
        if equals > 1 {
            starts.insert(0, meet);
        }
    }
    let mut queue: std::collections::VecDeque<usize> = starts.into_iter().collect();
    let mut first = true;
    while let Some(start) = queue.pop_front() {
        if held[start] {
            continue;
        }
        held[start] = true;
        let mut at = start;
        while let Some(e) = deepest(at) {
            // Targets of the same weight are equals: the path stops before them, and they stand
            // around the node, unless the node is a decision, whose path goes on below.
            let tied: std::collections::BTreeSet<usize> = forward(at)
                .into_iter()
                .filter(|&f| {
                    (depth[oriented[f].1], edges[f].minor) == (depth[oriented[e].1], edges[e].minor)
                })
                .map(|f| oriented[f].1)
                .collect();
            if tied.len() > 1 && !decisions[at] {
                break;
            }
            for f in forward(at) {
                if f != e && out[f].is_none() {
                    queue.push_back(oriented[f].1);
                }
            }
            let t = oriented[e].1;
            // A path other than the main one stops at a merge, which stays at the median.
            if held[t] || !first && ins[t] > 1 {
                break;
            }
            main[e] = true;
            held[t] = true;
            at = t;
        }
        first = false;
    }
    // A source with a single edge into a node that a path reaches, in a group that does not
    // hold that node, stands beside that node in its rank, on a side its branches leave free,
    // before it then after it: its edge runs straight across. `Some(after)` tells that the node stands after the source.
    let mut taken = vec![(false, false); n];
    for (e, side) in out.iter().enumerate() {
        if let Some(after) = *side {
            let (u, t) = oriented[e];
            if after {
                taken[u].1 = true;
                taken[t].0 = true;
            } else {
                taken[u].0 = true;
                taken[t].1 = true;
            }
        }
    }
    let lone = |s: usize| ins[s] == 0 && outs[s] == 1;
    for t in 0..n {
        if decisions[t]
            || out
                .iter()
                .zip(oriented)
                .any(|(o, &(_, w))| o.is_some() && w == t)
        {
            continue;
        }
        let arrivals: Vec<usize> = (0..oriented.len())
            .filter(|&e| !back[e] && oriented[e].1 == t)
            .collect();
        // The flow reaches the node by an edge of its own.
        if arrivals.iter().all(|&e| lone(oriented[e].0)) {
            continue;
        }
        for &e in &arrivals {
            let u = oriented[e].0;
            // Only a source in a group that does not hold the node stands beside it: its group
            // stands beside the group of the node. Others arrive along the flow.
            if !lone(u) || main[e] || group[u] == group[t] {
                continue;
            }
            let before = !taken[t].0;
            if before {
                taken[t].0 = true;
            } else if !taken[t].1 {
                taken[t].1 = true;
            } else {
                break;
            }
            out[e] = Some(before);
        }
    }
    (out, main)
}

/// The key of each group in the order of a walk: the first visit of its nodes, 0 when empty.
fn group_keys(groups: &[GroupIn], visit: &[usize]) -> Vec<f64> {
    groups
        .iter()
        .map(|g| {
            g.nodes
                .iter()
                .map(|&v| visit[v] as f64)
                .fold(f64::INFINITY, f64::min)
        })
        .map(|k| if k.is_finite() { k } else { 0.0 })
        .collect()
}

/// Rank of each node on the longest path, a source pulled down next to its first successor.
/// A source of a subgraph stands in the first rank of the other nodes of that subgraph that have
/// a predecessor, and the nodes after it follow.
fn ranks(n: usize, oriented: &[(usize, usize)], group: &[Option<usize>]) -> Vec<usize> {
    let mut indegree = vec![0usize; n];
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(u, v) in oriented {
        indegree[v] += 1;
        succ[u].push(v);
    }
    let mut order = Vec::with_capacity(n);
    let mut left = indegree.clone();
    let mut ready: Vec<usize> = (0..n).rev().filter(|&v| left[v] == 0).collect();
    while let Some(u) = ready.pop() {
        order.push(u);
        for &v in succ[u].iter().rev() {
            left[v] -= 1;
            if left[v] == 0 {
                ready.push(v);
            }
        }
    }
    let mut rank = vec![0i64; n];
    for &u in &order {
        for &v in &succ[u] {
            rank[v] = rank[v].max(rank[u] + 1);
        }
    }
    for &u in order.iter().rev() {
        if indegree[u] == 0 && !succ[u].is_empty() {
            rank[u] = succ[u].iter().map(|&v| rank[v]).min().unwrap_or(1) - 1;
        }
    }
    for u in 0..n {
        let Some(g) = group[u] else { continue };
        if indegree[u] != 0 {
            continue;
        }
        // The source moves with the nodes that only it reaches, and stays before the others.
        let mut own = vec![u];
        let mut grew = true;
        while grew {
            grew = false;
            for v in 0..n {
                let preds: Vec<usize> = (0..n).filter(|&w| succ[w].contains(&v)).collect();
                if !own.contains(&v) && !preds.is_empty() && preds.iter().all(|w| own.contains(w)) {
                    own.push(v);
                    grew = true;
                }
            }
        }
        let first = (0..n)
            .filter(|&v| !own.contains(&v) && group[v] == Some(g) && indegree[v] != 0)
            .map(|v| rank[v])
            .min();
        let Some(first) = first.filter(|&f| f > rank[u]) else {
            continue;
        };
        let room = own
            .iter()
            .flat_map(|&w| succ[w].iter().map(move |&v| (w, v)))
            .filter(|(_, v)| !own.contains(v))
            .map(|(w, v)| rank[v] - 1 - rank[w])
            .min()
            .unwrap_or(i64::MAX);
        let shift = (first - rank[u]).min(room);
        if shift > 0 {
            for &w in &own {
                rank[w] += shift;
            }
        }
    }
    let low = rank.iter().copied().min().unwrap_or(0);
    rank.iter()
        .map(|&r| usize::try_from(r - low).unwrap_or(0))
        .collect()
}

/// Groups from `g` up to the outermost.
fn ancestry(groups: &[GroupIn], g: Option<usize>) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut at = g;
    while let Some(c) = at {
        chain.push(c);
        at = groups[c].parent;
    }
    chain
}

pub(super) struct Layout<'a> {
    input: &'a Input,
    pub(super) items: Vec<Item>,
    /// Items of each rank, in order.
    pub(super) order: Vec<Vec<usize>>,
    /// Items linked to each item in the rank before and in the rank after.
    up: Vec<Vec<usize>>,
    down: Vec<Vec<usize>>,
    /// Groups from each group up to the outermost.
    chains: Vec<Vec<usize>>,
    /// Ranks that a group spans, `None` for a group without nodes.
    pub(super) spans: Vec<Option<(usize, usize)>>,
    /// Links that leave or reach a node by a side across the flow, both ways: they take no
    /// port on the sides along the flow and ask no position.
    lateral: std::cell::RefCell<std::collections::BTreeSet<(usize, usize)>>,
    /// The side of each of those links at its node, as the node, the lane item and whether the
    /// side lies after the centre.
    sides: std::cell::RefCell<BTreeMap<(usize, usize), bool>>,
    /// Distances that lanes keep from the node they end at, as a node, a lane item and the least
    /// distance across from the first to the second.
    reach: std::cell::RefCell<Vec<(usize, usize, f64)>>,
    /// Side branches that stand beside their parent in its rank: parent, branch, the room
    /// between them, and whether the branch stands after the parent in the rank.
    pub(super) flat: Vec<(usize, usize, f64, bool)>,
    /// The items of each edge of the main path, from its upper end.
    spine: Vec<Vec<usize>>,
    /// The kind of each edge: its look, whether it carries the main path, whether it closes a
    /// cycle.
    kinds: Vec<(usize, bool, bool)>,
    /// The groups that keep their title clear, with a title along the flow that an edge enters
    /// or leaves by the border of the title: their rank by the title keeps its items clear of
    /// the title.
    titled: Vec<bool>,
    /// The nodes that stand centred between their 2 targets: their edges run from the middle of
    /// their side to the middles of the sides of the targets.
    centred: std::cell::RefCell<std::collections::BTreeSet<usize>>,
    /// Whether the last positions across broke an order: a group whose borders could not line
    /// up, or separations in a cycle.
    broken: std::cell::Cell<bool>,
}

impl Layout<'_> {
    /// The rank of the nodes of group `g` next to its title along the flow, and the rank beyond
    /// the title. `None` for a title across the flow or a group without nodes.
    fn title_rank(&self, g: usize) -> Option<(usize, usize)> {
        let (lo, hi) = self.spans[g]?;
        match self.input.title_side {
            TitleSide::AlongLow => Some((lo, lo.checked_sub(1)?)),
            TitleSide::AlongHigh => Some((hi, hi + 1)),
            TitleSide::AcrossLow => None,
        }
    }

    pub(super) fn chain_of(&self, item: usize) -> &[usize] {
        match self.items[item].group {
            Some(g) => &self.chains[g],
            None => &[],
        }
    }

    fn link(&mut self, a: usize, b: usize) {
        self.down[a].push(b);
        self.up[b].push(a);
    }

    /// Whether nothing of rank `r` but `skip`, the group borders and the thin bends on the lane
    /// lies across between `a` and half an edge gap past `lane`, half an edge gap kept.
    fn clear(&self, x: &[f64], r: usize, a: f64, lane: f64, skip: usize) -> bool {
        let edge = self.input.spacing.edge;
        let b = lane + (lane - a).signum() * edge / 2.0;
        let (lo, hi) = (a.min(b), a.max(b));
        self.order[r].iter().all(|&j| {
            let item = &self.items[j];
            let on_lane =
                matches!(item.kind, Kind::Dummy(_)) && !item.label && (x[j] - lane).abs() < 0.05;
            j == skip
                || on_lane
                || matches!(item.kind, Kind::Border(..))
                || x[j] + self.items[j].hi + edge / 2.0 <= lo
                || x[j] - self.items[j].lo - edge / 2.0 >= hi
        })
    }

    /// The stretch across where the items `inner` of a lane fit between their neighbours at `x`.
    fn span(&self, x: &[f64], inner: &[usize]) -> (f64, f64) {
        let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
        for &i in inner {
            let rank = &self.order[self.items[i].rank];
            let p = rank.iter().position(|&j| j == i).unwrap_or(0);
            if p > 0 {
                lo = lo.max(x[rank[p - 1]] + self.separation(rank[p - 1], i));
            }
            if p + 1 < rank.len() {
                hi = hi.min(x[rank[p + 1]] - self.separation(i, rank[p + 1]));
            }
        }
        (lo, hi)
    }

    /// Whether the items `inner` of a lane fit at `to` across between their neighbours at `x`.
    fn room(&self, x: &[f64], inner: &[usize], to: f64) -> bool {
        inner.iter().all(|&i| {
            let rank = &self.order[self.items[i].rank];
            let p = rank.iter().position(|&j| j == i).unwrap_or(0);
            let left = p == 0 || to >= x[rank[p - 1]] + self.separation(rank[p - 1], i) - 1e-6;
            let right = p + 1 >= rank.len()
                || to <= x[rank[p + 1]] - self.separation(i, rank[p + 1]) + 1e-6;
            left && right
        })
    }

    /// Room that the gaps between ranks take.
    fn gap_room(&self) -> f64 {
        self.input.spacing.rank / 2.0 * self.order.len() as f64
    }

    /// Smallest distance between the centres of `a` and of `b` when `b` follows `a` in a rank.
    pub(super) fn separation(&self, a: usize, b: usize) -> f64 {
        let sp = &self.input.spacing;
        let (ia, ib) = (&self.items[a], &self.items[b]);
        if let Some(&(_, _, room, _)) = self
            .flat
            .iter()
            .find(|f| (f.0, f.1) == (a, b) || (f.1, f.0) == (a, b))
        {
            return ia.hi + ib.lo + room;
        }
        let thin = |i: &Item| matches!(i.kind, Kind::Dummy(_)) && !i.label;
        let gap = match (ia.kind, ib.kind) {
            (Kind::Border(g, false), _) => {
                // A title along the flow that edges cross by its border stands before the items
                // of its rank, an edge gap away.
                let by_title =
                    self.titled[g] && self.title_rank(g).is_some_and(|(t, _)| t == ia.rank);
                // A title across that keeps clear keeps an edge gap from the items below it.
                let clear = if self.input.groups[g].clear {
                    sp.edge
                } else {
                    0.0
                };
                let title = if self.input.title_side == TitleSide::AcrossLow {
                    self.input.groups[g].title.0 + clear
                } else if by_title {
                    self.input.groups[g].title.0 + sp.edge
                } else {
                    0.0
                };
                sp.pad + title
            }
            (_, Kind::Border(_, true)) => sp.pad,
            (Kind::Border(_, true), Kind::Border(_, false)) => sp.outside,
            (Kind::Border(..), _) | (_, Kind::Border(..)) => sp.outside,
            _ if thin(ia) && thin(ib) => sp.edge,
            _ if thin(ia) || thin(ib) => sp.edge * 1.5,
            _ if ia.label || ib.label => sp.node * 0.6,
            _ => sp.node,
        };
        ia.hi + ib.lo + gap
    }

    fn border(&self, g: usize, right: bool) -> Option<usize> {
        (0..self.items.len()).find(|&i| self.items[i].kind == Kind::Border(g, right))
    }
}

/// What the layout decides before it draws: the edges turned around to break the cycles, the rank
/// of each node, and the position of each node across the ranks.
pub struct Plan {
    pub back: Vec<bool>,
    pub rank: Vec<usize>,
    pub across: Vec<f64>,
    /// Whether each edge carries the main path.
    pub main: Vec<bool>,
}

/// The plan of `input`. `None` when it has no node.
pub fn plan(input: &Input) -> Option<Plan> {
    full(input, false, None, None, false, false).map(|(plan, _, _, _)| plan)
}

/// Lays out `input`. `None` when it has no node.
///
/// A node whose arrivals with labels cannot run as diagonals, their labels too close to the
/// other diagonals, grows across the flow: each round sets its ports 1 more gap apart.
/// The grown drawing wins when it costs less, and the rounds stop at the first that does not.
pub fn layout(input: &Input) -> Option<Output> {
    let back = back_edges(input.nodes.len(), &input.edges);
    let mut best = layout_once(input)?;
    let mut best_cost = drawing_cost(input, &back, &best);
    let mut grown = input.clone();
    for _ in 0..input.nodes.len() {
        if best.cramped.is_empty() {
            break;
        }
        for &v in &best.cramped {
            let ports = input
                .edges
                .iter()
                .filter(|e| e.to == v && e.from != v)
                .count();
            let more = (ports + 1) as f64 * MIN_GAP / 2.0;
            grown.nodes[v].lo += more;
            grown.nodes[v].hi += more;
        }
        let Some(out) = layout_once(&grown) else {
            break;
        };
        let c = drawing_cost(&grown, &back, &out);
        if !(c.0 < best_cost.0 || c.0 == best_cost.0 && c.1 < best_cost.1) {
            break;
        }
        best = out;
        best_cost = c;
    }
    // A box whose arrival by its upper side ends with a step grows across the flow until its
    // side reaches the lane of that arrival, so that the arrival runs straight into it.
    // The grown drawing wins when it costs less, and the rounds stop at the first that does
    // not.
    for _ in 0..input.nodes.len() {
        let wants = stepped_arrivals(&grown, &best);
        if wants.is_empty() {
            break;
        }
        let mut tried = grown.clone();
        for (v, half) in wants {
            tried.nodes[v].lo = tried.nodes[v].lo.max(half);
            tried.nodes[v].hi = tried.nodes[v].hi.max(half);
        }
        let Some(out) = layout_once(&tried) else {
            break;
        };
        let c = drawing_cost(&tried, &back, &out);
        if !(c.0 <= best_cost.0 && c.1 < best_cost.1) {
            break;
        }
        best = out;
        best_cost = c;
        grown = tried;
    }
    straight_last_runs(&grown, &mut best);
    let groups = best.groups.clone();
    top_arrivals(
        &grown,
        &best.nodes,
        &best.along,
        &back,
        &groups,
        &mut best.edges,
        &mut best.labels,
    );
    Some(best)
}

/// The boxes of `out` whose arrival by the upper side ends with a step, each with the half
/// width across that lets its side reach the lane the step leaves.
fn stepped_arrivals(input: &Input, out: &Output) -> Vec<(usize, f64)> {
    let mut wants: BTreeMap<usize, f64> = BTreeMap::new();
    for (e, segs) in out.edges.iter().enumerate() {
        let v = input.edges[e].to;
        let node = &input.nodes[v];
        if node.outline != Outline::Rect || input.edges[e].from == v {
            continue;
        }
        let anchors: Vec<P> = segs
            .iter()
            .map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
            })
            .collect();
        let Some(&end) = anchors.last() else {
            continue;
        };
        let (xv, yv) = out.nodes[v];
        if (end.1 - (yv - out.along[v] / 2.0)).abs() > 0.5 {
            continue;
        }
        // The last run along the flow before the one into the node.
        let Some(k) = anchors.iter().rposition(|p| (p.0 - end.0).abs() > 0.5) else {
            continue;
        };
        let lane = (1..=k).rev().find_map(|j| {
            let (a, b) = (anchors[j - 1], anchors[j]);
            ((a.0 - b.0).abs() < 0.05 && (b.1 - a.1).abs() > 0.5).then_some(b.0)
        });
        let Some(lane) = lane else {
            continue;
        };
        // A step narrower than the box, not a route that crosses the drawing.
        if (lane - end.0).abs() >= node.lo + node.hi {
            continue;
        }
        let reach = node.lo - side_reach(node);
        let half = (lane - xv).abs() + reach;
        if half > node.lo.max(node.hi) + 0.5 {
            let w = wants.entry(v).or_insert(0.0);
            *w = w.max(half);
        }
    }
    wants.into_iter().collect()
}

/// An arrival by the upper side of a box that steps aside just before it runs straight down
/// from its last run along the flow instead, when that run already stands within the reach of
/// the side and no other head ends nearer to it than an edge gap.
fn straight_last_runs(input: &Input, out: &mut Output) {
    for e in 0..out.edges.len() {
        let v = input.edges[e].to;
        let node = &input.nodes[v];
        if node.outline != Outline::Rect || input.edges[e].from == v {
            continue;
        }
        let segs = &out.edges[e];
        let anchors: Vec<P> = segs
            .iter()
            .map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
            })
            .collect();
        let Some(&end) = anchors.last() else {
            continue;
        };
        let (xv, yv) = out.nodes[v];
        let top = yv - out.along[v] / 2.0;
        if (end.1 - top).abs() > 0.5 {
            continue;
        }
        let Some(k) = anchors.iter().rposition(|p| (p.0 - end.0).abs() > 0.5) else {
            continue;
        };
        let Some(j) = (1..=k).rev().find(|&j| {
            let (a, b) = (anchors[j - 1], anchors[j]);
            (a.0 - b.0).abs() < 0.05 && (b.1 - a.1).abs() > 0.5
        }) else {
            continue;
        };
        let lane = anchors[j].0;
        if (lane - xv).abs() > side_reach(node) {
            continue;
        }
        let near = out.edges.iter().enumerate().any(|(f, p)| {
            f != e
                && input.edges[f].to == v
                && p.last().is_some_and(|s| {
                    let (Seg::Move(q) | Seg::Line(q) | Seg::Curve(_, _, q)) = *s;
                    (q.1 - top).abs() < 0.5 && (q.0 - lane).abs() < MIN_GAP
                })
        });
        if near {
            continue;
        }
        let mut straight: Vec<Seg> = segs[..j].to_vec();
        straight.push(Seg::Line((lane, top)));
        out.edges[e] = straight;
    }
}

/// The cost of drawing `out` of `input`: its crossings and shared runs, its turns, its area.
fn drawing_cost(input: &Input, back: &[bool], out: &Output) -> Cost {
    let (crossings, turns, _) = route_cost(&out.edges);
    let shared = shared_runs(&out.edges, &|e, f| !same_kind(input, &out.main, back, e, f));
    (crossings + shared, turns, drawn_area(input, out))
}

/// Lays out `input` once, its nodes at their own sizes.
fn layout_once(input: &Input) -> Option<Output> {
    let back = back_edges(input.nodes.len(), &input.edges);
    let cost = |out: &Output| drawing_cost(input, &back, out);
    let better = |c: (usize, usize, f64), b: (usize, usize, f64)| {
        c.0 < b.0 || c.0 == b.0 && (c.1 < b.1 || c.1 == b.1 && c.2 < b.2 * (1.0 - 1e-9))
    };
    // A drawing and its cost once its order is drawn again with the finishing of fans, which
    // keeps the order and never adds a crossing.
    let finished = |out: Output, c: Cost, order: Option<Forced>, straight: bool, push| {
        if let Some(order) = order
            && let Some((_, Some(done), _, _)) =
                full(input, true, Some(order), push, true, straight)
            && cost(&done).0 <= c.0
        {
            let c = cost(&done);
            return (done, c);
        }
        (out, c)
    };
    let (first, first_cost, order, straight) = drawn(input, None, &cost)?;
    let crossed = first_cost.0 > 0;
    let (mut best, mut best_cost) = finished(first, first_cost, order, straight, None);
    // A drawing that crosses may set a leaf off the main path 1 rank further, so that its edges
    // pass beside the other targets of their sources.
    // The drawings compare once finished.
    if crossed {
        let mut ins = vec![0usize; input.nodes.len()];
        let mut outs = vec![0usize; input.nodes.len()];
        for e in &input.edges {
            outs[e.from] += 1;
            ins[e.to] += 1;
        }
        for v in (0..input.nodes.len()).filter(|&v| outs[v] == 0 && ins[v] >= 2) {
            let ends_main = input
                .edges
                .iter()
                .zip(&best.main)
                .any(|(e, &m)| m && e.to == v);
            if ends_main {
                continue;
            }
            if let Some((out, c, order, straight)) = drawn(input, Some(v), &cost) {
                let (out, c) = finished(out, c, order, straight, Some(v));
                if better(c, best_cost) {
                    best = out;
                    best_cost = c;
                }
            }
        }
    }
    Some(best)
}

/// The drawing of `input` with leaf `push` set 1 rank further, its cost, its order and whether
/// its nodes moved to straighten edges: of the orders with as many crossings, the one with fewer
/// bends wins, then the one with a smaller area.
///
/// Each order is drawn as placed and with its nodes moved to straighten edges between their
/// ports. The second drawing wins with fewer crossings, then fewer bends, then a smaller area.
fn drawn(input: &Input, push: Option<usize>, cost: &dyn Fn(&Output) -> Cost) -> Option<Drawn> {
    let lower = |c: Cost, b: Cost| {
        c.0 < b.0 || c.0 == b.0 && (c.1 < b.1 || c.1 == b.1 && c.2 < b.2 * (1.0 - 1e-9))
    };
    // The cost of `out` with each line drawn through the gap of its label: a crossing under a
    // label counts.
    let whole = |out: &mut Output| {
        let drawn = out.edges.clone();
        for segs in &mut out.edges {
            for s in segs.iter_mut().skip(1) {
                if let Seg::Move(p) = *s {
                    *s = Seg::Line(p);
                }
            }
        }
        let c = cost(out);
        out.edges = drawn;
        c
    };
    // The drawing of `order` as placed, `out`, or with its edges straightened when that is
    // better.
    let either = |order: &Forced, mut out: Output| -> (Output, Cost, bool) {
        let c = cost(&out);
        if let Some((_, Some(mut moved), _, _)) =
            full(input, true, Some(order.clone()), push, false, true)
        {
            let (m, o) = (whole(&mut moved), whole(&mut out));
            if !lower(m, o) {
                return (out, c, false);
            }
            // A moved drawing counts its crossings under labels too.
            return (moved, m, true);
        }
        (out, c, false)
    };
    let (_, out, others, mut chosen) = full(input, true, None, push, false, false)?;
    let (mut best, mut best_cost, mut straight) = match &chosen {
        Some(order) => either(order, out?),
        None => {
            let out = out?;
            let c = cost(&out);
            (out, c, false)
        }
    };
    for order in others {
        let Some((_, Some(out), _, _)) = full(input, true, Some(order.clone()), push, false, false)
        else {
            continue;
        };
        let (out, c, moved) = either(&order, out);
        // A drawing that crosses and turns as much and keeps the order of the source better
        // wins by a smaller area only when its edges are no longer.
        let longer = drawn_disorder(input, &out) < drawn_disorder(input, &best)
            && route_cost(&out.edges).2 > route_cost(&best.edges).2;
        if c.0 <= best_cost.0
            && (c.1 < best_cost.1
                || c.1 == best_cost.1 && !longer && c.2 < best_cost.2 * (1.0 - 1e-9))
        {
            best = out;
            best_cost = c;
            straight = moved;
            chosen = Some(order);
        }
    }
    Some((best, best_cost, chosen, straight))
}

/// The pairs of targets of one node, and of sources of one node, that stand in one rank of
/// `out` in the reverse of the order of their edges in the source.
fn drawn_disorder(input: &Input, out: &Output) -> usize {
    let mut count = 0;
    for (e, a) in input.edges.iter().enumerate() {
        for b in input.edges.iter().skip(e + 1) {
            for (shared, s, t) in [
                (a.from == b.from, a.to, b.to),
                (a.to == b.to, a.from, b.from),
            ] {
                let (ps, pt) = (out.nodes[s], out.nodes[t]);
                if shared && s != t && (ps.1 - pt.1).abs() < 0.5 && ps.0 > pt.0 + 0.5 {
                    count += 1;
                }
            }
        }
    }
    count
}

/// The area of the box around the nodes of `out`.
pub(super) fn drawn_area(input: &Input, out: &Output) -> f64 {
    let (mut lo, mut hi) = (
        (f64::INFINITY, f64::INFINITY),
        (f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for (v, p) in out.nodes.iter().enumerate() {
        let node = &input.nodes[v];
        lo = (lo.0.min(p.0 - node.lo), lo.1.min(p.1 - out.along[v] / 2.0));
        hi = (hi.0.max(p.0 + node.hi), hi.1.max(p.1 + out.along[v] / 2.0));
    }
    (hi.0 - lo.0) * (hi.1 - lo.1)
}

/// An order chosen in place of the one the layout prefers: the ranks, the positions across and
/// the modes of the placement.
type Forced = (Vec<Vec<usize>>, Vec<f64>, (bool, bool));

/// The cost of a drawing: its crossings, its turns and its area.
type Cost = (usize, usize, f64);

/// A drawing, its cost, the order it took and whether its nodes moved to straighten edges.
type Drawn = (Output, Cost, Option<Forced>, bool);

/// A plan, its drawing, the other orders with as many crossings and the order it took.
type Full = (Plan, Option<Output>, Vec<Forced>, Option<Forced>);

/// The plan of `input`, and with `draw` the drawing that follows from it.
///
/// With `forced`, the layout takes that order. Without, it also returns the orders with as many
/// crossings where 2 neighbouring nodes of a rank swap, for the drawing to compare.
/// With `push`, that node stands 1 rank further.
/// With `polish`, the fans are finished: the sources of a fan into a node stand far enough apart
/// for their diagonals, and long edges of one kind into a box never enter by its sides.
/// With `straight`, the nodes then move to where more edges run straight between their ports.
/// The last item returned is the order the layout took.
/// The items of the layout of `input` and its candidate orders, before any position.
pub(super) struct Orders<'a> {
    pub(super) lay: Layout<'a>,
    /// The edges turned around to break the cycles.
    pub(super) back: Vec<bool>,
    /// Each edge as its upper end and its lower end.
    pub(super) oriented: Vec<(usize, usize)>,
    /// The rank of each node, 2 ranks apart, the odd ranks between them.
    pub(super) rank: Vec<usize>,
    /// The side branches: `Some(after)` for an edge that stands beside its node in its rank.
    pub(super) flat: Vec<Option<bool>>,
    /// Whether each edge carries the main path.
    pub(super) main: Vec<bool>,
    /// The item of each node.
    pub(super) node_item: Vec<usize>,
    /// The items of each edge from its upper end to its lower end.
    pub(super) edge_items: Vec<Vec<usize>>,
    /// Each candidate order: its crossings, its ranks, and whether its bends line up.
    pub(super) candidates: Vec<(usize, Vec<Vec<usize>>, bool)>,
}

/// The ranks and the candidate orders of `input`, with `push` set 1 rank further, and with
/// `returning` the side branches that return. `None` when it has no node.
pub(super) fn orders(input: &Input, push: Option<usize>, returning: bool) -> Option<Orders<'_>> {
    let n = input.nodes.len();
    if n == 0 {
        return None;
    }
    let back = back_edges(n, &input.edges);
    let oriented: Vec<(usize, usize)> = input
        .edges
        .iter()
        .zip(&back)
        .map(|(e, &b)| if b { (e.to, e.from) } else { (e.from, e.to) })
        .collect();
    let mut node_group = vec![None; n];
    for (g, group) in input.groups.iter().enumerate() {
        for &v in &group.nodes {
            node_group[v] = Some(g);
        }
    }
    let mut rank: Vec<usize> = ranks(n, &oriented, &node_group)
        .iter()
        .map(|r| r * 2)
        .collect();
    if let Some(v) = push {
        rank[v] += 2;
    }
    let decisions: Vec<bool> = input
        .nodes
        .iter()
        .map(|v| v.outline == Outline::Diamond)
        .collect();
    let (flat, main) = main_path(
        n,
        &input.edges,
        &oriented,
        &back,
        &decisions,
        &node_group,
        returning,
    );
    // A side branch takes the rank of its parent, a source beside its node the rank of that
    // node.
    let fed = |e: usize| {
        let s = oriented[e].0;
        input.edges.iter().all(|f| f.to != s)
            && input.edges.iter().filter(|f| f.from == s).count() == 1
    };
    for (e, side) in flat.iter().enumerate() {
        if side.is_some() && !fed(e) {
            rank[oriented[e].1] = rank[oriented[e].0];
        }
    }
    for (e, side) in flat.iter().enumerate() {
        if side.is_some() && fed(e) {
            rank[oriented[e].0] = rank[oriented[e].1];
        }
    }
    let chains: Vec<Vec<usize>> = (0..input.groups.len())
        .map(|g| ancestry(&input.groups, Some(g)))
        .collect();
    let mut spans: Vec<Option<(usize, usize)>> = vec![None; input.groups.len()];
    for v in 0..n {
        for &g in &ancestry(&input.groups, node_group[v]) {
            let s = spans[g].get_or_insert((rank[v], rank[v]));
            *s = (s.0.min(rank[v]), s.1.max(rank[v]));
        }
    }
    let depth = rank.iter().max().copied().unwrap_or(0) + 1;
    let mut lay = Layout {
        input,
        items: Vec::new(),
        order: vec![Vec::new(); depth],
        up: Vec::new(),
        down: Vec::new(),
        chains,
        spans,
        lateral: Default::default(),
        sides: Default::default(),
        reach: Default::default(),
        flat: Vec::new(),
        spine: Vec::new(),
        kinds: (0..input.edges.len())
            .map(|e| (input.edges[e].look, main[e], back[e]))
            .collect(),
        titled: vec![false; input.groups.len()],
        broken: Default::default(),
        centred: Default::default(),
    };
    let mut node_item = vec![0; n];
    for (v, node) in input.nodes.iter().enumerate() {
        node_item[v] = lay.items.len();
        lay.items.push(Item {
            kind: Kind::Node(v),
            rank: rank[v],
            lo: node.lo,
            hi: node.hi,
            along: node.along,
            group: node_group[v],
            label: false,
            short: true,
        });
    }
    let depths: Vec<usize> = lay.chains.iter().map(Vec::len).collect();
    // Items of each edge from its upper end to its lower end.
    let mut edge_items: Vec<Vec<usize>> = Vec::new();
    for (e, &(u, v)) in oriented.iter().enumerate() {
        let (ru, rv) = (rank[u], rank[v]);
        let mid = (ru + rv) / 2;
        let label_rank = if mid % 2 == 1 {
            mid
        } else {
            mid.saturating_sub(1)
        };
        let mut list = vec![node_item[u]];
        for r in ru + 1..rv {
            // The deepest group that holds the bend: one of the source above its last rank, or
            // one of the target below its first rank.
            let from = ancestry(&input.groups, node_group[u])
                .into_iter()
                .filter(|&g| lay.spans[g].is_some_and(|s| r <= s.1));
            let to = ancestry(&input.groups, node_group[v])
                .into_iter()
                .filter(|&g| lay.spans[g].is_some_and(|s| r >= s.0));
            let group = from.chain(to).max_by_key(|&g| (depths[g], usize::MAX - g));
            let label = input.edges[e].label.filter(|_| r == label_rank);
            let (across, along) = label.unwrap_or((0.0, 0.0));
            list.push(lay.items.len());
            lay.items.push(Item {
                kind: Kind::Dummy(e),
                rank: r,
                lo: across / 2.0,
                hi: across / 2.0,
                along,
                group,
                label: label.is_some(),
                short: rv - ru == 2,
            });
        }
        list.push(node_item[v]);
        edge_items.push(list);
    }
    for g in 0..input.groups.len() {
        if let Some((lo, hi)) = lay.spans[g] {
            for r in lo..=hi {
                for right in [false, true] {
                    lay.items.push(Item {
                        kind: Kind::Border(g, right),
                        rank: r,
                        lo: 0.0,
                        hi: 0.0,
                        along: 0.0,
                        group: Some(g),
                        label: false,
                        short: true,
                    });
                }
            }
        }
    }
    // An edge crosses the border by the title of a group where it steps from the rank beyond
    // the title to an item of the group in the rank next to the title.
    for g in 0..input.groups.len() {
        let Some((t, beyond)) = lay.title_rank(g) else {
            continue;
        };
        lay.titled[g] = input.groups[g].clear
            && edge_items.iter().any(|list| {
                list.windows(2).any(|w| {
                    let (a, b) = if lay.items[w[0]].rank == t {
                        (w[1], w[0])
                    } else {
                        (w[0], w[1])
                    };
                    lay.items[a].rank == beyond
                        && lay.items[b].rank == t
                        && lay.chain_of(b).contains(&g)
                })
            });
    }
    let count = lay.items.len();
    lay.up = vec![Vec::new(); count];
    lay.down = vec![Vec::new(); count];
    lay.spine = (0..edge_items.len())
        .filter(|&e| main[e])
        .map(|e| edge_items[e].clone())
        .collect();
    lay.spine.sort_by_key(|list| lay.items[list[0]].rank);
    for (e, list) in edge_items.iter().enumerate() {
        if let Some(after) = flat[e] {
            // Each run of a side branch keeps `MIN_RUN` beside its heads, on both sides of its
            // label.
            // A side branch without a label is as long as an edge between 2 ranks.
            let (tail, head) = input.edges[e].heads;
            // The widest label of the edges between the 2 nodes, which run side by side.
            let ends = |f: &EdgeIn| (f.from.min(f.to), f.from.max(f.to));
            let widest = input
                .edges
                .iter()
                .filter(|f| ends(f) == ends(&input.edges[e]))
                .filter_map(|f| f.label)
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let room = match widest {
                Some(l) => (l.0 + 2.0 * input.spacing.edge)
                    .max(l.0 + 2.0 * (LABEL_CUT + MIN_RUN + tail.max(head))),
                None => input.spacing.rank.max(MIN_RUN + tail + head),
            };
            // The borders of the groups that hold one end alone, and their padding, stand
            // around that room.
            let (cu, cv) = (lay.chain_of(list[0]), lay.chain_of(list[1]));
            let apart = cu.iter().filter(|g| !cv.contains(g)).count()
                + cv.iter().filter(|g| !cu.contains(g)).count();
            // A title across the flow and its clear gap stand inside the low border of the
            // groups of the end that stands after the other.
            let inside = |g: &usize, low: bool| {
                input.spacing.pad
                    + if low && input.title_side == TitleSide::AcrossLow {
                        input.groups[*g].title.0 + input.spacing.edge
                    } else {
                        0.0
                    }
            };
            let borders = if apart > 0 {
                cu.iter()
                    .filter(|g| !cv.contains(g))
                    .map(|g| inside(g, !after))
                    .chain(
                        cv.iter()
                            .filter(|g| !cu.contains(g))
                            .map(|g| inside(g, after)),
                    )
                    .sum::<f64>()
            } else {
                0.0
            };
            // Between groups, the label sits in the gap between their borders, off both.
            let room = if apart > 0 {
                let across = input.edges[e].label.map_or(0.0, |l| l.0);
                let gap = (across + 2.0 * LABEL_CUT).max(input.spacing.outside);
                room.max(input.spacing.node).max(gap + borders)
            } else {
                room.max(input.spacing.node)
            };
            // A source beside its node moves next to it, a branch next to its parent.
            if fed(e) {
                lay.flat.push((list[1], list[0], room, !after));
            } else {
                lay.flat.push((list[0], list[1], room, after));
            }
            continue;
        }
        // An edge between 2 items of one rank, the edge back beside a side branch, links no rank
        // to the next.
        for w in list.windows(2) {
            if lay.items[w[0]].rank != lay.items[w[1]].rank {
                lay.link(w[0], w[1]);
            }
        }
    }
    for g in 0..input.groups.len() {
        for right in [false, true] {
            let chain: Vec<usize> = (0..count)
                .filter(|&i| lay.items[i].kind == Kind::Border(g, right))
                .collect();
            for w in chain.windows(2) {
                lay.link(w[0], w[1]);
            }
        }
    }
    // First orders: walks from the sources, depth first both ways and breadth first, and the
    // order of the source. Each is improved from both ends; the fewest crossings win, then the
    // fewest bends, then the narrowest.
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut has_pred = vec![false; n];
    for &(u, v) in &oriented {
        succ[u].push(v);
        has_pred[v] = true;
    }
    let roots: Vec<usize> = (0..n)
        .filter(|&v| !has_pred[v])
        .chain((0..n).filter(|&v| has_pred[v]))
        .collect();
    let walk = |reversed: bool, breadth: bool| -> Vec<usize> {
        let mut visit = vec![usize::MAX; n];
        let mut counter = 0;
        for &root in &roots {
            let mut queue = std::collections::VecDeque::from([root]);
            while let Some(u) = if breadth {
                queue.pop_front()
            } else {
                queue.pop_back()
            } {
                if visit[u] != usize::MAX {
                    continue;
                }
                visit[u] = counter;
                counter += 1;
                let next: Vec<usize> = if reversed == breadth {
                    succ[u].iter().rev().copied().collect()
                } else {
                    succ[u].clone()
                };
                queue.extend(next);
            }
        }
        visit
    };
    // The bends of an edge that closes a cycle start before their upper node in its rank, the
    // others after it: the edges back and the edges forward take opposite sides.
    let side = |e: usize| if back[e] { -0.5 } else { 0.5 };
    let starts: Vec<Vec<usize>> = vec![
        walk(false, false),
        walk(true, false),
        walk(false, true),
        (0..n).collect(),
    ];
    let mut start: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for i in 0..count {
        start[lay.items[i].rank].push(i);
    }
    // The first candidate is the reference: the first walk, sweeps without exchanges, bends
    // lined up as they can.
    let mut candidates: Vec<(usize, Vec<Vec<usize>>, bool)> = Vec::new();
    for (k, visit) in starts.iter().enumerate() {
        let keys: Vec<f64> = lay
            .items
            .iter()
            .map(|item| match item.kind {
                Kind::Node(v) => visit[v] as f64,
                Kind::Dummy(e) => visit[oriented[e].0] as f64 + side(e) + e as f64 * 1e-6,
                Kind::Border(..) => 0.0,
            })
            .collect();
        let gkey = group_keys(&input.groups, visit);
        let runs: &[(bool, bool)] = if k == 0 {
            &[(true, false), (true, true), (false, true)]
        } else {
            &[(true, true), (false, true)]
        };
        for &(first_down, exchange) in runs {
            for (r, items) in start.iter().enumerate() {
                lay.order[r] = lay.arrange(None, items, &|i| Some(keys[i]), &gkey);
            }
            let crossings = lay.improve(first_down, exchange);
            if candidates.is_empty() {
                candidates.push((crossings, lay.order.clone(), false));
            }
            if !candidates.iter().skip(1).any(|c| c.1 == lay.order) {
                candidates.push((crossings, lay.order.clone(), true));
            }
        }
    }
    // The lanes of the long edges, each on the left or on the right of the nodes it runs past:
    // every assignment is a start when there are few of them.
    let long: Vec<usize> = (0..oriented.len())
        .filter(|&e| rank[oriented[e].1] - rank[oriented[e].0] > 2)
        .collect();
    if !long.is_empty() && long.len() <= MAX_LANE_TRIES {
        let visit = &starts[0];
        let gkey = group_keys(&input.groups, visit);
        let far = n as f64 + 1.0;
        for mask in 0..(1usize << long.len()) {
            let keys: Vec<f64> = lay
                .items
                .iter()
                .map(|item| match item.kind {
                    Kind::Node(v) => visit[v] as f64,
                    Kind::Dummy(e) => match long.iter().position(|&l| l == e) {
                        Some(k) if mask >> k & 1 == 1 => far + visit[oriented[e].0] as f64,
                        Some(_) => -far + visit[oriented[e].0] as f64,
                        None => visit[oriented[e].0] as f64 + side(e) + e as f64 * 1e-6,
                    },
                    Kind::Border(..) => 0.0,
                })
                .collect();
            for (r, items) in start.iter().enumerate() {
                lay.order[r] = lay.arrange(None, items, &|i| Some(keys[i]), &gkey);
            }
            let crossings = lay.improve(true, true);
            if !candidates.iter().skip(1).any(|c| c.1 == lay.order) {
                candidates.push((crossings, lay.order.clone(), true));
            }
        }
    }
    // Each order also tries the main path in the middle of its forks.
    for k in 0..candidates.len() {
        lay.order = candidates[k].1.clone();
        lay.balance();
        if !candidates.iter().any(|c| c.1 == lay.order) {
            let crossings = lay.crossings();
            candidates.push((crossings, lay.order.clone(), true));
        }
    }
    Some(Orders {
        lay,
        back,
        oriented,
        rank,
        flat,
        main,
        node_item,
        edge_items,
        candidates,
    })
}

fn full(
    input: &Input,
    draw: bool,
    forced: Option<Forced>,
    push: Option<usize>,
    polish: bool,
    straight: bool,
) -> Option<Full> {
    let n = input.nodes.len();
    let Orders {
        mut lay,
        back,
        oriented,
        rank,
        flat,
        main,
        node_item,
        edge_items,
        candidates,
    } = orders(input, push, true)?;
    let count = lay.items.len();
    let depth = lay.order.len();
    // The size is the area: the width across the ranks times the bands and the gaps along.
    let mut bands = vec![0.0f64; depth];
    for item in &lay.items {
        bands[item.rank] = bands[item.rank].max(item.along);
    }
    let band_sum: f64 = bands.iter().sum();
    let size = |lay: &Layout, x: &[f64]| {
        let hi = (0..count)
            .map(|i| x[i] + lay.items[i].hi)
            .fold(f64::NEG_INFINITY, f64::max);
        let lo = (0..count)
            .map(|i| x[i] - lay.items[i].lo)
            .fold(f64::INFINITY, f64::min);
        (hi - lo) * (band_sum + lay.gap_room())
    };
    // The pairs of targets of one node, and of sources of one node, that stand in a rank in the
    // reverse of their order in the source.
    let item_rank: Vec<usize> = lay.items.iter().map(|i| i.rank).collect();
    let disorder = |order: &[Vec<usize>]| -> usize {
        let mut at = vec![0usize; item_rank.len()];
        for list in order {
            for (p, &i) in list.iter().enumerate() {
                at[i] = p;
            }
        }
        let mut count = 0;
        for (e, a) in input.edges.iter().enumerate() {
            for (f, b) in input.edges.iter().enumerate().skip(e + 1) {
                let pairs = [
                    (a.from == b.from, node_item[a.to], node_item[b.to]),
                    (a.to == b.to, node_item[a.from], node_item[b.from]),
                ];
                for (shared, s, t) in pairs {
                    if shared
                        && !back[e]
                        && !back[f]
                        && s != t
                        && item_rank[s] == item_rank[t]
                        && at[s] > at[t]
                    {
                        count += 1;
                    }
                }
            }
        }
        count
    };
    // The first candidate is the reference. Another wins with fewer crossings, then fewer bends,
    // then the targets of each node in the order of the source, then a smaller area.
    // A larger area is fine.
    let mut best: Option<Chosen> = None;
    // An order that breaks a group box loses to any order that does not.
    let mut best_broken = true;
    // Every order tried, for the drawing to compare those with as many crossings.
    let mut tried: Vec<(usize, Forced)> = Vec::new();
    for (crossings, order, align) in candidates {
        lay.order = order;
        // The vector drawing places nodes under their parents; the grid keeps the mean.
        let modes: &[bool] = if align && input.under_parents {
            &[true]
        } else {
            &[false]
        };
        for &top_down in modes {
            let x = lay.across(align, top_down);
            let broken = lay.broken.get();
            let bends = lay.bends(&x);
            let area = size(&lay, &x);
            if draw && forced.is_none() && !broken {
                tried.push((crossings, (lay.order.clone(), x.clone(), (align, top_down))));
            }
            let better = best.as_ref().is_none_or(|b| {
                let (mixed, best_mixed) = (disorder(&lay.order), disorder(&b.3));
                !broken && best_broken
                    || broken == best_broken
                        && ((crossings, bends, mixed) < (b.0, b.1, best_mixed)
                            || (crossings, bends, mixed) == (b.0, b.1, best_mixed)
                                && area < b.2 * (1.0 - 1e-9))
            });
            if better {
                best_broken = broken;
                best = Some((
                    crossings,
                    bends,
                    area,
                    lay.order.clone(),
                    x,
                    (align, top_down),
                ));
            }
        }
    }
    // The orders with as many crossings where 2 neighbouring nodes of a rank swap, the ranks
    // around reordered from it.
    let mut others: Vec<Forced> = Vec::new();
    if let (Some(chosen), true, None) = (best.clone(), draw, forced.as_ref()) {
        let (crossings, _, _, ref order, _, (align, top_down)) = chosen;
        // The orders that only move the lanes of long edges past the nodes.
        let nodes_of = |order: &[Vec<usize>]| -> Vec<Vec<usize>> {
            order
                .iter()
                .map(|r| {
                    r.iter()
                        .copied()
                        .filter(|&i| matches!(lay.items[i].kind, Kind::Node(_)))
                        .collect()
                })
                .collect()
        };
        let own = nodes_of(order);
        // Also the orders that keep the targets and sources of each node nearer the order of
        // the source.
        let mixed = disorder(order);
        for (c, f) in &tried {
            if *c == crossings
                && f.0 != *order
                && (nodes_of(&f.0) == own || disorder(&f.0) < mixed)
                && others.iter().all(|o| o.0 != f.0)
            {
                others.push(f.clone());
            }
        }
        for r in 0..order.len() {
            for p in 0..order[r].len().saturating_sub(1) {
                let (a, b) = (order[r][p], order[r][p + 1]);
                let node = |i: usize| matches!(lay.items[i].kind, Kind::Node(_));
                if !node(a) || !node(b) || lay.items[a].group != lay.items[b].group {
                    continue;
                }
                lay.order = order.clone();
                lay.order[r].swap(p, p + 1);
                // The side branches of a parent keep to both of its sides, 1 on each.
                let at = |i: usize| lay.order[r].iter().position(|&j| j == i);
                let crowded = lay.flat.iter().any(|f| {
                    lay.flat.iter().any(|g| {
                        f.0 == g.0 && f.1 != g.1 && {
                            let side = |h: usize| at(h).zip(at(f.0)).map(|(x, y)| x > y);
                            side(f.1).is_some() && side(f.1) == side(g.1)
                        }
                    })
                });
                if crowded {
                    continue;
                }
                if lay.crossings() > crossings {
                    lay.sweep_from(r);
                }
                // A swap never puts the targets of a node further from the order of the source.
                if lay.crossings() == crossings && disorder(&lay.order) <= disorder(order) {
                    let x = lay.across(align, top_down);
                    if !lay.broken.get() {
                        others.push((lay.order.clone(), x, (align, top_down)));
                    }
                }
            }
        }
    }
    if let Some((order, x, modes)) = forced {
        best = Some((0, 0, 0.0, order, x, modes));
    }
    let (_, _, _, order, x, (align, top_down)) = best?;
    let chosen: Forced = (order.clone(), x.clone(), (align, top_down));
    lay.order = order;

    let sp = input.spacing;
    // Side exits: an edge whose lane runs beyond a side of its node leaves from that side, or
    // arrives there, when nothing of the rank lies between the node and the lane: 1 turn instead
    // of a step of 2. A side holds the edges that arrive and the edges that leave, in that order.
    let clear =
        |x: &[f64], r: usize, a: f64, lane: f64, skip: usize| lay.clear(x, r, a, lane, skip);
    // Head lengths at the upper and the lower end of each edge, in the order of the layout.
    let heads: Vec<(f64, f64)> = input
        .edges
        .iter()
        .zip(&back)
        .map(|(e, &b)| if b { (e.heads.1, e.heads.0) } else { e.heads })
        .collect();
    // The side exits and arrivals.
    // The boxes whose arrivals are all long forward edges of one kind, at least 2: when
    // polished, they take those edges by diagonals or straight, never by their sides.
    let long_fan: Vec<bool> = (0..n)
        .map(|v| {
            let arrivals: Vec<usize> = (0..edge_items.len())
                .filter(|&f| oriented[f].1 == v && flat[f].is_none())
                .collect();
            polish
                && input.nodes[v].outline != Outline::Diamond
                && arrivals.len() >= 2
                && arrivals.iter().all(|&f| {
                    !back[f]
                        && edge_items[f].len() > 3
                        && same_kind(input, &main, &back, f, arrivals[0])
                })
        })
        .collect();
    let exits = |x: &[f64], sinks: bool| -> Sides {
        let mut side_out: Vec<Option<f64>> = vec![None; input.edges.len()];
        let mut side_in: Vec<Option<f64>> = vec![None; input.edges.len()];
        // The sides that the side branches take, whole.
        let mut branches: Vec<(usize, bool)> = Vec::new();
        for (e, side) in flat.iter().enumerate() {
            if side.is_some() {
                let after = x[node_item[oriented[e].1]] > x[node_item[oriented[e].0]];
                branches.push((oriented[e].0, after));
                branches.push((oriented[e].1, !after));
            }
        }
        let order = (0..edge_items.len()).flat_map(|e| [(e, true), (e, false)]);
        for (e, leaving) in order {
            if flat[e].is_some() {
                continue;
            }
            let list = &edge_items[e];
            let (v, lane, head) = if leaving {
                (oriented[e].0, list[1], heads[e].0)
            } else {
                (oriented[e].1, list[list.len() - 2], heads[e].1)
            };
            let node = &input.nodes[v];
            let dx = x[lane] - x[node_item[v]];
            let sign = dx.signum();
            let right = sign > 0.0;
            // A side across the flow faces the other end of the edge, or that end lies level.
            let w = if leaving {
                oriented[e].1
            } else {
                oriented[e].0
            };
            // A long edge whose lane runs past the side leaves or arrives by it all the same: it
            // saves a turn.
            let long = list.len() > 3 && !back[e];
            if (x[node_item[w]] - x[node_item[v]]) * sign < -0.5 && !long {
                continue;
            }
            // An edge of a fan stays off the sides, at both its ends.
            let far_fan =
                lay.merges(node_item[w], leaving) && !(leaving && lay.shares(node_item[w]));
            if lay.merges(node_item[v], !leaving) || far_fan {
                continue;
            }
            // A side never takes an edge across the title of a group of its node: along the flow
            // from the rank beyond the title inside the box, or across the flow by the side of
            // the title out of the group in its rank by the title.
            let over_title = lay.chain_of(node_item[v]).iter().any(|&g| {
                if !input.groups[g].clear {
                    return false;
                }
                match lay.title_rank(g) {
                    Some((t, beyond)) => {
                        let (Some(l), Some(r)) = (lay.border(g, false), lay.border(g, true)) else {
                            return false;
                        };
                        rank[v] == t
                            && lay.items[lane].rank == beyond
                            && x[lane] >= x[l]
                            && x[lane] <= x[r]
                    }
                    None => {
                        sign < 0.0
                            && lay.spans[g].is_some_and(|s| s.0 == rank[v])
                            && !lay.chain_of(lane).contains(&g)
                    }
                }
            });
            if over_title {
                continue;
            }
            // A sink, a node that no edge leaves, may take a long arrival by a side across the
            // flow in the drawing.
            let sink = input.edges.iter().all(|f| f.from != v);
            if !leaving && long_fan[v] && !(sinks && sink) {
                continue;
            }
            if dx.abs() + 1e-6 < side_room(node, head, back[e])
                || right && node.hi > node.lo + 0.5
                || branches.contains(&(v, right))
                || !clear(
                    x,
                    rank[v],
                    x[node_item[v]] + sign * node.lo,
                    x[lane],
                    node_item[v],
                )
            {
                continue;
            }
            if leaving {
                side_out[e] = Some(sign);
            } else {
                side_in[e] = Some(sign);
            }
        }
        (side_out, side_in)
    };
    // Lanes of one kind that reach one node side by side join: the lane of the edge that runs
    // over fewer ranks moves onto the other one, when nothing lies between them in its ranks nor
    // between its source and the joined lane.
    // An edge that leaves its source by a side across the flow toward the lane at `to` may
    // carry its label on that run, near the side: a run, the label and a run before the corner.
    let label_across = |xv: &[f64], e: usize, to: f64| -> bool {
        let u = oriented[e].0;
        let Some(&item) = edge_items[e].iter().find(|&&i| lay.items[i].label) else {
            return true;
        };
        let node = &input.nodes[u];
        let c = xv[node_item[u]];
        let width = lay.items[item].lo + lay.items[item].hi;
        let room = (to - c).abs() - node.lo - CORNER - heads[e].0;
        room >= width + 2.0 * (LABEL_CUT + MIN_RUN)
            && lay.clear(
                xv,
                rank[u],
                c + (to - c).signum() * node.lo,
                to,
                node_item[u],
            )
    };
    // Lanes of one kind that reach one node side by side join: the lane of the edge that runs
    // over fewer ranks moves onto the other one, when nothing lies between them in its ranks nor
    // between its source and the joined lane.
    // A label stays on the run of its edge alone: on the lane, when the other lane does not share
    // its rank, else on the run that leaves the source across the flow.
    // Returns the edges whose labels go on that run, and the distances that labels on such
    // runs still ask of the layout.
    let join = |xv: &mut Vec<f64>| -> (Vec<bool>, Vec<(usize, usize, f64)>) {
        let mut across = vec![false; edge_items.len()];
        let mut needs = Vec::new();
        let lane_of = |xv: &[f64], e: usize| {
            let list = &edge_items[e];
            let inner = &list[1..list.len() - 1];
            let straight = flat[e].is_none()
                && !back[e]
                && !main[e]
                && !inner.is_empty()
                && inner.iter().all(|&i| (xv[i] - xv[inner[0]]).abs() < 0.05);
            straight.then_some(inner)
        };
        let labelled = |lane: &[usize]| lane.iter().any(|&i| lay.items[i].label);
        let mut lanes: Vec<(usize, &[usize])> = (0..edge_items.len())
            .filter_map(|e| lane_of(xv, e).map(|inner| (e, inner)))
            .collect();
        lanes.sort_by_key(|&(e, inner)| (std::cmp::Reverse(inner.len()), e));
        for k in 0..lanes.len() {
            let (f, short) = lanes[k];
            let (uf, vf) = oriented[f];
            let partner = lanes[..k].iter().find(|&&(e, long)| {
                oriented[e].1 == vf
                    && same_kind(input, &main, &back, e, f)
                    && long.len() > short.len()
                    && (xv[long[0]] - xv[short[0]]).abs() > 0.05
                    && short.iter().all(|&i| {
                        let r = lay.items[i].rank;
                        let Some(&j) = long.iter().find(|&&j| lay.items[j].rank == r) else {
                            return false;
                        };
                        let order = &lay.order[r];
                        let (pi, pj) = (
                            order.iter().position(|&o| o == i),
                            order.iter().position(|&o| o == j),
                        );
                        matches!((pi, pj), (Some(a), Some(b)) if a.abs_diff(b) == 1)
                    })
            });
            let Some(&(e, long)) = partner else { continue };
            let to = xv[long[0]];
            // The label of the other lane in a shared rank moves across too.
            let shared_label = long.iter().any(|&j| {
                lay.items[j].label
                    && !across[e]
                    && short
                        .iter()
                        .any(|&i| lay.items[i].rank == lay.items[j].rank)
            });
            // A lane that leaves its source within its side never joins.
            let (c, node) = (xv[node_item[uf]], &input.nodes[uf]);
            if (xv[short[0]] - c).abs() <= node.lo {
                continue;
            }
            if labelled(short) && !label_across(xv, f, to) {
                // The source asks the layout for the room of its label away from the lane.
                if let Some(&item) = short.iter().find(|&&i| lay.items[i].label) {
                    let width = lay.items[item].lo + lay.items[item].hi;
                    let least = node.lo + CORNER + heads[f].0 + width + 2.0 * (LABEL_CUT + MIN_RUN);
                    let lane = long
                        .iter()
                        .copied()
                        .find(|&j| lay.items[j].rank == rank[uf])
                        .unwrap_or(long[0]);
                    if to < xv[node_item[uf]] {
                        needs.push((lane, node_item[uf], least + 0.01));
                    } else {
                        needs.push((node_item[uf], lane, least + 0.01));
                    }
                }
                continue;
            }
            if shared_label && !label_across(xv, e, to) {
                continue;
            }
            let sign = (to - c).signum();
            if (to - c).abs() > node.lo
                && lay.clear(xv, rank[uf], c + sign * node.lo, to, node_item[uf])
            {
                for &i in short {
                    xv[i] = to;
                }
                across[f] |= labelled(short);
                across[e] |= shared_label;
            }
        }
        (across, needs)
    };
    // More placements, each knowing which links the one before sent by a side across the flow,
    // until those links stay the same.
    let mut x = x;
    let mut pushed;
    let mut round = 0;
    loop {
        for _ in 0..LATERAL_PASSES {
            let first = exits(&x, false);
            let mut links = std::collections::BTreeSet::new();
            let mut sides = BTreeMap::new();
            for (e, list) in edge_items.iter().enumerate() {
                if let Some(sign) = first.0[e] {
                    links.insert((list[0], list[1]));
                    links.insert((list[1], list[0]));
                    sides.insert((list[0], list[1]), sign > 0.0);
                }
                if let Some(sign) = first.1[e] {
                    let (a, b) = (list[list.len() - 1], list[list.len() - 2]);
                    links.insert((a, b));
                    links.insert((b, a));
                    sides.insert((a, b), sign > 0.0);
                }
            }
            if *lay.lateral.borrow() == links {
                break;
            }
            *lay.lateral.borrow_mut() = links;
            *lay.sides.borrow_mut() = sides;
            x = lay.across(align, top_down);
        }
        // The lanes of edges that run inside the reach of a side of a node they end at, moved
        // out past that side where their ranks leave room, so that the edge may turn once into
        // the side instead of stepping: the routes compare both. A lane that its ranks do not
        // let move asks the layout for that distance.
        pushed = x.clone();
        let mut blocked: Vec<(usize, usize, f64)> = Vec::new();
        for (e, list) in edge_items.iter().enumerate() {
            let inner = &list[1..list.len() - 1];
            if flat[e].is_some()
                || inner.is_empty()
                || inner.iter().any(|&i| (x[i] - x[inner[0]]).abs() > 0.05)
            {
                continue;
            }
            let (u, v) = oriented[e];
            for (w, head) in [(v, heads[e].1), (u, heads[e].0)] {
                let node = &input.nodes[w];
                let c = x[node_item[w]];
                let l = pushed[inner[0]];
                let dx = l - c;
                let least = side_room(node, head, back[e]);
                // A lane far enough out whose turn something of the rank blocks moves in too.
                let blocked_turn =
                    || !lay.clear(&pushed, rank[w], c + dx.signum() * node.lo, l, node_item[w]);
                if dx.abs() < 0.05 || dx.abs() >= least && !blocked_turn() {
                    continue;
                }
                // When polished, an edge that closes a cycle leaves its source by a side: its
                // lane asks for the room of the turn even from within the side.
                let leaves = polish && back[e] && w == v;
                // It arrives by a side too when its lane runs beyond the reach of the side of
                // its target along the flow.
                let leaves = leaves || polish && back[e] && w == u && dx.abs() > port_room(node);
                // When polished, what of the rank stands beyond the lane far enough out of a
                // forward edge, or of an edge that closes a cycle at a side it takes, keeps an
                // edge gap from the lane, for the edge to turn into the side.
                // The lane keeps the room of the turn from the node.
                if polish && (!back[e] || leaves) && dx.abs() + 1e-6 >= least {
                    let edge = sp.edge;
                    let mut needs: Vec<(usize, usize, f64)> = Vec::new();
                    for &j in &lay.order[rank[w]] {
                        let item = &lay.items[j];
                        let beyond = (pushed[j] - l) * dx > 0.0;
                        let near = if dx > 0.0 {
                            pushed[j] - item.lo - l < edge - 0.05
                        } else {
                            l - pushed[j] - item.hi < edge - 0.05
                        };
                        if !beyond || !near || matches!(item.kind, Kind::Border(..)) {
                            continue;
                        }
                        needs.push(if dx > 0.0 {
                            (inner[0], j, item.lo + edge + 0.01)
                        } else {
                            (j, inner[0], item.hi + edge + 0.01)
                        });
                    }
                    if !needs.is_empty() {
                        needs.push(if dx > 0.0 {
                            (node_item[w], inner[0], least)
                        } else {
                            (inner[0], node_item[w], least)
                        });
                    }
                    for need in needs {
                        if !lay.reach.borrow().contains(&need) {
                            blocked.push(need);
                        }
                    }
                }
                let out = if head > 0.0 && !back[e] {
                    least
                } else {
                    node.lo + CORNER + head
                };
                let to = c + dx.signum() * out;
                if lay.room(&pushed, inner, to) {
                    for &i in inner {
                        pushed[i] = to;
                    }
                } else if dx.abs() >= least {
                    continue;
                } else if (dx.abs() + 0.05 >= node.lo || leaves) && dx > 0.0 {
                    blocked.extend(inner.iter().map(|&i| (node_item[w], i, least + 0.01)));
                } else if dx.abs() + 0.05 >= node.lo || leaves {
                    blocked.extend(inner.iter().map(|&i| (i, node_item[w], least + 0.01)));
                }
            }
        }
        // When polished, a lane that turns into a side across the flow meets the side or its
        // head at the end of the turn, or leaves a run of `MIN_RUN` before it: a lane between
        // asks the layout for the room of that run.
        if polish {
            let (side_out, side_in) = exits(&x, false);
            for (e, list) in edge_items.iter().enumerate() {
                let ends = [
                    (side_out[e], oriented[e].0, list[1], heads[e].0),
                    (side_in[e], oriented[e].1, list[list.len() - 2], heads[e].1),
                ];
                for (sign, w, lane, head) in ends {
                    let Some(sign) = sign else { continue };
                    let node = &input.nodes[w];
                    let iw = node_item[w];
                    let run = (x[lane] - x[iw]) * sign - node.lo - head - CORNER;
                    if run <= 0.05 || run >= MIN_RUN - 0.05 {
                        continue;
                    }
                    let least = node.lo + head + CORNER + MIN_RUN + 0.01;
                    let need = if sign > 0.0 {
                        (iw, lane, least)
                    } else {
                        (lane, iw, least)
                    };
                    if !lay.reach.borrow().contains(&need) {
                        blocked.push(need);
                    }
                }
            }
        }
        // The source, the bend and the target of each edge made straight that way, and the
        // distances that hold it.
        let mut facing: Vec<[usize; 3]> = Vec::new();
        let mut aligned: Vec<(usize, usize, f64)> = Vec::new();
        // When polished, the arrivals with labels at a node from neighbouring sources of one rank
        // are made straight by the place of a source: of the sources with a single edge, the one
        // whose port stands nearest the middle of the side faces that port, its bend with it.
        // The ports spread evenly on the side, in the order of the sources.
        if polish {
            for v in 0..n {
                let iv = node_item[v];
                let fan: Vec<usize> = (0..edge_items.len())
                    .filter(|&e| oriented[e].1 == v && flat[e].is_none() && !back[e])
                    .collect();
                let r = fan.first().map(|&e| rank[oriented[e].0]);
                if fan.len() < 2
                    || lay.shares(iv)
                    || fan.iter().any(|&e| {
                        edge_items[e].len() != 3
                            || Some(rank[oriented[e].0]) != r
                            || !lay.items[edge_items[e][1]].label
                    })
                {
                    continue;
                }
                let mut sorted = fan.clone();
                sorted.sort_by(|&a, &b| {
                    x[node_item[oriented[a].0]].total_cmp(&x[node_item[oriented[b].0]])
                });
                let lo = input.nodes[v].lo;
                let k = sorted.len();
                let single = |u: usize| {
                    input
                        .edges
                        .iter()
                        .filter(|f| f.from == u || f.to == u)
                        .count()
                        == 1
                };
                let Some((e, off)) = sorted
                    .iter()
                    .enumerate()
                    .map(|(p, &e)| (e, -lo + 2.0 * lo * (p + 1) as f64 / (k + 1) as f64))
                    .filter(|&(e, _)| single(oriented[e].0))
                    .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                else {
                    continue;
                };
                let to = x[iv] + off;
                let (iu, bend) = (node_item[oriented[e].0], edge_items[e][1]);
                facing.push([iu, bend, iv]);
                let mut needs: Vec<(usize, usize, f64)> = Vec::new();
                for i in [iu, bend] {
                    if (x[i] - to).abs() > 0.05 {
                        needs.push(if x[i] > to {
                            (i, iv, -off)
                        } else {
                            (iv, i, off)
                        });
                    }
                }
                for need in needs {
                    if !lay.reach.borrow().contains(&need) {
                        blocked.push(need);
                    }
                    aligned.push(need);
                }
            }
        }
        // When polished, a source with several edges, one longer than the others, faces that
        // edge when its first bend holds its label: the port of the edge faces the label, and
        // the lane runs on at the height of the label.
        if polish {
            for u in (0..n).filter(|&u| input.edges.iter().all(|f| f.to != u)) {
                let iu = node_item[u];
                let out: Vec<usize> = (0..edge_items.len())
                    .filter(|&e| oriented[e].0 == u && flat[e].is_none() && !back[e])
                    .collect();
                let Some(&e) = out
                    .iter()
                    .max_by_key(|&&e| (edge_items[e].len(), usize::MAX - e))
                else {
                    continue;
                };
                let list = &edge_items[e];
                let label = list[1];
                if out.len() < 2
                    || list.len() <= 3
                    || !lay.items[label].label
                    || out
                        .iter()
                        .any(|&f| f != e && edge_items[f].len() == list.len())
                {
                    continue;
                }
                let at = x[iu] + lay.offset(iu, label);
                let mut needs: Vec<(usize, usize, f64)> = Vec::new();
                if (at - x[label]).abs() > 0.05 {
                    let off = lay.offset(iu, label);
                    needs.push(if at < x[label] {
                        (label, iu, -off)
                    } else {
                        (iu, label, off)
                    });
                }
                for &i in &list[2..list.len() - 1] {
                    if (x[i] - x[label]).abs() > 0.05 {
                        needs.push(if x[i] < x[label] {
                            (label, i, 0.0)
                        } else {
                            (i, label, 0.0)
                        });
                    }
                }
                for need in needs {
                    if !lay.reach.borrow().contains(&need) {
                        blocked.push(need);
                    }
                }
            }
        }
        // Labels carried across ask for their room too.
        let (_, needs) = join(&mut x.clone());
        blocked.extend(
            needs
                .into_iter()
                .filter(|n| !lay.reach.borrow().contains(n)),
        );
        // When polished, the sources of a fan of more than 2 into a node, without labels, stand
        // symmetric around the node.
        for v in 0..n {
            let iv = node_item[v];
            if !polish || !lay.merges(iv, true) || lay.shares(iv) {
                continue;
            }
            let fan: Vec<usize> = (0..edge_items.len())
                .filter(|&e| oriented[e].1 == v && flat[e].is_none() && !back[e])
                .collect();
            let mut sources: Vec<usize> = fan.iter().map(|&e| node_item[oriented[e].0]).collect();
            sources.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
            sources.dedup();
            let rank_of = |i: &usize| lay.items[*i].rank;
            if sources.len() < 3
                || sources.len() != fan.len()
                || fan
                    .iter()
                    .any(|&e| edge_items[e].len() != 3 || lay.items[edge_items[e][1]].label)
                || sources
                    .iter()
                    .map(rank_of)
                    .any(|r| Some(r) != sources.first().map(rank_of))
            {
                continue;
            }
            let k = sources.len();
            let mut needs: Vec<(usize, usize, f64)> = Vec::new();
            // Sources at mirrored places stand as far on both sides from the middle source,
            // or from the node when no source stands in the middle.
            let mid = if !k.is_multiple_of(2) {
                sources[k / 2]
            } else {
                iv
            };
            for p in 0..k / 2 {
                let (a, b) = (sources[p], sources[k - 1 - p]);
                let (da, db) = (x[mid] - x[a], x[b] - x[mid]);
                if (da - db).abs() < 0.05 {
                    continue;
                }
                needs.push(if da < db { (a, mid, db) } else { (mid, b, da) });
            }
            for need in needs {
                if !lay.reach.borrow().contains(&need) {
                    blocked.push(need);
                }
            }
        }
        // An edge made straight by the place of its source asks no other distance between its
        // source, its bend and its target.
        blocked.retain(|n| {
            aligned.contains(n) || !facing.iter().any(|f| f.contains(&n.0) && f.contains(&n.1))
        });
        round += 1;
        // When polished, the distances that a placement asks join those of the placements
        // before it, once per rank at most.
        if blocked.is_empty() || round > if polish { depth } else { 1 } {
            break;
        }
        if polish {
            lay.reach.borrow_mut().extend(blocked);
        } else {
            *lay.reach.borrow_mut() = blocked;
        }
        x = lay.across(align, top_down);
    }
    // When polished, a long arrival at a finished node runs straight out of the port of its
    // source.
    // A finished node with 2 lanes stands between them.
    //
    // A node that 2 sources of one rank reach by a fan stands between them, its arrivals at
    // the middle of its side.
    // The sources face the ports of the fan when they can, else stand far enough apart for
    // diagonals no flatter than `FLATTEST`, their ports within the reach of their sides.
    // Everything from the rank before the sources moves out from that middle: the orders and
    // the separations hold.
    // A sink with 2 long arrivals on both sides stands far enough from their lanes for each
    // to turn once into a side across the flow, by the same move.
    // A move that breaks a separation is not made.
    let band = |r: usize| {
        lay.order[r]
            .iter()
            .map(|&i| lay.items[i].along)
            .fold(0.0f64, f64::max)
    };
    let beyond = |w: usize| {
        let along = if input.nodes[w].boxy {
            (0..n)
                .filter(|&o| rank[o] == rank[w] && input.nodes[o].boxy)
                .map(|o| input.nodes[o].along)
                .fold(0.0f64, f64::max)
        } else {
            input.nodes[w].along
        };
        (band(rank[w]) - along) / 2.0
    };
    let fits = |xv: &[f64]| {
        lay.order.iter().all(|r| {
            r.windows(2)
                .all(|w| xv[w[1]] - xv[w[0]] >= lay.separation(w[0], w[1]) - 1e-6)
        })
    };
    let port = |xv: &[f64], e: usize| {
        let iu = node_item[oriented[e].0];
        xv[iu] + lay.offset(iu, edge_items[e][1])
    };
    // The links that leave item `i` toward the next rank, in their order.
    let leaving = |i: usize| -> Vec<usize> {
        let r = lay.items[i].rank + 1;
        let mut list: Vec<usize> = lay.down[i]
            .iter()
            .copied()
            .filter(|&j| !matches!(lay.items[j].kind, Kind::Border(..)))
            .collect();
        list.sort_by_key(|&j| lay.order[r].iter().position(|&o| o == j));
        list
    };
    // The port of edge `e` at the far end of the side of its source, when it is the outermost
    // of at least 2 edges there.
    let outer = |xv: &[f64], e: usize| -> Option<f64> {
        let u = oriented[e].0;
        let list = leaving(node_item[u]);
        let reach = side_reach(&input.nodes[u]);
        let d = edge_items[e][1];
        let at = xv[node_item[u]];
        match list.iter().position(|&j| j == d) {
            _ if list.len() < 2 => None,
            Some(0) => Some(at - reach),
            Some(k) if k + 1 == list.len() => Some(at + reach),
            _ => None,
        }
    };
    // The least offset toward the middle `m` that the port of item `d` at source item `i`
    // may take: 1 gap past the links on the far side, or the reach of the side.
    let inner_least = |xv: &[f64], i: usize, d: usize, m: f64| -> f64 {
        let Kind::Node(u) = lay.items[i].kind else {
            return 0.0;
        };
        let reach = side_reach(&input.nodes[u]);
        let sign = (m - xv[i]).signum();
        let list = leaving(i);
        let k = list.iter().position(|&j| j == d).unwrap_or(0);
        let far: Vec<usize> = if sign > 0.0 {
            list[..k].to_vec()
        } else {
            list[k + 1..].to_vec()
        };
        // A port on the far side stands at least at its place in the even spread of the side.
        let lo = input.nodes[u].lo;
        let even = |f: usize| {
            let j = list.iter().position(|&o| o == f).unwrap_or(0);
            (-lo + 2.0 * lo * (j + 1) as f64 / (list.len() + 1) as f64) * sign
        };
        far.iter()
            .map(|&f| ((xv[f] - xv[i]) * sign).clamp(-reach, reach).max(even(f)) + MIN_GAP)
            .fold(-reach, f64::max)
    };
    // The gaps along the flow that the finishing lengthens, after each rank.
    let longer = std::cell::RefCell::new(vec![0.0f64; depth]);
    let finish = |xv: &mut Vec<f64>| {
        if !polish || !input.groups.is_empty() {
            return;
        }
        for v in (0..n).filter(|&v| long_fan[v]) {
            let lanes: Vec<usize> = (0..edge_items.len())
                .filter(|&e| oriented[e].1 == v && flat[e].is_none())
                .collect();
            for &e in &lanes {
                let list = &edge_items[e];
                let inner = &list[1..list.len() - 1];
                if inner.iter().any(|&i| (xv[i] - xv[inner[0]]).abs() > 0.05) {
                    continue;
                }
                let to = outer(xv, e).unwrap_or_else(|| port(xv, e));
                if lay.room(xv, inner, to) {
                    for &i in inner {
                        xv[i] = to;
                    }
                }
            }
            if let [a, b] = lanes[..] {
                let lane = |e: usize| xv[edge_items[e][edge_items[e].len() - 2]];
                let mid = (lane(a) + lane(b)) / 2.0;
                if lay.room(xv, &[node_item[v]], mid) {
                    xv[node_item[v]] = mid;
                }
            }
        }
        let flattest = FLATTEST.to_radians().tan();
        // The lengthened gaps count.
        let along = |xv: &[f64], u: usize, w: usize| {
            let gap = gaps(&lay, xv);
            let more = longer.borrow();
            let r = rank[u];
            beyond(u) + gap[r] + more[r] + band(r + 1) + gap[r + 1] + more[r + 1] + beyond(w)
        };
        let arrivals = |w: usize| -> Vec<usize> {
            (0..edge_items.len())
                .filter(|&e| oriented[e].1 == w && flat[e].is_none())
                .collect()
        };
        let short = |e: usize| !back[e] && edge_items[e].len() == 3;
        let mut paired: Vec<(usize, usize)> = Vec::new();
        for v in 0..n {
            let iv = node_item[v];
            if !lay.merges(iv, true) || lay.shares(iv) {
                continue;
            }
            let mut fan = arrivals(v);
            if fan.len() != 2 || !fan.iter().all(|&e| short(e)) {
                continue;
            }
            fan.sort_by(|&e, &f| {
                xv[node_item[oriented[e].0]].total_cmp(&xv[node_item[oriented[f].0]])
            });
            let (u0, u1) = (oriented[fan[0]].0, oriented[fan[1]].0);
            let (i0, i1) = (node_item[u0], node_item[u1]);
            let r = rank[u0];
            if u0 == u1 || rank[u1] != r || r == 0 {
                continue;
            }
            paired.push((u0, u1));
            let m = (xv[i0] + xv[i1]) / 2.0;
            let saved = xv.clone();
            // The parent of both sources when each is its only arrival: it stands at the
            // middle, and its 2 diagonals end at the middles of their sides.
            let parent = match (&arrivals(u0)[..], &arrivals(u1)[..]) {
                (&[a], &[b]) if oriented[a].0 == oriented[b].0 && short(a) && short(b) => {
                    Some(oriented[a].0)
                }
                _ => None,
            };
            if let Some(p) = parent {
                let shift = m - xv[node_item[p]];
                for i in (0..xv.len()).filter(|&i| lay.items[i].rank <= rank[p]) {
                    xv[i] += shift;
                }
            }
            // The sink that both sources reach by long lanes keeps the room of a turn into
            // each of its sides across the flow.
            let mut least = 0.0f64;
            let mut sink_lanes: Vec<usize> = Vec::new();
            for w in (0..n).filter(|&w| long_fan[w] && input.edges.iter().all(|f| f.from != w)) {
                let lanes = arrivals(w);
                let [a, b] = lanes[..] else { continue };
                let mut from = [oriented[a].0, oriented[b].0];
                from.sort();
                let mut pair = [u0, u1];
                pair.sort();
                if from != pair {
                    continue;
                }
                sink_lanes.extend([a, b]);
                for e in [a, b] {
                    let off = (xv[edge_items[e][1]] - xv[node_item[oriented[e].0]]).abs();
                    least = least.max(side_room(&input.nodes[w], heads[e].1, back[e]) - off);
                }
            }
            let mut failed = false;
            let mut turns = true;
            for _ in 0..3 {
                let half = (xv[i1] - xv[i0]) / 2.0;
                // Each fan of the pair: its length along, and the least and most offset of
                // the port it may move, toward the middle.
                let mut fans = vec![(
                    along(xv, u0, v),
                    inner_least(xv, i0, edge_items[fan[0]][1], m).max(inner_least(
                        xv,
                        i1,
                        edge_items[fan[1]][1],
                        m,
                    )),
                    side_reach(&input.nodes[u0]).min(side_reach(&input.nodes[u1])),
                )];
                if let Some(p) = parent {
                    fans.push((along(xv, p, u0), 0.0, 0.0));
                }
                // The turns into the sink, then the parent, give way when no position meets
                // them all.
                // The gap after the parent may grow by up to 1 port gap along the flow for its
                // diagonals to reach the middles of their sides no flatter than `FLATTEST`.
                // A fan meets a half distance `c` when a diagonal no flatter than `FLATTEST`
                // joins a port between its least and most offsets to the middle.
                let ok = |c: f64, sink: bool, upper: bool| {
                    (!sink || c >= least - 0.05)
                        && fans.iter().take(if upper { 2 } else { 1 }).enumerate().all(
                            |(k, &(a, q, reach))| {
                                c >= q - 0.05
                                    && q <= reach + 0.05
                                    && c <= a * flattest + reach + 0.05
                                    || k == 1 && c <= (a + MIN_GAP) * flattest + 0.05
                            },
                        )
                };
                let mut candidates: Vec<f64> = fans
                    .iter()
                    .map(|&(_, q, _)| q)
                    .chain([half, least])
                    .filter(|&c| c >= half - 1e-9)
                    .collect();
                candidates.sort_by(f64::total_cmp);
                // The sources face the 2 ports of the fan, at 1 / 3 and 2 / 3 of the side of the
                // node, first.
                let facing = input.nodes[v].lo / 3.0;
                let found = [(true, true), (false, true), (true, false), (false, false)]
                    .iter()
                    .find_map(|&(sink, upper)| {
                        let c = std::iter::once(facing)
                            .filter(|&c| c >= half - 1e-9)
                            .chain(candidates.iter().copied())
                            .find(|&c| ok(c, sink, upper))?;
                        turns = sink;
                        Some(c)
                    });
                let Some(c) = found else {
                    failed = true;
                    break;
                };
                if c - half < 0.05 {
                    break;
                }
                for i in (0..xv.len()).filter(|&i| lay.items[i].rank + 1 >= r) {
                    if xv[i] < m - 0.05 {
                        xv[i] -= c - half;
                    } else if xv[i] > m + 0.05 {
                        xv[i] += c - half;
                    }
                }
            }
            xv[iv] = m;
            if let Some(p) = parent
                && !failed
            {
                let half = (xv[i1] - xv[i0]) / 2.0;
                let more = half / flattest - along(xv, p, u0);
                if more > 0.05 && more <= MIN_GAP + 0.05 {
                    let mut longer = longer.borrow_mut();
                    longer[rank[p]] = longer[rank[p]].max(more);
                }
            }
            // Lanes into a sink that keeps its side along the flow run straight from their
            // ports.
            if !turns {
                for &e in &sink_lanes {
                    let inner = &edge_items[e][1..edge_items[e].len() - 1];
                    let to = port(xv, e);
                    if lay.room(xv, inner, to) {
                        for &i in inner {
                            xv[i] = to;
                        }
                    }
                }
            }
            if failed || !fits(xv) {
                *xv = saved;
            }
        }
        // A node whose 2 departures of a fan reach 2 nodes of one rank, each their only
        // arrival, stands between them: 2 diagonals join the middle of its side to the middles
        // of theirs.
        // An edge of the main path keeps it straight instead.
        for p in 0..n {
            let mut kids: Vec<usize> = (0..edge_items.len())
                .filter(|&e| oriented[e].0 == p && flat[e].is_none())
                .collect();
            if kids.len() != 2 || !kids.iter().all(|&e| short(e) && !main[e]) {
                continue;
            }
            if !lay.merges(node_item[p], false) {
                continue;
            }
            kids.sort_by(|&e, &f| {
                xv[node_item[oriented[e].1]].total_cmp(&xv[node_item[oriented[f].1]])
            });
            let (u0, u1) = (oriented[kids[0]].1, oriented[kids[1]].1);
            let r = rank[u0];
            if u0 == u1
                || rank[u1] != r
                || arrivals(u0) != [kids[0]]
                || arrivals(u1) != [kids[1]]
                || paired.contains(&(u0, u1))
            {
                continue;
            }
            let (i0, i1) = (node_item[u0], node_item[u1]);
            let m = (xv[i0] + xv[i1]) / 2.0;
            let saved = xv.clone();
            let shift = m - xv[node_item[p]];
            for i in (0..xv.len()).filter(|&i| lay.items[i].rank <= rank[p]) {
                xv[i] += shift;
            }
            if !fits(xv) {
                *xv = saved;
            }
        }
        for v in (0..n).filter(|&v| long_fan[v] && input.edges.iter().all(|f| f.from != v)) {
            let lanes: Vec<usize> = (0..edge_items.len())
                .filter(|&e| oriented[e].1 == v && flat[e].is_none())
                .collect();
            let [a, b] = lanes[..] else { continue };
            // A pair of sources already placed keeps its place.
            let (s0, s1) = (oriented[a].0, oriented[b].0);
            if paired.contains(&(s0, s1)) || paired.contains(&(s1, s0)) {
                continue;
            }
            let c = xv[node_item[v]];
            let lane = |xv: &[f64], e: usize| xv[edge_items[e][edge_items[e].len() - 2]];
            let (da, db) = (lane(xv, a) - c, lane(xv, b) - c);
            let least = lanes
                .iter()
                .map(|&e| side_room(&input.nodes[v], heads[e].1, back[e]))
                .fold(0.0f64, f64::max);
            let near = da.abs().min(db.abs());
            if da * db >= 0.0 || near >= least {
                continue;
            }
            let r = rank[oriented[a].0].min(rank[oriented[b].0]);
            let saved = xv.clone();
            for i in (0..xv.len()).filter(|&i| lay.items[i].rank + 1 >= r) {
                if xv[i] < c - 0.05 {
                    xv[i] -= least - near;
                } else if xv[i] > c + 0.05 {
                    xv[i] += least - near;
                }
            }
            if !fits(xv) {
                *xv = saved;
            }
        }
    };
    // Both placements share the lengthened gaps: they are finished again from the start until
    // those gaps hold.
    let (start_x, start_pushed) = (x.clone(), pushed.clone());
    for _ in 0..2 {
        let held = longer.borrow().clone();
        x = start_x.clone();
        pushed = start_pushed.clone();
        finish(&mut x);
        finish(&mut pushed);
        if *longer.borrow() == held {
            break;
        }
    }
    // A node with exactly 2 edges out, into 2 nodes of the next rank of nodes that it alone
    // reaches and that stand next to each other, the one off the main path leading to a branch
    // of its own, stands centred between them, alone of all.
    // A decision keeps its main path straight instead.
    let centre = |xv: &mut Vec<f64>| {
        for u in 0..n {
            let out: Vec<usize> = (0..edge_items.len())
                .filter(|&e| oriented[e].0 == u || oriented[e].1 == u)
                .collect();
            let targets: Vec<usize> = out
                .iter()
                .filter(|&&e| {
                    oriented[e].0 == u
                        && !back[e]
                        && flat[e].is_none()
                        && edge_items[e].len() == 3
                        && input.edges.iter().filter(|f| f.to == oriented[e].1).count() == 1
                })
                .map(|&e| node_item[oriented[e].1])
                .collect();
            if out.len() != 2 || targets.len() != 2 || input.nodes[u].outline == Outline::Diamond {
                continue;
            }
            // The target off the main path leads to a branch of its own, which never joins the
            // rest.
            let own_branch = out.iter().filter(|&&e| !main[e]).all(|&e| {
                let mut stack = vec![oriented[e].1];
                let mut seen = vec![false; n];
                while let Some(w) = stack.pop() {
                    if std::mem::replace(&mut seen[w], true) {
                        continue;
                    }
                    if input.edges.iter().filter(|f| f.to == w).count() != 1 {
                        return false;
                    }
                    stack.extend(input.edges.iter().filter(|f| f.from == w).map(|f| f.to));
                }
                true
            });
            if !own_branch {
                continue;
            }
            let r = lay.items[targets[0]].rank;
            let rank = &lay.order[r];
            let at = |i: usize| rank.iter().position(|&j| j == i);
            let (Some(a), Some(b)) = (at(targets[0]), at(targets[1])) else {
                continue;
            };
            let (a, b) = (a.min(b), a.max(b));
            let between = rank[a + 1..b]
                .iter()
                .any(|&j| matches!(lay.items[j].kind, Kind::Node(_)));
            let to = (xv[targets[0]] + xv[targets[1]]) / 2.0;
            let iu = node_item[u];
            if !between && lay.room(xv, &[iu], to) {
                xv[iu] = to;
                lay.centred.borrow_mut().insert(u);
            }
        }
    };
    centre(&mut x);
    centre(&mut pushed);
    // A label goes on the first run of its edge, near the exit of its source, when that run
    // leaves the source by a side across the flow and holds the label.
    // The source of an edge that closes a cycle is its lower end.
    let first_runs = |xv: &[f64], sides: &Sides, across: &mut [bool]| {
        for (e, list) in edge_items.iter().enumerate() {
            let Some(&item) = list.iter().find(|&&i| lay.items[i].label) else {
                continue;
            };
            let (side, w, lane, head) = if back[e] {
                (sides.1[e], oriented[e].1, list[list.len() - 2], heads[e].1)
            } else {
                (sides.0[e], oriented[e].0, list[1], heads[e].0)
            };
            if side.is_none() || across[e] {
                continue;
            }
            let node = &input.nodes[w];
            let (c, to) = (xv[node_item[w]], xv[lane]);
            let width = lay.items[item].lo + lay.items[item].hi;
            let room = (to - c).abs() - node.lo - CORNER - head;
            across[e] = room >= width + 2.0 * (LABEL_CUT + MIN_RUN)
                && lay.clear(
                    xv,
                    rank[w],
                    c + (to - c).signum() * node.lo,
                    to,
                    node_item[w],
                );
        }
    };
    // With `straight`, each node then moves to where more of its edges run straight between
    // their ports.
    let straight_ends = place::Ends {
        edge_items: &edge_items,
        oriented: &oriented,
        flat: &flat,
        back: &back,
        node_item: &node_item,
    };
    // A node that a fan reaches stands where a middle edge of its fan runs straight.
    if draw {
        lay.balance_fans(&mut x);
        lay.balance_fans(&mut pushed);
    }
    if straight {
        let apart = pushed != x;
        lay.straight_ports(&straight_ends, &|xv| exits(xv, true), &mut x);
        if apart {
            lay.straight_ports(&straight_ends, &|xv| exits(xv, true), &mut pushed);
        }
    }
    // A source with a single edge out, to a target of the next rank of nodes, slides across
    // toward its target with the bend of its edge, as far as their neighbours in their ranks
    // and the distances asked between items allow.
    // It slides only from an end of its rank, toward a neighbour that is a source of the same
    // target.
    let slide = |xv: &mut Vec<f64>| {
        for u in 0..n {
            let outs: Vec<usize> = (0..input.edges.len())
                .filter(|&e| input.edges[e].from == u)
                .collect();
            let [e] = outs[..] else { continue };
            if input.edges.iter().any(|f| f.to == u)
                || back[e]
                || flat[e].is_some()
                || edge_items[e].len() != 3
            {
                continue;
            }
            let v = oriented[e].1;
            let moved = [node_item[u], edge_items[e][1]];
            let want = xv[node_item[v]] - xv[node_item[u]];
            if want.abs() < 0.5 {
                continue;
            }
            let sign = want.signum();
            let order = &lay.order[rank[u]];
            let end = if sign > 0.0 {
                order.first()
            } else {
                order.last()
            };
            if end != Some(&node_item[u]) {
                continue;
            }
            // Its neighbour toward the target is a source of the same target.
            let p = if sign > 0.0 {
                1
            } else {
                order.len().wrapping_sub(2)
            };
            let sibling = order.get(p).is_some_and(|&j| {
                matches!(lay.items[j].kind, Kind::Node(w)
                    if input.edges.iter().any(|f| f.from == w && f.to == input.edges[e].to))
            });
            if !sibling {
                continue;
            }
            let mut step = want.abs();
            for &i in &moved {
                let order = &lay.order[lay.items[i].rank];
                let Some(p) = order.iter().position(|&j| j == i) else {
                    continue;
                };
                let next = if sign > 0.0 {
                    order.get(p + 1)
                } else {
                    p.checked_sub(1).map(|q| &order[q])
                };
                if let Some(&j) = next {
                    let sep = if sign > 0.0 {
                        lay.separation(i, j)
                    } else {
                        lay.separation(j, i)
                    };
                    step = step.min((xv[j] - xv[i]).abs() - sep);
                }
            }
            if step < 0.5 {
                continue;
            }
            let mut tried = xv.clone();
            for &i in &moved {
                tried[i] += sign * step;
            }
            if lay
                .reach
                .borrow()
                .iter()
                .all(|&(a, b, d)| tried[b] - tried[a] >= d - 1e-6)
            {
                *xv = tried;
            }
        }
    };
    // The lanes of edges back that pass on one side of their ends, over ranks apart, stand at
    // one level: the nearer lane moves out to the farther, and the items beyond it make room.
    let level_lanes = |xv: &mut Vec<f64>| {
        let lanes: Vec<(usize, f64, f64, usize, usize)> = (0..edge_items.len())
            .filter(|&e| back[e] && flat[e].is_none() && edge_items[e].len() > 2)
            .filter_map(|e| {
                let list = &edge_items[e];
                let inner = &list[1..list.len() - 1];
                let lane = xv[inner[0]];
                if inner.iter().any(|&i| (xv[i] - lane).abs() > 0.05) {
                    return None;
                }
                let ends = (xv[list[0]] + xv[list[list.len() - 1]]) / 2.0;
                let ranks = inner.iter().map(|&i| lay.items[i].rank);
                let (lo, hi) = (ranks.clone().min()?, ranks.max()?);
                Some((e, lane, (lane - ends).signum(), lo, hi))
            })
            .collect();
        for &(e, lane, side, lo, hi) in &lanes {
            let far = lanes
                .iter()
                .filter(|&&(f, _, s, l, h)| f != e && s == side && (h < lo || l > hi))
                .map(|&(_, l, _, _, _)| l * side)
                .fold(lane * side, f64::max)
                * side;
            if (far - lane).abs() < 0.05 {
                continue;
            }
            let mut tried = xv.clone();
            let inner = &edge_items[e][1..edge_items[e].len() - 1];
            for &i in inner {
                let order = &lay.order[lay.items[i].rank];
                let Some(p) = order.iter().position(|&j| j == i) else {
                    continue;
                };
                tried[i] = far;
                // The items beyond move out of its way.
                let beyond: Vec<usize> = if side > 0.0 {
                    order[p + 1..].to_vec()
                } else {
                    order[..p].iter().rev().copied().collect()
                };
                let mut at = i;
                for j in beyond {
                    let sep = if side > 0.0 {
                        lay.separation(at, j)
                    } else {
                        lay.separation(j, at)
                    };
                    let least = tried[at] + side * sep;
                    if (tried[j] - least) * side >= -1e-9 {
                        break;
                    }
                    tried[j] = least;
                    at = j;
                }
            }
            let fits = lay.order.iter().all(|r| {
                r.windows(2)
                    .all(|w| tried[w[1]] - tried[w[0]] >= lay.separation(w[0], w[1]) - 1e-6)
            });
            if fits {
                *xv = tried;
            }
        }
    };
    if straight {
        slide(&mut x);
        slide(&mut pushed);
    }
    if draw {
        level_lanes(&mut x);
        level_lanes(&mut pushed);
    }
    let (mut across_x, _) = join(&mut x);
    let (mut across_pushed, _) = join(&mut pushed);
    let sides_x = exits(&x, true);
    first_runs(&x, &sides_x, &mut across_x);
    let mut variants: Vec<(Vec<f64>, Sides, Vec<bool>)> = vec![(x.clone(), sides_x, across_x)];
    if pushed != x {
        let sides_pushed = exits(&pushed, true);
        first_runs(&pushed, &sides_pushed, &mut across_pushed);
        variants.push((pushed.clone(), sides_pushed, across_pushed));
    }
    // A side across the flow that holds n edges is at least (n + 1) gaps long: the node grows
    // along the flow when it is shorter.
    let mut along_of: Vec<f64> = input.nodes.iter().map(|v| v.along).collect();
    for (_, (side_out, side_in), _) in &variants {
        let mut count: BTreeMap<(usize, bool), usize> = BTreeMap::new();
        for e in 0..edge_items.len() {
            if let Some(sign) = side_out[e] {
                *count.entry((oriented[e].0, sign > 0.0)).or_default() += 1;
            }
            if let Some(sign) = side_in[e] {
                *count.entry((oriented[e].1, sign > 0.0)).or_default() += 1;
            }
        }
        for (&(v, _), &k) in &count {
            along_of[v] = along_of[v].max((k + 1) as f64 * MIN_GAP);
        }
    }
    // A side branch and an edge back between the same 2 nodes run on either side of the centre:
    // both nodes are long enough along the flow for each edge to stay 1 gap from a corner.
    for e in (0..edge_items.len()).filter(|&e| flat[e].is_some()) {
        let pair = |f: &EdgeIn| (f.from.min(f.to), f.from.max(f.to));
        let twins = input
            .edges
            .iter()
            .filter(|f| pair(f) == pair(&input.edges[e]))
            .count();
        if twins < 2 {
            continue;
        }
        let (a, b) = pair(&input.edges[e]);
        let need = 2.0 * (twin_shift(input, a, b) + MIN_GAP);
        along_of[a] = along_of[a].max(need);
        along_of[b] = along_of[b].max(need);
    }
    // The boxes of text of a rank share the length of the longest along the flow.
    let mut longest = vec![0.0f64; depth];
    for v in (0..n).filter(|&v| input.nodes[v].boxy) {
        longest[rank[v]] = longest[rank[v]].max(along_of[v]);
    }
    for v in (0..n).filter(|&v| input.nodes[v].boxy) {
        along_of[v] = longest[rank[v]];
    }
    for v in 0..n {
        lay.items[node_item[v]].along = along_of[v];
    }

    // Positions along the ranks.
    let mut band = vec![0.0f64; depth];
    for item in &lay.items {
        band[item.rank] = band[item.rank].max(item.along);
    }
    let groups = &input.groups;
    let title_along = |g: usize| match input.title_side {
        TitleSide::AcrossLow => 0.0,
        _ => groups[g].title.1,
    };
    // Room above and below a rank for the group boxes that start or end on it, outer last.
    let mut stack_low = vec![0.0f64; groups.len()];
    let mut stack_high = vec![0.0f64; groups.len()];
    for g in (0..groups.len()).rev() {
        let Some((lo, hi)) = lay.spans[g] else {
            continue;
        };
        let (own_low, own_high) = match input.title_side {
            TitleSide::AlongLow => (sp.pad + title_along(g), sp.pad),
            TitleSide::AlongHigh => (sp.pad, sp.pad + title_along(g)),
            TitleSide::AcrossLow => (sp.pad, sp.pad),
        };
        let children = (0..groups.len()).filter(|&c| groups[c].parent == Some(g));
        let (mut inner_low, mut inner_high) = (0.0f64, 0.0f64);
        for c in children {
            if let Some((clo, chi)) = lay.spans[c] {
                if clo == lo {
                    inner_low = inner_low.max(stack_low[c]);
                }
                if chi == hi {
                    inner_high = inner_high.max(stack_high[c]);
                }
            }
        }
        stack_low[g] = own_low + inner_low;
        stack_high[g] = own_high + inner_high;
    }
    let mut need_low = vec![0.0f64; depth];
    let mut need_high = vec![0.0f64; depth];
    for g in 0..groups.len() {
        if let Some((lo, hi)) = lay.spans[g] {
            need_low[lo] = need_low[lo].max(stack_low[g]);
            need_high[hi] = need_high[hi].max(stack_high[g]);
        }
    }
    // A title across a box that spans one rank widens that rank.
    if input.title_side == TitleSide::AcrossLow {
        for g in (0..groups.len()).rev() {
            if let Some((lo, hi)) = lay.spans[g] {
                let have: f64 = (lo..=hi).map(|r| band[r]).sum::<f64>()
                    + (hi - lo) as f64 * sp.rank / 2.0
                    + stack_low[g]
                    + stack_high[g];
                let want = groups[g].title.1 + 2.0 * sp.pad;
                if have < want {
                    band[lo] += want - have;
                }
            }
        }
        // A title across that an edge would cross in the gap after the first rank of its box
        // stays within that rank: the rank grows along the flow to hold it.
        let left = |g: usize, r: usize, i: usize| {
            let rank = &lay.order[r];
            let at = |k: usize| rank.iter().position(|&j| j == k);
            let border = rank
                .iter()
                .position(|&j| lay.items[j].kind == Kind::Border(g, false));
            matches!((at(i), border), (Some(p), Some(b)) if p < b)
        };
        for (g, group) in groups.iter().enumerate() {
            let Some((lo, hi)) = lay.spans[g] else {
                continue;
            };
            let crossed = group.clear
                && lo < hi
                && edge_items.iter().any(|list| {
                    list.windows(2).any(|w| {
                        let (a, b) = (w[0], w[1]);
                        let (ra, rb) = (lay.items[a].rank, lay.items[b].rank);
                        let inside = |i: usize| lay.chain_of(i).contains(&g);
                        ra.min(rb) == lo
                            && ra.max(rb) == lo + 1
                            && (inside(a) && left(g, rb, b) || inside(b) && left(g, ra, a))
                    })
                });
            if crossed {
                band[lo] = band[lo].max(group.title.1 + sp.pad);
            }
        }
    }
    let mut gap = gaps(&lay, &x);
    let by_side = |e: usize, leaving: bool| {
        variants.iter().all(|(_, (side_out, side_in), _)| {
            if leaving { side_out[e] } else { side_in[e] }.is_some()
        })
    };
    label_gaps(&lay, &x, &edge_items, &by_side, &band, &mut gap);
    // The plan only needs the positions across.
    if !draw {
        let plan = Plan {
            rank: rank.iter().map(|r| r / 2).collect(),
            across: (0..n).map(|v| x[node_item[v]]).collect(),
            back: back.clone(),
            main: main.clone(),
        };
        return Some((plan, None, Vec::new(), Some(chosen)));
    }
    // Ports: where each edge leaves its upper node and reaches its lower node, spread across the
    // side in the order of what they lead to.
    let mut ends: Vec<Vec<(usize, bool)>> = vec![Vec::new(); n];
    for e in (0..edge_items.len()).filter(|&e| flat[e].is_none()) {
        ends[oriented[e].0].push((e, true));
        ends[oriented[e].1].push((e, false));
    }
    // The ports and the routes, with the ports shared evenly by default or placed to keep the
    // edges straight. The routes with fewer crossings, then fewer bends, then shorter win.
    // Where an end of an edge aims across: the first bend the route passes through, or, when
    // it meets the other node first, the middle of what both sides can reach, else that node.
    let aim = |e: usize, leaving: bool| -> f64 {
        let list = &edge_items[e];
        let inner = &list[1..list.len() - 1];
        let hard = |i: &&usize| lay.items[**i].label || band[lay.items[**i].rank] > 0.0;
        let bend = if leaving {
            inner.iter().find(hard)
        } else {
            inner.iter().rev().find(hard)
        };
        if let Some(&i) = bend {
            return x[i];
        }
        let (a, b) = (list[0], list[list.len() - 1]);
        let (a, b) = if leaving { (a, b) } else { (b, a) };
        // An end alone on its side stays at its middle.
        let (ra, rb) = if leaving {
            (lay.end_slack(a, true), lay.end_slack(b, false))
        } else {
            (lay.end_slack(a, false), lay.end_slack(b, true))
        };
        let lo = (x[a] - ra).max(x[b] - rb);
        let hi = (x[a] + ra).min(x[b] + rb);
        if lo <= hi { (lo + hi) / 2.0 } else { x[b] }
    };
    // Where edges may bend between rank `r` and the next, for the ranks at `pos` and the gaps
    // `gap` and `extra` after them.
    let zone_in = |pos: &[f64], gap: &[f64], extra: &[f64], r: usize| -> (f64, f64) {
        let from = pos[r] + band[r] / 2.0 + need_high[r];
        (from, from + gap[r] + extra[r])
    };
    let cramped = std::cell::RefCell::new(Vec::new());
    // The positions along the ranks and the routes drawn in the gaps `gap` and `extra`.
    let draw = |gap: &[f64], extra: &[f64]| -> Option<(Vec<f64>, Vec<P>, Plan, Routes)> {
        let mut pos = vec![0.0f64; depth];
        pos[0] = need_low[0] + band[0] / 2.0;
        for r in 1..depth {
            pos[r] = pos[r - 1]
                + band[r - 1] / 2.0
                + need_high[r - 1]
                + (gap[r - 1] + extra[r - 1])
                + need_low[r]
                + band[r] / 2.0;
        }
        let zone = |r: usize| zone_in(&pos, gap, extra, r);

        let nodes: Vec<P> = (0..n).map(|v| (x[node_item[v]], pos[rank[v]])).collect();
        let plan = Plan {
            rank: rank.iter().map(|r| r / 2).collect(),
            across: nodes.iter().map(|p| p.0).collect(),
            back: back.clone(),
            main: main.clone(),
        };
        let router = route::Router {
            input,
            lay: &lay,
            edge_items: &edge_items,
            oriented: &oriented,
            flat: &flat,
            back: &back,
            main: &main,
            finish: &long_fan,
            node_item: &node_item,
            ends: &ends,
            along_of: &along_of,
            nodes: &nodes,
            pos: &pos,
            band: &band,
            heads: &heads,
            rank: &rank,
            zone: &zone,
            aim: &aim,
            cramped: &cramped,
        };
        let route_with = |x: &[f64],
                          side_out: &[Option<f64>],
                          side_in: &[Option<f64>],
                          across: &[bool]|
         -> Routes { router.routes(x, side_out, side_in, across) };
        let (edges, labels) = {
            let mut best: Option<((usize, usize, u64), Routes)> = None;
            for (xv, (side_out, side_in), across) in &variants {
                let kept = cramped.borrow().clone();
                cramped.borrow_mut().clear();
                let routes = route_with(xv, side_out, side_in, across);
                let cost = route_cost(&routes.0);
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    best = Some((cost, routes));
                } else {
                    *cramped.borrow_mut() = kept;
                }
            }
            best?.1
        };
        Some((pos, nodes, plan, (edges, labels)))
    };
    // A straight run along the flow shorter than `MIN_RUN` widens its gap, and the routes are
    // drawn again, as many times as there are gaps at most.
    let mut extra = longer.into_inner();
    let mut widened = 0;
    let mut measured = false;
    // The gaps as guessed and the cost of the routes drawn in them, while the measured gaps
    // are tried.
    let mut guessed: Option<(Vec<f64>, (usize, usize, u64))> = None;
    let (mut pos, mut nodes, mut plan, (mut edges, mut labels)) = loop {
        let (pos, nodes, plan, (edges, labels)) = draw(&gap, &extra)?;
        let zone = |r: usize| zone_in(&pos, &gap, &extra, r);
        // A gap holds the runs across that the routes draw in it, not those guessed before:
        // once, the gaps that guessed more shrink to what the routes draw, and the routes are
        // drawn again.
        // The measured gaps stay only when their routes cross and turn no more.
        if !measured {
            measured = true;
            let drawn = drawn_gaps(&edges, &zone, depth, sp.rank / 2.0);
            if (0..depth).any(|r| drawn[r] < gap[r] - 0.5) {
                guessed = Some((gap.clone(), route_cost(&edges)));
                for r in 0..depth {
                    gap[r] = gap[r].min(drawn[r]);
                }
                continue;
            }
        } else if let Some((before, cost)) = guessed.take() {
            let now = route_cost(&edges);
            if (now.0, now.1) > (cost.0, cost.1) {
                gap = before;
                continue;
            }
        }
        let short = short_runs(input, &edges, &zone, depth);
        if widened == depth || short.is_empty() {
            break (pos, nodes, plan, (edges, labels));
        }
        for (r, more) in short {
            extra[r] += more;
        }
        widened += 1;
    };
    // A gap widened for a short run gives back the room its routes no longer use: it shrinks
    // to the least length, to half a pixel, at which the routes cross and turn no more, draw
    // no run shorter in it and end no head flatter than the flattest one before.
    // A gap that gives back less than half a pixel keeps its routes.
    for r in 0..depth {
        if extra[r] < 0.5 {
            continue;
        }
        let cost = route_cost(&edges);
        let flattest = flattest_head(input, &edges);
        let before = cramped.borrow().clone();
        let mut best = None;
        // No extra length first, then halves.
        let (mut lo, mut hi) = (0.0, extra[r]);
        let mut first = true;
        while hi - lo >= 0.5 {
            let mid = if first { 0.0 } else { (lo + hi) / 2.0 };
            first = false;
            let mut tried = extra.clone();
            tried[r] = mid;
            cramped.borrow_mut().clone_from(&before);
            let fit = draw(&gap, &tried).filter(|(p, _, _, (ed, _))| {
                let zone = |q: usize| zone_in(p, &gap, &tried, q);
                let now = route_cost(ed);
                (now.0, now.1) <= (cost.0, cost.1)
                    && short_runs(input, ed, &zone, depth)
                        .iter()
                        .all(|&(q, _)| q != r)
                    && flattest_head(input, ed) <= flattest + 0.01
            });
            if let Some(drawn) = fit {
                hi = mid;
                best = Some((tried, drawn, cramped.borrow().clone()));
            } else {
                lo = mid;
            }
        }
        match best {
            Some((tried, (p, nd, pl, (ed, lb)), kept)) if extra[r] - tried[r] >= 0.5 => {
                extra = tried;
                (pos, nodes, plan, edges, labels) = (p, nd, pl, ed, lb);
                *cramped.borrow_mut() = kept;
            }
            _ => *cramped.borrow_mut() = before,
        }
    }
    let boxes = (0..groups.len())
        .map(|g| {
            let (lo, hi) = lay.spans[g]?;
            let l = lay.border(g, false)?;
            let r = lay.border(g, true)?;
            Some([
                x[l],
                pos[lo] - band[lo] / 2.0 - stack_low[g],
                x[r],
                pos[hi] + band[hi] / 2.0 + stack_high[g],
            ])
        })
        .collect();
    let out = Output {
        nodes,
        edges,
        labels,
        groups: boxes,
        along: along_of,
        lo: input.nodes.iter().map(|v| v.lo).collect(),
        main,
        cramped: cramped.into_inner(),
        titles: vec![None; groups.len()],
    };
    Some((plan, Some(out), others, Some(chosen)))
}

/// Height of the gap after each rank of `lay` placed at `x`: half the rank spacing, more where
/// square steps need separate runs across, 1 port gap apart.
/// The edges of a fan into a node take no separate runs.
pub(super) fn gaps(lay: &Layout, x: &[f64]) -> Vec<f64> {
    let mut gap = vec![lay.input.spacing.rank / 2.0; lay.order.len()];
    // The bend of an edge of a fan between 2 neighbouring ranks of nodes, into a node whose
    // arrivals do not share a lane, or out of a node: the edge is a diagonal, or it joins 1
    // shared run.
    let fan = |d: usize| {
        let item = &lay.items[d];
        matches!(item.kind, Kind::Dummy(_))
            && item.short
            && !item.label
            && (lay.down[d]
                .first()
                .is_some_and(|&t| lay.merges(t, true) && !lay.shares(t))
                || lay.up[d].first().is_some_and(|&s| lay.merges(s, false)))
    };
    let mut guess = Vec::new();
    for (a, links) in lay.down.iter().enumerate() {
        if matches!(lay.items[a].kind, Kind::Border(..)) {
            continue;
        }
        let r = lay.items[a].rank as f64;
        for &b in links {
            if (x[b] - x[a]).abs() >= 0.5 && !fan(a) && !fan(b) {
                guess.push(Step {
                    edge: a,
                    step: b,
                    from: x[a],
                    to: x[b],
                    z0: r,
                    z1: r + 1.0,
                });
            }
        }
    }
    for (t, (_, count)) in guess.iter().zip(square_levels(&guess)) {
        let r = lay.items[t.edge].rank;
        gap[r] = gap[r].max((count as f64 + 1.0) * MIN_GAP);
    }
    gap
}

/// Shortens the gaps around the ranks of labels, `gap[r - 1]` before rank `r` and `gap[r]`
/// after it.
///
/// A label keeps a gap toward a node that its lane ends at, and toward a bend.
/// Where its lane runs on straight past a gap, the label fills that gap.
/// A lane runs on past the gap into a node that the edge leaves or reaches by a side across
/// the flow, `by_side(e, leaving)`.
/// The 2 gaps and the label together stay at least as long as the 2 gaps were.
fn label_gaps(
    lay: &Layout,
    x: &[f64],
    edge_items: &[Vec<usize>],
    by_side: &dyn Fn(usize, bool) -> bool,
    band: &[f64],
    gap: &mut [f64],
) {
    let depth = gap.len();
    // Per rank: whether a label lies there, and whether the gaps before and after it are free.
    let mut labelled = vec![false; depth];
    let mut free = vec![(true, true); depth];
    // The links between a node and the lane of an edge that leaves or reaches it by a side: the
    // lane turns into the side within the rank of the node, not in the gap.
    let mut turns = Vec::new();
    for (e, list) in edge_items.iter().enumerate() {
        let k = list.len();
        if k > 2 && by_side(e, true) {
            turns.push((list[0], list[1]));
        }
        if k > 2 && by_side(e, false) {
            turns.push((list[k - 2], list[k - 1]));
        }
    }
    for (e, list) in edge_items.iter().enumerate() {
        for k in 1..list.len().saturating_sub(1) {
            let i = list[k];
            if !lay.items[i].label {
                continue;
            }
            let r = lay.items[i].rank;
            labelled[r] = true;
            for (j, end) in [(k - 1, k == 1), (k + 1, k + 2 == list.len())] {
                let leaving = j < k;
                let j = list[j];
                let straight = if end {
                    by_side(e, leaving)
                } else {
                    matches!(lay.items[j].kind, Kind::Dummy(_)) && (x[j] - x[i]).abs() < 0.05
                };
                // No node of the rank beyond the gap stands within a gap of the label across.
                let (lo, hi) = (x[i] - lay.items[i].lo, x[i] + lay.items[i].hi);
                let clear = lay.order[lay.items[j].rank].iter().all(|&w| {
                    let item = &lay.items[w];
                    !matches!(item.kind, Kind::Node(_))
                        || x[w] + item.hi + MIN_GAP <= lo
                        || x[w] - item.lo - MIN_GAP >= hi
                });
                let on = straight && clear;
                if !on {
                    if lay.items[j].rank < r {
                        free[r].0 = false;
                    } else {
                        free[r].1 = false;
                    }
                }
            }
        }
    }
    // Whether an edge bends in the gap after rank `r`.
    let bends = |r: usize| {
        (0..lay.items.len())
            .filter(|&a| lay.items[a].rank == r && !matches!(lay.items[a].kind, Kind::Border(..)))
            .any(|a| {
                lay.down[a].iter().any(|&b| {
                    (x[b] - x[a]).abs() >= 0.5
                        && !turns.contains(&(a, b))
                        && !turns.contains(&(b, a))
                })
            })
    };
    let half = lay.input.spacing.rank / 2.0;
    for r in (1..depth.saturating_sub(1)).filter(|&r| labelled[r]) {
        let before = if free[r].0 && !bends(r - 1) {
            0.0
        } else {
            gap[r - 1]
        };
        let after = if free[r].1 && !bends(r) { 0.0 } else { gap[r] };
        let lack = (2.0 * half - (before + band[r] + after)).max(0.0);
        gap[r - 1] = gap[r - 1].min(before + lack / 2.0);
        gap[r] = gap[r].min(after + lack / 2.0);
    }
}

/// The flattest end of `paths` that carries a head and reaches its node at a slant: the
/// distance across per unit along the flow of its last line, 0 when none slants.
fn flattest_head(input: &Input, paths: &[Vec<Seg>]) -> f64 {
    let slope = |a: P, b: P| {
        let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
        if dx < 0.05 || dy < 0.05 { 0.0 } else { dx / dy }
    };
    let mut most: f64 = 0.0;
    for (e, segs) in paths.iter().enumerate() {
        let (tail, head) = input.edges[e].heads;
        if let (true, Some(Seg::Move(a)), Some(Seg::Line(b))) =
            (tail > 0.0, segs.first(), segs.get(1))
        {
            most = most.max(slope(*a, *b));
        }
        let n = segs.len();
        if n >= 2
            && head > 0.0
            && let Seg::Line(b) = segs[n - 1]
            && let Seg::Move(a) | Seg::Line(a) | Seg::Curve(_, _, a) = segs[n - 2]
        {
            most = most.max(slope(a, b));
        }
    }
    most
}

/// A side arrival that turns twice becomes an arrival by the upper side of its node, with 1
/// turn: the edge leaves its source by the same side, runs across to the middle of its target,
/// then along the flow into it.
/// It applies to a forward edge that is the only edge of its target, when the new route meets
/// no other node nor label and adds no crossing.
/// The label goes on the run across when it fits there, else on the run along the flow, and
/// never on the border of a group box.
fn top_arrivals(
    input: &Input,
    nodes: &[P],
    along_of: &[f64],
    back: &[bool],
    groups: &[Option<[f64; 4]>],
    paths: &mut [Vec<Seg>],
    labels: &mut [Option<P>],
) {
    type Rect = (f64, f64, f64, f64);
    let rect = |v: usize| -> Rect {
        let (x, y) = nodes[v];
        let n = &input.nodes[v];
        (
            x - n.lo,
            y - along_of[v] / 2.0,
            x + n.hi,
            y + along_of[v] / 2.0,
        )
    };
    let label_rect = |f: usize, at: P| -> Rect {
        let (w, h) = input.edges[f].label.unwrap_or((0.0, 0.0));
        (
            at.0 - w / 2.0,
            at.1 - h / 2.0,
            at.0 + w / 2.0,
            at.1 + h / 2.0,
        )
    };
    // Whether the segment from `a` to `b`, across or along, meets the inside of box `r`.
    let meets = |a: P, b: P, r: Rect| {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        x1 > r.0 + 0.05 && x0 < r.2 - 0.05 && y1 > r.1 + 0.05 && y0 < r.3 - 0.05
    };
    let boxes_meet = |a: Rect, b: Rect| {
        a.2 > b.0 + 0.05 && a.0 < b.2 - 0.05 && a.3 > b.1 + 0.05 && a.1 < b.3 - 0.05
    };
    // Whether box `a` lies across a border of a group box.
    let on_border = |a: Rect| {
        groups.iter().flatten().any(|g| {
            let inside = a.0 >= g[0] && a.2 <= g[2] && a.1 >= g[1] && a.3 <= g[3];
            boxes_meet(a, (g[0], g[1], g[2], g[3])) && !inside
        })
    };
    let ends = |p: &[Seg]| -> Option<(P, P)> {
        let Some(Seg::Move(a)) = p.first() else {
            return None;
        };
        let b = match p.last()? {
            Seg::Line(b) | Seg::Move(b) | Seg::Curve(_, _, b) => *b,
        };
        Some((*a, b))
    };
    for e in 0..input.edges.len() {
        let (u, v) = (input.edges[e].from, input.edges[e].to);
        let only = input
            .edges
            .iter()
            .filter(|f| f.from == v || f.to == v)
            .count()
            == 1;
        if back[e] || u == v || !only {
            continue;
        }
        let Some((start, end)) = ends(&paths[e]) else {
            continue;
        };
        let (xu, xv) = (nodes[u].0, nodes[v].0);
        let (ru, rv) = (rect(u), rect(v));
        let head = input.edges[e].heads.1;
        let sign = (start.0 - xu).signum();
        // A side exit toward the target, a side arrival, the target lower and aside.
        let side_out = start.1 > ru.1
            && start.1 < ru.3
            && ((start.0 - ru.0).abs() < 0.5 || (start.0 - ru.2).abs() < 0.5);
        let side_in = end.1 > rv.1
            && end.1 < rv.3
            && ((end.0 - rv.0).abs() < 0.5 || (end.0 - rv.2).abs() < 0.5);
        if !side_out
            || !side_in
            || rv.1 <= start.1 + CORNER
            || (xv - start.0).signum() != sign
            || (xv - start.0).abs() < CORNER + head
            || route_cost(std::slice::from_ref(&paths[e])).1 < 2
        {
            continue;
        }
        let corner = (xv, start.1);
        let stop = (xv, rv.1);
        let runs = [(start, corner), (corner, stop)];
        // The route meets no other node and no other label.
        let clear_nodes = (0..nodes.len())
            .filter(|&w| w != u && w != v)
            .all(|w| runs.iter().all(|&(a, b)| !meets(a, b, rect(w))));
        let clear_labels = (0..paths.len()).filter(|&f| f != e).all(|f| {
            labels[f].is_none_or(|c| runs.iter().all(|&(a, b)| !meets(a, b, label_rect(f, c))))
        });
        if !clear_nodes || !clear_labels {
            continue;
        }
        // A place for the label: clear of the nodes, the other labels, the other edges and the
        // borders of the group boxes.
        let free = |c: P| {
            let o = label_rect(e, c);
            !on_border(o)
                && (0..nodes.len()).all(|w| !boxes_meet(o, rect(w)))
                && (0..paths.len())
                    .filter(|&f| f != e)
                    .all(|f| labels[f].is_none_or(|l| !boxes_meet(o, label_rect(f, l))))
                && paths
                    .iter()
                    .enumerate()
                    .filter(|&(f, _)| f != e)
                    .all(|(_, p)| {
                        polylines(p)
                            .iter()
                            .all(|line| line.windows(2).all(|w| !meets(w[0], w[1], o)))
                    })
        };
        let label = input.edges[e].label;
        let mut at = None;
        if let Some((w, h)) = label {
            let across = (corner.0 - start.0).abs() - CORNER;
            let along = stop.1 - start.1 - CORNER;
            let first = (start.0 + sign * (across / 2.0), start.1);
            let second = (xv, start.1 + CORNER + along / 2.0);
            at = [
                (across >= w + 2.0 * (LABEL_CUT + MIN_RUN), first),
                (along >= h + 2.0 * (LABEL_CUT + MIN_RUN), second),
            ]
            .into_iter()
            .find(|&(fits, c)| fits && free(c))
            .map(|(_, c)| c);
            if at.is_none() {
                continue;
            }
        }
        let k = 4.0 / 3.0 * (std::f64::consts::PI / 8.0).tan() * CORNER;
        let turn_in = (xv - sign * CORNER, start.1);
        let turn_out = (xv, start.1 + CORNER);
        let turn = Seg::Curve(
            (turn_in.0 + sign * k, turn_in.1),
            (xv, turn_out.1 - k),
            turn_out,
        );
        let mut segs = vec![Seg::Move(start)];
        match (label, at) {
            (Some((w, _)), Some(c)) if (c.1 - start.1).abs() < 0.05 => {
                segs.push(Seg::Line((c.0 - sign * (w / 2.0 + LABEL_CUT), start.1)));
                segs.push(Seg::Move((c.0 + sign * (w / 2.0 + LABEL_CUT), start.1)));
                segs.extend([Seg::Line(turn_in), turn, Seg::Line(stop)]);
            }
            (Some((_, h)), Some(c)) => {
                segs.extend([Seg::Line(turn_in), turn]);
                segs.push(Seg::Line((xv, c.1 - h / 2.0 - LABEL_CUT)));
                segs.push(Seg::Move((xv, c.1 + h / 2.0 + LABEL_CUT)));
                segs.push(Seg::Line(stop));
            }
            _ => segs.extend([Seg::Line(turn_in), turn, Seg::Line(stop)]),
        }
        let before = route_cost(paths);
        let old = std::mem::replace(&mut paths[e], segs);
        let now = route_cost(paths);
        if now.0 > before.0 || now.1 >= before.1 {
            paths[e] = old;
            continue;
        }
        labels[e] = at.or(labels[e]);
    }
}

/// The length of each gap after a rank that the runs across of `paths` need: `least`, or 1
/// edge gap more than the levels of the runs across drawn in it, `MIN_GAP` apart.
fn drawn_gaps(
    paths: &[Vec<Seg>],
    zone: &dyn Fn(usize) -> (f64, f64),
    depth: usize,
    least: f64,
) -> Vec<f64> {
    let mut levels: Vec<Vec<f64>> = vec![Vec::new(); depth];
    for segs in paths {
        let mut at: Option<P> = None;
        for s in segs {
            let p = match *s {
                Seg::Move(p) => {
                    at = Some(p);
                    continue;
                }
                Seg::Line(p) => p,
                Seg::Curve(_, _, p) => {
                    at = Some(p);
                    continue;
                }
            };
            if let Some(q) = at
                && (p.1 - q.1).abs() < 0.05
                && (p.0 - q.0).abs() > 0.5
            {
                for (r, level) in levels.iter_mut().enumerate() {
                    let (a, b) = zone(r);
                    if p.1 > a - 0.5
                        && p.1 < b + 0.5
                        && level.iter().all(|&l| (l - p.1).abs() > 0.5)
                    {
                        level.push(p.1);
                    }
                }
            }
            at = Some(p);
        }
    }
    levels
        .iter()
        .map(|l| {
            if l.is_empty() {
                least
            } else {
                least.max((l.len() as f64 + 1.0) * MIN_GAP)
            }
        })
        .collect()
}

/// Whether edges `e` and `f` are of one kind and may share a run, an end and a head: the same
/// line, heads and label, the same role on the main path or off it, and the same direction.
pub(super) fn same_kind(input: &Input, main: &[bool], back: &[bool], e: usize, f: usize) -> bool {
    let (a, b) = (&input.edges[e], &input.edges[f]);
    a.look == b.look && a.said == b.said && main[e] == main[f] && back[e] == back[f]
}

/// The gaps that straight runs along the flow shorter than `MIN_RUN` need widened: each gap
/// after a rank, with the length to add.
///
/// A run ends at a curve, a move or an end of its edge, a head taken off.
/// A run of no length is no run.
/// A run next to a curve shares its gap with the run on the other side of the step, so the gap
/// grows by twice what the run lacks.
fn short_runs(
    input: &Input,
    paths: &[Vec<Seg>],
    zone: &dyn Fn(usize) -> (f64, f64),
    depth: usize,
) -> Vec<(usize, f64)> {
    let mut more: BTreeMap<usize, f64> = BTreeMap::new();
    for (e, segs) in paths.iter().enumerate() {
        let (tail, head) = input.edges[e].heads;
        // The runs along the flow: start, end, and whether a curve touches them.
        let mut runs: Vec<(P, P, bool)> = Vec::new();
        let mut at = (0.0, 0.0);
        let mut curved = false;
        for (k, s) in segs.iter().enumerate() {
            match *s {
                Seg::Line(q) if (q.0 - at.0).abs() < 0.5 && (q.1 - at.1).abs() >= 0.5 => {
                    let joined = matches!(runs.last(), Some(r) if r.1 == at && k > 0
                        && matches!(segs[k - 1], Seg::Line(_)));
                    if joined {
                        if let Some(r) = runs.last_mut() {
                            r.1 = q;
                        }
                    } else {
                        runs.push((at, q, curved));
                    }
                    curved = false;
                }
                Seg::Curve(..) => {
                    if let Some(r) = runs.last_mut().filter(|r| r.1 == at) {
                        r.2 = true;
                    }
                    curved = true;
                }
                _ => curved = false,
            }
            at = match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
            };
        }
        let first = match (segs.first(), segs.get(1)) {
            (Some(Seg::Move(p)), Some(Seg::Line(_))) => Some(*p),
            _ => None,
        };
        let last = match segs.last() {
            Some(Seg::Line(p)) => Some(*p),
            _ => None,
        };
        for (a, b, curve) in runs {
            let mut len = (b.1 - a.1).abs();
            if first == Some(a) {
                len -= tail;
            }
            if last == Some(b) {
                len -= head;
            }
            if len <= 0.05 || len >= MIN_RUN - 0.05 {
                continue;
            }
            let middle = (a.1 + b.1) / 2.0;
            let Some(r) = (0..depth).find(|&r| {
                let (lo, hi) = zone(r);
                middle >= lo - 0.05 && middle <= hi + 0.05
            }) else {
                continue;
            };
            let lack = (MIN_RUN - len) * if curve { 2.0 } else { 1.0 };
            let entry = more.entry(r).or_default();
            *entry = entry.max(lack);
        }
    }
    more.into_iter().collect()
}

/// Crossings, turns and length of a set of edge paths, to compare 2 routings: a step across makes
/// 2 turns, a quarter turn 1.
pub(super) fn route_cost(paths: &[Vec<Seg>]) -> (usize, usize, u64) {
    let runs: Vec<Vec<Vec<P>>> = paths.iter().map(|p| polylines(p)).collect();
    let mut crossings = 0;
    for (i, a) in runs.iter().enumerate() {
        for b in &runs[i + 1..] {
            for sa in a.iter().flat_map(|r| r.windows(2)) {
                for sb in b.iter().flat_map(|r| r.windows(2)) {
                    if crosses(sa[0], sa[1], sb[0], sb[1]) {
                        crossings += 1;
                    }
                }
            }
        }
    }
    let mut turns = 0;
    for p in paths {
        let mut at = (0.0, 0.0);
        for s in p {
            if let Seg::Curve(c1, c2, q) = *s
                && (q.0 - at.0).abs() > 0.5
                && (q.1 - at.1).abs() > 0.5
            {
                let (a, b) = ((c1.0 - at.0, c1.1 - at.1), (q.0 - c2.0, q.1 - c2.1));
                turns += if (a.0 * b.1 - a.1 * b.0).abs() < 1e-6 {
                    2
                } else {
                    1
                };
            }
            at = match *s {
                Seg::Move(q) | Seg::Line(q) | Seg::Curve(_, _, q) => q,
            };
        }
    }
    let length: f64 = runs
        .iter()
        .flatten()
        .flat_map(|r| r.windows(2))
        .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
        .sum();
    (crossings, turns, length.round() as u64)
}

/// The pieces of line that 2 edges share, for each pair of edges that `apart` keeps apart.
/// 2 such edges on 1 line read as 1 edge, and they leave it on swapped sides as at a crossing.
pub(super) fn shared_runs(paths: &[Vec<Seg>], apart: &dyn Fn(usize, usize) -> bool) -> usize {
    let runs: Vec<Vec<Vec<P>>> = paths.iter().map(|p| polylines(p)).collect();
    let mut shared = 0;
    for (e, a) in runs.iter().enumerate() {
        for (f, b) in runs.iter().enumerate().skip(e + 1) {
            if !apart(e, f) {
                continue;
            }
            for sa in a.iter().flat_map(|r| r.windows(2)) {
                for sb in b.iter().flat_map(|r| r.windows(2)) {
                    if overlap(sa[0], sa[1], sb[0], sb[1]) > MIN_SHARED {
                        shared += 1;
                    }
                }
            }
        }
    }
    shared
}

/// Longest piece of 2 lines that touch each other end to end, shorter than this, is no shared run.
const MIN_SHARED: f64 = 1.0;

/// The length that lines `a` to `b` and `c` to `d` have in common, 0 unless they lie on 1 line.
fn overlap(a: P, b: P, c: P, d: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 {
        return 0.0;
    }
    // Distance of `c` and `d` from the line of `a` to `b`.
    let off = |q: P| ((q.0 - a.0) * dy - (q.1 - a.1) * dx).abs() / len;
    if off(c) > 0.5 || off(d) > 0.5 {
        return 0.0;
    }
    let at = |q: P| ((q.0 - a.0) * dx + (q.1 - a.1) * dy) / len;
    let (c, d) = (at(c).min(at(d)), at(c).max(at(d)));
    (d.min(len) - c.max(0.0)).max(0.0)
}

/// The points along `segs`, each curve cut into short lines.
fn polylines(segs: &[Seg]) -> Vec<Vec<P>> {
    let mut runs: Vec<Vec<P>> = Vec::new();
    let mut at = (0.0, 0.0);
    for s in segs {
        match *s {
            Seg::Move(p) => {
                runs.push(vec![p]);
                at = p;
            }
            Seg::Line(p) => {
                if let Some(r) = runs.last_mut() {
                    r.push(p);
                }
                at = p;
            }
            Seg::Curve(a, b, p) => {
                if let Some(r) = runs.last_mut() {
                    for k in 1..=8 {
                        let t = f64::from(k) / 8.0;
                        let u = 1.0 - t;
                        let point = |s: f64, c: f64, d: f64, e: f64| {
                            u * u * u * s
                                + 3.0 * u * u * t * c
                                + 3.0 * u * t * t * d
                                + t * t * t * e
                        };
                        r.push((point(at.0, a.0, b.0, p.0), point(at.1, a.1, b.1, p.1)));
                    }
                }
                at = p;
            }
        }
    }
    runs
}

/// Whether the segments `a`-`b` and `c`-`d` cross, each taken without its end.
fn crosses(a: P, b: P, c: P, d: P) -> bool {
    let den = (b.0 - a.0) * (d.1 - c.1) - (b.1 - a.1) * (d.0 - c.0);
    if den.abs() < 1e-9 {
        return false;
    }
    let t = ((c.0 - a.0) * (d.1 - c.1) - (c.1 - a.1) * (d.0 - c.0)) / den;
    let u = ((c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)) / den;
    // 2 lines that leave 1 point, or that end at 1 point, do not cross there.
    let inside = 0.0..1.0 - 1e-9;
    inside.contains(&t) && inside.contains(&u) && (t > 1e-9 || u > 1e-9)
}

/// The pieces without lines of no length.
fn clean(segs: Vec<Seg>) -> Vec<Seg> {
    let mut out: Vec<Seg> = Vec::with_capacity(segs.len());
    let mut at = (f64::NAN, f64::NAN);
    for s in segs {
        match s {
            Seg::Line(p) if (p.0 - at.0).abs() < 0.01 && (p.1 - at.1).abs() < 0.01 => {}
            Seg::Move(p) => {
                if matches!(out.last(), Some(Seg::Move(_))) {
                    out.pop();
                }
                out.push(s);
                at = p;
            }
            Seg::Line(p) | Seg::Curve(_, _, p) => {
                out.push(s);
                at = p;
            }
        }
    }
    if matches!(out.last(), Some(Seg::Move(_))) {
        out.pop();
    }
    out
}

/// The same path walked from its end.
pub fn reverse(segs: &[Seg]) -> Vec<Seg> {
    // Split into runs that each start with a move.
    let mut runs: Vec<Vec<Seg>> = Vec::new();
    for &s in segs {
        if matches!(s, Seg::Move(_)) || runs.is_empty() {
            runs.push(Vec::new());
        }
        if let Some(run) = runs.last_mut() {
            run.push(s);
        }
    }
    let mut out = Vec::with_capacity(segs.len());
    for run in runs.iter().rev() {
        let points: Vec<P> = run
            .iter()
            .map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
            })
            .collect();
        let last = points.len() - 1;
        out.push(Seg::Move(points[last]));
        for k in (1..=last).rev() {
            match run[k] {
                Seg::Curve(c1, c2, _) => out.push(Seg::Curve(c2, c1, points[k - 1])),
                _ => out.push(Seg::Line(points[k - 1])),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spacing() -> Spacing {
        Spacing {
            node: 30.0,
            rank: 40.0,
            edge: 10.0,
            pad: 10.0,
            outside: 16.0,
            turn: 10.0,
        }
    }

    fn node() -> NodeIn {
        NodeIn {
            lo: 20.0,
            hi: 20.0,
            along: 20.0,
            outline: Outline::Rect,
            boxy: true,
        }
    }

    fn edge(from: usize, to: usize) -> EdgeIn {
        EdgeIn {
            from,
            to,
            label: None,
            heads: (0.0, 0.0),
            look: 0,
            said: 0,
            minor: false,
        }
    }

    #[test]
    fn edges_of_another_kind_never_share() {
        let mut dotted = edge(1, 2);
        dotted.look = 1;
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node(), node()],
            edges: vec![edge(0, 2), edge(1, 2), dotted, edge(2, 0)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let main = [false, false, false, true];
        let back = [false, false, false, true];
        assert!(same_kind(&input, &main, &back, 0, 1));
        // Another line, another role, another direction.
        assert!(!same_kind(&input, &main, &back, 1, 2));
        let main = [true, false, false, false];
        assert!(!same_kind(&input, &main, &back, 0, 1));
        assert!(!same_kind(&input, &[false; 4], &back, 0, 3));
    }

    #[test]
    fn a_fan_of_2_diagonals_meets_its_side_at_equal_intervals() {
        // 2 sources far above their target: 2 straight diagonals into 1 third and 2 thirds of
        // its top.
        let mut spacing = spacing();
        spacing.rank = 152.0;
        let mut target = node();
        target.lo = 30.0;
        target.hi = 30.0;
        let mut edges = vec![edge(0, 2), edge(1, 2)];
        for e in &mut edges {
            e.heads = (0.0, 8.0);
        }
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node(), target],
            edges,
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing,
        };
        let out = layout(&input).unwrap();
        let mut at = Vec::new();
        for p in &out.edges {
            let [Seg::Move(s), Seg::Line(q)] = p[..] else {
                panic!("{p:?}");
            };
            let tip = out.nodes[2].1 - out.along[2] / 2.0;
            at.push(q.0 + (tip - q.1) * (q.0 - s.0) / (q.1 - s.1) - out.nodes[2].0);
        }
        at.sort_by(f64::total_cmp);
        assert!(
            (at[0] + 10.0).abs() < 0.05 && (at[1] - 10.0).abs() < 0.05,
            "{at:?}"
        );
    }

    #[test]
    fn a_chain_runs_straight_down() {
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node(), node()],
            edges: vec![edge(0, 1), edge(1, 2)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        assert!(out.nodes[0].1 < out.nodes[1].1 && out.nodes[1].1 < out.nodes[2].1);
        assert!(
            (out.nodes[0].0 - out.nodes[2].0).abs() < 0.5,
            "{:?}",
            out.nodes
        );
    }

    #[test]
    fn nodes_of_a_rank_do_not_overlap() {
        let input = Input {
            under_parents: true,
            nodes: (0..4).map(|_| node()).collect(),
            edges: vec![edge(0, 1), edge(0, 2), edge(0, 3)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let mut xs: Vec<f64> = out.nodes[1..].iter().map(|p| p.0).collect();
        xs.sort_by(f64::total_cmp);
        assert!(xs.windows(2).all(|w| w[1] - w[0] >= 70.0 - 1e-6), "{xs:?}");
        let mid = (xs[0] + xs[2]) / 2.0;
        assert!((out.nodes[0].0 - mid).abs() < 1.0, "{:?}", out.nodes);
    }

    #[test]
    fn a_back_edge_goes_around_and_keeps_its_direction() {
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node(), node()],
            edges: vec![edge(0, 1), edge(1, 2), edge(2, 0)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let back = &out.edges[2];
        // It leaves the last node and reaches the first, around the middle one.
        let Seg::Move(first) = back[0] else { panic!() };
        assert!(
            (first.1 - out.nodes[2].1).abs() <= out.along[2] / 2.0 + 1e-6,
            "{back:?}"
        );
        let last = match back.last() {
            Some(Seg::Line(p) | Seg::Curve(_, _, p)) => *p,
            _ => panic!(),
        };
        assert!(
            (last.1 - out.nodes[0].1).abs() <= out.along[0] / 2.0 + 1e-6,
            "{back:?}"
        );
        // The bend runs beside the middle node, not through it.
        let beside = back.iter().any(|s| match s {
            Seg::Line(p) => {
                (p.1 - out.nodes[1].1).abs() < 30.0 && (p.0 - out.nodes[1].0).abs() > 20.0
            }
            _ => false,
        });
        assert!(beside, "{back:?}");
    }

    #[test]
    fn a_group_holds_its_nodes_and_keeps_others_out() {
        let input = Input {
            under_parents: true,
            nodes: (0..4).map(|_| node()).collect(),
            edges: vec![edge(0, 1), edge(0, 2), edge(1, 3), edge(2, 3)],
            groups: vec![GroupIn {
                parent: None,
                nodes: vec![1],
                title: (40.0, 14.0),
                clear: false,
            }],
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let b = out.groups[0].unwrap();
        let inside = |p: P, lo: f64, hi: f64| {
            p.0 - lo >= b[0] && p.0 + hi <= b[2] && p.1 > b[1] && p.1 < b[3]
        };
        assert!(inside(out.nodes[1], 20.0, 20.0), "{b:?} {:?}", out.nodes);
        for v in [0, 2, 3] {
            let p = out.nodes[v];
            let clear = p.0 + 20.0 <= b[0]
                || p.0 - 20.0 >= b[2]
                || p.1 + 10.0 <= b[1]
                || p.1 - 10.0 >= b[3];
            assert!(clear, "node {v} {p:?} in {b:?}");
        }
        assert!(b[2] - b[0] >= 60.0 - 1e-6);
    }

    #[test]
    fn a_crossing_free_order_is_found() {
        // 2 rows of 3: a-x, a-y, b-z, c-y cross in the order of the source, not as a c b.
        let input = Input {
            under_parents: true,
            nodes: (0..6).map(|_| node()).collect(),
            edges: vec![edge(0, 3), edge(1, 5), edge(2, 4), edge(0, 4)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let mut crossings = 0;
        let sampled: Vec<Vec<P>> = out
            .edges
            .iter()
            .map(|segs| {
                segs.iter()
                    .map(|s| match *s {
                        Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
                    })
                    .collect()
            })
            .collect();
        for (i, a) in sampled.iter().enumerate() {
            for b in &sampled[i + 1..] {
                for sa in a.windows(2) {
                    for sb in b.windows(2) {
                        let (p, q, r, t) = (sa[0], sa[1], sb[0], sb[1]);
                        let den = (q.0 - p.0) * (t.1 - r.1) - (q.1 - p.1) * (t.0 - r.0);
                        if den.abs() > 1e-9 {
                            let u = ((r.0 - p.0) * (t.1 - r.1) - (r.1 - p.1) * (t.0 - r.0)) / den;
                            let w = ((r.0 - p.0) * (q.1 - p.1) - (r.1 - p.1) * (q.0 - p.0)) / den;
                            if u > 0.0 && u < 1.0 && w > 0.0 && w < 1.0 {
                                crossings += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(crossings, 0, "{:?}", out.nodes);
    }

    #[test]
    fn an_edge_between_2_nodes_is_straight() {
        let input = Input {
            under_parents: true,
            nodes: vec![
                node(),
                NodeIn {
                    lo: 35.0,
                    hi: 35.0,
                    along: 20.0,
                    outline: Outline::Rect,
                    boxy: true,
                },
            ],
            edges: vec![edge(0, 1)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        assert!(
            out.edges[0].iter().all(|s| !matches!(s, Seg::Curve(..))),
            "{:?}",
            out.edges[0]
        );
    }

    fn first_point(segs: &[Seg]) -> P {
        match segs[0] {
            Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
        }
    }

    #[test]
    fn a_fan_out_of_diagonals_starts_from_the_middle() {
        let input = Input {
            under_parents: true,
            nodes: vec![
                NodeIn {
                    lo: 60.0,
                    hi: 60.0,
                    along: 20.0,
                    outline: Outline::Rect,
                    boxy: true,
                },
                node(),
                node(),
            ],
            edges: vec![edge(0, 1), edge(0, 2)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let (a, b) = (first_point(&out.edges[0]), first_point(&out.edges[1]));
        assert!(
            (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05,
            "{a:?} {b:?}"
        );
        assert!((a.0 - out.nodes[0].0).abs() < 0.05, "{a:?}");
    }

    #[test]
    fn ports_on_a_wide_side_keep_edges_straight() {
        // A fork of 2 or 3 children meeting again in a wide target: each arrives straight
        // under its child, the ports in order and at least 1 gap apart.
        for k in [2usize, 3] {
            let mut nodes = vec![node()];
            nodes.extend((0..k).map(|_| NodeIn {
                lo: 5.0,
                hi: 5.0,
                along: 20.0,
                outline: Outline::Rect,
                boxy: true,
            }));
            nodes.push(NodeIn {
                lo: 120.0,
                hi: 120.0,
                along: 20.0,
                outline: Outline::Rect,
                boxy: true,
            });
            let t = k + 1;
            let mut edges: Vec<EdgeIn> = (1..=k).map(|c| edge(0, c)).collect();
            edges.extend((1..=k).map(|c| edge(c, t)));
            let input = Input {
                under_parents: true,
                nodes,
                edges,
                groups: Vec::new(),
                title_side: TitleSide::AlongLow,
                reversed: false,
                spacing: spacing(),
            };
            let out = layout(&input).unwrap();
            let mut at = Vec::new();
            for e in &out.edges[k..] {
                let first = first_point(e);
                let last = match e.last() {
                    Some(Seg::Line(p) | Seg::Curve(_, _, p)) => *p,
                    _ => (f64::NAN, f64::NAN),
                };
                assert!((first.0 - last.0).abs() < 1e-6, "{k} edges: {e:?}");
                at.push(last.0);
            }
            at.sort_by(f64::total_cmp);
            for w in at.windows(2) {
                assert!(w[1] - w[0] >= MIN_GAP - 1e-6, "{k} edges: {at:?}");
            }
        }
    }

    #[test]
    fn an_edge_alone_on_its_side_uses_the_middle() {
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node()],
            edges: vec![edge(0, 1)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        assert!((first_point(&out.edges[0]).0 - out.nodes[0].0).abs() < 1e-6);
    }

    #[test]
    fn a_back_edge_leaves_by_a_side() {
        // The wide middle node keeps the way back off the column of the chain.
        let wide = NodeIn {
            lo: 60.0,
            hi: 60.0,
            along: 20.0,
            outline: Outline::Rect,
            boxy: true,
        };
        let input = Input {
            under_parents: true,
            nodes: vec![node(), wide, node()],
            edges: vec![edge(0, 1), edge(1, 2), edge(2, 0)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let back = &out.edges[2];
        // It goes around the wide middle node: a turn at each end, and a short step where it
        // meets the even ports of the last node.
        let (_, turns, _) = route_cost(std::slice::from_ref(back));
        assert!(turns <= 4, "{back:?}");
        let (c, half) = (out.nodes[1], 60.0);
        for run in polylines(back) {
            for p in run {
                assert!(
                    (p.0 - c.0).abs() >= half - 1e-6 || (p.1 - c.1).abs() >= 10.0 - 1e-6,
                    "{back:?}"
                );
            }
        }
    }

    #[test]
    fn ports_sit_on_the_outline_of_a_diamond() {
        let diamond = NodeIn {
            lo: 50.0,
            hi: 50.0,
            along: 40.0,
            outline: Outline::Diamond,
            boxy: true,
        };
        let input = Input {
            under_parents: true,
            nodes: vec![diamond, node(), node(), node()],
            edges: vec![edge(0, 1), edge(0, 2), edge(0, 3)],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let c = out.nodes[0];
        for segs in &out.edges {
            let p = first_point(segs);
            let on = (p.0 - c.0).abs() / 50.0 + (p.1 - c.1).abs() / 20.0;
            let side = (p.1 - c.1).abs() < 1e-6 && ((p.0 - c.0).abs() - 50.0).abs() < 1e-6;
            assert!((on - 1.0).abs() < 1e-6 || side, "{p:?} from {c:?}");
        }
    }

    #[test]
    fn a_label_cuts_its_edge() {
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node()],
            edges: vec![EdgeIn {
                from: 0,
                to: 1,
                label: Some((30.0, 14.0)),
                heads: (0.0, 0.0),
                look: 0,
                said: 0,
                minor: false,
            }],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let label = out.labels[0].unwrap();
        assert!(label.1 > out.nodes[0].1 && label.1 < out.nodes[1].1);
        assert_eq!(
            out.edges[0]
                .iter()
                .filter(|s| matches!(s, Seg::Move(_)))
                .count(),
            2
        );
    }

    #[test]
    fn a_back_edge_arrives_by_a_side_across_the_flow() {
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node()],
            edges: vec![
                edge(0, 1),
                EdgeIn {
                    from: 1,
                    to: 0,
                    label: Some((30.0, 14.0)),
                    heads: (0.0, 9.0),
                    look: 0,
                    said: 0,
                    minor: false,
                },
            ],
            groups: Vec::new(),
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let end = match out.edges[1].last().unwrap() {
            Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => *p,
        };
        let c = out.nodes[0];
        assert!(
            (end.1 - c.1).abs() < 20.0 && (end.0 - c.0).abs() >= 20.0 - 1e-6,
            "{end:?} from {c:?}"
        );
    }

    #[test]
    fn a_back_edge_inside_a_group_arrives_by_a_side_across_the_flow() {
        let input = Input {
            under_parents: true,
            nodes: vec![node(), node()],
            edges: vec![
                edge(0, 1),
                EdgeIn {
                    from: 1,
                    to: 0,
                    label: Some((30.0, 14.0)),
                    heads: (0.0, 9.0),
                    look: 0,
                    said: 0,
                    minor: false,
                },
            ],
            groups: vec![GroupIn {
                parent: None,
                nodes: vec![0, 1],
                title: (40.0, 14.0),
                clear: false,
            }],
            title_side: TitleSide::AlongLow,
            reversed: false,
            spacing: spacing(),
        };
        let out = layout(&input).unwrap();
        let end = match out.edges[1].last().unwrap() {
            Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => *p,
        };
        let c = out.nodes[0];
        assert!(
            (end.1 - c.1).abs() < 20.0 && (end.0 - c.0).abs() >= 20.0 - 1e-6,
            "{end:?} from {c:?}"
        );
    }
}
