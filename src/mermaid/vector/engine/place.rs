//! Steps 3 and 4: the ports of the edges, then the positions across the flow.

use super::Graph;
use super::geom::EPS;
use super::simplex::{self, Arc};
use crate::mermaid::vector::chart::TITLE_TOP;
use crate::mermaid::vector::layered::{
    self, CORNER, Kind, LABEL_CUT, Layout, MIN_GAP, MIN_RUN, Outline, TitleSide,
};

/// The arrivals of one kind at a node that step into 1 shared run: the node, the edges, and the
/// edge whose straight run the others join, when one does.
pub(super) type Fan = (usize, Vec<usize>, Option<usize>);

/// The weights of a link between 2 nodes, between a node and a bend, and between 2 bends.
/// They are the factors Ω of the paper of dot, which keep long edges straight.
const OMEGA: [f64; 3] = [1.0, 2.0, 8.0];

/// Where an edge meets one of its nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    /// A port on the side that faces the other end along the flow.
    Front,
    /// A port on a side across the flow: the high one, after the centre, or the low one.
    Side(bool),
}

/// The ports of the nodes.
struct Ports {
    /// For each node, the edges whose upper end it holds on its lower side, then the edges whose
    /// lower end it holds on its upper side, each side in the order of what the edges join.
    sides: Vec<[Vec<usize>; 2]>,
    /// For each edge, how it meets its upper node and its lower node.
    ends: Vec<[End; 2]>,
    /// For each edge of a fan or a lane that shares its port at its lower end, the edge that
    /// holds the port.
    shared: Vec<Option<usize>>,
    /// The edges that share 1 lane, by group.
    lanes: Vec<Vec<usize>>,
    /// Whether each node stands centred between its 2 targets with its main path: both edges
    /// leave it from the middle of its side.
    forks: Vec<bool>,
}

