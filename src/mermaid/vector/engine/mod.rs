//! A layout that fixes each quantity once, in this order, and never goes back.
//!
//! 1. The rank of each node, from the layered layout.
//! 2. The order in each rank, from the candidate orders of the layered layout and their
//!    neighbour swaps. Each candidate runs the steps after it and is scored.
//! 3. The ports: 1 port per edge on the side that faces the flow, sorted by what it joins.
//! 4. The positions across the flow, by the network simplex on the auxiliary graph of dot.
//! 5. The routes in the gaps between the ranks, then the length of each gap along the flow.
//!
//! A group is a frame: its borders are constraints of step 4, its padding and its title widen
//! the ranks it starts and ends on at step 5.

mod geom;
mod place;
mod route;
mod simplex;

use super::layered::{self, CORNER, Input, Kind, Layout, MIN_GAP, MIN_RUN, Orders, Output, Seg};

/// The score of a drawing, the lower the better: its crossings, a shared run counted as one,
/// then how many kinds of sides across the flow its placement gave up, then its edges of the
/// main path that do not run straight, then its long arrivals at a node that no edge leaves
/// that enter by the side facing the flow, then its corners, then the targets out of the order of their source, then
/// its area.
/// A drawing that gives up sides across the flow breaks L4, L5 or L7, and a main path that
/// bends breaks L4: such a drawing comes after every drawing with as many crossings that keeps
/// more of them.
/// The rule on those arrivals wins over the rule on corners.
type Score = ([usize; 6], f64);

/// What the steps after the order read from the ranks.
struct Graph<'a> {
    input: &'a Input,
    back: Vec<bool>,
    oriented: Vec<(usize, usize)>,
    flat: Vec<Option<bool>>,
    main: Vec<bool>,
    node_item: Vec<usize>,
    edge_items: Vec<Vec<usize>>,
}

/// Lays out `input`. `None` when it has no node.
pub(super) fn layout(input: &Input) -> Option<Output> {
    let (mut best, mut score) = best_order(input, None)?;
    // A drawing that crosses may set a leaf off the main path 1 rank further, so that its edges
    // pass beside the other targets of their sources.
    if score.0[0] > 0 {
        let n = input.nodes.len();
        let mut ins = vec![0usize; n];
        let mut outs = vec![0usize; n];
        for e in &input.edges {
            outs[e.from] += 1;
            ins[e.to] += 1;
        }
        for v in (0..n).filter(|&v| outs[v] == 0 && ins[v] >= 2) {
            let ends_main = input
                .edges
                .iter()
                .zip(&best.main)
                .any(|(e, &m)| m && e.to == v);
            if ends_main {
                continue;
            }
            if let Some((out, s)) = best_order(input, Some(v))
                && better(s, score)
            {
                best = out;
                score = s;
            }
        }
    }
    Some(best)
}

/// Whether edges `e` and `f` are of one kind and may merge: the same look, which holds their
/// colour, their line and their heads, and the same direction.
/// The main path is no role of its own.
fn same_kind(g: &Graph, e: usize, f: usize) -> bool {
    g.input.edges[e].look == g.input.edges[f].look && g.back[e] == g.back[f]
}

/// Whether score `a` beats score `b`.
fn better(a: Score, b: Score) -> bool {
    a.0 < b.0 || a.0 == b.0 && a.1 < b.1 * (1.0 - 1e-9)
}

