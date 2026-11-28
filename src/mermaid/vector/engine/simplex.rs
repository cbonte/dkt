//! Network simplex on a graph of difference constraints.
//!
//! It is the rank assignment of Gansner, Koutsofios, North and Vo, "A technique for drawing
//! directed graphs", 1993.
//! dot runs it on its auxiliary graph to place the nodes across the ranks.
//!
//! Each arc asks `x[head] - x[tail] >= least` and costs `weight * (x[head] - x[tail])`.
//! The solver returns the positions of least total cost.

/// A constraint and its cost.
#[derive(Clone, Copy, Debug)]
pub(super) struct Arc {
    pub(super) tail: usize,
    pub(super) head: usize,
    pub(super) least: f64,
    pub(super) weight: f64,
}

/// Slack under which an arc is tight, and cut value under which an arc leaves the tree.
const TIGHT: f64 = 1e-9;

/// The positions of `count` variables that meet every arc at the least cost.
/// `None` when the arcs cannot all hold: a cycle of arcs asks a positive length.
pub(super) fn solve(count: usize, arcs: &[Arc]) -> Option<Vec<f64>> {
    let mut x = feasible(count, arcs)?;
    let mut tree = tight_tree(count, arcs, &mut x);
    // Every exchange lowers the cost or keeps it with another tree.
    // The bound only ends a cycle of exchanges that keep the cost.
    let bound = (count + 1) * (arcs.len() + 1);
    for _ in 0..bound {
        let shape = Shape::new(count, arcs, &tree);
        let Some(leave) = shape.leaving(&tree) else {
            break;
        };
        let f = arcs[tree[leave]];
        let child = shape.child(f);
        let Some(enter) = shape.entering(arcs, &tree, &x, f) else {
            break;
        };
        // The head side of the leaving arc moves away from its tail side until the entering
        // arc is tight.
        let s = slack(arcs[enter], &x);
        let sign = if child == f.head { 1.0 } else { -1.0 };
        for (v, at) in x.iter_mut().enumerate() {
            if shape.same_tree(v, child) && shape.under(v, child) {
                *at += sign * s;
            }
        }
        tree[leave] = enter;
    }
    Some(x)
}

/// How much longer than its least an arc is at `x`.
fn slack(a: Arc, x: &[f64]) -> f64 {
    x[a.head] - x[a.tail] - a.least
}

/// Positions that meet every arc: the longest paths from 0.
fn feasible(count: usize, arcs: &[Arc]) -> Option<Vec<f64>> {
    let mut x = vec![0.0; count];
    for _ in 0..=count {
        let mut changed = false;
        for a in arcs {
            if slack(*a, &x) < -TIGHT {
                x[a.head] = x[a.tail] + a.least;
                changed = true;
            }
        }
        if !changed {
            return Some(x);
        }
    }
    None
}

/// A spanning forest of tight arcs, as indices into `arcs`, with `x` moved to make it tight.
///
/// Each tree grows from a root over tight arcs.
/// When it stops, it moves as a whole by the least slack of an arc that joins it to the rest.
/// That arc becomes tight and the tree grows on.
fn tight_tree(count: usize, arcs: &[Arc], x: &mut [f64]) -> Vec<usize> {
    let mut held = vec![false; count];
    let mut tree: Vec<usize> = Vec::new();
    let mut touching: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (k, a) in arcs.iter().enumerate() {
        touching[a.tail].push(k);
        touching[a.head].push(k);
    }
    for root in 0..count {
        if held[root] {
            continue;
        }
        held[root] = true;
        let mut members = vec![root];
        let mut grown = 0;
        loop {
            while grown < members.len() {
                let v = members[grown];
                for &a in &touching[v] {
                    let arc = arcs[a];
                    let w = if arc.tail == v { arc.head } else { arc.tail };
                    if !held[w] && slack(arc, x).abs() <= TIGHT {
                        held[w] = true;
                        members.push(w);
                        tree.push(a);
                    }
                }
                grown += 1;
            }
            let mut best: Option<(f64, usize)> = None;
            for &v in &members {
                for &a in &touching[v] {
                    let arc = arcs[a];
                    if held[arc.tail] != held[arc.head] {
                        let s = slack(arc, x);
                        if best.is_none_or(|b| s < b.0) {
                            best = Some((s, a));
                        }
                    }
                }
            }
            let Some((s, a)) = best else { break };
            // The tree moves toward the arc: up when it holds its tail, down when its head.
            let shift = if held[arcs[a].tail] { s } else { -s };
            for &v in &members {
                x[v] += shift;
            }
            // The tree grows again from every member: the arc is now tight.
            grown = 0;
        }
    }
    tree
}

