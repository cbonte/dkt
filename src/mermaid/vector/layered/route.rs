//! The ports and the routes of the edges, once the nodes have their places.

use super::*;

/// What the routes need of the layout: the input, the items, the ranks and the places.
pub(super) struct Router<'a> {
    pub(super) input: &'a Input,
    pub(super) lay: &'a Layout<'a>,
    pub(super) edge_items: &'a Vec<Vec<usize>>,
    pub(super) oriented: &'a Vec<(usize, usize)>,
    pub(super) flat: &'a Vec<Option<bool>>,
    pub(super) back: &'a Vec<bool>,
    /// Whether each edge carries the main path.
    pub(super) main: &'a Vec<bool>,
    /// The nodes whose long arrivals end as diagonals.
    pub(super) finish: &'a Vec<bool>,
    pub(super) node_item: &'a Vec<usize>,
    pub(super) ends: &'a Vec<Vec<(usize, bool)>>,
    pub(super) along_of: &'a Vec<f64>,
    pub(super) nodes: &'a Vec<P>,
    pub(super) pos: &'a Vec<f64>,
    pub(super) band: &'a Vec<f64>,
    pub(super) heads: &'a Vec<(f64, f64)>,
    pub(super) rank: &'a Vec<usize>,
    /// Where edges may bend between a rank and the next.
    pub(super) zone: &'a dyn Fn(usize) -> (f64, f64),
    /// Where an end of an edge aims across.
    pub(super) aim: &'a dyn Fn(usize, bool) -> f64,
    /// Filled with the nodes whose arrivals with labels stay square for lack of room between
    /// the labels.
    pub(super) cramped: &'a std::cell::RefCell<Vec<usize>>,
}