/// The best drawing of `input` with leaf `push` set 1 rank further, and its score.
///
/// Every candidate order of the layered layout is drawn and scored.
/// Then every swap of 2 neighbouring nodes of a rank in the best one is tried, the ranks after
/// it ordered again when the swap adds crossings.
fn best_order(input: &Input, push: Option<usize>) -> Option<(Output, Score)> {
    let Orders {
        mut lay,
        back,
        oriented,
        flat,
        main,
        node_item,
        edge_items,
        candidates,
        ..
    } = layered::orders(input, push, false)?;
    let graph = Graph {
        input,
        back,
        oriented,
        flat,
        main,
        node_item,
        edge_items,
    };
    let mut best: Option<(Output, Score, Vec<Vec<usize>>)> = None;
    // A drawing whose side branches cross is drawn again with them out of the side that faces
    // the flow.
    // A drawing with long edges that close a cycle is drawn twice: they leave their sources by
    // sides across the flow, then by the sides that face the flow.
    let long_back = (0..input.edges.len()).any(|e| graph.back[e] && graph.edge_items[e].len() > 3);
    let fronts: &[bool] = if long_back { &[false, true] } else { &[false] };
    let consider = |lay: &Layout, best: &mut Option<(Output, Score, Vec<Vec<usize>>)>| {
        for &front in fronts {
            let mut from = 0;
            while let Some((out, given)) = draw(&graph, lay, from, front) {
                let s = score(&graph, lay, &out, given);
                if best.as_ref().is_none_or(|b| better(s, b.1)) {
                    *best = Some((out, s, lay.order.clone()));
                }
                if s.0[0] == 0 || given > 0 {
                    break;
                }
                from = 1;
            }
        }
    };
    for (_, order, _) in &candidates {
        lay.order = order.clone();
        consider(&lay, &mut best);
    }
    let order = best.as_ref()?.2.clone();
    lay.order = order.clone();
    let crossings = lay.crossings();
    let reference = disorder(&graph, &lay);
    for r in 0..order.len() {
        for p in 0..order[r].len().saturating_sub(1) {
            let (a, b) = (order[r][p], order[r][p + 1]);
            let node = |i: usize| matches!(lay.items[i].kind, Kind::Node(_));
            // 2 nodes of different groups keep their frames apart.
            if !node(a) || !node(b) || lay.items[a].group != lay.items[b].group {
                continue;
            }
            lay.order = order.clone();
            lay.order[r].swap(p, p + 1);
            if crowded(&lay, r) {
                continue;
            }
            if lay.crossings() > crossings {
                lay.sweep_from(r);
            }
            if lay.crossings() == crossings
                && disorder(&graph, &lay) <= reference
                && lay.order != order
            {
                consider(&lay, &mut best);
            }
        }
    }
    best.map(|b| (b.0, b.1))
}

/// Whether 2 side branches of 1 parent stand on the same side of it in rank `r`.
fn crowded(lay: &Layout, r: usize) -> bool {
    let at = |i: usize| lay.order[r].iter().position(|&j| j == i);
    lay.flat.iter().any(|f| {
        lay.flat.iter().any(|g| {
            f.0 == g.0 && f.1 != g.1 && {
                let side = |h: usize| at(h).zip(at(f.0)).map(|(x, y)| x > y);
                side(f.1).is_some() && side(f.1) == side(g.1)
            }
        })
    })
}

/// The pairs of targets of one node, and of sources of one node, that stand in a rank in the
/// reverse of their order in the source.
///
/// 2 edges out of 1 node are judged at the rank of the nearer target: the target there and the
/// bend of the other edge.
/// 2 edges into 1 node are judged at the rank of the nearer source.
fn disorder(g: &Graph, lay: &Layout) -> usize {
    let mut at = vec![0usize; lay.items.len()];
    for list in &lay.order {
        for (p, &i) in list.iter().enumerate() {
            at[i] = p;
        }
    }
    // The item of edge `e` in rank `r`.
    let item = |e: usize, r: usize| {
        g.edge_items[e]
            .iter()
            .copied()
            .find(|&i| lay.items[i].rank == r)
    };
    let edges = &g.input.edges;
    let mut count = 0;
    for (e, a) in edges.iter().enumerate() {
        for (f, b) in edges.iter().enumerate().skip(e + 1) {
            if g.back[e] || g.back[f] || g.flat[e].is_some() || g.flat[f].is_some() {
                continue;
            }
            let rank = |v: usize| lay.items[g.node_item[v]].rank;
            let pairs = [
                (a.from == b.from, rank(a.to).min(rank(b.to))),
                (a.to == b.to, rank(a.from).max(rank(b.from))),
            ];
            for (shared, r) in pairs {
                if !shared {
                    continue;
                }
                if let (Some(s), Some(t)) = (item(e, r), item(f, r))
                    && s != t
                    && at[s] > at[t]
                {
                    count += 1;
                }
            }
        }
    }
    count
}