/// The forest rooted: postorder numbers that tell whether a variable lies under another, and
/// the cut value of each tree arc.
struct Shape {
    /// The root of the tree of each variable.
    root: Vec<usize>,
    /// The postorder number of each variable, and the least number in its subtree.
    lim: Vec<usize>,
    low: Vec<usize>,
    /// The cut value of each tree arc, by its place in the tree.
    cut: Vec<f64>,
}

impl Shape {
    /// The cut value of a tree arc is the weight of the arcs from its tail side to its head side,
    /// less the weight of the arcs back.
    /// The net weight out of a subtree gives it: the arcs inside the subtree cancel.
    fn new(count: usize, arcs: &[Arc], tree: &[usize]) -> Shape {
        let mut adjacent: Vec<Vec<usize>> = vec![Vec::new(); count];
        for (k, &a) in tree.iter().enumerate() {
            adjacent[arcs[a].tail].push(k);
            adjacent[arcs[a].head].push(k);
        }
        let mut out = vec![0.0; count];
        for a in arcs {
            out[a.tail] += a.weight;
            out[a.head] -= a.weight;
        }
        let mut root = vec![usize::MAX; count];
        let mut lim = vec![0; count];
        let mut low = vec![0; count];
        let mut cut = vec![0.0; tree.len()];
        let mut next = 0;
        for r in 0..count {
            if root[r] != usize::MAX {
                continue;
            }
            root[r] = r;
            low[r] = next;
            // Each frame: the variable, the tree arc it came by, the next arc to look at.
            let mut stack: Vec<(usize, Option<usize>, usize)> = vec![(r, None, 0)];
            while let Some(top) = stack.last_mut() {
                let (v, by, i) = *top;
                if i < adjacent[v].len() {
                    top.2 += 1;
                    let k = adjacent[v][i];
                    if Some(k) == by {
                        continue;
                    }
                    let a = arcs[tree[k]];
                    let w = if a.tail == v { a.head } else { a.tail };
                    root[w] = r;
                    low[w] = next;
                    stack.push((w, Some(k), 0));
                    continue;
                }
                stack.pop();
                lim[v] = next;
                next += 1;
                if let Some(k) = by {
                    let a = arcs[tree[k]];
                    cut[k] = if a.tail == v { out[v] } else { -out[v] };
                    let parent = if a.tail == v { a.head } else { a.tail };
                    out[parent] += out[v];
                }
            }
        }
        Shape {
            root,
            lim,
            low,
            cut,
        }
    }

    /// Whether `v` lies in the subtree of `c`.
    fn under(&self, v: usize, c: usize) -> bool {
        self.low[c] <= self.lim[v] && self.lim[v] <= self.lim[c]
    }

    fn same_tree(&self, v: usize, w: usize) -> bool {
        self.root[v] == self.root[w]
    }

    /// The end of tree arc `a` further from the root.
    fn child(&self, a: Arc) -> usize {
        if self.lim[a.tail] < self.lim[a.head] {
            a.tail
        } else {
            a.head
        }
    }

    /// The first tree arc, by its place in the tree, whose cut value is negative.
    fn leaving(&self, tree: &[usize]) -> Option<usize> {
        (0..tree.len()).find(|&k| self.cut[k] < -TIGHT)
    }