/// 1 port per edge end.
///
/// An edge that closes a cycle meets each of its nodes by a side across the flow, when its port
/// on the side facing the flow would stand before all the others, the low side, or after all of
/// them, the high one.
/// Alone on its side, it takes the low one.
/// With `front`, a long one leaves its source by the side that faces the flow, as every long
/// edge does: the placement then holds its lane where a port of that side faces it.
/// A decision sends its edges out by its side vertices, all but its main path.
/// A box sends its other edges out by its sides across the flow when its main path leaves it:
/// they are side branches, and the main path keeps the side that faces the flow.
/// A box centred between its 2 targets keeps both edges on the side that faces the flow.
/// A side branch into the next rank turns into its target within the frames of its target.
/// A long edge meets its target by a side across the flow, when its port on the side facing the
/// flow would stand before all the others or after all of them.
/// So does each end of `aside`, by its side.
/// A long edge that is no side branch leaves its source by the side that faces the flow.
/// The other ports stand on the sides that face the flow, sorted by the place, in its rank, of
/// the item that each edge reaches next: the edges of a side never cross at their node.
/// The edges of each of `fans`, and of each lane that edges share, share 1 port, the first
/// one's, or the port of the straight run that the others of a fan join.
fn ports(
    g: &Graph,
    lay: &Layout,
    given: usize,
    front: bool,
    fans: &[Fan],
    aside: &[Aside],
) -> Ports {
    let sides_across = given < 2;
    let n = g.input.nodes.len();
    let mut at = vec![0usize; lay.items.len()];
    for rank in &lay.order {
        for (p, &i) in rank.iter().enumerate() {
            at[i] = p;
        }
    }
    let edges = g.edge_items.len();
    let mut ends = vec![[End::Front; 2]; edges];
    let mut sides: Vec<[Vec<usize>; 2]> = vec![[Vec::new(), Vec::new()]; n];
    let mut leaves = vec![false; n];
    let mut flat_at = vec![false; n];
    for (e, edge) in g.input.edges.iter().enumerate() {
        leaves[edge.from] = true;
        if g.flat[e].is_some() {
            flat_at[edge.from] = true;
            flat_at[edge.to] = true;
        }
    }
    for e in 0..edges {
        if g.flat[e].is_some() {
            continue;
        }
        let (u, v) = g.oriented[e];
        sides[u][0].push(e);
        sides[v][1].push(e);
    }
    for side in &mut sides {
        side[0].sort_by_key(|&e| at[g.edge_items[e][1]]);
        side[1].sort_by_key(|&e| {
            let list = &g.edge_items[e];
            at[list[list.len() - 2]]
        });
    }
    if sides_across {
        for side in &mut sides {
            for (s, list) in side.iter_mut().enumerate() {
                // With `front`, a long edge that closes a cycle leaves its source, its lower
                // node, by the side that faces the flow.
                let aside = |e: usize| g.back[e] && !(front && s == 1 && g.edge_items[e].len() > 3);
                let before = list.iter().take_while(|&&e| aside(e)).count();
                let after = list.iter().rev().take_while(|&&e| aside(e)).count();
                let after = if before == list.len() { 0 } else { after };
                for (k, &e) in list.iter().enumerate() {
                    if k < before {
                        ends[e][s] = End::Side(false);
                    } else if k >= list.len() - after {
                        ends[e][s] = End::Side(true);
                    }
                }
                list.retain(|&e| ends[e][s] == End::Front);
            }
        }
    }
    // A long edge whose port would stand before all the others of its target, or after all of
    // them, takes the side across the flow on that hand instead.
    // A side keeps its edges when all of them are long, but for the arrivals at a node that
    // no edge leaves: their first half takes the low side and the rest the high one.
    // With `front`, a long edge that closes a cycle keeps the side that faces the flow at its
    // lower node, which it leaves.
    let outer = |list: &[usize], sink: bool| -> (usize, usize) {
        let long = |e: &usize| g.edge_items[*e].len() > 3 && !(front && g.back[*e]);
        let before = list.iter().take_while(|e| long(e)).count();
        let after = list.iter().rev().take_while(|e| long(e)).count();
        match (before == list.len(), sink) {
            (true, true) => (list.len().div_ceil(2), list.len() / 2),
            (true, false) => (0, 0),
            (false, _) => (before, after),
        }
    };
    let mut shared = vec![None; edges];
    let mut lanes: Vec<Vec<usize>> = Vec::new();
    let mut forks = vec![false; n];
    if sides_across {
        // A decision keeps its main path out of its vertex that faces the flow: its other
        // edges out leave by its side vertices, those before the main path by the low one.
        // A box keeps its main path out of the side that faces the flow too, alone: its other
        // edges out, and its long edges that close a cycle, are side branches, which leave by
        // its sides across the flow, those before the main path by the low one.
        // A box that stands centred between its 2 targets keeps both edges on that side.
        for u in 0..n {
            if flat_at[u] {
                continue;
            }
            let list = sides[u][0].clone();
            let Some(m) = list.iter().position(|&e| g.main[e]) else {
                continue;
            };
            let diamond = g.input.nodes[u].outline == Outline::Diamond;
            let fork = !diamond && centred(g, lay, &at, u);
            forks[u] = fork;
            // A side branch runs along the flow on 1 lane, which stands inside every frame that
            // holds its bend and every frame that holds its target, as each item does (D17).
            // A bend in a frame that does not hold the target leaves no such lane: the edge
            // leaves by the side that faces the flow.
            let framed = |e: usize| {
                let list = &g.edge_items[e];
                let target = lay.chain_of(list[list.len() - 1]);
                lay.chain_of(list[1]).iter().all(|grp| target.contains(grp))
            };
            let branch = |e: usize| {
                let long = g.edge_items[e].len() > 3;
                diamond || given == 0 && !fork && (long || !g.back[e] && framed(e))
            };
            for (k, &e) in list.iter().enumerate() {
                if k != m && branch(e) {
                    ends[e][0] = End::Side(k > m);
                }
            }
            sides[u][0].retain(|&e| ends[e][0] == End::Front);
        }
        lanes = lane_merges(g, lay, &at, &ends);
    }
    // A node that no edge leaves takes its long arrivals by its sides across the flow (D15): they
    // share no port.
    let sink_lanes = |v: usize, m: &[usize]| {
        sides_across && !leaves[v] && m.iter().all(|&e| g.edge_items[e].len() > 3)
    };
    for (v, members) in fans
        .iter()
        .filter(|f| f.2.is_none() && !sink_lanes(f.0, &f.1))
        .map(|(v, m, _)| (*v, m))
        .chain(lanes.iter().map(|m| (g.oriented[m[0]].1, m)))
    {
        let Some(&first) = sides[v][1].iter().find(|e| members.contains(e)) else {
            continue;
        };
        for &e in members {
            shared[e] = Some(first);
        }
        sides[v][1].retain(|e| *e == first || !members.contains(e));
    }
    if sides_across {
        for v in 0..n {
            let merged = |e: &usize| shared[*e].is_some();
            if flat_at[v] || sides[v][1].iter().any(merged) {
                continue;
            }
            let list = sides[v][1].clone();
            // A node that no edge leaves frees its side facing the flow for its main path: the
            // arrivals before the main path take the low side, those after it the high one.
            let main = list.iter().position(|&e| g.main[e]);
            let (low, high) = match main {
                Some(m) if !leaves[v] && list.len() > 1 => (m, list.len() - m - 1),
                _ => outer(&list, !leaves[v]),
            };
            for &e in &list[..low] {
                ends[e][1] = End::Side(false);
            }
            for &e in &list[list.len() - high..] {
                ends[e][1] = End::Side(true);
            }
            sides[v][1] = list[low..list.len() - high].to_vec();
        }
        // An end of `aside` meets its node by its side, when its port on the side facing the
        // flow would stand first or last there.
        for &(e, s, high) in aside {
            let v = if s == 0 {
                g.oriented[e].0
            } else {
                g.oriented[e].1
            };
            let list = &sides[v][s];
            let at = list.iter().position(|&f| f == e);
            let outer = at.is_some_and(|k| if high { k + 1 == list.len() } else { k == 0 });
            if outer && shared[e].is_none() {
                ends[e][s] = End::Side(high);
                sides[v][s].retain(|&f| f != e);
            }
        }
    }
    // The arrivals that join the straight run of another share its port, once the long
    // arrivals took their sides.
    for (v, members, run) in fans {
        let Some(run) = *run else { continue };
        if !sides[*v][1].contains(&run) {
            continue;
        }
        let joined: Vec<usize> = members
            .iter()
            .copied()
            .filter(|e| sides[*v][1].contains(e))
            .collect();
        for &e in &joined {
            shared[e] = Some(run);
        }
        sides[*v][1].retain(|e| *e == run || !joined.contains(e));
    }
    Ports {
        sides,
        ends,
        shared,
        lanes,
        forks,
    }
}

/// Whether node `u` stands centred between its 2 targets: exactly 2 edges leave it, into 2
/// nodes of the next rank of nodes that stand next to each other and that it alone reaches, and
/// the one off the main path leads to a branch that never joins the rest.
fn centred(g: &Graph, lay: &Layout, at: &[usize], u: usize) -> bool {
    let edges = &g.input.edges;
    let out: Vec<usize> = (0..edges.len()).filter(|&e| edges[e].from == u).collect();
    let alone = |v: usize| edges.iter().filter(|f| f.to == v).count() == 1;
    let short = |e: usize| !g.back[e] && g.flat[e].is_none() && g.edge_items[e].len() == 3;
    if out.len() != 2 || !out.iter().all(|&e| short(e) && alone(edges[e].to)) {
        return false;
    }
    let (a, b) = (g.node_item[edges[out[0]].to], g.node_item[edges[out[1]].to]);
    let rank = &lay.order[lay.items[a].rank];
    let (lo, hi) = (at[a].min(at[b]), at[a].max(at[b]));
    if rank[lo + 1..hi]
        .iter()
        .any(|&i| matches!(lay.items[i].kind, Kind::Node(_)))
    {
        return false;
    }
    // Every node that the branch off the main path reaches has that branch alone before it.
    out.iter().filter(|&&e| !g.main[e]).all(|&e| {
        let mut stack = vec![edges[e].to];
        let mut seen = vec![false; g.input.nodes.len()];
        while let Some(w) = stack.pop() {
            if std::mem::replace(&mut seen[w], true) {
                continue;
            }
            if !alone(w) {
                return false;
            }
            stack.extend(edges.iter().filter(|f| f.from == w).map(|f| f.to));
        }
        true
    })
}