/// The score of the drawing `out` of the order of `lay`.
///
/// The crossings count on the edges joined again under their labels: a label hides none.
fn score(g: &Graph, lay: &Layout, out: &Output, given: usize) -> Score {
    let joined: Vec<Vec<Seg>> = out
        .edges
        .iter()
        .map(|path| {
            path.iter()
                .enumerate()
                .map(|(k, &s)| match s {
                    Seg::Move(p) if k > 0 => Seg::Line(p),
                    s => s,
                })
                .collect()
        })
        .collect();
    let (_, corners, _) = layered::route_cost(&joined);
    let shared = layered::shared_runs(&joined, &|e, f| !same_kind(g, e, f));
    // 2 edges of a merge meet at its joins: they cross nowhere.
    let tip = |e: usize| match out.edges[e].last() {
        Some(Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p)) => Some(*p),
        None => None,
    };
    let merged = |e: usize, f: usize| {
        same_kind(g, e, f)
            && g.input.edges[e].to == g.input.edges[f].to
            && matches!((tip(e), tip(f)), (Some(a), Some(b)) if (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6)
    };
    let mut crossings = 0;
    for e in 0..joined.len() {
        for f in e + 1..joined.len() {
            if !merged(e, f) {
                crossings += layered::route_cost(&[joined[e].clone(), joined[f].clone()]).0;
            }
        }
    }
    // A long arrival enters by the side facing the flow when its path ends heading along the
    // flow.
    let leaves: Vec<bool> = (0..g.input.nodes.len())
        .map(|v| g.input.edges.iter().any(|e| e.from == v))
        .collect();
    let fronts = (0..g.input.edges.len())
        .filter(|&e| {
            let to = g.input.edges[e].to;
            let long = g.edge_items[e].len() > 3 && !g.back[e] && g.flat[e].is_none();
            let mut points = out.edges[e].iter().map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
            });
            let end = points.next_back();
            let before = points.next_back();
            long && !leaves[to]
                && matches!((before, end), (Some(a), Some(b)) if (b.1 - a.1).abs() > (b.0 - a.0).abs())
        })
        .count();
    // An edge of the main path runs straight when all its points stand at 1 place across.
    let bent = (0..g.input.edges.len())
        .filter(|&e| g.main[e] && g.flat[e].is_none())
        .filter(|&e| {
            let mut across = out.edges[e].iter().map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p.0,
            });
            let first = across.next().unwrap_or(0.0);
            across.any(|x| (x - first).abs() > geom::EPS)
        })
        .count();
    (
        [
            crossings + shared,
            given,
            bent,
            fronts,
            corners,
            disorder(g, lay),
        ],
        layered::drawn_area(g.input, out),
    )
}

/// The centring and the side ends that a drawing tries.
type Try<'a> = (
    (&'a [place::Spread], &'a [place::Longer]),
    &'a [place::Aside],
);

/// What a drawing costs when it tries its centring and side ends: its crossings and shared
/// runs, the kinds of sides it gave up, and its long arrivals at a node that no edge leaves by
/// the side that faces the flow.
type Cost = (usize, usize, usize);

