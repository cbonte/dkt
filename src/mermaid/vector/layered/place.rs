//! The positions of the items across the ranks: blocks that line up, rounds toward where each
//! wants to sit, under the constraints of the ranks.

use super::*;

impl Layout<'_> {
    /// Improves the current order by sweeps, the first one downward or upward, each followed by
    /// exchanges of neighbours, and keeps the order with the fewest crossings. Returns its count.
    /// Asks each side branch to stand next to its parent, at the room between them.
    pub(super) fn tie(&self, desired: &mut [f64], weight: &mut [f64], x: &[f64], block: &[usize]) {
        for &(u, v, _, after) in &self.flat {
            let sep = self.separation(u, v);
            let b = block[v];
            desired[b] = x[block[u]] + if after { sep } else { -sep };
            weight[b] = weight[b].max(TIE);
        }
    }

    /// Bends that the positions `x` leave: links whose ends do not face each other, a node
    /// taking up the offset across its side.
    pub(super) fn bends(&self, x: &[f64]) -> usize {
        // A main path that leaves a fork off its middle counts 1 more.
        let mut count = 0;
        for list in &self.spine {
            let (a, b) = (list[0], list[1]);
            let shared = self.down[a]
                .iter()
                .filter(|&&j| !matches!(self.items[j].kind, Kind::Border(..)))
                .count()
                > 1;
            if shared && self.offset(a, b).abs() > 0.5 {
                count += 1;
            }
        }
        for (a, links) in self.down.iter().enumerate() {
            if matches!(self.items[a].kind, Kind::Border(..)) {
                continue;
            }
            for &b in links {
                if (x[b] - x[a] - self.want(b, a)).abs() <= 0.5 {
                    // A fork turns once at its vertex.
                    if self.fork_offset(a, b).is_some_and(|o| o != 0.0) {
                        count += 1;
                    }
                    continue;
                }
                // 1 turn when an end can leave or reach a side vertex, else a step of 2.
                let beside = |i: usize, j: usize| match self.items[i].kind {
                    Kind::Node(v) => (x[j] - x[i]).abs() >= self.input.nodes[v].lo + MIN_CORNER,
                    _ => false,
                };
                count += if beside(a, b) || beside(b, a) { 1 } else { 2 };
            }
        }
        count
    }

    /// Positions across the ranks.
    /// Positions across the ranks. With `align`, nodes line up with their middle neighbours and
    /// an edge lines up its bends only where that does not widen the layout; without, the bends
    /// of each edge line up wherever they can. With `top_down`, a node then sits under its parent,
    /// siblings around their parent's axis and a node with several parents at their median.
    pub(super) fn across(&self, align: bool, top_down: bool) -> Vec<f64> {
        let count = self.items.len();
        // Items that share one position: the borders of a group, the bends of an edge.
        let mut block: Vec<usize> = (0..count).collect();
        let mut seps: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for rank in &self.order {
            for w in rank.windows(2) {
                let s = self.separation(w[0], w[1]);
                let e = seps.entry((w[0], w[1])).or_insert(s);
                *e = e.max(s);
            }
        }
        let mut extra: Vec<(usize, usize, f64)> = Vec::new();
        if self.input.title_side != TitleSide::AcrossLow {
            for (g, group) in self.input.groups.iter().enumerate() {
                let l = self.border(g, false);
                let r = self.border(g, true);
                if let (Some(l), Some(r)) = (l, r) {
                    extra.push((l, r, group.title.0 + 2.0 * self.input.spacing.pad));
                }
            }
        }
        extra.extend(self.reach.borrow().iter().copied());
        // A side branch keeps the room of its edge from its parent, groups between them or not,
        // on the side the order gives it.
        for &(u, v, _, _) in &self.flat {
            let rank = &self.order[self.items[u].rank];
            let at = |i: usize| rank.iter().position(|&j| j == i);
            let sep = self.separation(u, v);
            if let (Some(a), Some(b)) = (at(u), at(v)) {
                extra.push(if a < b { (u, v, sep) } else { (v, u, sep) });
                // Between groups, the gap between their facing borders holds the label.
                let (cu, cv) = (self.chain_of(u), self.chain_of(v));
                let outer =
                    |c: &[usize], o: &[usize]| c.iter().rev().copied().find(|g| !o.contains(g));
                let (first, second) = if a < b { (u, v) } else { (v, u) };
                let (cf, cs) = if a < b { (cu, cv) } else { (cv, cu) };
                let low = outer(cf, cs).and_then(|g| self.border(g, true));
                let high = outer(cs, cf).and_then(|g| self.border(g, false));
                let across = self
                    .input
                    .edges
                    .iter()
                    .enumerate()
                    .find(|(f, _)| {
                        let k = self.items[u].kind;
                        let l = self.items[v].kind;
                        matches!((k, l), (Kind::Node(p), Kind::Node(q))
                            if (self.input.edges[*f].from, self.input.edges[*f].to) == (p, q)
                                || (self.input.edges[*f].from, self.input.edges[*f].to) == (q, p))
                    })
                    .and_then(|(_, e)| e.label)
                    .map_or(0.0, |l| l.0);
                let gap = (across + 2.0 * LABEL_CUT).max(self.input.spacing.outside);
                match (low, high) {
                    (Some(l), Some(h)) => extra.push((l, h, gap)),
                    (Some(l), None) => extra.push((l, second, gap / 2.0 + self.items[second].lo)),
                    (None, Some(h)) => extra.push((first, h, gap / 2.0 + self.items[first].hi)),
                    (None, None) => {}
                }
            }
        }
        let mut chains: Vec<Vec<usize>> = Vec::new();
        for g in 0..self.input.groups.len() {
            for right in [false, true] {
                let c: Vec<usize> = (0..count)
                    .filter(|&i| self.items[i].kind == Kind::Border(g, right))
                    .collect();
                chains.push(c);
            }
        }
        for e in 0..self.input.edges.len() {
            let c: Vec<usize> = (0..count)
                .filter(|&i| self.items[i].kind == Kind::Dummy(e))
                .collect();
            chains.push(c);
        }
        // Every separation, those of the ranks then those of the group titles.
        let pairs: Vec<(usize, usize, f64)> = seps
            .iter()
            .map(|(&(a, b), &s)| (a, b, s))
            .chain(extra.iter().copied())
            .collect();
        self.broken.set(false);
        let topo = topological(&block, &pairs).unwrap_or_else(|| {
            self.broken.set(true);
            Vec::new()
        });
        let borders = 2 * self.input.groups.len();
        let mut width = self.compact_width(&block, &topo, &pairs);
        // Each merge of blocks is tried on the constraints: kept when they stay without a cycle,
        // and for most when the compact width stays close.
        let mut probe = Probe::new(count, pairs.len());
        for (k, chain) in chains.iter().enumerate().filter(|(_, c)| c.len() > 1) {
            let saved = block.clone();
            let root = block[chain[0]];
            for &i in chain {
                let old = block[i];
                for b in block.iter_mut() {
                    if *b == old {
                        *b = root;
                    }
                }
            }
            // The borders of a group always line up; the bends of an edge do when that does not
            // widen the layout.
            match probe.width(self, &block, &pairs) {
                Some(w) => {
                    if !align || k < borders || w <= width + WIDER {
                        width = width.max(w);
                    } else {
                        block = saved;
                    }
                }
                None => {
                    // A group whose borders cannot line up has no box: the order is broken.
                    if k < borders && chain.len() > 1 {
                        self.broken.set(true);
                    }
                    block = saved;
                }
            }
        }
        // An item faces its median neighbour above when each is the middle neighbour of the
        // other and nothing lies between them, so that a chain and a link to a single successor
        // run straight. Without a middle neighbour, the item stays between its neighbours.
        let mut pos = vec![0usize; count];
        for rank in &self.order {
            for (p, &i) in rank.iter().enumerate() {
                pos[i] = p;
            }
        }
        let movable = |i: usize| !matches!(self.items[i].kind, Kind::Border(..));
        // With an even count, the edges to the next rank of nodes count alone: an edge to a far
        // rank is not the one that carries on.
        let middle = |links: &[usize]| -> Option<usize> {
            let mut list: Vec<usize> = links.iter().copied().filter(|&u| movable(u)).collect();
            if list.len().is_multiple_of(2) {
                list.retain(|&u| self.items[u].short);
            }
            if list.len().is_multiple_of(2) {
                return None;
            }
            list.sort_by_key(|&u| pos[u]);
            Some(list[list.len() / 2])
        };
        // The main path lines up, edge after edge from the top, wherever no cycle forbids it.
        for list in &self.spine {
            // A sink whose side takes several arrivals stands free: its ports slide to keep the
            // main path straight.
            // Its side counts the short arrivals that do not turn into a side across the flow.
            let last = list[list.len() - 1];
            let lateral = self.lateral.borrow();
            let sink = match self.items[last].kind {
                Kind::Node(v) => {
                    self.input.edges.iter().all(|e| e.from != v)
                        && self.up[last]
                            .iter()
                            .filter(|&&j| {
                                self.items[j].short
                                    && matches!(self.items[j].kind, Kind::Dummy(_))
                                    && !lateral.contains(&(last, j))
                            })
                            .count()
                            > 1
                }
                _ => false,
            };
            drop(lateral);
            let list = if sink {
                &list[..list.len() - 1]
            } else {
                &list[..]
            };
            let saved = block.clone();
            let root = block[list[0]];
            for &i in list {
                let old = block[i];
                for b in block.iter_mut() {
                    if *b == old {
                        *b = root;
                    }
                }
            }
            if probe.width(self, &block, &pairs).is_none() {
                block = saved;
            }
        }
        // In every mode, the 2 ends of an edge that is alone on both their sides line up.
        let border = |i: usize| matches!(self.items[i].kind, Kind::Border(..));
        let degree = |links: &[usize]| links.iter().filter(|&&j| !border(j)).count();
        for rank in self.order.iter().skip(1) {
            for &v in rank {
                if border(v) || degree(&self.up[v]) != 1 {
                    continue;
                }
                let Some(&u) = self.up[v].iter().find(|&&j| !border(j)) else {
                    continue;
                };
                if degree(&self.down[u]) != 1 || block[u] == block[v] {
                    continue;
                }
                let saved = block.clone();
                let (old, root) = (block[v], block[u]);
                for b in block.iter_mut() {
                    if *b == old {
                        *b = root;
                    }
                }
                match probe.width(self, &block, &pairs) {
                    Some(w) if w <= width + WIDER => {}
                    _ => block = saved,
                }
            }
        }
        let aligned: &[Vec<usize>] = if align { &self.order[1..] } else { &[] };
        for rank in aligned {
            let mut last: Option<usize> = None;
            for &v in rank {
                if !movable(v) {
                    continue;
                }
                // A node whose arrivals merge lines up with the lane they join.
                let lane = self.merge_lane(v);
                let Some(u) = lane.or_else(|| middle(&self.up[v])) else {
                    continue;
                };
                if lane.is_none() && middle(&self.down[u]) != Some(v)
                    || block[u] == block[v]
                    || last.is_some_and(|l| pos[u] <= l)
                {
                    continue;
                }
                let saved = block.clone();
                let (old, root) = (block[v], block[u]);
                for b in block.iter_mut() {
                    if *b == old {
                        *b = root;
                    }
                }
                match probe.width(self, &block, &pairs) {
                    Some(w) if w <= width + WIDER => {
                        last = Some(pos[u]);
                    }
                    _ => block = saved,
                }
            }
        }
        let topo = topological(&block, &pairs).unwrap_or_default();
        // Constraints between blocks, the largest of each pair.
        let mut cons: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (&(a, b), &s) in &seps {
            let e = cons.entry((block[a], block[b])).or_insert(s);
            *e = e.max(s);
        }
        for &(a, b, s) in &extra {
            let e = cons.entry((block[a], block[b])).or_insert(s);
            *e = e.max(s);
        }
        let cons: Vec<(usize, usize, f64)> =
            cons.into_iter().map(|((a, b), s)| (a, b, s)).collect();
        let blocks: Vec<usize> = topo;
        let mut before: Vec<Vec<(usize, f64)>> = vec![Vec::new(); count];
        for &(a, c, s) in &cons {
            before[c].push((a, s));
        }
        let mut x = vec![0.0f64; count];
        for &b in &blocks {
            for &(a, s) in &before[b] {
                x[b] = x[b].max(x[a] + s);
            }
        }
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); count];
        for (i, &b) in block.iter().enumerate() {
            members[b].push(i);
        }
        let weight_of = |a: usize, b: usize| {
            let dummy = |i: usize| matches!(self.items[i].kind, Kind::Dummy(_));
            match (dummy(a), dummy(b)) {
                (true, true) => 8.0,
                (false, false) => 1.0,
                _ => 2.0,
            }
        };
        // What pulls each block, in the order of its members: a group border hugs what its group
        // holds, an item is pulled by each neighbour of another block, with a weight, toward where
        // it wants to sit from it. The blocks stay the same through the rounds.
        let pulls: Vec<Vec<Pull>> = (0..count)
            .map(|b| {
                let mut list = Vec::new();
                for &i in &members[b] {
                    match self.items[i].kind {
                        Kind::Border(g, right) => list.push(Pull::Hug(g, right)),
                        _ => {
                            let lane = self.merge_lane(i);
                            for &j in self.up[i].iter().chain(&self.down[i]) {
                                if block[j] == b {
                                    continue;
                                }
                                // A node whose arrivals merge stands under their shared lane.
                                if let Some(l) = lane
                                    && self.up[i].contains(&j)
                                {
                                    if j == l {
                                        list.push(Pull::Link(block[j], weight_of(i, j), 0.0));
                                    }
                                    continue;
                                }
                                if !self.loose(i, j) {
                                    list.push(Pull::Link(
                                        block[j],
                                        weight_of(i, j),
                                        self.want(i, j),
                                    ));
                                } else if let Some((m, inner)) = self.mirror(i, j)
                                    && block[m] != b
                                    && self.loose(m, j)
                                {
                                    // Opposite its mirror, and packed toward the middle.
                                    let w = weight_of(i, j);
                                    list.push(Pull::Mirror(block[j], block[m], w));
                                    if block[inner] != b {
                                        list.push(Pull::Link(block[inner], w, 0.0));
                                    }
                                } else if let Some((m, _)) = self.mirror(j, i)
                                    && block[m] != b
                                    && block[j] != block[m]
                                    && self.loose(m, i)
                                {
                                    list.push(Pull::Mid(block[j], block[m], weight_of(i, j)));
                                }
                            }
                        }
                    }
                }
                list
            })
            .collect();
        let mut projector = Projector::new(&cons, count);
        for _ in 0..ROUNDS {
            let mut desired = vec![0.0; count];
            let mut weight = vec![0.0; count];
            for &b in &blocks {
                let (mut sum, mut wsum) = (0.0, 0.0);
                for pull in &pulls[b] {
                    match *pull {
                        Pull::Hug(g, right) => {
                            if let Some(edge) = self.hug(g, right, &x, &block) {
                                sum += edge;
                                wsum += 1.0;
                            }
                        }
                        Pull::Link(j, w, want) => {
                            sum += w * (x[j] + want);
                            wsum += w;
                        }
                        Pull::Mirror(j, m, w) => {
                            sum += w * (2.0 * x[j] - x[m]);
                            wsum += w;
                        }
                        Pull::Mid(a, c, w) => {
                            sum += w * (x[a] + x[c]) / 2.0;
                            wsum += w;
                        }
                    }
                }
                if wsum > 0.0 {
                    desired[b] = (x[b] + sum / wsum) / 2.0;
                    weight[b] = wsum;
                } else {
                    desired[b] = x[b];
                    weight[b] = 0.1;
                }
            }
            self.tie(&mut desired, &mut weight, &x, &block);
            x = projector.project(&blocks, &desired, &weight);
        }
        if top_down {
            for round in 0..TOP_DOWN_ROUNDS {
                let downward = round % 2 == 0;
                let (mut desired, mut weight) =
                    self.hierarchy(&x, &block, &blocks, &members, downward);
                self.tie(&mut desired, &mut weight, &x, &block);
                x = projector.project(&blocks, &desired, &weight);
            }
        }
        let positions: Vec<f64> = (0..count).map(|i| x[block[i]]).collect();
        let positions = self.straighten(positions, &members);
        let low = (0..count)
            .map(|i| positions[i] - self.items[i].lo)
            .fold(f64::INFINITY, f64::min);
        positions.iter().map(|p| p - low).collect()
    }

    /// Where each block wants to be: downward, under its parent among its siblings, or at the
    /// median of its parents; upward, over the middle of the children it is the only parent of.
    pub(super) fn hierarchy(
        &self,
        x: &[f64],
        block: &[usize],
        blocks: &[usize],
        members: &[Vec<usize>],
        downward: bool,
    ) -> (Vec<f64>, Vec<f64>) {
        let count = self.items.len();
        let border = |i: usize| matches!(self.items[i].kind, Kind::Border(..));
        let mut pos = vec![0usize; count];
        for rank in &self.order {
            for (p, &i) in rank.iter().enumerate() {
                pos[i] = p;
            }
        }
        let mut desired = vec![0.0; count];
        let mut weight = vec![0.0; count];
        for &b in blocks {
            let (mut sum, mut n) = (0.0, 0.0);
            for &i in &members[b] {
                if border(i) {
                    if let Kind::Border(g, right) = self.items[i].kind
                        && let Some(edge) = self.hug(g, right, x, block)
                    {
                        sum += edge;
                        n += 1.0;
                    }
                    continue;
                }
                let near = if downward { &self.up[i] } else { &self.down[i] };
                let others: Vec<usize> = near
                    .iter()
                    .copied()
                    .filter(|&j| block[j] != b && !border(j))
                    .filter(|&j| !self.loose(i, j))
                    .collect();
                // Each neighbour asks for the position that makes their edge straight between
                // its 2 ports.
                let facing = |j: usize| x[block[j]] + self.want(i, j);
                if downward && others.len() == 1 {
                    // Under the parent at its port, or past its vertex on a fork. Children too
                    // wide for the ports of the side pack around the parent's axis.
                    let p = others[0];
                    let mut sibs: Vec<usize> = self.down[p]
                        .iter()
                        .copied()
                        .filter(|&j| !border(j))
                        .collect();
                    sibs.sort_by_key(|&j| pos[j]);
                    let mut packed = Vec::with_capacity(sibs.len());
                    let mut at = 0.0;
                    for (k, &j) in sibs.iter().enumerate() {
                        if k > 0 {
                            at += self.separation(sibs[k - 1], j);
                        }
                        packed.push(at);
                    }
                    let middle = (packed[0] + packed[packed.len() - 1]) / 2.0;
                    let k = sibs.iter().position(|&j| j == i).unwrap_or(0);
                    let pack = packed[k] - middle;
                    let want = self.want(i, p);
                    let offset =
                        if self.fork_offset(p, i).is_some() || pack.abs() <= want.abs() + 0.5 {
                            want
                        } else {
                            pack
                        };
                    sum += x[block[p]] + offset;
                    n += 1.0;
                } else if others.is_empty() {
                    // Linked by sides across the flow only: opposite a sibling around the
                    // common neighbour.
                    for &j in near.iter().filter(|&&j| block[j] != b && !border(j)) {
                        if let Some((m, _)) = self
                            .mirror(i, j)
                            .filter(|&(m, _)| block[m] != b && self.loose(m, j))
                        {
                            sum += 2.0 * x[block[j]] - x[block[m]];
                            n += 1.0;
                        }
                    }
                } else if let Some(l) = self.merge_lane(i).filter(|_| downward) {
                    // Under the lane its arrivals merge into.
                    sum += x[block[l]];
                    n += 1.0;
                } else if downward {
                    // At the median of several parents.
                    if !others.is_empty() {
                        let mut xs: Vec<f64> = others.iter().map(|&j| facing(j)).collect();
                        xs.sort_by(f64::total_cmp);
                        let m = xs.len();
                        sum += (xs[(m - 1) / 2] + xs[m / 2]) / 2.0;
                        n += 1.0;
                    }
                } else {
                    // Over its children: over the only one, or over its port on a merge.
                    if !others.is_empty() {
                        sum += others.iter().map(|&j| facing(j)).sum::<f64>() / others.len() as f64;
                        n += 1.0;
                    }
                }
            }
            if n > 0.0 {
                desired[b] = sum / n;
                weight[b] = n;
            } else {
                desired[b] = x[b];
                weight[b] = 0.1;
            }
        }
        (desired, weight)
    }

    /// The offset of child `c` from its parent `p` when `p` forks to 2 or 3 children: the outer
    /// ones past the side vertices by the radius of the turn, the third one under it. `None` for
    /// another link.
    pub(super) fn fork_offset(&self, p: usize, c: usize) -> Option<f64> {
        let Kind::Node(v) = self.items[p].kind else {
            return None;
        };
        let border = |i: usize| matches!(self.items[i].kind, Kind::Border(..));
        if !self.down[p].contains(&c) {
            return None;
        }
        let mut sibs: Vec<usize> = self.down[p]
            .iter()
            .copied()
            .filter(|&j| !border(j))
            .collect();
        if !(2..=3).contains(&sibs.len()) {
            return None;
        }
        let r = self.items[c].rank;
        sibs.sort_by_key(|&l| self.order[r].iter().position(|&o| o == l).unwrap_or(0));
        let k = sibs.iter().position(|&j| j == c)?;
        let reach = self.input.nodes[v].lo + self.input.spacing.turn;
        Some(if k == 0 {
            -reach
        } else if k == sibs.len() - 1 {
            reach
        } else {
            0.0
        })
    }

    /// Whether the forward edges on one side of node `i`, the side toward the rank before with
    /// `up`, form a fan that keeps off the sides across the flow.
    ///
    /// A fan holds at least 2 edges to the neighbouring rank of nodes, of one line, heads and
    /// direction, and of one role on the main path when they arrive.
    /// So do arrivals that join the lane of one of them.
    /// A diamond keeps its vertices for its edges.
    pub(super) fn merges(&self, i: usize, up: bool) -> bool {
        let Kind::Node(v) = self.items[i].kind else {
            return false;
        };
        if self.input.nodes[v].outline == Outline::Diamond {
            return false;
        }
        if up && self.merge_lane(i).is_some() {
            return true;
        }
        let links = if up { &self.up[i] } else { &self.down[i] };
        let edges: Option<Vec<usize>> = links
            .iter()
            .filter(|&&j| !matches!(self.items[j].kind, Kind::Border(..)))
            .map(|&j| match self.items[j].kind {
                Kind::Dummy(e) if !self.kinds[e].2 => Some(e),
                _ => None,
            })
            .collect();
        let Some(edges) = edges else {
            return false;
        };
        let short = |e: usize| {
            self.items
                .iter()
                .filter(|item| item.kind == Kind::Dummy(e))
                .count()
                == 1
        };
        let kind = |e: usize| {
            let (look, main, back) = self.kinds[e];
            (look, main && up, back)
        };
        edges.len() >= 2 && edges.iter().all(|&e| short(e) && kind(e) == kind(edges[0]))
    }

    /// The place across, from the centre of a decision of half width `lo`, of arrival `k` of its
    /// fan of `m`: the middle of the fan at the vertex, the others evenly along the 2 faces
    /// toward the rank before, a single one at the middle of its face.
    pub(super) fn face_port(m: usize, k: usize, lo: f64) -> f64 {
        let n = m / 2;
        if m % 2 == 1 && k == n {
            return 0.0;
        }
        if k < n {
            -lo + lo * (k + 1) as f64 / (n + 1) as f64
        } else {
            lo * (k + n + 1 - m) as f64 / (n + 1) as f64
        }
    }

    /// The forward arrivals of decision `i` from the rank before, each by a single bend, with the
    /// node each one comes from, in the order of the bends: at least 2, from sources with no
    /// other edge, else none.
    pub(super) fn decision_fan(&self, i: usize) -> Vec<(usize, usize)> {
        let Kind::Node(v) = self.items[i].kind else {
            return Vec::new();
        };
        if self.input.nodes[v].outline != Outline::Diamond {
            return Vec::new();
        }
        let mut fan: Vec<(usize, usize)> = self.up[i]
            .iter()
            .filter_map(|&d| {
                let Kind::Dummy(e) = self.items[d].kind else {
                    return None;
                };
                let w = *self.up[d].first()?;
                let single = self
                    .items
                    .iter()
                    .filter(|it| it.kind == Kind::Dummy(e))
                    .count()
                    == 1;
                (single && !self.kinds[e].2 && matches!(self.items[w].kind, Kind::Node(_)))
                    .then_some((d, w))
            })
            .collect();
        // The sources have no other edge and no group, so that they stand freely around it.
        let alone =
            |w: usize| self.items[w].group.is_none() && self.up[w].len() + self.down[w].len() == 1;
        if fan.len() < 2 || !fan.iter().all(|&(_, w)| alone(w)) {
            return Vec::new();
        }
        let place = |d: usize| self.order[self.items[d].rank].iter().position(|&j| j == d);
        fan.sort_by_key(|&(d, _)| place(d));
        fan
    }

    /// Whether the arrivals at node `i` share the middle of its side: they join the lane of one
    /// of them.
    pub(super) fn shares(&self, i: usize) -> bool {
        match self.items[i].kind {
            Kind::Node(v) => {
                self.input.nodes[v].outline != Outline::Diamond && self.merge_lane(i).is_some()
            }
            _ => false,
        }
    }

    /// The lane that the edges arriving at node `i` from the rank before join: the edges are
    /// forward, of one kind and with one label, at least 2, and one of them runs over more ranks than any other.
    /// The others merge into it, and the node stands under it.
    pub(super) fn merge_lane(&self, i: usize) -> Option<usize> {
        if !matches!(self.items[i].kind, Kind::Node(_)) {
            return None;
        }
        let ups: Vec<(usize, usize)> = self.up[i]
            .iter()
            .filter(|&&j| !matches!(self.items[j].kind, Kind::Border(..)))
            .map(|&j| match self.items[j].kind {
                Kind::Dummy(e) => Some((j, e)),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let (_, first) = *ups.first()?;
        let kind = self.kinds[first];
        let said = self.input.edges[first].said;
        if ups.len() < 2
            || kind.2
            || ups
                .iter()
                .any(|&(_, e)| self.kinds[e] != kind || self.input.edges[e].said != said)
        {
            return None;
        }
        let span = |e: usize| {
            self.items
                .iter()
                .filter(|item| item.kind == Kind::Dummy(e))
                .count()
        };
        let longest = ups.iter().map(|&(_, e)| span(e)).max()?;
        let mut top = ups.iter().filter(|&&(_, e)| span(e) == longest);
        let lane = top.next()?.0;
        top.next().is_none().then_some(lane)
    }

    /// The sibling that `i` faces around its neighbour `j`, and the next sibling of `i` toward
    /// the middle. The siblings are the neighbours of `j` on the side of `i`, in their order.
    /// `None` for the middle one and for a neighbour alone.
    pub(super) fn mirror(&self, i: usize, j: usize) -> Option<(usize, usize)> {
        let links = if self.up[j].contains(&i) {
            &self.up[j]
        } else {
            &self.down[j]
        };
        let r = self.items[i].rank;
        let mut list: Vec<usize> = links
            .iter()
            .copied()
            .filter(|&l| !matches!(self.items[l].kind, Kind::Border(..)))
            .collect();
        list.sort_by_key(|&l| self.order[r].iter().position(|&o| o == l).unwrap_or(0));
        let k = list.iter().position(|&l| l == i)?;
        let n = list.len();
        let m = list[n - 1 - k];
        let inner = if 2 * k + 1 < n {
            list[k + 1]
        } else {
            list[k.saturating_sub(1)]
        };
        // Siblings that reach `j` by sides across the flow face each other only from opposite
        // sides.
        let sides = self.sides.borrow();
        let opposite = match (sides.get(&(j, i)), sides.get(&(j, m))) {
            (Some(a), Some(b)) => a != b,
            _ => true,
        };
        (m != i && opposite).then_some((m, inner))
    }

    /// Whether the link between `i` and `j` leaves or reaches a node by a side across the flow and
    /// asks no position: a fork keeps its pull.
    pub(super) fn loose(&self, i: usize, j: usize) -> bool {
        self.lateral.borrow().contains(&(i, j))
            && self.fork_offset(i, j).is_none()
            && self.fork_offset(j, i).is_none()
    }

    /// How far across from its neighbour `j` item `i` wants to sit: past a side vertex for the
    /// outer child of a fork, else so that their edge runs straight between its 2 ports.
    pub(super) fn want(&self, i: usize, j: usize) -> f64 {
        if let Some(o) = self.fork_offset(j, i) {
            return o;
        }
        if let Some(o) = self.fork_offset(i, j) {
            return -o;
        }
        self.offset(j, i) - self.offset(i, j)
    }

    /// Where the edge from item `i` to its neighbour `j` attaches across, from the centre of `i`:
    /// n edges on a side sit at (k + 1) / (n + 1) of it, in the order of their neighbours.
    pub(super) fn offset(&self, i: usize, j: usize) -> f64 {
        let Kind::Node(v) = self.items[i].kind else {
            return 0.0;
        };
        // Arrivals that share a lane aim at the middle of the side: the node stands centred on
        // them.
        if self.up[i].contains(&j) && self.shares(i) {
            return 0.0;
        }
        let links = if self.down[i].contains(&j) {
            &self.down[i]
        } else {
            &self.up[i]
        };
        let lateral = self.lateral.borrow();
        let mut list: Vec<usize> = links
            .iter()
            .copied()
            .filter(|&l| !matches!(self.items[l].kind, Kind::Border(..)))
            .filter(|&l| l == j || !lateral.contains(&(i, l)))
            .collect();
        let r = self.items[j].rank;
        list.sort_by_key(|&l| self.order[r].iter().position(|&o| o == l).unwrap_or(0));
        let n = list.len();
        let k = list.iter().position(|&l| l == j).unwrap_or(0);
        let lo = self.input.nodes[v].lo;
        -lo + 2.0 * lo * (k + 1) as f64 / (n + 1) as f64
    }

    /// How far across from the centre of item `i` an edge to its neighbour may attach: 0 for a
    /// node with that edge alone on its side, which takes the middle.
    pub(super) fn end_slack(&self, i: usize, downward: bool) -> f64 {
        let Kind::Node(v) = self.items[i].kind else {
            return 0.0;
        };
        let links = if downward { &self.down[i] } else { &self.up[i] };
        let shared = links
            .iter()
            .filter(|&&j| !matches!(self.items[j].kind, Kind::Border(..)))
            .count()
            > 1;
        if shared {
            side_reach(&self.input.nodes[v])
        } else {
            0.0
        }
    }

    /// Moves each block that is not a group border to where more of its links run straight,
    /// within the room its ranks leave: the order stays, so no crossing comes.
    pub(super) fn straighten(&self, mut x: Vec<f64>, members: &[Vec<usize>]) -> Vec<f64> {
        let count = self.items.len();
        let mut place = vec![(0usize, 0usize); count];
        for (r, rank) in self.order.iter().enumerate() {
            for (p, &i) in rank.iter().enumerate() {
                place[i] = (r, p);
            }
        }
        for _ in 0..6 {
            let mut moved = false;
            for list in members.iter().filter(|m| !m.is_empty()) {
                // A group border stays, and so does a node with several parents, at their median.
                let border = |i: usize| matches!(self.items[i].kind, Kind::Border(..));
                let merge = |i: usize| {
                    matches!(self.items[i].kind, Kind::Node(_))
                        && self.up[i].iter().filter(|&&j| !border(j)).count() > 1
                };
                if list.iter().any(|&i| border(i) || merge(i)) {
                    continue;
                }
                let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
                let mut targets = Vec::new();
                for &i in list {
                    for &j in self.up[i].iter().chain(&self.down[i]) {
                        if list.contains(&j)
                            || matches!(self.items[j].kind, Kind::Border(..))
                            || self.loose(i, j)
                        {
                            continue;
                        }
                        targets.push(x[j] + self.want(i, j));
                    }
                    let (r, p) = place[i];
                    let rank = &self.order[r];
                    if p > 0 {
                        let l = rank[p - 1];
                        lo = lo.max(x[l] + self.separation(l, i));
                    }
                    if p + 1 < rank.len() {
                        let n = rank[p + 1];
                        hi = hi.min(x[n] - self.separation(i, n));
                    }
                    for &(a, b, s) in self.reach.borrow().iter() {
                        if b == i {
                            lo = lo.max(x[a] + s);
                        }
                        if a == i {
                            hi = hi.min(x[b] - s);
                        }
                    }
                }
                let at = x[list[0]];
                let straight = |t: f64| targets.iter().filter(|&&u| (u - t).abs() < 0.5).count();
                let now = straight(at);
                let best = targets
                    .iter()
                    .copied()
                    .filter(|&t| t >= lo - 1e-9 && t <= hi + 1e-9)
                    .map(|t| (straight(t), -(t - at).abs(), t))
                    .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
                if let Some((more, _, to)) = best
                    && more > now
                {
                    for &i in list {
                        x[i] = to;
                    }
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        x
    }

    /// Width of the layout with every block pushed to the left as far as the constraints let it.
    pub(super) fn compact_width(
        &self,
        block: &[usize],
        topo: &[usize],
        pairs: &[(usize, usize, f64)],
    ) -> f64 {
        let count = block.len();
        let (start, from) = incoming(block, pairs);
        let mut x = vec![0.0f64; count];
        for &b in topo {
            for &(a, s) in &from[start[b]..start[b + 1]] {
                x[b] = x[b].max(x[a] + s);
            }
        }
        let hi = (0..count)
            .map(|i| x[block[i]] + self.items[i].hi)
            .fold(f64::NEG_INFINITY, f64::max);
        let lo = (0..count)
            .map(|i| x[block[i]] - self.items[i].lo)
            .fold(f64::INFINITY, f64::min);
        hi - lo
    }

    /// Where the border `right` of group `g` would touch what the group holds.
    pub(super) fn hug(&self, g: usize, right: bool, x: &[f64], block: &[usize]) -> Option<f64> {
        let pad = self.input.spacing.pad;
        let inside = (0..self.items.len()).filter(|&i| {
            self.chain_of(i).contains(&g)
                && self.items[i].kind != Kind::Border(g, !right)
                && self.items[i].kind != Kind::Border(g, right)
        });
        if right {
            inside
                .map(|i| x[block[i]] + self.items[i].hi + pad)
                .reduce(f64::max)
        } else {
            inside
                .map(|i| x[block[i]] - self.items[i].lo - pad)
                .reduce(f64::min)
        }
    }
}

/// What pulls a block across in a round of the placement.
pub(super) enum Pull {
    /// A group border, toward what its group holds: the group and the side.
    Hug(usize, bool),
    /// A link by a side across the flow, toward the mirror of a sibling around their common
    /// neighbour: that neighbour, the sibling and the weight.
    Mirror(usize, usize, f64),
    /// A node linked by sides across the flow, toward the middle of 2 siblings that face each
    /// other around it: the 2 siblings and the weight.
    Mid(usize, usize, f64),
    /// A link to another block: that block, the weight, and the offset wanted from it.
    Link(usize, f64, f64),
}

/// Buffers to try merges of blocks, kept from one try to the next.
pub(super) struct Probe {
    /// The blocks each block must precede, with the separations, as slices of one list.
    start: Vec<usize>,
    fill: Vec<usize>,
    next: Vec<(usize, f64)>,
    indegree: Vec<usize>,
    ready: Vec<usize>,
    /// The position of each block pushed to the left.
    x: Vec<f64>,
}

impl Probe {
    pub(super) fn new(count: usize, pairs: usize) -> Probe {
        Probe {
            start: vec![0; count + 1],
            fill: vec![0; count + 1],
            next: vec![(0, 0.0); pairs],
            indegree: vec![0; count],
            ready: Vec::with_capacity(count),
            x: vec![0.0; count],
        }
    }

    /// The compact width of `lay` with the items in `block`, as `Layout::compact_width` finds
    /// it, or `None` when the constraints make a cycle.
    pub(super) fn width(
        &mut self,
        lay: &Layout,
        block: &[usize],
        pairs: &[(usize, usize, f64)],
    ) -> Option<f64> {
        let n = block.len();
        self.start.fill(0);
        self.indegree.fill(0);
        for &(a, b, _) in pairs {
            let (a, b) = (block[a], block[b]);
            if a == b {
                return None;
            }
            self.start[a + 1] += 1;
            self.indegree[b] += 1;
        }
        for k in 0..n {
            self.start[k + 1] += self.start[k];
        }
        self.fill.copy_from_slice(&self.start);
        for &(a, b, s) in pairs {
            let a = block[a];
            self.next[self.fill[a]] = (block[b], s);
            self.fill[a] += 1;
        }
        // Each block takes its place once all the blocks before it have theirs.
        self.x.fill(0.0);
        self.ready.clear();
        let mut roots = 0;
        for (b, &root) in block.iter().enumerate() {
            if root == b {
                roots += 1;
                if self.indegree[b] == 0 {
                    self.ready.push(b);
                }
            }
        }
        let mut placed = 0;
        while let Some(b) = self.ready.pop() {
            placed += 1;
            for k in self.start[b]..self.start[b + 1] {
                let (c, s) = self.next[k];
                self.x[c] = self.x[c].max(self.x[b] + s);
                self.indegree[c] -= 1;
                if self.indegree[c] == 0 {
                    self.ready.push(c);
                }
            }
        }
        if placed != roots {
            return None;
        }
        let hi = (0..n)
            .map(|i| self.x[block[i]] + lay.items[i].hi)
            .fold(f64::NEG_INFINITY, f64::max);
        let lo = (0..n)
            .map(|i| self.x[block[i]] - lay.items[i].lo)
            .fold(f64::INFINITY, f64::min);
        Some(hi - lo)
    }
}

/// The blocks in an order where each constraint goes forward, `None` when they make a cycle.
pub(super) fn topological(block: &[usize], pairs: &[(usize, usize, f64)]) -> Option<Vec<usize>> {
    let n = block.len();
    // The blocks each block must precede, in the order of the pairs, as slices of one list.
    let mut start = vec![0usize; n + 1];
    let mut indegree = vec![0usize; n];
    for &(a, b, _) in pairs {
        let (a, b) = (block[a], block[b]);
        if a == b {
            return None;
        }
        start[a + 1] += 1;
        indegree[b] += 1;
    }
    for k in 0..n {
        start[k + 1] += start[k];
    }
    let mut fill = start.clone();
    let mut next = vec![0usize; pairs.len()];
    for &(a, b, _) in pairs {
        let a = block[a];
        next[fill[a]] = block[b];
        fill[a] += 1;
    }
    let roots: Vec<usize> = (0..n).filter(|&b| block[b] == b).collect();
    let mut ready: Vec<usize> = roots
        .iter()
        .rev()
        .copied()
        .filter(|&b| indegree[b] == 0)
        .collect();
    let mut order = Vec::with_capacity(roots.len());
    while let Some(b) = ready.pop() {
        order.push(b);
        for &c in next[start[b]..start[b + 1]].iter().rev() {
            indegree[c] -= 1;
            if indegree[c] == 0 {
                ready.push(c);
            }
        }
    }
    (order.len() == roots.len()).then_some(order)
}

/// The blocks that each block must follow, with their separations, in the order of the pairs, as
/// slices of one list: those of block `b` lie from `start[b]` to `start[b + 1]`.
pub(super) fn incoming(
    block: &[usize],
    pairs: &[(usize, usize, f64)],
) -> (Vec<usize>, Vec<(usize, f64)>) {
    let n = block.len();
    let mut start = vec![0usize; n + 1];
    for &(_, b, _) in pairs {
        start[block[b] + 1] += 1;
    }
    for k in 0..n {
        start[k + 1] += start[k];
    }
    let mut fill = start.clone();
    let mut from = vec![(0usize, 0.0f64); pairs.len()];
    for &(a, b, s) in pairs {
        let b = block[b];
        from[fill[b]] = (block[a], s);
        fill[b] += 1;
    }
    (start, from)
}

/// Places blocks as close as the constraints let them to where they want to be, with buffers
/// kept from one placement to the next over the same constraints.
pub(super) struct Projector {
    /// The constraints that end at each block, `(a, s)` for `x[b] - x[a] >= s`, in their order.
    incoming: Vec<Vec<(usize, f64)>>,
    /// The cluster of each block, `usize::MAX` before it is placed, and its offset in it.
    cluster: Vec<usize>,
    offset: Vec<f64>,
    /// The blocks of each cluster.
    vars: Vec<Vec<usize>>,
    /// The position of each cluster, and its sums of weights and of weighted wishes.
    posn: Vec<f64>,
    wsum: Vec<f64>,
    wdsum: Vec<f64>,
}

impl Projector {
    /// A projector for the constraints `cons` between `count` blocks.
    pub(super) fn new(cons: &[(usize, usize, f64)], count: usize) -> Projector {
        let mut incoming: Vec<Vec<(usize, f64)>> = vec![Vec::new(); count];
        for &(a, b, s) in cons {
            incoming[b].push((a, s));
        }
        Projector {
            incoming,
            cluster: vec![usize::MAX; count],
            offset: vec![0.0; count],
            vars: vec![Vec::new(); count],
            posn: vec![0.0; count],
            wsum: vec![0.0; count],
            wdsum: vec![0.0; count],
        }
    }

    /// Positions of the blocks closest to `desired`, weighed by `weight`, that keep every
    /// constraint. Blocks come in an order where each constraint goes forward.
    pub(super) fn project(
        &mut self,
        blocks: &[usize],
        desired: &[f64],
        weight: &[f64],
    ) -> Vec<f64> {
        let count = self.cluster.len();
        self.cluster.fill(usize::MAX);
        self.offset.fill(0.0);
        self.posn.fill(0.0);
        self.wsum.fill(0.0);
        self.wdsum.fill(0.0);
        for v in &mut self.vars {
            v.clear();
        }
        let Projector {
            incoming,
            cluster,
            offset,
            vars,
            posn,
            wsum,
            wdsum,
        } = self;
        // Each variable sits in a cluster at an offset from the cluster position.
        for &v in blocks {
            cluster[v] = v;
            vars[v].push(v);
            wsum[v] = weight[v];
            wdsum[v] = weight[v] * desired[v];
            posn[v] = desired[v];
            let mut c = v;
            loop {
                let mut worst: Option<(usize, usize, f64, f64)> = None;
                for &m in &vars[c] {
                    for &(a, s) in &incoming[m] {
                        let ca = cluster[a];
                        if ca == c || ca == usize::MAX {
                            continue;
                        }
                        let violation = posn[ca] + offset[a] + s - (posn[c] + offset[m]);
                        if violation > 1e-9 && worst.is_none_or(|w| violation > w.3) {
                            worst = Some((a, m, s, violation));
                        }
                    }
                }
                let Some((a, m, s, _)) = worst else { break };
                let target = cluster[a];
                let shift = offset[a] + s - offset[m];
                let moved = std::mem::take(&mut vars[c]);
                for &u in &moved {
                    offset[u] += shift;
                    cluster[u] = target;
                    wdsum[target] += weight[u] * (desired[u] - offset[u]);
                    wsum[target] += weight[u];
                }
                vars[target].extend(moved);
                posn[target] = wdsum[target] / wsum[target];
                c = target;
            }
        }
        (0..count)
            .map(|v| {
                if cluster[v] == usize::MAX {
                    0.0
                } else {
                    posn[cluster[v]] + offset[v]
                }
            })
            .collect()
    }
}

/// The ends of the edges as the drawing sees them, for `Layout::straight_ports`.
pub(super) struct Ends<'a> {
    pub(super) edge_items: &'a [Vec<usize>],
    pub(super) oriented: &'a [(usize, usize)],
    pub(super) flat: &'a [Option<bool>],
    pub(super) back: &'a [bool],
    pub(super) node_item: &'a [usize],
}

impl Layout<'_> {
    /// Moves nodes, decisions aside, to where more edges of the drawing run straight. A node
    /// pushes the items of its rank that stand in its way: the order stays, so no crossing
    /// comes. A move is kept when the drawing holds more straight edges.
    ///
    /// The ports of a side slide within its reach, in the order of their edges, 1 gap apart.
    /// An edge alone on a side keeps the middle.
    /// The bend of a short edge follows onto the straight line.
    /// `sides` gives the edges that take a side across the flow at each placement.
    pub(super) fn straight_ports(
        &self,
        ends: &Ends,
        sides: &dyn Fn(&[f64]) -> Sides,
        x: &mut Vec<f64>,
    ) {
        let Ends {
            edge_items,
            oriented,
            flat,
            back,
            node_item,
        } = *ends;
        let input = self.input;
        let n = input.nodes.len();
        let count = self.items.len();
        let mut place = vec![(0usize, 0usize); count];
        for (r, rank) in self.order.iter().enumerate() {
            for (p, &i) in rank.iter().enumerate() {
                place[i] = (r, p);
            }
        }
        let edges: Vec<usize> = (0..edge_items.len())
            .filter(|&e| flat[e].is_none())
            .collect();
        let diamond = |v: usize| input.nodes[v].outline == Outline::Diamond;
        let mut edges_of: Vec<Vec<usize>> = vec![Vec::new(); n];
        for &e in &edges {
            edges_of[oriented[e].0].push(e);
            edges_of[oriented[e].1].push(e);
        }
        // A node on a cycle keeps its place: its edges back share its sides.
        // A node with 2 targets or more in the next rank of nodes stays centred between them.
        let movable = |v: usize| {
            let targets = edges_of[v]
                .iter()
                .filter(|&&e| oriented[e].0 == v && edge_items[e].len() == 3)
                .count();
            !diamond(v)
                && self.items[node_item[v]].group.is_none()
                && !edges_of[v].is_empty()
                && edges_of[v].iter().all(|&e| !back[e])
                && targets < 2
        };
        let side_of = |s: &Sides, v: usize, lower: bool| -> Vec<usize> {
            edges
                .iter()
                .copied()
                .filter(|&e| {
                    if lower {
                        oriented[e].0 == v && s.0[e].is_none()
                    } else {
                        oriented[e].1 == v && s.1[e].is_none()
                    }
                })
                .collect()
        };
        // The offsets where the port of `e` at node `v` may sit, on its lower side with `lower`.
        // The ports of a fan stand at (k + 1) / (n + 1) of their side.
        // Only the middle edge of an odd fan runs straight: the fan stays balanced around it.
        // An even fan of 4 or more with labels may keep one of its 2 middle edges straight.
        // Another even fan keeps its edges as diagonals.
        // Other ports slide within the reach of the side, in the order of their edges, 1 gap
        // apart, and a port alone keeps the middle.
        // Arrivals that share a lane share the middle.
        let range = |x: &[f64], s: &Sides, v: usize, e: usize, lower: bool| {
            if diamond(v) || back[e] {
                return None;
            }
            let i = node_item[v];
            let mut side = side_of(s, v, lower);
            if !side.contains(&e) {
                return None;
            }
            if !lower && self.shares(i) {
                return Some((0.0, 0.0));
            }
            let next = |f: usize| {
                let list = &edge_items[f];
                if lower {
                    x[list[1]]
                } else {
                    x[list[list.len() - 2]]
                }
            };
            side.sort_by(|&a, &b| next(a).total_cmp(&next(b)).then(a.cmp(&b)));
            let k = side.iter().position(|&f| f == e)?;
            let m = side.len();
            if self.merges(i, !lower) {
                let labelled = m >= 4
                    && side
                        .iter()
                        .all(|&f| edge_items[f].len() == 3 && self.items[edge_items[f][1]].label);
                let middle = 2 * k + 1 == m || labelled && (2 * k + 2 == m || 2 * k == m);
                if !middle {
                    return None;
                }
                let lo = input.nodes[v].lo;
                let at = -lo + 2.0 * lo * (k + 1) as f64 / (m + 1) as f64;
                return Some((at, at));
            }
            if m == 1 {
                return Some((0.0, 0.0));
            }
            let room = port_room(&input.nodes[v]);
            let (lo, hi) = (
                -room + k as f64 * MIN_GAP,
                room - (m - 1 - k) as f64 * MIN_GAP,
            );
            (lo <= hi).then_some((lo, hi))
        };
        // The line across where edge `e` runs straight, its bends on it. `None` when its ports
        // cannot face each other or a bend cannot stand there.
        let line = |x: &[f64], s: &Sides, e: usize| -> Option<f64> {
            let (u, w) = oriented[e];
            let list = &edge_items[e];
            let inner = &list[1..list.len() - 1];
            let (a, b) = range(x, s, u, e, true)?;
            let (c, d) = range(x, s, w, e, false)?;
            let (xu, xw) = (x[node_item[u]], x[node_item[w]]);
            let lo = (xu + a).max(xw + c);
            let hi = (xu + b).min(xw + d);
            if lo > hi + 0.05 {
                return None;
            }
            let hi = hi.max(lo);
            if inner.len() == 1 {
                let (r, p) = place[inner[0]];
                let rank = &self.order[r];
                let (mut bl, mut bh) = (lo, hi);
                if p > 0 {
                    let l = rank[p - 1];
                    bl = bl.max(x[l] + self.separation(l, inner[0]));
                }
                if p + 1 < rank.len() {
                    let m = rank[p + 1];
                    bh = bh.min(x[m] - self.separation(inner[0], m));
                }
                return (bl <= bh + 1e-6).then(|| x[inner[0]].clamp(bl, bh.max(bl)));
            }
            let lane = x[inner[0]];
            let flat = inner.iter().all(|&i| (x[i] - lane).abs() < 0.05);
            (flat && lane > lo - 0.05 && lane < hi + 0.05).then_some(lane)
        };
        // Whether long edge `e` runs straight out of the port of its source, its lane level
        // and within the reach of that port, when it turns into a side of its target.
        let out_straight = |x: &[f64], s: &Sides, e: usize| {
            let list = &edge_items[e];
            if list.len() <= 3 || s.1[e].is_none() || s.0[e].is_some() {
                return false;
            }
            let inner = &list[1..list.len() - 1];
            let lane = x[inner[0]];
            let u = oriented[e].0;
            inner.iter().all(|&i| (x[i] - lane).abs() < 0.05)
                && range(x, s, u, e, true).is_some_and(|(a, b)| {
                    let c = x[node_item[u]];
                    lane > c + a - 0.05 && lane < c + b + 0.05
                })
        };
        // The straight edges of a placement, the bends of short ones moved onto their lines.
        // The lines are found on the placement as it stands, then the bends move onto them.
        let settle = |x: &mut Vec<f64>| -> Vec<bool> {
            let straight = |x: &[f64], s: &Sides| {
                edges
                    .iter()
                    .map(|&e| !back[e] && (line(x, s, e).is_some() || out_straight(x, s, e)))
                    .collect()
            };
            // A bend that moves may change the sides of the others: the moves repeat until
            // the bends hold, once per edge at most.
            for _ in 0..edges.len() {
                let s = sides(x);
                let moves: Vec<(usize, f64)> = edges
                    .iter()
                    .filter(|&&e| !back[e] && edge_items[e].len() == 3)
                    .filter_map(|&e| line(x, &s, e).map(|t| (edge_items[e][1], t)))
                    .filter(|&(i, t)| (x[i] - t).abs() > 0.05)
                    .collect();
                if moves.is_empty() {
                    break;
                }
                for (i, t) in moves {
                    x[i] = t;
                }
            }
            let s = sides(x);
            straight(x, &s)
        };
        // A placement gains when it keeps every straight edge and adds one.
        let count = |set: &[bool]| set.iter().filter(|&&b| b).count();
        let gains = |new: &[bool], old: &[bool]| {
            new.iter().zip(old).all(|(&a, &b)| a || !b) && count(new) > count(old)
        };
        // Moves item `i` to `t`, the items of its rank pushed out of its way.
        let shove = |x: &mut Vec<f64>, i: usize, t: f64| {
            let (r, p) = place[i];
            let rank = &self.order[r];
            x[i] = t;
            for q in p + 1..rank.len() {
                let (a, b) = (rank[q - 1], rank[q]);
                let least = x[a] + self.separation(a, b);
                if x[b] >= least - 1e-9 {
                    break;
                }
                x[b] = least;
            }
            for q in (0..p).rev() {
                let (a, b) = (rank[q], rank[q + 1]);
                let most = x[b] - self.separation(a, b);
                if x[a] <= most + 1e-9 {
                    break;
                }
                x[a] = most;
            }
        };
        // Node moves, each kept when the drawing gains a straight edge, until none helps.
        let nodes = |best_x: &mut Vec<f64>, best: &mut Vec<bool>| {
            // Each move adds a straight edge: the moves end.
            loop {
                let mut moved = false;
                for v in (0..n).filter(|&v| movable(v)) {
                    let i = node_item[v];
                    // The positions that bring an edge of `v` straight: the ends of its range,
                    // with the sides as they stand and with the short edges of `v` along the
                    // flow.
                    let now = sides(best_x);
                    let mut along = now.clone();
                    for &e in edges_of[v].iter().filter(|&&e| edge_items[e].len() == 3) {
                        along.0[e] = None;
                        along.1[e] = None;
                    }
                    let mut tries = Vec::new();
                    for (s, e) in [now, along]
                        .iter()
                        .flat_map(|s| edges_of[v].iter().map(move |&e| (s, e)))
                    {
                        let (u, w) = oriented[e];
                        let lower = u == v;
                        let other = if lower { w } else { u };
                        let (Some((a, b)), Some((c, d))) = (
                            range(best_x, s, v, e, lower),
                            range(best_x, s, other, e, !lower),
                        ) else {
                            continue;
                        };
                        let list = &edge_items[e];
                        let far = if list.len() > 3 {
                            let lane = best_x[if lower { list[1] } else { list[list.len() - 2] }];
                            (lane, lane)
                        } else {
                            let o = best_x[node_item[other]];
                            (o + c, o + d)
                        };
                        tries.extend([far.0 - b, far.1 - a]);
                        // The bend of a short edge stops at its neighbours in its rank.
                        if list.len() == 3 {
                            let d = list[1];
                            let (r, p) = place[d];
                            let rank = &self.order[r];
                            if p > 0 {
                                let l = rank[p - 1];
                                let t = best_x[l] + self.separation(l, d);
                                tries.extend([t - a, t - b]);
                            }
                            if p + 1 < rank.len() {
                                let m = rank[p + 1];
                                let t = best_x[m] - self.separation(d, m);
                                tries.extend([t - a, t - b]);
                            }
                        }
                    }
                    let at = best_x[i];
                    let was = sides(best_x);
                    let mut found: Option<(Vec<bool>, f64, Vec<f64>)> = None;
                    for t in tries {
                        if (t - at).abs() < 0.05 {
                            continue;
                        }
                        let mut y = best_x.clone();
                        shove(&mut y, i, t);
                        let set = settle(&mut y);
                        // A move never takes a side across the flow from an edge that it does not
                        // make straight.
                        let now = sides(&y);
                        let lost = edges.iter().enumerate().any(|(k, &e)| {
                            !set[k]
                                && (was.0[e].is_some() && now.0[e].is_none()
                                    || was.1[e].is_some() && now.1[e].is_none())
                        });
                        if lost {
                            continue;
                        }
                        let better = found.as_ref().is_none_or(|f| {
                            count(&set) > count(&f.0)
                                || count(&set) == count(&f.0) && (t - at).abs() < (f.1 - at).abs()
                        });
                        if gains(&set, best) && better {
                            found = Some((set, t, y));
                        }
                    }
                    if let Some((set, _, y)) = found {
                        *best = set;
                        *best_x = y;
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
        };
        let mut best_x = x.clone();
        let mut best = settle(&mut best_x);
        let before = best.clone();
        nodes(&mut best_x, &mut best);
        // The lane of a long edge that turns into a side of its target moves to the height of
        // the port of its source, the items of its ranks pushed out of its way, the nodes moved
        // again after it.
        for &e in &edges {
            let list = &edge_items[e];
            let u = oriented[e].0;
            if back[e] || list.len() <= 3 || !movable(u) {
                continue;
            }
            let mut s = sides(&best_x);
            if s.1[e].is_none() || out_straight(&best_x, &s, e) {
                continue;
            }
            s.0[e] = None;
            let Some((a, b)) = range(&best_x, &s, u, e, true) else {
                continue;
            };
            let inner = &list[1..list.len() - 1];
            let c = best_x[node_item[u]];
            let lane = best_x[inner[0]];
            let mut found: Option<(Vec<bool>, Vec<f64>)> = None;
            for t in [c + a, c + b] {
                if (t - lane).abs() < 0.05 {
                    continue;
                }
                let mut y = best_x.clone();
                for &i in inner {
                    shove(&mut y, i, t);
                }
                let mut set = settle(&mut y);
                nodes(&mut y, &mut set);
                if !out_straight(&y, &sides(&y), e) {
                    continue;
                }
                if gains(&set, &best) && found.as_ref().is_none_or(|f| count(&set) > count(&f.0)) {
                    found = Some((set, y));
                }
            }
            if let Some((set, y)) = found {
                best = set;
                best_x = y;
            }
        }
        if gains(&best, &before) {
            *x = best_x;
        }
    }

    /// Moves each node that a fan reaches, decisions and members of groups aside, so that the
    /// fan spreads evenly around it: an odd fan keeps its middle edge straight, an even one
    /// stands halfway between the places where its 2 middle edges run straight.
    /// An even fan of 4 or more with labels keeps the nearer of its 2 middle edges straight,
    /// its labels on both sides of it.
    /// The larger side of a node with a fan on both sides leads, its arrivals when both are
    /// equal.
    /// The node pushes the items of its rank out of its way, and its side branches stand next
    /// to it.
    /// The bends of its fan sit halfway between their ports.
    pub(super) fn balance_fans(&self, x: &mut [f64]) {
        let count = self.items.len();
        let mut place = vec![(0usize, 0usize); count];
        for (r, rank) in self.order.iter().enumerate() {
            for (p, &i) in rank.iter().enumerate() {
                place[i] = (r, p);
            }
        }
        let shove = |x: &mut [f64], i: usize, t: f64| {
            let (r, p) = place[i];
            let rank = &self.order[r];
            x[i] = t;
            for q in p + 1..rank.len() {
                let (a, b) = (rank[q - 1], rank[q]);
                let least = x[a] + self.separation(a, b);
                if x[b] >= least - 1e-9 {
                    break;
                }
                x[b] = least;
            }
            for q in (0..p).rev() {
                let (a, b) = (rank[q], rank[q + 1]);
                let most = x[b] - self.separation(a, b);
                if x[a] <= most + 1e-9 {
                    break;
                }
                x[a] = most;
            }
        };
        // The bends of the fan of item `i` toward the rank before with `up`, with the node each
        // one leads to, in the order of the bends.
        let fan_of = |i: usize, up: bool| -> Vec<(usize, usize)> {
            if !self.merges(i, up) || up && self.shares(i) {
                return Vec::new();
            }
            let links = if up { &self.up[i] } else { &self.down[i] };
            let mut fan: Vec<(usize, usize)> = links
                .iter()
                .filter(|&&d| matches!(self.items[d].kind, Kind::Dummy(_)))
                .filter_map(|&d| {
                    let w = *if up { &self.up[d] } else { &self.down[d] }.first()?;
                    matches!(self.items[w].kind, Kind::Node(_)).then_some((d, w))
                })
                .collect();
            fan.sort_by_key(|&(d, _)| place[d].1);
            fan
        };
        for r in 0..self.order.len() {
            for i in self.order[r].clone() {
                let Kind::Node(v) = self.items[i].kind else {
                    continue;
                };
                let diamond = self.input.nodes[v].outline == Outline::Diamond;
                let (mut arrivals, departures) = (fan_of(i, true), fan_of(i, false));
                // The arrivals of a decision from the rank before, each by a single bend.
                if diamond {
                    arrivals = self.decision_fan(i);
                }
                // A node in a group, or a decision, keeps its place: the sources of its fan of
                // arrivals that have no other edge and no group stand over their ports instead,
                // evenly around it.
                if self.items[i].group.is_some() || diamond {
                    let alone = |w: usize| {
                        self.items[w].group.is_none() && self.up[w].len() + self.down[w].len() == 1
                    };
                    let m = arrivals.len();
                    if m < 2 || !arrivals.iter().all(|&(_, w)| alone(w)) {
                        continue;
                    }
                    let lo = self.input.nodes[v].lo;
                    let port = |k: usize| {
                        if diamond {
                            Self::face_port(m, k, lo)
                        } else {
                            -lo + 2.0 * lo * (k + 1) as f64 / (m + 1) as f64
                        }
                    };
                    for (k, &(d, w)) in arrivals.iter().enumerate() {
                        shove(x, w, x[i] + port(k) - self.offset(w, d));
                    }
                    // The sources then stand evenly around the node.
                    let (first, last) = (arrivals[0].1, arrivals[m - 1].1);
                    let shift = x[i] - (x[first] + x[last]) / 2.0;
                    let order: Vec<usize> = if shift > 0.0 {
                        (0..m).rev().collect()
                    } else {
                        (0..m).collect()
                    };
                    for k in order {
                        let w = arrivals[k].1;
                        shove(x, w, x[w] + shift);
                    }
                    for (k, &(d, w)) in arrivals.iter().enumerate() {
                        let mid = (x[w] + self.offset(w, d) + x[i] + port(k)) / 2.0;
                        shove(x, d, mid);
                    }
                    continue;
                }
                let fan = if departures.len() > arrivals.len() {
                    departures
                } else {
                    arrivals
                };
                let m = fan.len();
                if m < 2 {
                    continue;
                }
                let lo = self.input.nodes[v].lo;
                let port = |k: usize| -lo + 2.0 * lo * (k + 1) as f64 / (m + 1) as f64;
                let here = x[i];
                let straight = |k: usize| {
                    let (d, w) = fan[k];
                    x[w] + self.offset(w, d) - port(k)
                };
                let labelled = m >= 4 && fan.iter().all(|&(d, _)| self.items[d].label);
                let t = if m % 2 == 1 {
                    straight(m / 2)
                } else if labelled {
                    let (a, b) = (straight(m / 2 - 1), straight(m / 2));
                    if (a - here).abs() <= (b - here).abs() {
                        a
                    } else {
                        b
                    }
                } else {
                    (straight(m / 2 - 1) + straight(m / 2)) / 2.0
                };
                if (t - here).abs() < 0.05 {
                    continue;
                }
                shove(x, i, t);
                for &(_, branch, _, after) in self.flat.iter().filter(|f| f.0 == i) {
                    let sep = self.separation(i, branch);
                    shove(x, branch, t + if after { sep } else { -sep });
                }
                for (k, &(d, w)) in fan.iter().enumerate() {
                    let mid = (x[w] + self.offset(w, d) + x[i] + port(k)) / 2.0;
                    shove(x, d, mid);
                }
            }
        }
    }
}