/// The edges of one kind into 1 node that leave their sources by sides across the flow on the
/// same hand: they share 1 lane, which ends at 1 port of the node.
/// Each group holds 2 edges or more whose items stand together in each rank, with the sources
/// that stand in a rank beside the lane.
fn lane_merges(g: &Graph, lay: &Layout, at: &[usize], ends: &[[End; 2]]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (e, end) in ends.iter().enumerate() {
        let End::Side(hand) = end[0] else { continue };
        if g.back[e] || g.flat[e].is_some() || end[1] != End::Front {
            continue;
        }
        let joins = |f: usize| {
            g.oriented[f].1 == g.oriented[e].1
                && ends[f][0] == End::Side(hand)
                && super::same_kind(g, e, f)
        };
        match groups.iter_mut().find(|grp| joins(grp[0])) {
            Some(grp) => grp.push(e),
            None => groups.push(vec![e]),
        }
    }
    groups.retain(|grp| {
        if grp.len() < 2 {
            return false;
        }
        let items: Vec<usize> = grp
            .iter()
            .flat_map(|&e| {
                let list = &g.edge_items[e];
                list[1..list.len() - 1].to_vec()
            })
            .collect();
        let ranks: Vec<usize> = items.iter().map(|&i| lay.items[i].rank).collect();
        let sources = grp
            .iter()
            .map(|&e| g.edge_items[e][0])
            .filter(|&i| ranks.contains(&lay.items[i].rank));
        let mut places: Vec<(usize, usize)> = items
            .iter()
            .copied()
            .chain(sources)
            .map(|i| (lay.items[i].rank, at[i]))
            .collect();
        places.sort_unstable();
        places
            .windows(2)
            .all(|w| w[0].0 != w[1].0 || w[1].1 == w[0].1 + 1)
    });
    groups
}

/// The positions across the flow.
pub(super) struct Placed {
    /// The position across of each item.
    pub(super) x: Vec<f64>,
    /// The position across of the port of each edge at its upper end and at its lower end, on a
    /// side that faces the flow.
    pub(super) port: Vec<[f64; 2]>,
    /// How each edge meets its upper node and its lower node.
    pub(super) ends: Vec<[End; 2]>,
    /// The low and the high side across of the box of each node.
    pub(super) boxes: Vec<(f64, f64)>,
    /// The fans whose arrivals step into 1 shared run, which ends at their shared port.
    pub(super) fans: Vec<Fan>,
    /// For each side branch between 2 groups, the position across of the 2 walls that hold
    /// its label: the borders of the gap between the groups, or the side of a node.
    pub(super) walls: Vec<Option<(f64, f64)>>,
    /// The size of the label of each edge that the placement keeps room for on the run out of
    /// the side across the flow that the edge leaves by.
    pub(super) side_room: Vec<Option<(f64, f64)>>,
    /// How many kinds of ends across the flow the placement gave up: 0 when all held, 1 when
    /// the side branches out of boxes leave by the side that faces the flow, 2 when no edge
    /// takes a side across the flow.
    pub(super) given: usize,
    /// Whether each node stands centred between its 2 targets with its main path.
    pub(super) forks: Vec<bool>,
    /// The gaps that grow for the diagonals of a node to reach the middles of its 2 targets.
    pub(super) longer: Vec<Longer>,
}

/// The positions across of the items, the ports and the boxes that cost the least.
///
/// The variables are the items, the ports of the sides with 2 ports or more, and 1 variable per
/// link of an edge.
/// The arcs keep the items of a rank apart in their order, the ports of a side a port gap apart
/// in their order within the reach of the side, and the variable of a link below both of its ends.
/// A link costs its weight times its offset across: the ends of an edge face each other where
/// the arcs let them.
/// A box grows across the flow only to hold the ports of a side apart.
/// A lone port stands at the middle of its side.
/// The ends of a straight side stand evenly along it, departures and arrivals together.
/// A lane that ends on a side across the flow keeps the room of a corner from that side, and
/// the room of a run and a head when a head ends there, and nothing of the rank of the node
/// stands between them.
/// A label stands at the upper end of the gap that holds it, where its edge leaves, when that
/// end is a lane or a port alone on its side: it shares the variable of that end.
/// When that cannot hold, each label has its own variable.
/// When that cannot hold either, which a lane beside a node over a short side may ask, the
/// arrivals face their sources.
/// Then the side branches out of boxes, then all the ends across the flow, give way to ports
/// that face the flow.
/// The first `from` of those 2 kinds give way from the start.
///
/// The arrivals of each of `fans` share 1 port.
/// Their sources stand a step wide from it, all but the middle one of an odd count, which faces
/// it.
///
/// The borders of a group on each side stand at 1 place in every rank: its frame is a box,
/// which costs its width.
/// A side branch between 2 groups keeps its room past their borders, and its label fits the
/// gap between them.
/// A title along the flow takes a place across the top of its frame clear of the edges that
/// cross that top: when the positions leave no such place, the frame grows to hold the title
/// at its first place.
pub(super) fn place(
    g: &Graph,
    lay: &Layout,
    fans: &[Fan],
    (spread, longer): (&[Spread], &[Longer]),
    aside: &[Aside],
    from: usize,
    front: bool,
) -> Option<Placed> {
    (from..3)
        .flat_map(|given| {
            [(true, true), (true, false), (false, true), (false, false)]
                .map(|(even, attach)| (even, attach, given))
        })
        .find_map(|(even, attach, given)| {
            let ports = ports(g, lay, given, front, fans, aside);
            let mut placed = model(g, lay, &ports, (even, attach), fans, spread)?;
            placed.given = given;
            placed.longer = longer.to_vec();
            Some(placed)
        })
}