/// Steps 3 to 5 on the order of `lay`, and how many kinds of sides across the flow its
/// placement gave up, `from` of them at least.
/// With `front`, the long edges that close a cycle leave their sources by the sides that face
/// the flow.
///
/// The fans whose arrivals the routes step into 1 shared run share their port at step 3: the
/// steps run again with them.
fn draw(g: &Graph, lay: &Layout, from: usize, front: bool) -> Option<(Output, usize)> {
    let placed = place::place(g, lay, &[], (&[], &[]), &[], from, front)?;
    let (out, fans) = route::route(g, lay, &placed);
    let (spread, longer) = spread(g, lay, &placed, &out);
    let aside = aside(g, lay, &placed, &fans, &spread);
    if fans.is_empty() && spread.is_empty() && aside.is_empty() {
        return Some((out, placed.given));
    }
    let again = |spread: (&[place::Spread], &[place::Longer]), aside: &[place::Aside]| {
        place::place(g, lay, &fans, spread, aside, from, front)
            .map(|p| (route::route(g, lay, &p).0, p.given))
    };
    // The centring and the sides that the nodes in place ask for hold unless they add
    // crossings, runs that 2 edges into different nodes share, sides given up or long arrivals
    // at a node that no edge leaves by the side that faces the flow.
    // The fuller drawing wins a tie.
    let cost = |d: &(Output, usize)| {
        let s = score(g, lay, &d.0, d.1);
        (s.0[0] + overlaps(g, &d.0), s.0[1], s.0[3])
    };
    let mut tries: Vec<Try> = vec![((&spread, &longer), &aside)];
    if !aside.is_empty() {
        tries.push(((&spread, &longer), &[]));
    }
    if !spread.is_empty() {
        tries.push(((&[], &[]), &aside));
    }
    let mut best: Option<(Cost, (Output, usize), Try)> = None;
    for (s, a) in tries {
        if let Some(d) = again(s, a) {
            let c = cost(&d);
            if best.as_ref().is_none_or(|b| c < b.0) {
                best = Some((c, d, (s, a)));
            }
        }
    }
    let Some((c, d, (s, a))) = best else {
        return Some((out, placed.given));
    };
    // The centring measured again, from the first places along the gaps of the drawing it
    // gave, holds when it differs, unless it costs more.
    let (next, grown) = if s.0.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        self::spread(g, lay, &placed, &d.0)
    };
    let differ = |a: &[(usize, usize, f64)], b: &[(usize, usize, f64)]| {
        a.len() != b.len()
            || a.iter().zip(b).any(|(x, y)| {
                x.0 != y.0 || x.1 != y.1 || (x.2 - y.2).abs() > geom::EPS * x.2.abs().max(1.0)
            })
    };
    let moved = differ(&next, s.0) || differ(&grown, s.1);
    if moved
        && let Some(d2) = again((&next, &grown), a)
        && cost(&d2) <= c
    {
        return Some(d2);
    }
    Some(d)
}

/// The nodes that stand centred between their 2 targets.
///
/// A node, not a decision, whose 2 departures reach 2 nodes next to each other in 1 rank, each
/// their only arrival, stands between them: when both are off the main path, or when it stands
/// centred between them with its main path.
/// Off the main path, they stand apart for 2 diagonals at the smallest multiple of 15 degrees
/// that keeps them apart, from the middle of its side to the middles of theirs.
/// With its main path, they stand as near as their separation allows.
/// The length along the flow comes from the drawing `out` of `placed`.
fn spread(
    g: &Graph,
    lay: &Layout,
    placed: &place::Placed,
    out: &Output,
) -> (Vec<place::Spread>, Vec<place::Longer>) {
    let input = g.input;
    let n = input.nodes.len();
    let short = |e: usize| g.flat[e].is_none() && g.edge_items[e].len() == 3;
    let arrivals = |w: usize| -> Vec<usize> {
        (0..g.edge_items.len())
            .filter(|&e| g.oriented[e].1 == w && g.flat[e].is_none())
            .collect()
    };
    let mut list = Vec::new();
    let mut longer = Vec::new();
    for p in 0..n {
        if input.nodes[p].outline == layered::Outline::Diamond {
            continue;
        }
        let mut kids: Vec<usize> = (0..g.edge_items.len())
            .filter(|&e| g.oriented[e].0 == p && g.flat[e].is_none())
            .collect();
        let off_main = |e: usize| !g.main[e] || placed.forks[p];
        if kids.len() != 2 || !kids.iter().all(|&e| short(e) && off_main(e) && !g.back[e]) {
            continue;
        }
        let item = |e: usize| g.node_item[g.oriented[e].1];
        let rank = &lay.order[lay.items[item(kids[0])].rank];
        let place = |e: usize| rank.iter().position(|&i| i == item(e));
        kids.sort_by_key(|&e| place(e));
        let (u0, u1) = (g.oriented[kids[0]].1, g.oriented[kids[1]].1);
        let (i0, i1) = (g.node_item[u0], g.node_item[u1]);
        let next = rank
            .iter()
            .position(|&i| i == i0)
            .is_some_and(|k| rank.get(k + 1) == Some(&i1));
        if u0 == u1 || !next || arrivals(u0) != [kids[0]] || arrivals(u1) != [kids[1]] {
            continue;
        }
        let half = lay.separation(i0, i1) / 2.0;
        let along = (out.nodes[u0].1 - out.along[u0] / 2.0) - (out.nodes[p].1 + out.along[p] / 2.0);
        // A node centred with its main path stands at the least distance that keeps its targets
        // apart.
        // Off the main path, when the targets are the sources of a pair into 1 box that holds
        // them further apart (D11), the gap after the node grows by up to 1 port gap for its
        // diagonals to reach their middles at a multiple of 15 degrees (D8).
        let tan = |k: usize| (k as f64 * 15f64).to_radians().tan();
        let need = pair_half(g, placed, out, u0, u1).filter(|&d| d > half + geom::EPS);
        let grown = need.and_then(|d| {
            (1..6).rev().find_map(|k| {
                let want = d / tan(k);
                (want >= along.abs() * (1.0 - geom::EPS)
                    && want <= along.abs() + MIN_GAP + geom::EPS)
                    .then_some((d, want))
            })
        });
        let found = if placed.forks[p] {
            Some(half)
        } else if let Some((d, want)) = grown {
            longer.push((p, u0, want));
            Some(d)
        } else {
            let least = need.unwrap_or(half);
            (1..6)
                .map(|k| along.abs() * tan(k))
                .find(|&d| d >= least - geom::EPS)
        };
        if let Some(d) = found {
            list.extend([(p, u0, -d), (p, u1, d)]);
        }
    }
    let more = gather(g, lay, placed, out, &list);
    list.extend(more);
    (list, longer)
}