impl Router<'_> {
    /// The routes of the edges and the places of their labels, with the bends at `x` and the
    /// sides across the flow that the edges leave by and arrive by.
    ///
    /// The edges of `across` that leave by a side carry their label on that run, near the side.
    pub(super) fn routes(
        &self,
        x: &[f64],
        side_out: &[Option<f64>],
        side_in: &[Option<f64>],
        across: &[bool],
    ) -> Routes {
        let Router {
            input,
            lay,
            edge_items,
            oriented,
            flat,
            back,
            main,
            node_item,
            ends,
            along_of,
            nodes,
            pos,
            band,
            heads,
            rank,
            zone,
            aim: _,
            finish,
            cramped,
        } = *self;
        let mut x = x.to_vec();
        let mut side_out = side_out.to_vec();
        let side_in = side_in.to_vec();
        // An edge that would leave by a side and arrive by a side takes 1 turn instead: its lane
        // moves under its source, as near its middle as the ranks leave room and within the
        // reach of its side, when no other edge leaves there, and it arrives by the side.
        for (e, list) in edge_items.iter().enumerate() {
            let (Some(_), Some(sign)) = (side_out[e], side_in[e]) else {
                continue;
            };
            let inner = &list[1..list.len() - 1];
            if inner.is_empty() || inner.iter().any(|&i| (x[i] - x[inner[0]]).abs() > 0.05) {
                continue;
            }
            let (u, v) = oriented[e];
            let taken = ends[u]
                .iter()
                .any(|&(f, lower)| lower && f != e && side_out[f].is_none());
            let (lo, hi) = lay.span(&x, inner);
            let centre = x[node_item[u]];
            let to = centre.clamp(lo, hi.max(lo));
            let node = &input.nodes[v];
            let c = x[node_item[v]];
            let turn = (to - c) * sign + 1e-6 >= side_room(node, heads[e].1, back[e])
                && lay.clear(&x, rank[v], c + sign * node.lo, to, node_item[v]);
            let reach = (to - centre).abs() <= side_reach(&input.nodes[u]) + 1e-6;
            if !taken && turn && reach && lo <= hi + 1e-6 {
                for &i in inner {
                    x[i] = to;
                }
                side_out[e] = None;
            }
        }
        let (side_out, side_in) = (&side_out[..], &side_in[..]);
        let mut port = self.even_ports(side_out, side_in);
        let lateral = self.laterals(&x, side_out, side_in);
        // Whether the items `inner` of the lane of `e` fit at `to` across between their
        // neighbours, its sides across the flow still clear and long enough for a turn.
        let lane_fits = |x: &[f64], e: usize, inner: &[usize], to: f64| {
            let (u, v) = oriented[e];
            let side_ok = |w: usize, sign: Option<f64>, head: f64| {
                sign.is_none_or(|sign| {
                    let node = &input.nodes[w];
                    let c = x[node_item[w]];
                    (to - c) * sign + 1e-6 >= side_room(node, head, back[e])
                        && lay.clear(x, rank[w], c + sign * node.lo, to, node_item[w])
                })
            };
            side_ok(u, side_out[e], heads[e].0)
                && side_ok(v, side_in[e], heads[e].1)
                && lay.room(x, inner, to)
        };
        // A label never bends its lane.
        // A long edge whose lane steps off the height of the port it leaves runs at that height
        // when its bends fit there and its other end keeps its turns: into a side across the
        // flow, or a port at that height.
        // Its label then slides along the lane to a bend where it fits at that height.
        let mut label_at: Vec<Option<usize>> = edge_items
            .iter()
            .map(|list| list.iter().copied().find(|&i| lay.items[i].label))
            .collect();
        let sp = input.spacing;
        // Whether item `i` of rank `r` fits at `t` between its neighbours, `half` across on each
        // side of `t`, as a label when `label`.
        let fits_at = |x: &[f64], i: usize, t: f64, half: f64, label: bool| {
            let rank = &lay.order[lay.items[i].rank];
            let Some(p) = rank.iter().position(|&j| j == i) else {
                return false;
            };
            // A line or a label slid onto a lane keeps half an edge gap from a label or a bend, and
            // an edge gap and a half from a node.
            let gap = |j: usize| {
                if label && matches!(lay.items[j].kind, Kind::Node(_)) {
                    sp.edge * 1.5
                } else {
                    sp.edge / 2.0
                }
            };
            let left = p == 0 || {
                let j = rank[p - 1];
                x[j] + lay.items[j].hi + gap(j) <= t - half + 1e-6
            };
            let right = p + 1 >= rank.len() || {
                let j = rank[p + 1];
                t + half + gap(j) <= x[j] - lay.items[j].lo + 1e-6
            };
            left && right
        };
        for (e, list) in edge_items.iter().enumerate() {
            let Some(li) = label_at[e] else { continue };
            let inner = &list[1..list.len() - 1];
            let others: Vec<usize> = inner.iter().copied().filter(|&i| i != li).collect();
            if others.is_empty() {
                continue;
            }
            let (u, v) = oriented[e];
            if side_out[e].is_some() {
                continue;
            }
            let t = x[node_item[u]] + port[e].0;
            let end = match side_in[e] {
                Some(sign) => {
                    (t - x[node_item[v]]) * sign + 1e-6
                        >= side_room(&input.nodes[v], heads[e].1, back[e])
                }
                None => (x[node_item[v]] + port[e].1 - t).abs() < 0.05,
            };
            if !end
                || inner.iter().all(|&i| (x[i] - t).abs() < 0.05)
                || !inner.iter().all(|&i| fits_at(&x, i, t, 0.0, false))
            {
                continue;
            }
            let Some((across, along)) = input.edges[e].label else {
                continue;
            };
            // The bend of the lane that holds the label at that height, the nearest first.
            let mut slots: Vec<usize> = inner.to_vec();
            let rank_of = |i: usize| lay.items[i].rank;
            slots.sort_by_key(|&i| rank_of(i).abs_diff(rank_of(li)));
            let slot = slots.into_iter().find(|&i| {
                let r = rank_of(i);
                let room = band[r] + 1e-6 >= along;
                let free = fits_at(&x, i, t, across / 2.0, true);
                room && free
            });
            let Some(slot) = slot else { continue };
            for &i in inner {
                x[i] = t;
            }
            label_at[e] = Some(slot);
        }
        // The bends of a lane that steps between its own ranks line up on one of its levels,
        // the one nearest its target first, when its ranks leave room for it.
        for list in edge_items.iter() {
            let inner = &list[1..list.len() - 1];
            if inner.len() < 2 || inner.iter().all(|&i| (x[i] - x[inner[0]]).abs() <= 0.05) {
                continue;
            }
            let levels: Vec<f64> = inner.iter().rev().map(|&i| x[i]).collect();
            if let Some(to) = levels.into_iter().find(|&to| lay.room(&x, inner, to)) {
                for &i in inner {
                    x[i] = to;
                }
            }
        }
        // A lane moves onto the port it reaches, or leaves, when its ranks leave room for it.
        for (e, list) in edge_items.iter().enumerate() {
            let inner = &list[1..list.len() - 1];
            if inner.is_empty() || inner.iter().any(|&i| (x[i] - x[inner[0]]).abs() > 0.05) {
                continue;
            }
            let (u, v) = oriented[e];
            let to = if side_in[e].is_none() {
                x[node_item[v]] + port[e].1
            } else if side_out[e].is_none() {
                x[node_item[u]] + port[e].0
            } else {
                continue;
            };
            if (to - x[inner[0]]).abs() < 0.05 {
                continue;
            }
            if lane_fits(&x, e, inner, to) {
                for &i in inner {
                    x[i] = to;
                }
            }
        }
        // A lane that turns into sides across the flow keeps whole corners at both ends: it moves
        // out until each turn meets its side or head, or leaves a run of `MIN_RUN` before it,
        // when its ranks leave room for it.
        for (e, list) in edge_items.iter().enumerate() {
            let inner = &list[1..list.len() - 1];
            if inner.is_empty()
                || side_out[e].is_none() && side_in[e].is_none()
                || inner.iter().any(|&i| (x[i] - x[inner[0]]).abs() > 0.05)
            {
                continue;
            }
            let (u, v) = oriented[e];
            let lane = x[inner[0]];
            let ends = [
                (side_out[e], u, lateral[e].0, heads[e].0),
                (side_in[e], v, lateral[e].1, heads[e].1),
            ];
            let mut to = lane;
            for (sign, w, along, head) in ends {
                let Some(sign) = sign else { continue };
                let node = &input.nodes[w];
                let side = x[node_item[w]] + sign * side_across(node, along_of[w], along);
                let run = (lane - side) * sign - head - CORNER;
                if run > 0.05 && run < MIN_RUN - 0.05 {
                    let out = side + sign * (head + CORNER + MIN_RUN);
                    to = if sign > 0.0 { to.max(out) } else { to.min(out) };
                }
            }
            if (to - lane).abs() > 0.05 && lane_fits(&x, e, inner, to) {
                for &i in inner {
                    x[i] = to;
                }
            }
        }
        // A port moves onto the position across of what its edge meets next, so that the edge
        // runs straight, when its side leaves room for it: the ports keep their order and 1 gap
        // between them, and stay in the reach of the side.
        let hard = |i: usize| lay.items[i].label || band[lay.items[i].rank] > 0.0;
        // The ports of a side stand at equal intervals along it, a port alone at its middle.
        // A port off a fan leaves that place only for its edge to run straight.
        // A decision keeps its vertices, and arrivals that share a lane share the middle.
        let decision = |w: usize| input.nodes[w].outline == Outline::Diamond;
        let even: std::collections::BTreeSet<(usize, bool)> = (0..edge_items.len())
            .filter(|&e| flat[e].is_none() && !back[e])
            .flat_map(|e| {
                let (u, v) = oriented[e];
                let out = side_out[e].is_none() && !decision(u);
                let into = side_in[e].is_none() && !decision(v) && !lay.shares(node_item[v]);
                [(out, (e, true)), (into, (e, false))]
            })
            .filter_map(|(on, end)| on.then_some(end))
            .collect();
        // The ends of a fan never leave their places.
        let fan: std::collections::BTreeSet<(usize, bool)> = even
            .iter()
            .copied()
            .filter(|&(e, leaving)| {
                let (u, v) = oriented[e];
                if leaving {
                    lay.merges(node_item[u], false)
                } else {
                    lay.merges(node_item[v], true)
                }
            })
            .collect();
        // The moves that bring the port of `e` at its upper or lower node to `to`: the ports
        // beyond it on its side give way when their edges do not run straight yet.
        // A port keeps its place in the even spread of its side, unless `free`: then it moves so
        // that its edge runs straight.
        let shift_as = |port: &[(f64, f64)],
                        fixed: &std::collections::BTreeSet<(usize, bool)>,
                        e: usize,
                        leaving: bool,
                        to: f64,
                        free: bool|
         -> Option<Vec<(usize, f64)>> {
            let even = |end: &(usize, bool)| fan.contains(end) || !free && even.contains(end);
            let v = if leaving {
                oriented[e].0
            } else {
                oriented[e].1
            };
            let room = port_room(&input.nodes[v]);
            let of = |f: usize| if leaving { port[f].0 } else { port[f].1 };
            let mut side: Vec<usize> = ends[v]
                .iter()
                .filter(|&&(f, lower)| {
                    lower == leaving
                        && if lower {
                            side_out[f].is_none()
                        } else {
                            side_in[f].is_none()
                        }
                })
                .map(|&(f, _)| f)
                .collect();
            if to.abs() > room + 1e-6 || even(&(e, leaving)) && (to - of(e)).abs() > 0.05 {
                return None;
            }
            side.sort_by(|&f, &g| of(f).total_cmp(&of(g)).then(f.cmp(&g)));
            let k = side.iter().position(|&f| f == e)?;
            let mut moves = vec![(e, to)];
            // Up the side, then down: each port at least 1 gap past the one before it.
            let mut at = to;
            for &f in &side[k + 1..] {
                let want = of(f).max(at + MIN_GAP);
                if want > of(f) + 0.05
                    && (fixed.contains(&(f, leaving)) || even(&(f, leaving)) || want > room)
                {
                    return None;
                }
                moves.push((f, want));
                at = want;
            }
            at = to;
            for &f in side[..k].iter().rev() {
                let want = of(f).min(at - MIN_GAP);
                if want < of(f) - 0.05
                    && (fixed.contains(&(f, leaving)) || even(&(f, leaving)) || want < -room)
                {
                    return None;
                }
                moves.push((f, want));
                at = want;
            }
            Some(moves)
        };
        let shift = |port: &[(f64, f64)],
                     fixed: &std::collections::BTreeSet<(usize, bool)>,
                     e: usize,
                     leaving: bool,
                     to: f64| shift_as(port, fixed, e, leaving, to, false);
        let slide = |port: &[(f64, f64)],
                     fixed: &std::collections::BTreeSet<(usize, bool)>,
                     e: usize,
                     leaving: bool,
                     to: f64| shift_as(port, fixed, e, leaving, to, true);
        let apply = |port: &mut [(f64, f64)], moves: &[(usize, f64)], leaving: bool| {
            for &(f, to) in moves {
                if leaving {
                    port[f].0 = to;
                } else {
                    port[f].1 = to;
                }
            }
        };
        // Where an end of an edge goes next across: its first hard bend, or the other end.
        let next = |port: &[(f64, f64)], x: &[f64], e: usize, leaving: bool| -> f64 {
            let list = &edge_items[e];
            let (u, v) = oriented[e];
            let inner = &list[1..list.len() - 1];
            if leaving {
                match inner.iter().copied().find(|&i| hard(i)) {
                    Some(i) => x[i],
                    None if side_in[e].is_none() => x[node_item[v]] + port[e].1,
                    None => x[inner[inner.len() - 1]],
                }
            } else {
                match inner.iter().rev().copied().find(|&i| hard(i)) {
                    Some(i) => x[i],
                    None if side_out[e].is_none() => x[node_item[u]] + port[e].0,
                    None => x[inner[0]],
                }
            }
        };
        // The ends that already meet what comes next stay where they are.
        let mut fixed = std::collections::BTreeSet::new();
        for e in (0..edge_items.len()).filter(|&e| flat[e].is_none()) {
            let (u, v) = oriented[e];
            if side_out[e].is_none()
                && (x[node_item[u]] + port[e].0 - next(&port, &x, e, true)).abs() < 0.05
            {
                fixed.insert((e, true));
            }
            if side_in[e].is_none()
                && (x[node_item[v]] + port[e].1 - next(&port, &x, e, false)).abs() < 0.05
            {
                fixed.insert((e, false));
            }
        }
        for _ in 0..2 {
            for (e, list) in edge_items.iter().enumerate() {
                if flat[e].is_some() {
                    continue;
                }
                let (u, v) = oriented[e];
                let (xu, xv) = (x[node_item[u]], x[node_item[v]]);
                let inner = &list[1..list.len() - 1];
                // An arrival of a fan is made straight by the place of its source, never by
                // moving the port of a source that it leaves alone.
                let held = !back[e]
                    && lay.merges(node_item[v], true)
                    && !lay.shares(node_item[v])
                    && ends[u]
                        .iter()
                        .filter(|&&(f, lower)| lower && side_out[f].is_none())
                        .count()
                        == 1;
                // A straight lane between 2 ports along the flow: the ports and the lane take
                // one position across, the first of the lane, the start, the end or halfway
                // that all 3 can reach.
                let uniform = inner.iter().all(|&i| (x[i] - x[inner[0]]).abs() < 0.05);
                if uniform && side_out[e].is_none() && side_in[e].is_none() {
                    let (a, b) = (xu + port[e].0, xv + port[e].1);
                    let lane_now = inner.first().map(|&i| x[i]);
                    let straight =
                        (a - b).abs() < 0.05 && lane_now.is_none_or(|l| (l - a).abs() < 0.05);
                    if straight {
                        continue;
                    }
                    let mut options = vec![a, b, (a + b) / 2.0];
                    if let Some(l) = lane_now {
                        options.insert(0, l);
                    }
                    for c in options {
                        let start = if (c - a).abs() < 0.05 {
                            Some(Vec::new())
                        } else if held {
                            None
                        } else {
                            slide(&port, &fixed, e, true, c - xu)
                        };
                        let end = if (c - b).abs() < 0.05 {
                            Some(Vec::new())
                        } else {
                            slide(&port, &fixed, e, false, c - xv)
                        };
                        let lane = lane_now
                            .is_none_or(|l| (l - c).abs() < 0.05 || lane_fits(&x, e, inner, c));
                        if let (Some(start), Some(end), true) = (start, end, lane) {
                            apply(&mut port, &start, true);
                            apply(&mut port, &end, false);
                            port[e] = (c - xu, c - xv);
                            for &i in inner {
                                x[i] = c;
                            }
                            fixed.insert((e, true));
                            fixed.insert((e, false));
                            break;
                        }
                    }
                    continue;
                }
                for leaving in [true, false] {
                    let lateral = if leaving { side_out[e] } else { side_in[e] };
                    if lateral.is_some() || leaving && held {
                        continue;
                    }
                    let (centre, now) = if leaving {
                        (xu, xu + port[e].0)
                    } else {
                        (xv, xv + port[e].1)
                    };
                    let to = next(&port, &x, e, leaving);
                    if (to - now).abs() > 0.05
                        && let Some(moves) = slide(&port, &fixed, e, leaving, to - centre)
                    {
                        apply(&mut port, &moves, leaving);
                        fixed.insert((e, leaving));
                    }
                }
            }
        }
        // Arrivals of one kind on one side along the flow share a port: an edge that steps
        // joins the port of an edge of its kind that arrives straight, the nearest, when their
        // sources do not lie on both sides of that port.
        // No other port lies between, unless its edge joins the same port.
        // A decision takes its arrivals at its vertex: there the kind is the line, the heads and
        // the direction, whatever the role on the main path.
        let mut joined = std::collections::BTreeSet::new();
        for (v, at) in ends.iter().enumerate() {
            let vertex = input.nodes[v].outline == Outline::Diamond;
            let side: Vec<usize> = at
                .iter()
                .filter(|&&(e, lower)| !lower && side_in[e].is_none())
                .map(|&(e, _)| e)
                .collect();
            // A fan of its own lanes draws each edge apart, straight or as a diagonal.
            if lay.merges(node_item[v], true) && !lay.shares(node_item[v]) {
                continue;
            }
            let forward: Vec<usize> = side.iter().copied().filter(|&e| !back[e]).collect();
            let xv = x[node_item[v]];
            let straight = |port: &[(f64, f64)], f: usize| {
                (next(port, &x, f, false) - xv - port[f].1).abs() < 0.05
            };
            // Each edge that steps, with the edge whose port it would join.
            let mut joins: Vec<(usize, usize)> = Vec::new();
            for &e in &forward {
                if straight(&port, e) {
                    continue;
                }
                let from = next(&port, &x, e, false);
                let join = forward
                    .iter()
                    .copied()
                    .filter(|&f| {
                        f != e
                            && (same_kind(input, main, back, e, f)
                                || vertex
                                    && input.edges[e].look == input.edges[f].look
                                    && input.edges[e].said == input.edges[f].said
                                    && back[e] == back[f])
                    })
                    .filter(|&f| straight(&port, f))
                    .filter(|&f| {
                        let at = xv + port[f].1;
                        let side = |g: usize| x[node_item[oriented[g].0]] - at;
                        side(e) * side(f) >= -1e-6 || side(f).abs() < 0.5
                    })
                    .min_by(|&f, &g| {
                        let d = |h: usize| (xv + port[h].1 - from).abs();
                        d(f).total_cmp(&d(g)).then(f.cmp(&g))
                    });
                if let Some(f) = join {
                    joins.push((e, f));
                }
            }
            let mut moved: Vec<(usize, f64)> = Vec::new();
            for &(e, f) in &joins {
                let from = next(&port, &x, e, false);
                let to = port[f].1;
                let (lo, hi) = ((from - xv).min(to), (from - xv).max(to));
                let between = side.iter().any(|&g| {
                    g != e
                        && !joins.contains(&(g, f))
                        && (port[g].1 - to).abs() >= 0.05
                        && port[g].1 > lo + 0.05
                        && port[g].1 < hi - 0.05
                });
                if !between {
                    moved.push((e, to));
                }
            }
            for (e, to) in moved {
                port[e].1 = to;
                joined.insert(e);
            }
        }
        // A fan that leaves a node is square when one of its edges must step: a side, or a
        // target whose arrivals share a lane or a port.
        // Its edges then all step from their own ports.
        let mut square_fans = std::collections::BTreeSet::new();
        for (u, at) in ends.iter().enumerate() {
            if !lay.merges(node_item[u], false) {
                continue;
            }
            let fan: Vec<usize> = at
                .iter()
                .filter(|&&(f, lower)| lower && !back[f])
                .map(|&(f, _)| f)
                .collect();
            let steps = |f: usize| {
                side_out[f].is_some()
                    || side_in[f].is_some()
                    || lay.shares(node_item[oriented[f].1])
                    || joined.contains(&f)
            };
            if !fan.iter().any(|&f| steps(f)) {
                continue;
            }
            square_fans.insert(u);
        }
        // A step between 2 neighbouring ranks of nodes too short across for 2 corners and a run,
        // or cramped along the flow, becomes a straight diagonal between its ports.
        // A port moves only to make the edge straight, the side order and gaps kept.
        for e in (0..edge_items.len()).filter(|&e| flat[e].is_none()) {
            let list = &edge_items[e];
            if list.len() != 3 || side_out[e].is_some() || side_in[e].is_some() {
                continue;
            }
            let (u, v) = oriented[e];
            // A node centred between its 2 targets joins the middles of their sides.
            if lay.centred.borrow().contains(&u) {
                port[e] = (0.0, 0.0);
                fixed.insert((e, true));
                fixed.insert((e, false));
                continue;
            }
            // An arrival of the fan of a decision reaches its own place on a face.
            let decision = lay.decision_fan(node_item[v]);
            if let Some(k) = decision.iter().position(|&(d, _)| d == list[1]) {
                port[e].1 = Layout::face_port(decision.len(), k, input.nodes[v].lo);
                fixed.insert((e, true));
                fixed.insert((e, false));
                continue;
            }
            // Arrivals that share a lane or a port keep square steps into it.
            if lay.shares(node_item[v]) || joined.contains(&e) || square_fans.contains(&u) {
                continue;
            }
            let (xu, xv) = (x[node_item[u]], x[node_item[v]]);
            let offset = xv + port[e].1 - xu - port[e].0;
            // A forward step without a label is cramped when the gaps it turns in cannot hold 2
            // corners, 2 runs and its heads.
            let mid = list[1];
            let height = zone(lay.items[mid].rank).1 - zone(rank[u]).0;
            let cramped = !back[e]
                && !lay.items[mid].label
                && height < 2.0 * CORNER + 2.0 * MIN_RUN + heads[e].0 + heads[e].1;
            // The edges of a fan between 2 neighbouring ranks are straight or diagonal.
            let fan = !back[e]
                && (lay.merges(node_item[u], false)
                    || lay.merges(node_item[v], true)
                    || !lay.decision_fan(node_item[v]).is_empty());
            if offset.abs() < 0.05 || offset.abs() >= 2.0 * CORNER + MIN_RUN && !cramped && !fan {
                continue;
            }
            let sign = offset.signum();
            let mut done = false;
            // An edge of a fan that leaves a node keeps its own port at its source, and its
            // diagonal moves the port at its target.
            if even.contains(&(e, true)) {
                fixed.insert((e, true));
                fixed.insert((e, false));
                done = true;
            }
            // An arrival alone on its side keeps the middle: its upper port moves first.
            let arrivals: Vec<usize> = ends[v]
                .iter()
                .filter(|&&(f, lower)| !lower && side_in[f].is_none())
                .map(|&(f, _)| f)
                .collect();
            let alone = arrivals.len() == 1;
            let order: &[bool] = if alone {
                &[true, false]
            } else {
                &[false, true]
            };
            // The upper port stays and the lower one moves in line with it, then the other way.
            if !done {
                for &leaving in order {
                    let (end, to) = if leaving {
                        (true, xv + port[e].1 - xu)
                    } else {
                        (false, xu + port[e].0 - xv)
                    };
                    if let Some(moves) = shift(&port, &fixed, e, end, to) {
                        apply(&mut port, &moves, end);
                        fixed.insert((e, true));
                        fixed.insert((e, false));
                        done = true;
                        break;
                    }
                }
            }
            // A step that no diagonal fits makes room for 2 whole corners and a run: its lower
            // port moves out, else its upper one.
            if !done && offset.abs() < 2.0 * CORNER + MIN_RUN {
                let wide = sign * (2.0 * CORNER + MIN_RUN);
                for (end, to) in [
                    (false, xu + port[e].0 + wide - xv),
                    (true, xv + port[e].1 - wide - xu),
                ] {
                    if let Some(moves) = shift(&port, &fixed, e, end, to) {
                        apply(&mut port, &moves, end);
                        fixed.insert((e, true));
                        fixed.insert((e, false));
                        break;
                    }
                }
            }
        }
        // Diagonals of one kind that converge on a side along the flow merge: each bends with a
        // rounded corner into one run along the flow, which ends in one head.
        // The run keeps `MIN_RUN` beside the head.
        let mut merge: Vec<Option<f64>> = vec![None; input.edges.len()];
        for (v, at) in ends.iter().enumerate() {
            if lay.merges(node_item[v], true) {
                continue;
            }
            let arriving: Vec<usize> = at
                .iter()
                .filter(|&&(e, lower)| {
                    !lower
                        && side_in[e].is_none()
                        && side_out[e].is_none()
                        && !back[e]
                        && edge_items[e].len() == 3
                        && !lay.items[edge_items[e][1]].label
                })
                .map(|&(e, _)| e)
                .collect();
            let mut done: Vec<usize> = Vec::new();
            for &e in &arriving {
                if done.contains(&e) {
                    continue;
                }
                let group: Vec<usize> = arriving
                    .iter()
                    .copied()
                    .filter(|&f| same_kind(input, main, back, e, f))
                    .collect();
                done.extend(&group);
                let xv = x[node_item[v]];
                let source = |f: usize| x[node_item[oriented[f].0]] + port[f].0;
                let diagonal = |f: usize| (source(f) - xv - port[f].1).abs() >= 0.05;
                if group.iter().filter(|&&f| diagonal(f)).count() < 2 {
                    continue;
                }
                // The shared port: the one an edge already reaches straight, else the middle.
                let to = group
                    .iter()
                    .copied()
                    .find(|&f| !diagonal(f))
                    .map_or(0.0, |f| port[f].1);
                let nv = &input.nodes[v];
                let end = nodes[v].1 - reach(nv.outline, 2.0 * nv.lo, along_of[v], to);
                // Each diagonal leaves its port where it stands and bends into the shared run.
                let mut angles: Vec<(usize, f64)> = Vec::new();
                for &f in group.iter().filter(|&&f| diagonal(f)) {
                    let u = oriented[f].0;
                    let nu = &input.nodes[u];
                    let start = nodes[u].1 + reach(nu.outline, 2.0 * nu.lo, along_of[u], port[f].0);
                    let room = end - MIN_RUN - heads[f].1 - start;
                    let Some(angle) = steepest_turn((xv + to - source(f)).abs(), room) else {
                        angles.clear();
                        break;
                    };
                    angles.push((f, angle));
                }
                if angles.is_empty() {
                    continue;
                }
                for &(f, angle) in &angles {
                    port[f].1 = to;
                    merge[f] = Some(angle);
                    fixed.insert((f, true));
                    fixed.insert((f, false));
                }
                for &f in group.iter().filter(|&&f| merge[f].is_none()) {
                    port[f].1 = to;
                }
            }
        }
        // The height of the run across of each square step, by edge and step.
        let mut tracks: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        // The square steps of the first pass: edge, step, start, end, top and bottom of the gap.
        let mut steps: Vec<Step> = Vec::new();
        let mut edges = Vec::new();
        let mut labels = Vec::new();
        // The straight diagonals that may replace square routes, with their labels.
        let mut diagonals: Vec<(usize, Vec<Seg>, Option<P>)> = Vec::new();
        for pass in 0..2 {
            edges = Vec::with_capacity(input.edges.len());
            labels = Vec::with_capacity(input.edges.len());
            for (e, list) in edge_items.iter().enumerate() {
                let (u, v) = oriented[e];
                // The edge of a side branch and an edge back between the same 2 nodes run
                // parallel, on either side of the centre.
                let pair = |f: usize| {
                    let (a, b) = (input.edges[f].from, input.edges[f].to);
                    (a.min(b), a.max(b))
                };
                let twin = (0..input.edges.len()).find(|&g| {
                    g != e && pair(g) == pair(e) && (flat[g].is_some() || flat[e].is_some())
                });
                let shift = |a: usize, b: usize| twin_shift(input, a, b);
                if let (Some(g), None) = (twin, flat[e]) {
                    // The edge back beside a side branch, from the branch to its parent.
                    let (s, t) = (input.edges[e].from, input.edges[e].to);
                    let sign = if nodes[t].0 > nodes[s].0 { 1.0 } else { -1.0 };
                    let y = nodes[t].1 + shift(s, t);
                    let from = nodes[s].0 + sign * input.nodes[s].lo;
                    let to =
                        nodes[t].0 - sign * side_across(&input.nodes[t], along_of[t], shift(s, t));
                    let mut segs = vec![Seg::Move((from, y))];
                    let mut label = None;
                    if let Some((across, _)) = input.edges[e].label {
                        let mid = (from + to) / 2.0;
                        segs.push(Seg::Line((mid - sign * across / 2.0, y)));
                        segs.push(Seg::Move((mid + sign * across / 2.0, y)));
                        label = Some((mid, y));
                    }
                    segs.push(Seg::Line((to, y)));
                    let _ = g;
                    edges.push(clean(segs));
                    labels.push(label);
                    continue;
                }
                if flat[e].is_some() {
                    // A side branch: straight across from the side of its parent to the facing side
                    // of the branch, the label on the line.
                    let sign = if nodes[v].0 > nodes[u].0 { 1.0 } else { -1.0 };
                    let dy = twin.map_or(0.0, |_| shift(u, v));
                    let y = nodes[u].1 - dy;
                    let from = nodes[u].0 + sign * side_across(&input.nodes[u], along_of[u], dy);
                    let to = nodes[v].0 - sign * input.nodes[v].lo;
                    let mut segs = vec![Seg::Move((from, y))];
                    let mut label = None;
                    if let Some((across, _)) = input.edges[e].label {
                        // The label sits between the borders of the groups that hold one end
                        // alone when it fits there, else between the 2 ends.
                        let (cu, cv) = (lay.chain_of(list[0]), lay.chain_of(list[1]));
                        let facing = |chain: &[usize], other: &[usize], right: bool, end: f64| {
                            chain
                                .iter()
                                .rev()
                                .find(|g| !other.contains(g))
                                .and_then(|&g| lay.border(g, right))
                                .map_or(end, |b| x[b])
                        };
                        let a = facing(cu, cv, sign > 0.0, from);
                        let b = facing(cv, cu, sign < 0.0, to);
                        let cut = across / 2.0;
                        // A label that the borders leave no room for sits between the 2 ends.
                        let mid = if (b - a).abs() >= across {
                            (a + b) / 2.0
                        } else {
                            (from + to) / 2.0
                        };
                        segs.push(Seg::Line((mid - sign * cut, y)));
                        segs.push(Seg::Move((mid + sign * cut, y)));
                        label = Some((mid, y));
                    }
                    segs.push(Seg::Line((to, y)));
                    edges.push(clean(segs));
                    labels.push(label);
                    continue;
                }
                let nu = &input.nodes[u];
                let nv = &input.nodes[v];
                let (ux, vx) = (nodes[u].0 + port[e].0, nodes[v].0 + port[e].1);
                let start = (
                    ux,
                    nodes[u].1 + reach(nu.outline, 2.0 * nu.lo, along_of[u], port[e].0),
                );
                let end = (
                    vx,
                    nodes[v].1 - reach(nv.outline, 2.0 * nv.lo, along_of[v], port[e].1),
                );
                let mut segs = vec![Seg::Move(start)];
                let mut at = start;
                let mut label = None;
                if let Some(sign) = side_out[e] {
                    // Out of the side, one rounded turn, then down the lane.
                    let lane = x[list[1]];
                    let y = nodes[u].1 + lateral[e].0;
                    let from_x = nodes[u].0 + sign * side_across(nu, along_of[u], lateral[e].0);
                    let r = CORNER;
                    segs = vec![Seg::Move((from_x, y))];
                    if across[e]
                        && !back[e]
                        && let Some(&i) = list.iter().find(|&&i| lay.items[i].label)
                    {
                        // The label near the side, a run of `MIN_RUN` and the head before it.
                        let half = (lay.items[i].lo + lay.items[i].hi) / 2.0;
                        let near = from_x + sign * (heads[e].0 + MIN_RUN);
                        let mid = near + sign * half;
                        segs.push(Seg::Line((near, y)));
                        segs.push(Seg::Move((mid + sign * half, y)));
                        label = Some((mid, y));
                    }
                    segs.extend([
                        Seg::Line((lane - sign * r, y)),
                        Seg::Curve(
                            (lane - sign * r * (1.0 - ARC), y),
                            (lane, y + r * (1.0 - ARC)),
                            (lane, y + r),
                        ),
                    ]);
                    at = (lane, y + r);
                }
                // The rank of the band that the path last left.
                let mut from = rank[u];
                for (k, &i) in list.iter().enumerate().skip(1) {
                    let item = &lay.items[i];
                    let r = item.rank;
                    let last = k == list.len() - 1;
                    // A label carried across leaves its item a plain bend.
                    let on_side = if back[e] {
                        side_in[e].is_some()
                    } else {
                        side_out[e].is_some()
                    };
                    let labelled = label_at[e] == Some(i) && !(across[e] && on_side);
                    // A bend in a band that holds no label nor node is not a point the path must go
                    // through: one curve joins the bands around it.
                    let lane_end = side_in[e].is_some() && k == list.len() - 2;
                    let lane_start = side_out[e].is_some() && k == 1;
                    if !last && !labelled && band[r] <= 0.0 && !lane_end && !lane_start {
                        continue;
                    }
                    if last && let Some(sign) = side_in[e] {
                        // Down the lane, one rounded turn, then into the side.
                        let y = nodes[v].1 + lateral[e].1;
                        let to_x = nodes[v].0 + sign * side_across(nv, along_of[v], lateral[e].1);
                        let r = CORNER;
                        segs.push(Seg::Line((at.0, y - r)));
                        segs.push(Seg::Curve(
                            (at.0, y - r * (1.0 - ARC)),
                            (at.0 - sign * r * (1.0 - ARC), y),
                            (at.0 - sign * r, y),
                        ));
                        // An edge that closes a cycle carries its label on that run, near the
                        // side it leaves: the label, then a run and the head before the side.
                        if across[e]
                            && back[e]
                            && let Some(&j) = list.iter().find(|&&j| lay.items[j].label)
                        {
                            let half = (lay.items[j].lo + lay.items[j].hi) / 2.0;
                            let near = to_x + sign * (heads[e].1 + MIN_RUN);
                            let mid = near + sign * half;
                            segs.push(Seg::Line((mid + sign * half, y)));
                            segs.push(Seg::Move((near, y)));
                            label = Some((mid, y));
                        }
                        segs.push(Seg::Line((to_x, y)));
                        break;
                    }
                    let target_x = if last { end.0 } else { x[i] };
                    let (z0, _) = zone(from);
                    let z0 = z0.max(at.1);
                    let (_, z1) = zone(r - 1);
                    // An end with a head arrives on a straight line as long as the head.
                    let z0 = if segs.len() == 1 && heads[e].0 > 0.0 {
                        z0.max((start.1 + heads[e].0 + 2.0).min(z1 - 4.0))
                    } else {
                        z0
                    };
                    let z1 = if last && heads[e].1 > 0.0 {
                        z1.min((end.1 - heads[e].1 - 2.0).max(z0 + 4.0))
                    } else {
                        z1
                    };
                    // A line runs up to the border of its own label.
                    let cut = if labelled {
                        input.edges[e].label.map_or(item.along, |l| l.1) / 2.0
                    } else {
                        item.along / 2.0
                    };
                    let top = if last {
                        end.1
                    } else if labelled {
                        pos[r] - cut
                    } else {
                        pos[r] - band[r] / 2.0
                    };
                    // A long arrival at a finished node may end as a diagonal, joined to its lane
                    // by a rounded corner.
                    // The diagonal is the steepest whose corner starts where the lane enters the
                    // last gap, no flatter than `FLATTEST`.
                    if last && finish[v] && (target_x - at.0).abs() >= 0.05 {
                        let dx = target_x - at.0;
                        let fit = steepest_turn(dx.abs(), end.1 - at.1).and_then(|angle| {
                            let tangent = CORNER * (angle / 2.0).tan();
                            let turn = end.1 - dx.abs() / angle.tan();
                            let diagonal = dx.abs() / angle.sin();
                            (diagonal - tangent >= heads[e].1 + MIN_RUN)
                                .then_some((angle, tangent, turn))
                        });
                        if let Some((angle, tangent, turn)) = fit {
                            let sign = dx.signum();
                            let d = (sign * angle.sin(), angle.cos());
                            let p1 = (at.0, turn - tangent);
                            let p2 = (at.0 + d.0 * tangent, turn + d.1 * tangent);
                            let k = 4.0 / 3.0 * (angle / 4.0).tan() * CORNER;
                            let mut alt = segs.clone();
                            alt.push(Seg::Line(p1));
                            alt.push(Seg::Curve(
                                (p1.0, p1.1 + k),
                                (p2.0 - d.0 * k, p2.1 - d.1 * k),
                                p2,
                            ));
                            alt.push(Seg::Line(end));
                            diagonals.push((e, clean(alt), label));
                        }
                    }
                    if (target_x - at.0).abs() < 0.05 {
                        segs.push(Seg::Line((at.0, top)));
                    } else {
                        // Square: down to the middle of the gap, across, down, the corners rounded.
                        let dx = target_x - at.0;
                        let sign = dx.signum();
                        if pass == 0 {
                            steps.push(Step {
                                edge: e,
                                step: k,
                                from: at.0,
                                to: target_x,
                                z0,
                                z1,
                            });
                        }
                        let zm = tracks.get(&(e, k)).copied().unwrap_or((z0 + z1) / 2.0);
                        // Every corner keeps the radius `CORNER`.
                        // Only a step narrower than 2 corners meets its 2 turns without a run.
                        let r = CORNER.min(dx.abs() / 2.0);
                        let q = r;
                        let (k, j) = (r * (1.0 - ARC), q * (1.0 - ARC));
                        segs.push(Seg::Line((at.0, zm - r)));
                        segs.push(Seg::Curve(
                            (at.0, zm - k),
                            (at.0 + sign * k, zm),
                            (at.0 + sign * r, zm),
                        ));
                        segs.push(Seg::Line((target_x - sign * q, zm)));
                        segs.push(Seg::Curve(
                            (target_x - sign * j, zm),
                            (target_x, zm + j),
                            (target_x, zm + q),
                        ));
                        segs.push(Seg::Line((target_x, top)));
                    }
                    if last {
                        break;
                    }
                    if labelled {
                        segs.push(Seg::Line((x[i], pos[r] - cut)));
                        segs.push(Seg::Move((x[i], pos[r] + cut)));
                        label = Some((x[i], pos[r]));
                    } else {
                        segs.push(Seg::Line((x[i], pos[r] + band[r] / 2.0)));
                    }
                    at = (
                        x[i],
                        if labelled {
                            pos[r] + cut
                        } else {
                            pos[r] + band[r] / 2.0
                        },
                    );
                    from = r;
                }
                // A merged diagonal: down to a rounded corner, then along the flow to the shared
                // port.
                if let Some(angle) = merge[e] {
                    let tangent = CORNER * (angle / 2.0).tan();
                    let j = (end.0, end.1 - tangent - MIN_RUN - heads[e].1);
                    let (dx, dy) = (j.0 - start.0, j.1 - start.1);
                    let len = (dx * dx + dy * dy).sqrt().max(1e-9);
                    let d = (dx / len, dy / len);
                    let p1 = (j.0 - tangent * d.0, j.1 - tangent * d.1);
                    let p2 = (j.0, j.1 + tangent);
                    let k = 4.0 / 3.0 * (angle / 4.0).tan() * CORNER;
                    let line = vec![
                        Seg::Move(start),
                        Seg::Line(p1),
                        Seg::Curve((p1.0 + k * d.0, p1.1 + k * d.1), (p2.0, p2.1 - k), p2),
                        Seg::Line(end),
                    ];
                    diagonals.push((e, line, None));
                }
                // An edge between 2 neighbouring ranks of nodes runs as one straight diagonal when
                // the line between its 2 ports lies at any angle no flatter than `FLATTEST`, and
                // crosses no node, label nor other edge; else it stays square.
                // It lies across at most twice as far as `STEEPEST_FAN` reaches.
                // An edge with an edge back between the same 2 nodes stays square beside it.
                let twin = input.edges.iter().enumerate().any(|(f, g)| {
                    f != e && g.from == input.edges[e].to && g.to == input.edges[e].from
                });
                if side_out[e].is_none()
                    && side_in[e].is_none()
                    && list.len() == 3
                    && !twin
                    && !lay.shares(node_item[v])
                    && !joined.contains(&e)
                {
                    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
                    let angle = dx.abs().atan2(dy).to_degrees();
                    let clear = (0..lay.items.len()).all(|j| {
                        let item = &lay.items[j];
                        let near = item.rank + 1 >= rank[u] && item.rank <= rank[v];
                        let mine = j == list[0] || j == list[1] || j == list[2];
                        // The labels are checked once the diagonals are chosen.
                        let solid = matches!(item.kind, Kind::Node(_));
                        if !near || mine || !solid {
                            return true;
                        }
                        let (l, r) = (x[j] - item.lo, x[j] + item.hi);
                        let (t, b) = (
                            pos[item.rank] - item.along / 2.0,
                            pos[item.rank] + item.along / 2.0,
                        );
                        (0..=24).all(|k| {
                            let f = f64::from(k) / 24.0;
                            let (px, py) = (start.0 + dx * f, start.1 + dy * f);
                            px <= l || px >= r || py <= t || py >= b
                        })
                    });
                    if dx.abs() >= 0.5
                        && dy > 0.0
                        && (angle <= FLATTEST + 0.5
                            && dx.abs() <= 2.0 * dy * STEEPEST_FAN.to_radians().tan() + 0.5
                            || lay.centred.borrow().contains(&u))
                        && clear
                    {
                        let mut line = vec![Seg::Move(start)];
                        let mut diagonal_label = label;
                        if lay.items[list[1]].label {
                            let mid = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
                            let len = (dx * dx + dy * dy).sqrt();
                            let item = &lay.items[list[1]];
                            // The line runs up to the border of the pill.
                            let cut =
                                pill_reach((item.lo, item.along / 2.0), (dx / len, dy / len)) / len;
                            line.push(Seg::Line((mid.0 - dx * cut, mid.1 - dy * cut)));
                            line.push(Seg::Move((mid.0 + dx * cut, mid.1 + dy * cut)));
                            diagonal_label = Some(mid);
                        }
                        line.push(Seg::Line(end));
                        let line = clean(line);
                        diagonals.push((
                            e,
                            if back[e] { reverse(&line) } else { line },
                            diagonal_label,
                        ));
                    }
                }
                let segs = clean(segs);
                edges.push(if back[e] { reverse(&segs) } else { segs });
                labels.push(label);
            }
            // Each diagonal takes the place of its square route when it crosses no more edges
            // than that route.
            // An edge of a decision is a diagonal only when every edge of the decision is one, or
            // straight.
            let count = |path: &[Seg], e: usize, edges: &[Vec<Seg>]| -> usize {
                let mine = polylines(path);
                edges
                    .iter()
                    .enumerate()
                    .filter(|&(f, _)| f != e)
                    .map(|(_, other)| {
                        let theirs = polylines(other);
                        let mut n = 0;
                        for m in mine.iter().flat_map(|r| r.windows(2)) {
                            for t in theirs.iter().flat_map(|r| r.windows(2)) {
                                n += usize::from(crosses(m[0], m[1], t[0], t[1]));
                            }
                        }
                        n
                    })
                    .sum()
            };
            // The other edges count as they would be drawn: as their diagonals when they have
            // one.
            let mut likely = edges.clone();
            for (f, line, _) in &diagonals {
                likely[*f] = line.clone();
            }
            let mut taken: Vec<(usize, Vec<Seg>, Option<P>)> = std::mem::take(&mut diagonals)
                .into_iter()
                .filter(|(e, line, _)| {
                    let crossed = count(line, *e, &edges).min(count(line, *e, &likely));
                    crossed <= count(&edges[*e], *e, &edges)
                })
                .collect();
            // The label of a diagonal that meets another label or a node at the middle, or that
            // another diagonal passes nearer than half an edge gap, slides along its diagonal to
            // the nearest place where it is clear.
            // A label that slides may free the place another one needs: the labels slide again
            // until none moves.
            for _ in 0..taken.len() {
                let mut moved = false;
                for k in 0..taken.len() {
                    let e = taken[k].0;
                    let (Some(mid), Some((a, l))) = (taken[k].2, input.edges[e].label) else {
                        continue;
                    };
                    if back[e] || edge_items[e].len() != 3 {
                        continue;
                    }
                    let points: Vec<P> = polylines(&taken[k].1).concat();
                    let (Some(&start), Some(&end)) = (points.first(), points.last()) else {
                        continue;
                    };
                    let others: Vec<[f64; 4]> = (0..edges.len())
                        .filter(|&f| f != e)
                        .filter_map(|f| {
                            let c = taken.iter().find(|t| t.0 == f).map_or(labels[f], |t| t.2)?;
                            let (fa, fl) = input.edges[f].label?;
                            Some([
                                c.0 - fa / 2.0,
                                c.1 - fl / 2.0,
                                c.0 + fa / 2.0,
                                c.1 + fl / 2.0,
                            ])
                        })
                        .collect();
                    let lines: Vec<Vec<P>> = taken
                        .iter()
                        .filter(|t| t.0 != e)
                        .flat_map(|t| polylines(&t.1))
                        .collect();
                    let clear = |c: P| {
                        let r = [c.0 - a / 2.0, c.1 - l / 2.0, c.0 + a / 2.0, c.1 + l / 2.0];
                        let pad = input.spacing.edge / 2.0;
                        let off_lines = lines.iter().all(|run| {
                            run.windows(2).all(|w| {
                                (0..=12).all(|k| {
                                    let t = f64::from(k) / 12.0;
                                    let p = (
                                        w[0].0 + (w[1].0 - w[0].0) * t,
                                        w[0].1 + (w[1].1 - w[0].1) * t,
                                    );
                                    p.0 <= r[0] - pad
                                        || p.0 >= r[2] + pad
                                        || p.1 <= r[1] - pad
                                        || p.1 >= r[3] + pad
                                })
                            })
                        });
                        let apart = |q: [f64; 4]| {
                            r[2] <= q[0] || q[2] <= r[0] || r[3] <= q[1] || q[3] <= r[1]
                        };
                        let off_nodes = (0..input.nodes.len()).all(|w| {
                            let (c, node) = (nodes[w], &input.nodes[w]);
                            apart([
                                c.0 - node.lo,
                                c.1 - along_of[w] / 2.0,
                                c.0 + node.hi,
                                c.1 + along_of[w] / 2.0,
                            ])
                        });
                        others.iter().all(|&q| apart(q)) && off_nodes && off_lines
                    };
                    if clear(mid) {
                        continue;
                    }
                    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
                    let len = (dx * dx + dy * dy).sqrt().max(1e-9);
                    let item = &lay.items[edge_items[e][1]];
                    let cut = pill_reach((item.lo, item.along / 2.0), (dx / len, dy / len)) / len;
                    let slid = (1..=8)
                        .flat_map(|j| {
                            let f = f64::from(j) * 0.025;
                            [0.5 - f, 0.5 + f]
                        })
                        .filter(|&f| f - cut > 0.1 && f + cut < 0.9)
                        .map(|f| (f, (start.0 + dx * f, start.1 + dy * f)))
                        .find(|&(_, c)| clear(c));
                    if let Some((f, c)) = slid {
                        taken[k].1 = clean(vec![
                            Seg::Move(start),
                            Seg::Line((start.0 + dx * (f - cut), start.1 + dy * (f - cut))),
                            Seg::Move((start.0 + dx * (f + cut), start.1 + dy * (f + cut))),
                            Seg::Line(end),
                        ]);
                        taken[k].2 = Some(c);
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
            loop {
                let decision = |w: usize| input.nodes[w].outline == Outline::Diamond;
                let kept: Vec<usize> = taken.iter().map(|t| t.0).collect();
                let before = taken.len();
                // A fan that leaves a node is drawn with diagonals only when all of its edges to
                // the next rank of nodes are diagonals or straight.
                let straight = |f: usize| {
                    let ends: Vec<f64> = edges[f]
                        .iter()
                        .filter_map(|s| match *s {
                            Seg::Move(p) | Seg::Line(p) => Some(p.0),
                            Seg::Curve(..) => None,
                        })
                        .collect();
                    edges[f].iter().all(|s| !matches!(s, Seg::Curve(..)))
                        && ends.iter().all(|&a| (a - ends[0]).abs() < 0.05)
                };
                // A side branch leaves a decision free to take diagonals, and so does a straight
                // edge when its sources stand around it.
                let square = |w: usize| {
                    (0..edge_items.len()).any(|f| {
                        let (a, b) = oriented[f];
                        (a == w || b == w)
                            && !kept.contains(&f)
                            && flat[f].is_none()
                            && !(straight(f) && !lay.decision_fan(node_item[w]).is_empty())
                    })
                };
                let fan_square = |w: usize| {
                    lay.merges(node_item[w], false)
                        && (0..edge_items.len()).any(|f| {
                            oriented[f].0 == w
                                && !back[f]
                                && edge_items[f].len() == 3
                                && !kept.contains(&f)
                                && !straight(f)
                        })
                };
                // The box of the label of each edge, with `pad` around it: on its diagonal when
                // the edge is one of `set`, else where its square route puts it.
                let boxed = |f: usize, pad: f64, set: &[usize]| -> Option<[f64; 4]> {
                    let c = match taken.iter().find(|t| t.0 == f && set.contains(&f)) {
                        Some(t) => t.2,
                        None => labels[f],
                    }?;
                    let (a, l) = input.edges[f].label?;
                    Some([
                        c.0 - a / 2.0 - pad,
                        c.1 - l / 2.0 - pad,
                        c.0 + a / 2.0 + pad,
                        c.1 + l / 2.0 + pad,
                    ])
                };
                let inside =
                    |p: P, r: [f64; 4]| p.0 > r[0] && p.0 < r[2] && p.1 > r[1] && p.1 < r[3];
                let apart = |r: [f64; 4], q: [f64; 4]| {
                    r[2] <= q[0] || q[2] <= r[0] || r[3] <= q[1] || q[3] <= r[1]
                };
                // A diagonal crosses no label, and its own label stays clear of the other labels
                // and of the nodes.
                // The labels of the other edges keep half an edge gap from a diagonal.
                let clear_of_labels = |e: usize, line: &[Seg], set: &[usize]| {
                    let others: Vec<[f64; 4]> = (0..edges.len())
                        .filter(|&f| f != e)
                        .filter_map(|f| boxed(f, input.spacing.edge / 2.0, set))
                        .collect();
                    let runs = polylines(line);
                    let crosses = runs.iter().any(|run| {
                        run.windows(2).any(|w| {
                            (0..=12).any(|k| {
                                let t = f64::from(k) / 12.0;
                                let p = (
                                    w[0].0 + (w[1].0 - w[0].0) * t,
                                    w[0].1 + (w[1].1 - w[0].1) * t,
                                );
                                others.iter().any(|&r| inside(p, r))
                            })
                        })
                    });
                    let own = boxed(e, 0.0, set).is_none_or(|r| {
                        (0..edges.len())
                            .filter(|&f| f != e)
                            .filter_map(|f| boxed(f, 0.0, set))
                            .all(|q| apart(r, q))
                            && (0..input.nodes.len()).all(|w| {
                                let (c, node) = (nodes[w], &input.nodes[w]);
                                apart(
                                    r,
                                    [
                                        c.0 - node.lo,
                                        c.1 - along_of[w] / 2.0,
                                        c.0 + node.hi,
                                        c.1 + along_of[w] / 2.0,
                                    ],
                                )
                            })
                    });
                    !crosses && own
                };
                // The diagonals of `set` that meet a label.
                let meeting = |set: &[usize]| -> Vec<usize> {
                    taken
                        .iter()
                        .filter(|t| set.contains(&t.0) && !clear_of_labels(t.0, &t.1, set))
                        .map(|t| t.0)
                        .collect()
                };
                // Of the diagonals that meet a label, the one whose square route leaves the
                // fewest others meeting a label gives way first, then the later edge.
                let all: Vec<usize> = taken.iter().map(|t| t.0).collect();
                let blocked: Vec<usize> = meeting(&all)
                    .into_iter()
                    .map(|b| {
                        let rest: Vec<usize> = all.iter().copied().filter(|&f| f != b).collect();
                        (meeting(&rest).len(), b)
                    })
                    .min_by(|x, y| x.0.cmp(&y.0).then(y.1.cmp(&x.1)))
                    .map(|t| t.1)
                    .into_iter()
                    .collect();
                if pass == 1 {
                    let mut cramped = cramped.borrow_mut();
                    for &b in &blocked {
                        let v = oriented[b].1;
                        if !back[b] && input.edges[b].label.is_some() && !cramped.contains(&v) {
                            cramped.push(v);
                        }
                    }
                }
                taken.retain(|(e, _, _)| {
                    let (a, b) = oriented[*e];
                    !(decision(a) && square(a)
                        || decision(b) && square(b)
                        || !back[*e] && fan_square(a)
                        || blocked.contains(e))
                });
                if taken.len() == before {
                    break;
                }
            }
            for (e, line, label) in taken {
                edges[e] = line;
                labels[e] = label;
            }
            if pass == 0 {
                tracks = square_tracks(&steps);
                // Steps toward one position, or from one, share their run across: the middle of
                // their heights, within the stretch of the gap they all cross.
                let mut toward: BTreeMap<(bool, i64), Vec<usize>> = BTreeMap::new();
                for (k, t) in steps.iter().enumerate() {
                    for (arriving, at) in [(true, t.to), (false, t.from)] {
                        toward
                            .entry((arriving, (at * 10.0).round() as i64))
                            .or_default()
                            .push(k);
                    }
                }
                for group in toward.values().filter(|g| g.len() > 1) {
                    let lo = group.iter().map(|&k| steps[k].z0).fold(f64::MIN, f64::max);
                    let hi = group.iter().map(|&k| steps[k].z1).fold(f64::MAX, f64::min);
                    if lo >= hi {
                        continue;
                    }
                    let key = |k: usize| (steps[k].edge, steps[k].step);
                    let mean =
                        group.iter().map(|&k| tracks[&key(k)]).sum::<f64>() / group.len() as f64;
                    for &k in group {
                        tracks.insert(key(k), mean.clamp(lo, hi));
                    }
                }
            }
        }
        // A short edge that steps twice around its label, when no run along the flow holds the
        // label, steps once instead: its label sits on the step across the flow, in the middle
        // of the gap between its 2 nodes, where the label is clear of the nodes, the other
        // labels and the other edges, and the step crosses no more edges.
        let sp = input.spacing;
        for e in 0..edges.len() {
            let list = &edge_items[e];
            let Some((across, along)) = input.edges[e].label else {
                continue;
            };
            if list.len() != 3
                || back[e]
                || flat[e].is_some()
                || side_out[e].is_some()
                || side_in[e].is_some()
                || turns_of(&edges[e]) < 4
            {
                continue;
            }
            let pts = polylines(&edges[e]);
            let (Some(start), Some(end)) = (
                pts.first().and_then(|r| r.first()).copied(),
                pts.last().and_then(|r| r.last()).copied(),
            ) else {
                continue;
            };
            let (s0, s1) = (start.0, end.0);
            let sign = (s1 - s0).signum();
            // The label stands between the 2 corners of the step, a run of `MIN_RUN` from each.
            if (s1 - s0).abs() < across + 2.0 * (CORNER + MIN_RUN) {
                continue;
            }
            let mid = (s0 + s1) / 2.0;
            let step = (start.1 + end.1) / 2.0;
            let pad = sp.edge / 2.0;
            // Whether a label centred at `c` is clear of the nodes, the other labels and the
            // other edges.
            let clear = |c: P| {
                let pill = [
                    c.0 - across / 2.0 - pad,
                    c.1 - along / 2.0 - pad,
                    c.0 + across / 2.0 + pad,
                    c.1 + along / 2.0 + pad,
                ];
                let inside =
                    |p: P| p.0 > pill[0] && p.0 < pill[2] && p.1 > pill[1] && p.1 < pill[3];
                let meets = |a: P, b: P| {
                    (0..=12).any(|k| {
                        let t = f64::from(k) / 12.0;
                        inside((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
                    })
                };
                let lines = (0..edges.len()).filter(|&f| f != e).all(|f| {
                    polylines(&edges[f])
                        .iter()
                        .all(|run| run.windows(2).all(|w| !meets(w[0], w[1])))
                });
                let others = (0..edges.len()).filter(|&f| f != e).all(|f| {
                    let (Some(c), Some((a, l))) = (labels[f], input.edges[f].label) else {
                        return true;
                    };
                    c.0 + a / 2.0 <= pill[0]
                        || c.0 - a / 2.0 >= pill[2]
                        || c.1 + l / 2.0 <= pill[1]
                        || c.1 - l / 2.0 >= pill[3]
                });
                let boxes = (0..input.nodes.len()).all(|w| {
                    let (n, node) = (nodes[w], &input.nodes[w]);
                    n.0 + node.hi <= pill[0]
                        || n.0 - node.lo >= pill[2]
                        || n.1 + along_of[w] / 2.0 <= pill[1]
                        || n.1 - along_of[w] / 2.0 >= pill[3]
                });
                lines && others && boxes
            };
            // A run along the flow at the height of either port that holds the label keeps the
            // edge to the rules of its runs.
            if clear((s0, step)) || clear((s1, step)) {
                continue;
            }
            if !clear((mid, step))
                || step - along / 2.0 - pad < start.1 + CORNER
                || step + along / 2.0 + pad > end.1 - CORNER - heads[e].1
            {
                continue;
            }
            let r = CORNER;
            let k = r * (1.0 - ARC);
            // The step runs up to the border of the label, which keeps clear of its corners.
            let cut0 = mid - sign * across / 2.0;
            let cut1 = mid + sign * across / 2.0;
            let path = vec![
                Seg::Move(start),
                Seg::Line((s0, step - r)),
                Seg::Curve((s0, step - k), (s0 + sign * k, step), (s0 + sign * r, step)),
                Seg::Line((cut0, step)),
                Seg::Move((cut1, step)),
                Seg::Line((s1 - sign * r, step)),
                Seg::Curve((s1 - sign * k, step), (s1, step + k), (s1, step + r)),
                Seg::Line(end),
            ];
            let count = |segs: &[Seg]| {
                let mine = polylines(segs);
                (0..edges.len())
                    .filter(|&f| f != e)
                    .map(|f| {
                        let theirs = polylines(&edges[f]);
                        mine.iter()
                            .flat_map(|r| r.windows(2))
                            .map(|m| {
                                theirs
                                    .iter()
                                    .flat_map(|r| r.windows(2))
                                    .filter(|t| crosses(m[0], m[1], t[0], t[1]))
                                    .count()
                            })
                            .sum::<usize>()
                    })
                    .sum::<usize>()
            };
            // The step keeps half an edge gap from the other labels.
            let off_labels = (0..edges.len()).filter(|&f| f != e).all(|f| {
                let (Some(c), Some((a, l))) = (labels[f], input.edges[f].label) else {
                    return true;
                };
                let pill = [
                    c.0 - a / 2.0 - pad,
                    c.1 - l / 2.0 - pad,
                    c.0 + a / 2.0 + pad,
                    c.1 + l / 2.0 + pad,
                ];
                polylines(&path).iter().all(|run| {
                    run.windows(2).all(|w| {
                        (0..=12).all(|k| {
                            let t = f64::from(k) / 12.0;
                            let p = (
                                w[0].0 + (w[1].0 - w[0].0) * t,
                                w[0].1 + (w[1].1 - w[0].1) * t,
                            );
                            !(p.0 > pill[0] && p.0 < pill[2] && p.1 > pill[1] && p.1 < pill[3])
                        })
                    })
                })
            });
            if off_labels && count(&path) <= count(&edges[e]) {
                edges[e] = path;
                labels[e] = Some((mid, step));
            }
        }
        (edges, labels)
    }

    /// The ports on the sides along the flow, as offsets across from the centre of each end:
    /// n ports at (k + 1) / (n + 1) of the side, in the order of what they lead to, the middle
    /// for one alone.
    fn even_ports(&self, side_out: &[Option<f64>], side_in: &[Option<f64>]) -> Vec<(f64, f64)> {
        let (input, ends, aim) = (self.input, self.ends, self.aim);
        let mut port = vec![(0.0f64, 0.0f64); input.edges.len()];
        for (v, at) in ends.iter().enumerate() {
            for low_side in [true, false] {
                let mut side: Vec<(f64, usize)> = at
                    .iter()
                    .filter(|&&(_, lower)| lower == low_side)
                    .filter(|&&(e, lower)| {
                        if lower {
                            side_out[e].is_none()
                        } else {
                            side_in[e].is_none()
                        }
                    })
                    .map(|&(e, lower)| (aim(e, lower), e))
                    .collect();
                side.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                // Arrivals that share a lane share the middle of the side.
                if !low_side && self.lay.shares(self.node_item[v]) {
                    continue;
                }
                let node = &input.nodes[v];
                let k = side.len();
                for (i, &(_, e)) in side.iter().enumerate() {
                    let dx = -node.lo + 2.0 * node.lo * (i + 1) as f64 / (k + 1) as f64;
                    if low_side {
                        port[e].0 = dx;
                    } else {
                        port[e].1 = dx;
                    }
                }
            }
        }
        port
    }

    /// The ports on the sides across the flow, as offsets along from the centre of each end: n
    /// slots at (k + 1) / (n + 1) of the side, from the low end. The edges that arrive from the
    /// rank before come first, from the inner lane, then the edges that leave toward the rank
    /// after, from the outer lane, so that the lanes do not cross.
    fn laterals(
        &self,
        x: &[f64],
        side_out: &[Option<f64>],
        side_in: &[Option<f64>],
    ) -> Vec<(f64, f64)> {
        let (input, edge_items, oriented) = (self.input, self.edge_items, self.oriented);
        let (node_item, along_of, back, main) =
            (self.node_item, self.along_of, self.back, self.main);
        let mut lateral = vec![(0.0f64, 0.0f64); input.edges.len()];
        let mut groups: BTreeMap<(usize, bool), Vec<SideEnd>> = BTreeMap::new();
        for (e, list) in edge_items.iter().enumerate() {
            if let Some(sign) = side_out[e] {
                let u = oriented[e].0;
                let d = (x[list[1]] - x[node_item[u]]).abs();
                groups
                    .entry((u, sign > 0.0))
                    .or_default()
                    .push((true, -d, e));
            }
            if let Some(sign) = side_in[e] {
                let v = oriented[e].1;
                let d = (x[list[list.len() - 2]] - x[node_item[v]]).abs();
                groups
                    .entry((v, sign > 0.0))
                    .or_default()
                    .push((false, d, e));
            }
        }
        // Each edge takes a slot of its own, but edges of one kind that arrive at the node on one
        // lane share their slot, their last run and their head.
        for (&(v, _), list) in &mut groups {
            list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
            let half = along_of[v] / 2.0;
            let arrives = |leaving: bool, e: usize| leaving == back[e];
            let mut slot = vec![0usize; list.len()];
            for i in 1..list.len() {
                let ((l, d, e), (m, c, f)) = (list[i], list[i - 1]);
                let shared = arrives(l, e)
                    && arrives(m, f)
                    && l == m
                    && (d - c).abs() < 0.05
                    && same_kind(input, main, back, e, f);
                slot[i] = slot[i - 1] + usize::from(!shared);
            }
            let k = slot.last().map_or(0, |s| s + 1);
            for (&i, &(leaving, _, e)) in slot.iter().zip(list.iter()) {
                let dy = -half + 2.0 * half * (i + 1) as f64 / (k + 1) as f64;
                if leaving {
                    lateral[e].0 = dy;
                } else {
                    lateral[e].1 = dy;
                }
            }
        }
        lateral
    }
}

/// An end of an edge on a side across the flow: whether the edge leaves, the distance of its
/// lane from the node, and the edge.
type SideEnd = (bool, f64, usize);

/// How far from the centre of a label pill a line through it along `d` meets its border.
///
/// The pill has the half sizes `half` across and along the flow, and round ends of the radius
/// of its smaller half.
/// The line runs through the centre, and `d` is its unit direction across and along.
fn pill_reach(half: P, d: P) -> f64 {
    let radius = half.0.min(half.1);
    // The segment between the centres of the 2 round ends.
    let core = (half.0 - radius, half.1 - radius);
    let inside = |s: f64| {
        let p = (d.0 * s, d.1 * s);
        let q = (
            p.0.abs() - core.0.min(p.0.abs()),
            p.1.abs() - core.1.min(p.1.abs()),
        );
        q.0 * q.0 + q.1 * q.1 <= radius * radius
    };
    // The border lies between the centre and the corner of the box around the pill.
    let (mut lo, mut hi) = (0.0f64, half.0.hypot(half.1));
    while hi - lo > 0.01 {
        let mid = (lo + hi) / 2.0;
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The turns of `segs`: a curve whose end moves both across and along.
fn turns_of(segs: &[Seg]) -> usize {
    let mut at = (f64::NAN, f64::NAN);
    let mut count = 0;
    for s in segs {
        let p = match *s {
            Seg::Move(p) | Seg::Line(p) => p,
            Seg::Curve(_, _, p) => {
                if (p.0 - at.0).abs() > 0.5 && (p.1 - at.1).abs() > 0.5 {
                    count += 1;
                }
                p
            }
        };
        at = p;
    }
    count
}

/// The steepest angle from the flow, in radians, of a diagonal that crosses `across` and,
/// with a rounded corner of radius `CORNER` above it, fits in `room` along the flow.
/// `None` when even a diagonal at `FLATTEST` does not fit.
///
/// With `t` the tangent of half the angle, the corner and the diagonal take
/// `across * (1 - t * t) / (2 * t) + CORNER * t` along the flow.
/// The steepest angle is the smallest root of that length equal to `room`.
fn steepest_turn(across: f64, room: f64) -> Option<f64> {
    let a = 2.0 * CORNER - across;
    let disc = room * room - a * across;
    if room <= 0.0 || disc < 0.0 {
        return None;
    }
    let angle = 2.0 * (across / (room + disc.sqrt())).atan();
    (angle <= FLATTEST.to_radians() + 1e-9).then_some(angle)
}