/// A position across: a variable and an offset from it.
type Point = (usize, f64);

/// A node that stands at a set distance across from another: the other node, the node, and
/// the distance, negative before it.
pub(super) type Spread = (usize, usize, f64);

/// A gap that grows: the node before it, a node after it, and the least distance along the
/// flow between their facing sides.
pub(super) type Longer = (usize, usize, f64);

/// An end that meets its node by a side across the flow: the edge, its end (0 at its upper
/// node, 1 at its lower one) and the side, high or low.
pub(super) type Aside = (usize, usize, bool);

/// The size of the label of edge `e` when the placement keeps it room on the run out of the
/// side across the flow that the edge leaves by.
/// An edge out of a decision keeps its label near its exit when its lane runs on past the next
/// rank of nodes: a long edge, or an edge whose lane others join.
fn side_room(g: &Graph, ports: &Ports, e: usize) -> Option<(f64, f64)> {
    let size = g.input.edges[e].label?;
    let leaves_aside = matches!(ports.ends[e][0], End::Side(_)) && !g.back[e];
    let (u, _) = g.oriented[e];
    let on = g.edge_items[e].len() > 3 || ports.lanes.iter().any(|grp| grp.contains(&e));
    let near = on && g.input.nodes[u].outline == Outline::Diamond;
    (leaves_aside && near).then_some(size)
}