/// The least half distance between the centres of 2 nodes next to each other for their pair
/// of diagonals into 1 box to keep a multiple of 15 degrees (D11): the length along the flow
/// at 15 degrees, plus the offset of the port of each source in the middle of the room that
/// its side leaves it toward the other source.
/// The room starts 1 port gap past the ports beyond it, each at least at its place in the even
/// spread of the side, and ends at the reach of the side.
/// `None` when the 2 nodes are not the sources of such a pair.
fn pair_half(g: &Graph, placed: &place::Placed, out: &Output, u0: usize, u1: usize) -> Option<f64> {
    let input = g.input;
    let edges = g.edge_items.len();
    let bare = |e: usize| {
        g.flat[e].is_none()
            && !g.back[e]
            && g.edge_items[e].len() == 3
            && input.edges[e].label.is_none()
    };
    let into = |u: usize, w: usize| (0..edges).find(|&e| g.oriented[e] == (u, w) && bare(e));
    let w = (0..input.nodes.len()).find(|&w| {
        let arrivals: Vec<usize> = (0..edges)
            .filter(|&e| g.oriented[e].1 == w && g.flat[e].is_none())
            .collect();
        arrivals.len() == 2
            && matches!((into(u0, w), into(u1, w)), (Some(a), Some(b))
                if arrivals.contains(&a) && arrivals.contains(&b) && same_kind(g, a, b))
    })?;
    let tan = 15f64.to_radians().tan();
    let mid = (placed.x[g.node_item[u0]] + placed.x[g.node_item[u1]]) / 2.0;
    let mut most = 0.0f64;
    for u in [u0, u1] {
        let e = into(u, w)?;
        let at = placed.x[g.node_item[u]];
        let sign = (mid - at).signum();
        let lo = input.nodes[u].lo;
        let reach = layered::side_reach(&input.nodes[u]);
        let mut side: Vec<usize> = (0..edges)
            .filter(|&f| g.oriented[f].0 == u && g.flat[f].is_none() && !g.back[f])
            .filter(|&f| matches!(placed.ends[f][0], place::End::Front))
            .collect();
        side.sort_by(|&a, &b| placed.port[a][0].total_cmp(&placed.port[b][0]));
        let k = side.iter().position(|&f| f == e)?;
        let count = side.len();
        let even = |j: usize| (-lo + 2.0 * lo * (j + 1) as f64 / (count + 1) as f64) * sign;
        let far: Vec<usize> = if sign > 0.0 {
            (0..k).collect()
        } else {
            (k + 1..count).collect()
        };
        let least = far
            .iter()
            .map(|&j| {
                ((placed.port[side[j]][0] - at) * sign)
                    .clamp(-reach, reach)
                    .max(even(j))
                    + MIN_GAP
            })
            .fold(-reach, f64::max);
        let along = (out.nodes[w].1 - out.along[w] / 2.0) - (out.nodes[u].1 + out.along[u] / 2.0);
        most = most.max(along.abs() * tan + (least + reach) / 2.0);
    }
    Some(most)
}