    /// The arc of least slack at `x` that goes from the head side of the tree arc `f` to its
    /// tail side, the first one on a tie.
    fn entering(&self, arcs: &[Arc], tree: &[usize], x: &[f64], f: Arc) -> Option<usize> {
        let child = self.child(f);
        let head_side =
            |v: usize| self.same_tree(v, child) && self.under(v, child) == (child == f.head);
        let mut in_tree = vec![false; arcs.len()];
        for &a in tree {
            in_tree[a] = true;
        }
        let mut best: Option<(f64, usize)> = None;
        for (k, a) in arcs.iter().enumerate() {
            if in_tree[k]
                || !head_side(a.tail)
                || head_side(a.head)
                || !self.same_tree(a.head, child)
            {
                continue;
            }
            let s = slack(*a, x);
            if best.is_none_or(|b| s < b.0 - TIGHT) {
                best = Some((s, k));
            }
        }
        best.map(|b| b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(tail: usize, head: usize, least: f64, weight: f64) -> Arc {
        Arc {
            tail,
            head,
            least,
            weight,
        }
    }

    fn cost(arcs: &[Arc], x: &[f64]) -> f64 {
        arcs.iter()
            .map(|a| a.weight * (x[a.head] - x[a.tail]))
            .sum()
    }

    fn holds(arcs: &[Arc], x: &[f64]) -> bool {
        arcs.iter().all(|a| slack(*a, x) >= -1e-6)
    }

    /// The cost of `|x[a] - x[b]|` through a variable `n` below both.
    fn pull(arcs: &mut Vec<Arc>, n: usize, a: usize, b: usize, weight: f64) {
        arcs.push(arc(n, a, 0.0, weight));
        arcs.push(arc(n, b, 0.0, weight));
    }

    #[test]
    fn a_separation_alone_is_met_exactly() {
        let mut arcs = vec![arc(0, 1, 5.0, 0.0)];
        pull(&mut arcs, 2, 0, 1, 1.0);
        let x = solve(3, &arcs).unwrap();
        assert!((x[1] - x[0] - 5.0).abs() < 1e-9, "{x:?}");
    }

    #[test]
    fn a_node_pulled_by_3_others_goes_to_their_median() {
        // 0, 1 and 2 stand in a rank, 10 apart.
        // 3 stands in the next rank, pulled toward each of them.
        let mut arcs = vec![arc(0, 1, 10.0, 0.0), arc(1, 2, 10.0, 0.0)];
        pull(&mut arcs, 4, 0, 3, 1.0);
        pull(&mut arcs, 5, 1, 3, 1.0);
        pull(&mut arcs, 6, 2, 3, 1.0);
        let x = solve(7, &arcs).unwrap();
        assert!(holds(&arcs, &x));
        assert!((x[3] - x[1]).abs() < 1e-9, "{x:?}");
    }

    #[test]
    fn the_heavier_pull_wins() {
        let mut arcs = vec![arc(0, 1, 20.0, 0.0)];
        pull(&mut arcs, 3, 0, 2, 1.0);
        pull(&mut arcs, 4, 1, 2, 3.0);
        let x = solve(5, &arcs).unwrap();
        assert!((x[2] - x[1]).abs() < 1e-9, "{x:?}");
    }

    #[test]
    fn a_cycle_that_asks_too_much_has_no_solution() {
        let arcs = vec![arc(0, 1, 5.0, 1.0), arc(1, 0, -4.0, 1.0)];
        assert!(solve(2, &arcs).is_none());
    }

    #[test]
    fn a_cycle_that_fits_holds_an_equality() {
        // x1 - x0 = 7 exactly, and 2 pulled toward 0.
        let mut arcs = vec![arc(0, 1, 7.0, 0.0), arc(1, 0, -7.0, 0.0)];
        pull(&mut arcs, 3, 0, 2, 1.0);
        pull(&mut arcs, 4, 1, 2, 2.0);
        let x = solve(5, &arcs).unwrap();
        assert!((x[1] - x[0] - 7.0).abs() < 1e-9, "{x:?}");
        assert!((x[2] - x[1]).abs() < 1e-9, "{x:?}");
    }

    #[test]
    fn separate_components_each_find_their_least_cost() {
        let mut arcs = vec![arc(0, 1, 3.0, 0.0), arc(2, 3, 4.0, 0.0)];
        pull(&mut arcs, 4, 0, 1, 1.0);
        pull(&mut arcs, 5, 2, 3, 1.0);
        let x = solve(6, &arcs).unwrap();
        assert!((x[1] - x[0] - 3.0).abs() < 1e-9 && (x[3] - x[2] - 4.0).abs() < 1e-9);
    }

    #[test]
    fn small_random_problems_reach_the_least_cost() {
        // 2 ranks of 2 variables with separations, and pulls between the ranks.
        // Such a problem has an integer optimum, which a search over a grid finds.
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |m: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % m
        };
        for _ in 0..60 {
            let seps = [(0, 1, (1 + next(5)) as f64), (2, 3, (1 + next(5)) as f64)];
            let pulls: Vec<(usize, usize, f64)> = [(0, 2), (0, 3), (1, 3), (1, 2)]
                .iter()
                .map(|&(a, b)| (a, b, next(4) as f64))
                .collect();
            let mut arcs: Vec<Arc> = seps.iter().map(|&(a, b, l)| arc(a, b, l, 0.0)).collect();
            for (k, &(a, b, w)) in pulls.iter().enumerate() {
                pull(&mut arcs, 4 + k, a, b, w);
            }
            let x = solve(8, &arcs).unwrap();
            assert!(holds(&arcs, &x));
            let price =
                |x: &[f64]| -> f64 { pulls.iter().map(|&(a, b, w)| w * (x[a] - x[b]).abs()).sum() };
            let mut best = f64::INFINITY;
            let top = 12;
            for code in 0..(top + 1i32).pow(4) {
                let y: Vec<f64> = (0..4)
                    .map(|k| f64::from(code / (top + 1).pow(k) % (top + 1)))
                    .collect();
                if seps.iter().all(|&(a, b, l)| y[b] - y[a] >= l) {
                    best = best.min(price(&y));
                }
            }
            assert!(
                (price(&x) - best).abs() < 1e-6,
                "{} against {best} for {seps:?} {pulls:?}",
                price(&x)
            );
            assert!((cost(&arcs, &x) - price(&x)).abs() < 1e-6);
        }
    }
}