/// The positions of `place` with `ports`, the labels at the ends of their gaps with `attach`.
fn model(
    g: &Graph,
    lay: &Layout,
    ports: &Ports,
    (even, attach): (bool, bool),
    fans: &[Fan],
    spread: &[Spread],
) -> Option<Placed> {
    let input = g.input;
    let edges = input.edges.len();
    let mut count = lay.items.len();
    let mut arcs: Vec<Arc> = Vec::new();
    let fixed = |tail: Point, head: Point, least: f64| Arc {
        tail: tail.0,
        head: head.0,
        least: least + tail.1 - head.1,
        weight: 0.0,
    };
    // The half extent across of each node.
    // A box of text grows to hold the ports of its busiest side a port gap apart and from its
    // corners, and by no more: the sources that cannot face its ports arrive by diagonals.
    let half: Vec<f64> = input
        .nodes
        .iter()
        .zip(&ports.sides)
        .map(|(node, sides)| {
            let most = sides.iter().map(Vec::len).max().unwrap_or(0);
            if node.outline == Outline::Rect && most > 1 {
                node.lo.max((most + 1) as f64 * MIN_GAP / 2.0)
            } else {
                node.lo
            }
        })
        .collect();
    let boxes: Vec<(Point, Point)> = (0..input.nodes.len())
        .map(|v| ((g.node_item[v], -half[v]), (g.node_item[v], half[v])))
        .collect();
    // The point of each end of each edge on a side that faces the flow.
    let mut end: Vec<[Option<Point>; 2]> = vec![[None; 2]; edges];
    for (v, sides) in ports.sides.iter().enumerate() {
        let item = g.node_item[v];
        let lo = half[v];
        for (s, list) in sides.iter().enumerate() {
            let k = list.len();
            if k == 1 {
                end[list[0]][s] = Some((item, 0.0));
                continue;
            }
            if k == 0 {
                continue;
            }
            // The ends of a straight side stand evenly along it, departures and arrivals
            // together: port `p` of `k` at (p + 1) / (k + 1) of the side.
            let reach = match input.nodes[v].outline {
                Outline::Rect | Outline::Cylinder(_) => Some(lo),
                Outline::Narrow(inset) => Some(lo - inset),
                _ => None,
            };
            // A side that holds the main path and an end of an edge that closes a cycle keeps the
            // main path in line, below.
            // Without `even`, the ends face what they meet.
            let in_line = list.iter().any(|&e| g.main[e]) && list.iter().any(|&e| g.back[e]);
            // A node centred between its 2 targets sends both from the middle of its side (D7).
            let centred = list.len() == 2
                && list
                    .iter()
                    .all(|&e| spread.iter().any(|c| c.0 == v && c.1 == g.oriented[e].1));
            // 2 bare diagonals of one kind into a box, from sources with other departures,
            // share the middle of its side (D10).
            let busy = |e: usize| ports.sides[g.oriented[e].0][0].len() > 1;
            let pair = s == 1
                && list.len() == 2
                && super::same_kind(g, list[0], list[1])
                && list.iter().all(|&e| {
                    !g.back[e]
                        && g.edge_items[e].len() == 3
                        && input.edges[e].label.is_none()
                        && busy(e)
                });
            if (s == 0 && (ports.forks[v] || centred)) || pair {
                for &e in list {
                    end[e][s] = Some((item, 0.0));
                }
                continue;
            }
            if let Some(reach) = reach.filter(|_| !in_line && even) {
                for (p, &e) in list.iter().enumerate() {
                    let at = -reach + 2.0 * reach * (p + 1) as f64 / (k + 1) as f64;
                    end[e][s] = Some((item, at));
                }
                continue;
            }
            // A port gap between the ports and from the corners, less when the side is short.
            // A side that leaves the band of its rank toward its corners holds its ports
            // together around its middle, where the edges meet it nearest the band.
            let gap = MIN_GAP.min(2.0 * lo / (k + 1) as f64);
            let (low, high) = match input.nodes[v].outline {
                Outline::Rect | Outline::Cylinder(_) => ((item, gap - lo), (item, lo - gap)),
                Outline::Narrow(inset) => {
                    let reach = (lo - inset - gap).max((k - 1) as f64 * gap / 2.0);
                    ((item, -reach), (item, reach))
                }
                Outline::Diamond | Outline::Round | Outline::Hexagon(_) => {
                    let reach = (k - 1) as f64 * gap / 2.0;
                    ((item, -reach), (item, reach))
                }
            };
            for (p, &e) in list.iter().enumerate() {
                end[e][s] = Some((count + p, 0.0));
            }
            // The outermost of 2 departures or more, a long edge into a side across the flow,
            // leaves from the far end of the reach of its side.
            let far = |e: usize| {
                s == 0
                    && k > 1
                    && !g.back[e]
                    && g.edge_items[e].len() > 3
                    && matches!(ports.ends[e][1], End::Side(_))
            };
            let outer = layered::side_reach(&layered::NodeIn {
                lo,
                ..input.nodes[v].clone()
            });
            let boxy = matches!(input.nodes[v].outline, Outline::Rect | Outline::Cylinder(_));
            let (low, high) = (
                if boxy && far(list[0]) {
                    arcs.push(fixed((count, 0.0), (item, -outer), 0.0));
                    (item, -outer)
                } else {
                    low
                },
                if boxy && far(list[k - 1]) {
                    arcs.push(fixed((item, outer), (count + k - 1, 0.0), 0.0));
                    (item, outer)
                } else {
                    high
                },
            );
            arcs.push(fixed(low, (count, 0.0), 0.0));
            for p in 1..k {
                arcs.push(fixed((count + p - 1, 0.0), (count + p, 0.0), gap));
            }
            arcs.push(fixed((count + k - 1, 0.0), high, 0.0));
            // A side that holds the main path and an end of an edge that closes a cycle keeps the
            // main path at its middle, in line: the other ports face what they meet beside it.
            if let Some(m) = list.iter().position(|&e| g.main[e])
                && list.iter().any(|&e| g.back[e])
            {
                arcs.push(fixed((item, 0.0), (count + m, 0.0), 0.0));
                arcs.push(fixed((count + m, 0.0), (item, 0.0), 0.0));
            }
            count += k;
        }
    }
    for (e, first) in ports.shared.iter().enumerate() {
        if let Some(f) = *first {
            end[e][1] = end[f][1];
        }
    }
    // The gap that holds the label of each edge: its first one, or for an edge that closes a
    // cycle the one that the order gave its label, on its long run.
    let label_item = |e: usize| -> Option<usize> {
        g.edge_items[e]
            .iter()
            .copied()
            .find(|&i| lay.items[i].label)
    };
    // The labels that stand in another gap than their item, or on the run out of a side across
    // the flow, whose item is then thin.
    let mut moved = vec![false; lay.items.len()];
    for (e, list) in g.edge_items.iter().enumerate() {
        for &i in list {
            let aside = side_room(g, ports, e).is_some();
            if lay.items[i].label && (label_item(e) != Some(i) || aside) {
                moved[i] = true;
            }
        }
    }
    // The group of the shared lane that each item carries.
    let mut lane_of: Vec<Option<usize>> = vec![None; lay.items.len()];
    for (k, grp) in ports.lanes.iter().enumerate() {
        for &e in grp {
            let list = &g.edge_items[e];
            for &i in &list[1..list.len() - 1] {
                lane_of[i] = Some(k);
            }
        }
    }
    let one_lane = |a: usize, b: usize| lane_of[a].is_some() && lane_of[a] == lane_of[b];
    // The variable of each item: its own, the one of the borders of its group on its side, or
    // for a label the variable of the upper end of its gap.
    let mut var: Vec<Point> = (0..lay.items.len()).map(|i| (i, 0.0)).collect();
    let mut wall: Vec<[Option<usize>; 2]> = vec![[None; 2]; input.groups.len()];
    for (i, item) in lay.items.iter().enumerate() {
        if let Kind::Border(grp, high) = item.kind {
            var[i] = (*wall[grp][usize::from(high)].get_or_insert(i), 0.0);
        }
    }
    for (e, list) in g.edge_items.iter().enumerate() {
        let Some(i) = label_item(e) else { continue };
        if !attach || g.back[e] || list[1] != i {
            continue;
        }
        if let Some(p) = end[e][0]
            && p.0 == list[0]
        {
            var[i] = p;
        }
    }
    // The low and high sides of each item.
    let half = |i: usize, high: bool| {
        if moved[i] {
            0.0
        } else if high {
            lay.items[i].hi
        } else {
            lay.items[i].lo
        }
    };
    let low_of = |i: usize| -> Point {
        match lay.items[i].kind {
            Kind::Node(v) => boxes[v].0,
            _ => (var[i].0, var[i].1 - half(i, false)),
        }
    };
    let high_of = |i: usize| -> Point {
        match lay.items[i].kind {
            Kind::Node(v) => {
                let node = &input.nodes[v];
                (boxes[v].1.0, boxes[v].1.1 + node.hi - node.lo)
            }
            _ => (var[i].0, var[i].1 + half(i, true)),
        }
    };
    // The room between item `a` and item `b` after it in a rank.
    // A title across the flow keeps an edge gap from the bends and labels below it.
    let apart = |a: usize, b: usize| {
        let gap = lay.separation(a, b) - lay.items[a].hi - lay.items[b].lo;
        let titled = input.title_side == TitleSide::AcrossLow
            && matches!(lay.items[a].kind, Kind::Border(_, false))
            && matches!(lay.items[b].kind, Kind::Dummy(_));
        if titled {
            gap + (TITLE_TOP + input.spacing.edge - input.spacing.pad).max(0.0)
        } else {
            gap
        }
    };
    for rank in &lay.order {
        for w in rank.windows(2) {
            let (a, b) = (w[0], w[1]);
            // The items of a shared lane stand at 1 place.
            if one_lane(a, b) {
                arcs.push(fixed(var[a], var[b], 0.0));
                arcs.push(fixed(var[b], var[a], 0.0));
                continue;
            }
            arcs.push(fixed(high_of(a), low_of(b), apart(a, b)));
        }
    }
    // The lanes that end on a side across the flow.
    // A lane that turns out of its side by its corner alone: the side, the lane, the hand and
    // the room of the corner.
    let mut turns: Vec<(Point, Point, bool, f64)> = Vec::new();
    let at = |i: usize| {
        let rank = &lay.order[lay.items[i].rank];
        (rank, rank.iter().position(|&j| j == i).unwrap_or(0))
    };
    for (e, list) in g.edge_items.iter().enumerate() {
        let heads = input.edges[e].heads;
        let heads = if g.back[e] {
            [heads.1, heads.0]
        } else {
            [heads.0, heads.1]
        };
        for (k, (node, lane)) in [
            (list[0], list[1]),
            (list[list.len() - 1], list[list.len() - 2]),
        ]
        .into_iter()
        .enumerate()
        {
            let End::Side(high) = ports.ends[e][k] else {
                continue;
            };
            // A label on the run out of the side keeps the cut of its line, `LABEL_CUT`, on both
            // of its sides, and a run of `MIN_RUN` on its other side.
            let label = match side_room(g, ports, e) {
                Some(size) if k == 0 => size.0 + 2.0 * LABEL_CUT + MIN_RUN,
                _ => 0.0,
            };
            // A lane turns out of the side by its corner alone, unless a head or a label stands
            // on its run across: a run of `MIN_RUN` then keeps them from the side.
            let run = if heads[k] > 0.0 || label > 0.0 {
                MIN_RUN
            } else {
                0.0
            };
            let clear = CORNER + run + heads[k] + label;
            let item = lane;
            let lane = var[lane];
            let (rank, p) = at(node);
            if run == 0.0 {
                let side = if high { high_of(node) } else { low_of(node) };
                turns.push((side, lane, high, clear));
            }
            // A border keeps from the lane the room it keeps from a bend.
            let border = |j: usize| matches!(lay.items[j].kind, Kind::Border(..));
            // The border of a group that does not hold the lane stands between the lane and the
            // node: the lane runs outside the frame, and its run across enters it.
            let outside = |j: usize| match lay.items[j].kind {
                Kind::Border(grp, _) => !lay.chain_of(item).contains(&grp),
                _ => false,
            };
            // Past the borders of the frames of the node, the border that opens toward the node
            // a group that holds the lane keeps the lane inside that frame.
            let holds = |j: usize| match lay.items[j].kind {
                Kind::Border(grp, closing) => closing != high && lay.chain_of(item).contains(&grp),
                _ => false,
            };
            if high {
                arcs.push(fixed(high_of(node), lane, clear));
                let mut q = p + 1;
                while let Some(&next) = rank.get(q).filter(|&&j| outside(j)) {
                    arcs.push(fixed(var[next], lane, apart(next, item)));
                    q += 1;
                }
                if let Some(&next) = rank.get(q).filter(|&&j| holds(j)) {
                    arcs.push(fixed(var[next], lane, apart(next, item)));
                } else if let Some(&next) = rank.get(q).filter(|&&j| !one_lane(item, j)) {
                    let gap = if border(next) {
                        apart(item, next)
                    } else {
                        input.spacing.edge
                    };
                    arcs.push(fixed(lane, low_of(next), gap));
                }
            } else {
                arcs.push(fixed(lane, low_of(node), clear));
                let mut q = p;
                while let Some(&prev) = q
                    .checked_sub(1)
                    .and_then(|r| rank.get(r))
                    .filter(|&&j| outside(j))
                {
                    arcs.push(fixed(lane, var[prev], apart(item, prev)));
                    q -= 1;
                }
                let before = q.checked_sub(1).and_then(|r| rank.get(r));
                if let Some(&prev) = before.filter(|&&j| holds(j)) {
                    arcs.push(fixed(lane, var[prev], apart(item, prev)));
                } else if let Some(&prev) = before.filter(|&&j| !one_lane(item, j)) {
                    let gap = if border(prev) {
                        apart(prev, item)
                    } else {
                        input.spacing.edge
                    };
                    arcs.push(fixed(high_of(prev), lane, gap));
                }
            }
        }
    }
    // An edge that meets a side across the flow runs straight from its other end to that side,
    // and around between 2 such sides.
    for (e, list) in g.edge_items.iter().enumerate() {
        if g.flat[e].is_some() || ports.ends[e].iter().all(|&end| end == End::Front) {
            continue;
        }
        let mut chain: Vec<Point> = list[1..list.len() - 1].iter().map(|&i| var[i]).collect();
        chain.extend(end[e][0]);
        chain.extend(end[e][1]);
        for w in chain.windows(2) {
            arcs.push(fixed(w[0], w[1], 0.0));
            arcs.push(fixed(w[1], w[0], 0.0));
        }
    }
    // A side branch whose nodes stand apart in their rank, borders between them, keeps its room
    // between them.
    // Its label stands in the gap between the borders that close the groups of 1 node and open
    // the groups of the other, `LABEL_CUT` off both, with a run of `MIN_RUN` and the heads on
    // each side of it.
    let mut walls: Vec<Option<(Point, Point)>> = vec![None; edges];
    for (e, list) in g.edge_items.iter().enumerate() {
        if g.flat[e].is_none() {
            continue;
        }
        let (rank, pa) = at(list[0]);
        let pb = at(list[1]).1;
        let (lo, hi) = (pa.min(pb), pa.max(pb));
        if hi == lo + 1 {
            continue;
        }
        let (a, b) = (rank[lo], rank[hi]);
        let room = lay
            .flat
            .iter()
            .find(|f| (f.0, f.1) == (a, b) || (f.1, f.0) == (a, b))
            .map_or(input.spacing.node, |f| f.2);
        arcs.push(fixed(high_of(a), low_of(b), room));
        let between = &rank[lo + 1..hi];
        let closing = between
            .iter()
            .rposition(|&i| matches!(lay.items[i].kind, Kind::Border(_, true)));
        let opening = between
            .iter()
            .enumerate()
            .skip(closing.map_or(0, |c| c + 1))
            .find(|(_, i)| matches!(lay.items[**i].kind, Kind::Border(_, false)))
            .map(|(k, _)| k);
        let left = closing.map_or(high_of(a), |k| var[between[k]]);
        let right = opening.map_or(low_of(b), |k| var[between[k]]);
        walls[e] = Some((left, right));
        let Some(size) = input.edges[e].label else {
            continue;
        };
        let heads = input.edges[e].heads;
        let half = size.0 / 2.0 + LABEL_CUT;
        let run = half + MIN_RUN + heads.0.max(heads.1);
        let label = (count, 0.0);
        count += 1;
        arcs.push(fixed(left, label, half));
        arcs.push(fixed(label, right, half));
        arcs.push(fixed(high_of(a), label, run));
        arcs.push(fixed(label, low_of(b), run));
    }
    // A frame costs its width.
    // A title across its top keeps the padding on both of its sides.
    for (grp, side) in wall.iter().enumerate() {
        if let [Some(l), Some(r)] = *side {
            let title = match input.title_side {
                TitleSide::AcrossLow => 0.0,
                _ => input.groups[grp].title.0 + 2.0 * input.spacing.pad,
            };
            arcs.push(Arc {
                tail: l,
                head: r,
                least: title,
                weight: OMEGA[0],
            });
        }
    }
    let mut pull = |a: Point, b: Point, weight: f64, arcs: &mut Vec<Arc>| {
        arcs.push(Arc {
            tail: count,
            head: a.0,
            least: -a.1,
            weight,
        });
        arcs.push(Arc {
            tail: count,
            head: b.0,
            least: -b.1,
            weight,
        });
        count += 1;
    };
    for (e, list) in g.edge_items.iter().enumerate() {
        if g.flat[e].is_some() {
            pull((list[0], 0.0), (list[1], 0.0), OMEGA[0], &mut arcs);
            continue;
        }
        let last = list.len() - 1;
        for (j, w) in list.windows(2).enumerate() {
            let a = if j == 0 { end[e][0] } else { Some(var[w[0]]) };
            let b = if j + 1 == last {
                end[e][1]
            } else {
                Some(var[w[1]])
            };
            let (Some(a), Some(b)) = (a, b) else { continue };
            if a == b {
                continue;
            }
            // The main path runs straight, and a long edge runs straight out of its source:
            // their links weigh as much as the links between bends.
            let weight = if g.main[e] || j > 0 && j + 1 < last || j == 0 && last > 2 {
                OMEGA[2]
            } else {
                OMEGA[1]
            };
            pull(a, b, weight, &mut arcs);
        }
    }
    // The main path runs on in line through a node: its port in faces its port out.
    for v in 0..input.nodes.len() {
        let main_end = |s: usize| {
            ports.sides[v][s]
                .iter()
                .find(|&&e| g.main[e])
                .and_then(|&e| end[e][s])
        };
        if let (Some(a), Some(b)) = (main_end(1), main_end(0))
            && a != b
        {
            pull(a, b, OMEGA[2], &mut arcs);
        }
    }
    // The sources of a fan stand a step wide from its shared port, or face it.
    // The source of the run that the others join faces it, the others stand a step wide.
    let wide = 2.0 * CORNER + MIN_RUN;
    for (_, members, run) in fans {
        let head = run.unwrap_or(members[0]);
        let Some(port) = end[head][1] else {
            continue;
        };
        let mut from: Vec<(usize, Point)> = Vec::new();
        for &e in members
            .iter()
            .filter(|&&e| run.is_none() || ports.shared[e] == Some(head))
        {
            let list = &g.edge_items[e];
            let point = if list.len() == 3 {
                end[e][0]
            } else {
                Some(var[list[list.len() - 3]])
            };
            let place = at(list[list.len() - 3]).1;
            from.extend(point.map(|p| (place, p)));
        }
        if let Some(run) = *run {
            let list = &g.edge_items[run];
            let mine = at(list[list.len() - 3]).1;
            for &(place, p) in &from {
                if place < mine {
                    arcs.push(fixed(p, port, wide));
                } else if place > mine {
                    arcs.push(fixed(port, p, wide));
                } else {
                    arcs.push(fixed(p, port, 0.0));
                    arcs.push(fixed(port, p, 0.0));
                }
            }
            continue;
        }
        from.sort_by_key(|f| f.0);
        let m = from.len();
        let c = m / 2;
        // The sources of a fan of 3 or more, each a node with 1 short edge into it, keep even
        // gaps between their facing sides: each gap is the widest that the steps of the middle
        // sources ask.
        let sources: Vec<usize> = members
            .iter()
            .filter(|&&e| g.edge_items[e].len() == 3)
            .map(|&e| g.oriented[e].0)
            .collect();
        let mut distinct = sources.clone();
        distinct.sort_unstable();
        distinct.dedup();
        if m >= 3 && sources.len() == m && distinct.len() == m {
            let mut nodes: Vec<(usize, usize)> =
                sources.iter().map(|&u| (at(g.node_item[u]).1, u)).collect();
            nodes.sort_unstable();
            let need = |p: usize| match m % 2 {
                0 if p + 1 == c => 2.0 * wide,
                1 if p + 1 == c || p == c => wide,
                _ => 0.0,
            };
            let even = nodes
                .windows(2)
                .enumerate()
                .map(|(p, w)| {
                    let (a, b) = (g.node_item[w[0].1], g.node_item[w[1].1]);
                    need(p) - high_of(a).1 + low_of(b).1
                })
                .fold(f64::NEG_INFINITY, f64::max);
            for w in nodes.windows(2) {
                let (a, b) = (g.node_item[w[0].1], g.node_item[w[1].1]);
                arcs.push(fixed(high_of(a), low_of(b), even));
            }
        }
        if m % 2 == 1 {
            arcs.push(fixed(from[c].1, port, 0.0));
            arcs.push(fixed(port, from[c].1, 0.0));
            if c > 0 {
                arcs.push(fixed(from[c - 1].1, port, wide));
            }
            if c + 1 < m {
                arcs.push(fixed(port, from[c + 1].1, wide));
            }
        } else if c > 0 {
            arcs.push(fixed(from[c - 1].1, port, wide));
            arcs.push(fixed(port, from[c].1, wide));
        }
    }
    // The nodes of `spread` stand at their distance across from the other node.
    for &(p, u, d) in spread {
        let (ip, iu) = (g.node_item[p], g.node_item[u]);
        arcs.push(fixed((ip, 0.0), (iu, 0.0), d));
        arcs.push(fixed((iu, 0.0), (ip, 0.0), -d));
    }
    let mut x = simplex::solve(count, &arcs)?;
    // A lane that its corner alone does not reach keeps a run of `MIN_RUN` past the corner.
    // A lane that moves for one of its ends may leave its other end short: the check runs
    // again, once per such turn at most.
    let value = |x: &[f64], p: Point| x[p.0] + p.1;
    for _ in 0..turns.len() {
        let short: Vec<Arc> = turns
            .iter()
            .filter(|&&(side, lane, high, clear)| {
                let run = if high {
                    value(&x, lane) - value(&x, side)
                } else {
                    value(&x, side) - value(&x, lane)
                } - clear;
                run > EPS && run < MIN_RUN - EPS
            })
            .map(|&(side, lane, high, clear)| {
                if high {
                    fixed(side, lane, clear + MIN_RUN)
                } else {
                    fixed(lane, side, clear + MIN_RUN)
                }
            })
            .collect();
        if short.is_empty() {
            break;
        }
        arcs.extend(short);
        match simplex::solve(count, &arcs) {
            Some(longer) => x = longer,
            None => break,
        }
    }
    // The edges that cross the top of each frame whose title lies along the flow: the point of
    // each across, at the rank of nodes next to the title.
    let mut crossing: Vec<Vec<Point>> = vec![Vec::new(); input.groups.len()];
    for (grp, list) in crossing.iter_mut().enumerate() {
        let Some((lo, hi)) = lay.spans[grp] else {
            continue;
        };
        let low = match input.title_side {
            TitleSide::AlongLow => true,
            TitleSide::AlongHigh => false,
            TitleSide::AcrossLow => continue,
        };
        for (e, items) in g.edge_items.iter().enumerate() {
            if g.flat[e].is_some() {
                continue;
            }
            let last = items.len() - 1;
            for (j, w) in items.windows(2).enumerate() {
                let (rp, rq) = (lay.items[w[0]].rank, lay.items[w[1]].rank);
                // The item at the rank of the title, the end of the edge it may be, and the
                // lane beside it.
                let (item, k, lane) = if low && rq == lo && rp + 1 == lo {
                    (w[1], (j + 1 == last).then_some(1), w[0])
                } else if !low && rp == hi && rq == hi + 1 {
                    (w[0], (j == 0).then_some(0), w[1])
                } else {
                    continue;
                };
                if !lay.chain_of(item).contains(&grp) {
                    continue;
                }
                let point = match k {
                    Some(k) if ports.ends[e][k] == End::Front => end[e][k],
                    Some(_) => Some(var[lane]),
                    None => Some(var[item]),
                };
                list.extend(point);
            }
        }
    }
    // The first place of a title across the top of its frame clear of the edges that cross it.
    let free = |x: &[f64], grp: usize| {
        let (Some(l), Some(r)) = (wall[grp][0], wall[grp][1]) else {
            return true;
        };
        let (l, r) = (x[l], x[r]);
        let (pad, gap) = (input.spacing.pad, input.spacing.edge);
        let tw = input.groups[grp].title.0;
        [l + pad, r - pad - tw, (l + r - tw) / 2.0]
            .iter()
            .any(|&s| {
                crossing[grp].iter().all(|p| {
                    let v = x[p.0] + p.1;
                    v <= l || v >= r || v <= s - gap - EPS || v >= s + tw + gap + EPS
                })
            })
    };
    let crowded: Vec<usize> = (0..input.groups.len())
        .filter(|&grp| !free(&x, grp))
        .collect();
    if !crowded.is_empty() {
        let mut grown = arcs.clone();
        for &grp in &crowded {
            let Some(l) = wall[grp][0] else { continue };
            let room =
                input.spacing.pad + input.groups[grp].title.0 + input.spacing.edge + 2.0 * EPS;
            for &p in &crossing[grp] {
                grown.push(fixed((l, 0.0), p, room));
            }
        }
        if let Some(wider) = simplex::solve(count, &grown) {
            x = wider;
        }
    }
    let value = |p: Point| x[p.0] + p.1;
    let port = (0..edges)
        .map(|e| [0, 1].map(|s| end[e][s].map_or(0.0, value)))
        .collect();
    Some(Placed {
        x: var.iter().map(|&p| value(p)).collect(),
        port,
        ends: ports.ends.clone(),
        boxes: boxes.iter().map(|&(l, h)| (value(l), value(h))).collect(),
        fans: fans.to_vec(),
        side_room: (0..edges).map(|e| side_room(g, ports, e)).collect(),
        walls: walls
            .iter()
            .map(|w| w.map(|(l, r)| (value(l), value(r))))
            .collect(),
        given: 0,
        forks: ports.forks.clone(),
        longer: Vec::new(),
    })
}