/// The sources of a fan into 1 node, short edges of one kind without a label, the sources next
/// to each other in their rank.
/// The node stands centred on them.
/// When an edge has a label or a source has other edges, the sources keep their places, and
/// with an odd count the middle one runs straight into the middle port.
///
/// 2 sources keep the distance the placement gave them, the node at their middle.
/// With an odd count, the middle source runs straight into the middle port.
/// Each other source, from the middle out, stands where a diagonal at the smallest multiple of
/// 15 degrees that keeps it apart from the source inside it reaches its port, from the middle of
/// its side.
fn gather(
    g: &Graph,
    lay: &Layout,
    placed: &place::Placed,
    out: &Output,
    known: &[place::Spread],
) -> Vec<place::Spread> {
    let input = g.input;
    let edges = g.edge_items.len();
    let mut list = Vec::new();
    for v in 0..input.nodes.len() {
        if input.nodes[v].outline == layered::Outline::Diamond {
            continue;
        }
        let mut into: Vec<usize> = (0..edges)
            .filter(|&e| g.oriented[e].1 == v && g.flat[e].is_none())
            .collect();
        let alone = |e: usize| {
            let u = g.oriented[e].0;
            (0..edges)
                .filter(|&f| g.oriented[f].0 == u || g.oriented[f].1 == u)
                .count()
                == 1
        };
        let fit = |e: usize| {
            !g.back[e]
                && g.edge_items[e].len() == 3
                && placed.ends[e] == [place::End::Front; 2]
                && same_kind(g, e, into[0])
        };
        // A sink that takes 2 long edges by its 2 sides across the flow, from 2 sources that a
        // node centres between them, stands at the middle of their lanes by that node.
        if let [a, b] = into[..]
            && let (place::End::Side(x), place::End::Side(y)) =
                (placed.ends[a][1], placed.ends[b][1])
            && x != y
            && !g.back[a]
            && !g.back[b]
        {
            let from = |e: usize| known.iter().find(|s| s.1 == g.oriented[e].0).copied();
            if let (Some(p), Some(q)) = (from(a), from(b))
                && p.0 == q.0
                && p.1 != q.1
            {
                list.push((p.0, v, (p.2 + q.2) / 2.0));
            }
            continue;
        }
        if into.len() < 2 || !into.iter().all(|&e| fit(e)) {
            continue;
        }
        let item = |e: usize| g.node_item[g.oriented[e].0];
        let rank = &lay.order[lay.items[item(into[0])].rank];
        let place = |e: usize| rank.iter().position(|&i| i == item(e));
        into.sort_by_key(|&e| place(e));
        let next = into.windows(2).all(|w| {
            place(w[0])
                .zip(place(w[1]))
                .is_some_and(|(a, b)| b == a + 1)
        });
        if !next {
            continue;
        }
        let m = into.len();
        let x = |e: usize| placed.x[item(e)];
        let at = placed.x[g.node_item[v]];
        let offset = |e: usize| placed.port[e][1] - at;
        // Sources with other edges keep their places: with an odd count, the middle one runs
        // straight into the middle port.
        let bare = into.iter().all(|&e| input.edges[e].label.is_none());
        if !bare || !into.iter().all(|&e| alone(e)) {
            if m % 2 == 1 {
                let c = into[m / 2];
                list.push((v, g.oriented[c].0, offset(c)));
                gather_busy(g, lay, placed, out, &into, v, &mut list);
            } else if m == 2 && bare {
                // A pair from 2 sources that a node centres between them stands at their
                // middle by that node.
                let from = |e: usize| known.iter().find(|s| s.1 == g.oriented[e].0).copied();
                if let (Some(a), Some(b)) = (from(into[0]), from(into[1]))
                    && a.0 == b.0
                {
                    list.push((a.0, v, (a.2 + b.2) / 2.0));
                }
            }
            continue;
        }
        if m == 2 {
            let (u0, u1) = (g.oriented[into[0]].0, g.oriented[into[1]].0);
            // 2 sources that a node centres between them already stand apart from it: the node
            // stands at their middle by that node.
            let from = |u: usize| known.iter().find(|s| s.1 == u).copied();
            match (from(u0), from(u1)) {
                (Some(a), Some(b)) if a.0 == b.0 => list.push((a.0, v, (a.2 + b.2) / 2.0)),
                _ => {
                    let half = (x(into[1]) - x(into[0])) / 2.0;
                    list.extend([(v, u0, -half), (v, u1, half)]);
                }
            }
            continue;
        }
        let u0 = g.oriented[into[0]].0;
        let along = (out.nodes[v].1 - out.along[v] / 2.0) - (out.nodes[u0].1 + out.along[u0] / 2.0);
        let least = |j: usize| lay.separation(item(into[j]), item(into[j + 1]));
        // The distance of a source that reaches its port by a diagonal at `k` times 15 degrees.
        let reach = |e: usize, k: usize, sign: f64| {
            offset(e) + sign * along.abs() * (k as f64 * 15f64).to_radians().tan()
        };
        // The lengths come from text measured in single precision: they compare relatively.
        let clear = |d: f64, least: f64| d >= least * (1.0 - geom::EPS);
        let c = m / 2;
        let mut d = vec![0.0; m];
        let mut ok = true;
        if m % 2 == 1 {
            d[c] = offset(into[c]);
        } else {
            // The 2 middle sources take the smallest multiple that keeps them apart.
            match (1..6).find(|&k| {
                clear(
                    reach(into[c], k, 1.0) - reach(into[c - 1], k, -1.0),
                    least(c - 1),
                )
            }) {
                Some(k) => {
                    d[c - 1] = reach(into[c - 1], k, -1.0);
                    d[c] = reach(into[c], k, 1.0);
                }
                None => ok = false,
            }
        }
        // Each source out from the middle takes the smallest multiple that keeps it apart from
        // the source inside it, and stands exactly that far when no multiple reaches further.
        let first = c + 1;
        for j in first..m {
            match (1..6)
                .map(|k| reach(into[j], k, 1.0))
                .find(|&x| clear(x - d[j - 1], least(j - 1)))
            {
                Some(x) => d[j] = x.max(d[j - 1] + least(j - 1)),
                None => ok = false,
            }
        }
        let last = if m % 2 == 1 { c } else { c - 1 };
        for j in (0..last).rev() {
            match (1..6)
                .map(|k| reach(into[j], k, -1.0))
                .find(|&x| clear(d[j + 1] - x, least(j)))
            {
                Some(x) => d[j] = x.min(d[j + 1] - least(j)),
                None => ok = false,
            }
        }
        if ok {
            for (j, &e) in into.iter().enumerate() {
                list.push((v, g.oriented[e].0, d[j]));
            }
        }
    }
    list
}

/// The sources of an odd fan `into` node `v`, with labels or other edges, around the middle one
/// that runs straight.
///
/// A source with other edges on its side stands, from the middle out, at least as far as the
/// placement put it.
/// It stands where a diagonal at the smallest multiple of 15 degrees reaches its port, from its
/// own port, apart from the source inside it.
/// A source alone on its side keeps its place: its port slides along its side.
fn gather_busy(
    g: &Graph,
    lay: &Layout,
    placed: &place::Placed,
    out: &Output,
    into: &[usize],
    v: usize,
    list: &mut Vec<place::Spread>,
) {
    let edges = g.edge_items.len();
    let item = |e: usize| g.node_item[g.oriented[e].0];
    let at = placed.x[g.node_item[v]];
    let u0 = g.oriented[into[0]].0;
    let along = (out.nodes[v].1 - out.along[v] / 2.0) - (out.nodes[u0].1 + out.along[u0] / 2.0);
    let side_alone = |e: usize| {
        let u = g.oriented[e].0;
        (0..edges)
            .filter(|&f| {
                g.flat[f].is_none()
                    && g.oriented[f].0 == u
                    && placed.ends[f][0] == place::End::Front
            })
            .count()
            == 1
    };
    let m = into.len();
    let c = m / 2;
    let mut d: Vec<f64> = into.iter().map(|&e| placed.x[item(e)] - at).collect();
    let mut fixed = vec![false; m];
    fixed[c] = true;
    let order: Vec<(usize, f64)> = (c + 1..m)
        .map(|j| (j, 1.0))
        .chain((0..c).rev().map(|j| (j, -1.0)))
        .collect();
    for (j, sign) in order {
        let e = into[j];
        if side_alone(e) {
            continue;
        }
        let inner = if sign > 0.0 { j - 1 } else { j + 1 };
        let least = lay.separation(item(into[j.min(inner)]), item(into[j.max(inner)]));
        let port = placed.port[e][1] - at;
        let own = placed.port[e][0] - placed.x[item(e)];
        let found = (1..6)
            .map(|k| port - own + sign * along.abs() * (k as f64 * 15f64).to_radians().tan())
            .find(|&x| {
                sign * (x - d[j]) >= -geom::EPS * least
                    && sign * (x - d[inner]) >= least * (1.0 - geom::EPS)
            });
        if let Some(x) = found {
            d[j] = x;
            fixed[j] = true;
        }
    }
    for (j, &e) in into.iter().enumerate() {
        if fixed[j] && j != c {
            list.push((v, g.oriented[e].0, d[j]));
        }
    }
}

/// The ends that take a side across the flow once the nodes stand in place: edge, end (0 at
/// its upper node, 1 at its lower one) and side (high or low).
///
/// A short edge whose bend stands inside a frame that does not hold 1 of its nodes meets that
/// node by the side that faces the bend: it turns once, outside the frame of that node.
/// An arrival, on an edge that closes no cycle, whose run into its target stands beyond a side
/// of it, by the half extent of the target, a corner, a run and its head, and whose source
/// stands on that side, enters by that side.
/// The bare arrivals of one kind at a node, a fan, keep the side that faces the flow, and so do the
/// edges of a node centred between its 2 targets.
fn aside(
    g: &Graph,
    lay: &Layout,
    placed: &place::Placed,
    fans: &[place::Fan],
    spread: &[place::Spread],
) -> Vec<place::Aside> {
    let input = g.input;
    let mut list = Vec::new();
    for e in 0..g.edge_items.len() {
        if g.flat[e].is_some() || g.back[e] {
            continue;
        }
        let (u, v) = g.oriented[e];
        // Arrivals with labels never merge: only bare ones of one kind form a fan.
        let bare = |f: usize| input.edges[f].label.is_none();
        let kin = bare(e)
            && (0..g.edge_items.len()).any(|f| {
                f != e
                    && g.oriented[f].1 == v
                    && g.flat[f].is_none()
                    && bare(f)
                    && same_kind(g, e, f)
            });
        let centred = spread
            .iter()
            .any(|s| s.0 == u && s.1 == v || s.0 == v && s.1 == u);
        if kin || centred || fans.iter().any(|f| f.1.contains(&e)) {
            continue;
        }
        let items = &g.edge_items[e];
        let (iu, iv) = (g.node_item[u], g.node_item[v]);
        if items.len() == 3 {
            let bend = items[1];
            let held = lay.chain_of(bend);
            let outside = |i: usize| held.iter().any(|grp| !lay.chain_of(i).contains(grp));
            let mut framed = false;
            for (k, i) in [(0, iu), (1, iv)] {
                if outside(i) && placed.ends[e][k] == place::End::Front {
                    list.push((e, k, placed.x[bend] > placed.x[i]));
                    framed = true;
                }
            }
            if framed {
                continue;
            }
        }
        if placed.ends[e][1] != place::End::Front {
            continue;
        }
        let at = placed.x[iv];
        // A short edge out of the side of its source that faces the flow runs out of its port,
        // any other along its lane.
        let run = if items.len() == 3 && placed.ends[e][0] == place::End::Front {
            placed.port[e][0]
        } else {
            placed.x[items[items.len() - 2]]
        };
        let dx = run - at;
        let source = placed.x[iu] - at;
        let room = input.nodes[v].lo + CORNER + MIN_RUN + input.edges[e].heads.1;
        if dx.abs() + geom::EPS >= room && source * dx > 0.0 {
            list.push((e, 1, dx > 0.0));
        }
    }
    list
}

/// The runs that 2 edges into different nodes share: they never merge.
fn overlaps(g: &Graph, out: &Output) -> usize {
    let joined: Vec<Vec<Seg>> = out
        .edges
        .iter()
        .map(|path| {
            path.iter()
                .enumerate()
                .map(|(k, &s)| match s {
                    Seg::Move(p) if k > 0 => Seg::Line(p),
                    s => s,
                })
                .collect()
        })
        .collect();
    let edges = &g.input.edges;
    layered::shared_runs(&joined, &|e, f| edges[e].to != edges[f].to)
}
