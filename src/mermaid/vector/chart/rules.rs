//! The drawing rules of the HTML page, counted on every diagram of the tests.
//!
//! The report test prints how many times each drawing breaks each rule.
//! It never fails on a violation.

use super::fixtures::*;
use super::*;
use crate::mermaid::graph::Edge;

/// A fan out of 3 that meets again in 1 node.
const FAN: &str =
    "flowchart DIR\n  A --> B\n  A --> C\n  A --> D\n  B --> H\n  C --> H\n  D --> H\n";
/// 4 sources into 1 node.
const MERGE: &str = "flowchart DIR\n  S1 --> T\n  S2 --> T\n  S3 --> T\n  S4 --> T\n";
/// 2 nodes with an edge to themselves, 1 of them labelled.
const LOOPS: &str = "flowchart DIR\n  A -- \"retry\" --> A\n  A --> B\n  B --> B\n  B --> C\n";

/// The distance under which 2 positions on the page are one.
pub(in crate::mermaid::vector) const NEAR: f64 = 0.5;
/// The tolerance of a radius or a length computed from the pieces of a path.
const EXACT: f64 = 0.05;
/// The tolerance of a point read back from the SVG, whose numbers keep 1 decimal.
const READ: f64 = 0.25;

/// A rule broken: the rule, how many times, and what breaks it.
struct Found {
    rule: &'static str,
    count: usize,
    detail: String,
}

fn found(rule: &'static str, detail: String) -> Found {
    Found {
        rule,
        count: 1,
        detail,
    }
}

/// A diagram of the corpus and its drawing.
struct Sketch {
    flow: Flow,
    d: Drawing,
    counted: Counted,
    /// The edge of `flow` behind each path of `d.paths`.
    laid: Vec<usize>,
    /// Each edge of a node to itself and its path read back from the SVG, heads included.
    /// `None` when the SVG holds no run that is clearly that loop.
    loops: Vec<(usize, Option<Vec<Seg>>)>,
}

/// How the report takes a rule.
enum Take {
    /// A count that the report shows apart from the violations.
    Count(fn(&Sketch) -> Vec<Found>),
    Check(fn(&Sketch) -> Vec<Found>),
    Not(&'static str),
    Dropped,
}

/// Every rule of the page in its order, and how the report takes it.
fn rule_list() -> Vec<(&'static str, Take)> {
    use Take::{Check, Count, Dropped, Not};
    vec![
        ("L1", Count(l1)),
        ("L2", Check(l2)),
        ("L3", Check(l3)),
        (
            "L4",
            Not("a choice the plan still has to fix: which edge carries the main path"),
        ),
        ("L5", Check(l5)),
        (
            "L6",
            Not("no geometric test of the edges: it sizes the boxes"),
        ),
        (
            "L7",
            Not("a choice the plan still has to fix: which edges leave and come back"),
        ),
        (
            "L8",
            Not("no geometric test: it rules the terminal drawing"),
        ),
        ("D1", Check(d1)),
        ("D2", Check(d2)),
        ("D3", Check(d3)),
        (
            "D4",
            Not("a choice the plan still has to fix: the main path of a decision"),
        ),
        (
            "D5",
            Not("a choice the plan still has to fix: when a decision takes diagonals"),
        ),
        (
            "D6",
            Not("a choice the plan still has to fix: which targets weigh the same"),
        ),
        ("D7", Dropped),
        (
            "D8",
            Not("a choice the plan still has to fix: which targets weigh the same"),
        ),
        (
            "D9",
            Not(
                "a choice the plan still has to fix: when a multiple of 15 degrees reaches the middle",
            ),
        ),
        ("D10", Dropped),
        (
            "D11",
            Not("a choice the plan still has to fix: when a multiple of 15 degrees fits"),
        ),
        (
            "D12",
            Not("a choice the plan still has to fix: when arrivals join 1 shared run"),
        ),
        (
            "D13",
            Not("a choice the plan still has to fix: which edges are long"),
        ),
        (
            "D14",
            Not("a choice the plan still has to fix: which edges are long, and D15 wins over it"),
        ),
        ("D15", Check(d15)),
        ("D16", Check(d16)),
        ("D17", Check(d17)),
        ("D18", Check(d18)),
        (
            "D19",
            Not("a choice the plan still has to fix: where a source with a single edge stands"),
        ),
        (
            "D20",
            Not("a choice the plan still has to fix: which gap holds the label"),
        ),
        ("D21", Dropped),
        (
            "D22",
            Not("a choice the plan still has to fix: which fans take their arrivals square"),
        ),
        (
            "D23",
            Not("a choice the plan still has to fix: where a label goes first"),
        ),
        (
            "D24",
            Not("a choice the plan still has to fix: when a label fits on no run"),
        ),
        (
            "M1",
            Not("a choice the plan still has to fix: what makes 2 edges of one kind"),
        ),
        (
            "M2",
            Not("a choice the plan still has to fix: where a label stands before the merge"),
        ),
        (
            "M3",
            Not("a choice the plan still has to fix: when converging diagonals merge"),
        ),
        ("P1", Check(p1)),
        (
            "P2",
            Not("a choice the plan still has to fix: when a step becomes a diagonal"),
        ),
        (
            "P3",
            Not("a choice the plan still has to fix: when a multiple of 15 degrees fits"),
        ),
        (
            "P4",
            Not("a choice the plan still has to fix: which fans keep a multiple of 15 degrees"),
        ),
        (
            "P5",
            Not("a choice the plan still has to fix: where the label of a diagonal sits"),
        ),
        ("P6", Check(p6)),
        (
            "P7",
            Not("no geometric test: it compares 2 orders of the layout"),
        ),
        (
            "P8",
            Not("no geometric test: it compares 2 orders of the layout"),
        ),
        ("P9", Not("counted under L1")),
        (
            "P10",
            Not("no geometric test of the edges: the direction of the diagram"),
        ),
        (
            "P11",
            Not("no geometric test of the edges: the condensed style"),
        ),
        (
            "P12",
            Not("no geometric test of the edges: the lines of a node"),
        ),
        (
            "P13",
            Not("no geometric test of the edges: the lines of a label"),
        ),
        (
            "P14",
            Not("no geometric test of the edges: the lines of a label"),
        ),
        (
            "P15",
            Not("no geometric test of the edges: the scale of the page"),
        ),
        ("heads", Check(heads)),
        ("corners", Check(corners)),
        ("overlaps", Check(overlaps)),
        ("loops", Check(loops)),
        ("spread", Check(spread)),
        ("pills", Check(clearance)),
    ]
}

/// The graph and the kind of the diagram `code`, read as `vector::svg` reads it.
/// `None` for a diagram that is not a graph.
pub(super) fn read(code: &str) -> Option<(Flow, Kind)> {
    let first = code
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("%%"))?;
    match first.trim_end_matches(';').split_whitespace().next()? {
        "graph" | "flowchart" => Some((crate::mermaid::parse::parse(code)?, Kind::Flowchart)),
        "stateDiagram" | "stateDiagram-v2" => {
            Some((crate::mermaid::state::parse(code)?, Kind::State))
        }
        "classDiagram" | "classDiagram-v2" => {
            Some((crate::mermaid::class::parse(code)?, Kind::Class))
        }
        "erDiagram" => Some((crate::mermaid::er::parse(code)?, Kind::Entity)),
        _ => None,
    }
}

/// Whether `code` is a diagram that the layered layout draws.
fn is_graph(code: &str) -> bool {
    let first = code
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("%%"));
    let word = first
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("");
    matches!(
        word,
        "graph"
            | "flowchart"
            | "stateDiagram"
            | "stateDiagram-v2"
            | "classDiagram"
            | "classDiagram-v2"
            | "erDiagram"
    )
}

/// Every diagram of the report: its name and its source.
fn corpus() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let fixed = [
        ("CHAIN", CHAIN),
        ("DECISION", DECISION),
        ("SUCCESSOR", SUCCESSOR),
        ("SIDE_MERGE", SIDE_MERGE),
        ("MAIN_MERGE", MAIN_MERGE),
        ("WIDE_TARGET", WIDE_TARGET),
        ("FORK_OF_5", FORK_OF_5),
        ("CYCLE", CYCLE),
        ("SOLID", SOLID),
        ("SHORT_LABEL", SHORT_LABEL),
        ("ENTITY", ENTITY),
    ];
    for (name, code) in fixed {
        out.push((name.to_string(), code.to_string()));
    }
    let directed = [("FAN", FAN), ("MERGE", MERGE), ("LOOPS", LOOPS)];
    for (name, code) in directed {
        for dir in ["LR", "TD"] {
            out.push((format!("{name} {dir}"), code.replace("DIR", dir)));
        }
    }
    out.extend(markdown_blocks());
    out
}

/// The fenced `mermaid` blocks of graphs in the Markdown files under `docs/` and `examples/`.
fn markdown_blocks() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["docs", "examples"] {
        markdown_files(&root.join(dir), &mut files);
    }
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let name = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        let mut lines = text.lines().enumerate();
        while let Some((at, line)) = lines.next() {
            if line.trim() != "```mermaid" {
                continue;
            }
            let mut code = String::new();
            for (_, line) in lines.by_ref() {
                if line.trim().starts_with("```") {
                    break;
                }
                code.push_str(line);
                code.push('\n');
            }
            if is_graph(&code) {
                out.push((format!("{name}:{}", at + 1), code));
            }
        }
    }
    out
}

fn markdown_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

/// The drawing of `code` laid out by `engine`, with what the checks read from it.
fn sketch(code: &str, engine: Engine) -> Result<Sketch, &'static str> {
    let (flow, kind) = read(code).ok_or("not parsed")?;
    let d = choose_with(&flow, kind, engine).ok_or("not drawn")?;
    let counted = super::measure::measure_with(&flow, kind, engine).ok_or("not measured")?;
    let laid = (0..flow.edges.len())
        .filter(|&e| flow.edges[e].from != flow.edges[e].to)
        .collect();
    let loops = loops_of(&flow, &d);
    Ok(Sketch {
        flow,
        d,
        counted,
        laid,
        loops,
    })
}

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn dot(a: P, b: P) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn cross(a: P, b: P) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The position of `p` along the flow and across it.
fn along(horizontal: bool, p: P) -> f64 {
    if horizontal { p.0 } else { p.1 }
}

fn across(horizontal: bool, p: P) -> f64 {
    if horizontal { p.1 } else { p.0 }
}

fn direction(d: Direction) -> &'static str {
    match d {
        Direction::TopDown => "TD",
        Direction::BottomUp => "BT",
        Direction::LeftRight => "LR",
        Direction::RightLeft => "RL",
    }
}

/// The text of node `v`, short, or its index when it has none.
pub(super) fn node_name(flow: &Flow, v: usize) -> String {
    let text = flow.nodes[v].lines.join(" ");
    if text.is_empty() {
        return format!("#{v}");
    }
    let short: String = text.chars().take(20).collect();
    if short.len() < text.len() {
        format!("\"{short}...\"")
    } else {
        format!("\"{short}\"")
    }
}

fn edge_name(flow: &Flow, e: usize) -> String {
    let edge = &flow.edges[e];
    format!(
        "e{e} {} -> {}",
        node_name(flow, edge.from),
        node_name(flow, edge.to)
    )
}

/// A piece of a path with the point it starts from.
#[derive(Clone, Copy)]
enum Piece {
    Line(P, P),
    Curve(P, P, P, P),
}

/// The runs of `segs`, each cut at a move, as pieces.
fn runs(segs: &[Seg]) -> Vec<Vec<Piece>> {
    let mut out: Vec<Vec<Piece>> = Vec::new();
    let mut at = (0.0, 0.0);
    for s in segs {
        match *s {
            Seg::Move(_) => out.push(Vec::new()),
            Seg::Line(p) => {
                if out.is_empty() {
                    out.push(Vec::new());
                }
                if let Some(r) = out.last_mut() {
                    r.push(Piece::Line(at, p));
                }
            }
            Seg::Curve(c1, c2, p) => {
                if out.is_empty() {
                    out.push(Vec::new());
                }
                if let Some(r) = out.last_mut() {
                    r.push(Piece::Curve(at, c1, c2, p));
                }
            }
        }
        at = end_point(s);
    }
    out
}

/// The unit headings of a curve from `a` to `b` at its 2 ends.
fn tangents(a: P, c1: P, c2: P, b: P) -> (P, P) {
    let start = if dist(c1, a) > 1e-9 { c1 } else { c2 };
    let end = if dist(b, c2) > 1e-9 { c2 } else { c1 };
    (unit(a, start), unit(end, b))
}

/// What a curve does to the heading of its edge.
#[derive(Clone, Copy, PartialEq)]
enum Bend {
    /// A turn of 90 degrees.
    Quarter,
    /// 2 turns that bring the edge back to its heading, offset across.
    Step,
    /// A rounded corner of another angle.
    Other,
}

fn bend(a: P, c1: P, c2: P, b: P) -> Bend {
    let (t0, t1) = tangents(a, c1, c2, b);
    if dot(t0, t1).abs() < 1e-3 {
        Bend::Quarter
    } else if cross(t0, t1).abs() < 1e-3 && dot(t0, t1) > 0.0 && cross(t0, sub(b, a)).abs() > NEAR {
        Bend::Step
    } else {
        Bend::Other
    }
}

/// The lengths of the 2 tangents of a corner: from each end of the curve to the point where
/// its headings meet. They are both the radius for a circular quarter turn.
fn tangent_lengths(a: P, c1: P, c2: P, b: P) -> Option<(f64, f64)> {
    let (t0, t1) = tangents(a, c1, c2, b);
    let det = cross(t0, t1);
    if det.abs() < 1e-9 {
        return None;
    }
    let ab = sub(b, a);
    Some((cross(ab, t1) / det, cross(t0, ab) / det))
}

/// The steps of `segs`: its first point, its last point and its offset across.
///
/// A step is a curve that comes back to its heading, or 2 corners that turn opposite ways with
/// only straight lines between them.
fn steps(segs: &[Seg]) -> Vec<(P, P, f64)> {
    let mut out = Vec::new();
    for run in runs(segs) {
        // The last corner not yet paired: its start, its heading in and the way it turns.
        let mut open: Option<(P, P, f64)> = None;
        for piece in run {
            let Piece::Curve(a, c1, c2, b) = piece else {
                continue;
            };
            let (t0, t1) = tangents(a, c1, c2, b);
            if bend(a, c1, c2, b) == Bend::Step {
                out.push((a, b, cross(t0, sub(b, a)).abs()));
                open = None;
                continue;
            }
            let way = cross(t0, t1).signum();
            match open {
                Some((start, heading, before))
                    if before == -way
                        && cross(heading, t1).abs() < 1e-3
                        && dot(heading, t1) > 0.0 =>
                {
                    out.push((start, b, cross(heading, sub(b, start)).abs()));
                    open = None;
                }
                _ => open = Some((a, t0, way)),
            }
        }
    }
    out
}

/// The rank of each node: the place of its centre along the flow among the distinct centres,
/// in the order of the flow.
fn ranks(s: &Sketch) -> Vec<usize> {
    let horizontal = s.flow.direction.horizontal();
    let sign = match s.flow.direction {
        Direction::BottomUp | Direction::RightLeft => -1.0,
        _ => 1.0,
    };
    let at: Vec<f64> =
        s.d.boxes
            .iter()
            .map(|b| sign * along(horizontal, b.0))
            .collect();
    let mut levels: Vec<f64> = at.clone();
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    at.iter()
        .map(|&a| {
            levels
                .iter()
                .position(|&l| (l - a).abs() < 1.0)
                .unwrap_or(0)
        })
        .collect()
}

/// Whether node `v` is left by no edge but its loops.
fn sink(flow: &Flow, v: usize) -> bool {
    !flow.edges.iter().any(|e| e.from == v && e.to != v)
}

/// Whether the edge of path `k` ends in a node that no edge leaves, from a rank 2 or more
/// before it.
fn long_into_sink(s: &Sketch, k: usize, rank: &[usize]) -> bool {
    let edge = &s.flow.edges[s.laid[k]];
    sink(&s.flow, edge.to) && rank[edge.to].abs_diff(rank[edge.from]) >= 2
}

/// Whether the path `segs` ends heading along the flow, into the side of its target that faces
/// the flow.
fn ends_along(horizontal: bool, segs: &[Seg]) -> bool {
    tip(segs, true).is_some_and(|(_, h)| along(horizontal, h).abs() > across(horizontal, h).abs())
}

/// The side of the box `(c, w, h)` that the point `p` lies on, the position of `p` along that
/// side and the middle of the side.
fn side_of(p: P, (c, w, h): (P, f64, f64)) -> (char, f64, f64) {
    let (nx, ny) = ((p.0 - c.0) / (w / 2.0), (p.1 - c.1) / (h / 2.0));
    if nx.abs() >= ny.abs() {
        (if nx < 0.0 { 'w' } else { 'e' }, p.1, c.1)
    } else {
        (if ny < 0.0 { 'n' } else { 's' }, p.0, c.0)
    }
}

fn box_of(s: &Sketch, v: usize) -> (P, f64, f64) {
    let (c, w, h, _) = s.d.boxes[v];
    (c, w, h)
}

/// L1: the crossings that `measure` counts, and each run that 2 edges share when they may
/// not merge.
///
/// 2 edges may merge when they are of one kind and end in 1 node.
fn l1(s: &Sketch) -> Vec<Found> {
    let mut out = Vec::new();
    if s.counted.crossings > 0 {
        out.push(Found {
            rule: "L1",
            count: s.counted.crossings,
            detail: format!("{} crossings of 2 edges", s.counted.crossings),
        });
    }
    let lines: Vec<Vec<(P, P)>> =
        s.d.paths
            .iter()
            .map(|p| {
                runs(p)
                    .into_iter()
                    .flatten()
                    .filter_map(|piece| match piece {
                        Piece::Line(a, b) if dist(a, b) > NEAR => Some((a, b)),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            let (a, b) = (&s.flow.edges[s.laid[i]], &s.flow.edges[s.laid[j]]);
            if mergeable(a, b) {
                continue;
            }
            let shared = lines[i]
                .iter()
                .flat_map(|&p| lines[j].iter().map(move |&q| overlap(p, q)))
                .fold(0.0, f64::max);
            if shared > NEAR {
                out.push(found(
                    "L1",
                    format!(
                        "{} and {} share a run of {shared:.1}",
                        edge_name(&s.flow, s.laid[i]),
                        edge_name(&s.flow, s.laid[j])
                    ),
                ));
            }
        }
    }
    out
}

/// Whether 2 edges may share a run: of one kind, into 1 node.
fn mergeable(a: &Edge, b: &Edge) -> bool {
    a.to == b.to && (a.weight, a.from_end, a.to_end) == (b.weight, b.from_end, b.to_end)
}

/// The length that 2 straight lines run on top of each other.
fn overlap((a, b): (P, P), (c, d): (P, P)) -> f64 {
    let u = unit(a, b);
    let n = (-u.1, u.0);
    if cross(u, unit(c, d)).abs() > 1e-3
        || dot(sub(c, a), n).abs() > NEAR
        || dot(sub(d, a), n).abs() > NEAR
    {
        return 0.0;
    }
    let (s0, s1) = (0.0, dot(sub(b, a), u));
    let (t0, t1) = (dot(sub(c, a), u), dot(sub(d, a), u));
    (s1.max(s0).min(t0.max(t1)) - s0.min(s1).max(t0.min(t1))).max(0.0)
}

/// L2: each step whose 2 corners turn opposite ways closer than 2 `CORNER` across, and each
/// turn that `useless_bends` finds.
///
/// A diagonal that leaves or reaches a side off its middle costs no turn when that side holds
/// other ends: every edge has a port of its own.
///
/// The turn that D15 asks of a long arrival at a node that no edge leaves is not counted:
/// D15 wins over L2.
fn l2(s: &Sketch) -> Vec<Found> {
    let mut out = Vec::new();
    let horizontal = s.flow.direction.horizontal();
    for (k, p) in s.d.paths.iter().enumerate() {
        for (_, _, offset) in steps(p) {
            if offset < 2.0 * layered::rule::CORNER - EXACT {
                out.push(found(
                    "L2",
                    format!(
                        "{}: a step of {offset:.1} across",
                        edge_name(&s.flow, s.laid[k])
                    ),
                ));
            }
        }
    }
    let rank = ranks(s);
    // The sides of the nodes and the ends they hold.
    let mut held: std::collections::BTreeMap<(usize, char), usize> =
        std::collections::BTreeMap::new();
    let mut side_ends: Vec<[(usize, char, bool); 2]> = Vec::new();
    for (k, p) in s.d.paths.iter().enumerate() {
        let edge = &s.flow.edges[s.laid[k]];
        let (Some(first), Some(last)) = (p.first(), p.last()) else {
            side_ends.push([(0, 'n', false); 2]);
            continue;
        };
        let mut pair = [(0, 'n', false); 2];
        for (i, (v, q)) in [(edge.from, end_point(first)), (edge.to, end_point(last))]
            .into_iter()
            .enumerate()
        {
            let (side, at, middle) = side_of(q, box_of(s, v));
            *held.entry((v, side)).or_default() += 1;
            pair[i] = (v, side, (at - middle).abs() > NEAR);
        }
        side_ends.push(pair);
    }
    for (e, p) in &s.loops {
        let v = s.flow.edges[*e].from;
        for q in p.iter().flat_map(|p| [p.first(), p.last()]).flatten() {
            *held
                .entry((v, side_of(end_point(q), box_of(s, v)).0))
                .or_default() += 1;
        }
    }
    for (k, &n) in super::measure::useless_bends(&s.flow, &s.d)
        .iter()
        .enumerate()
    {
        let d15 = long_into_sink(s, k, &rank) && !ends_along(horizontal, &s.d.paths[k]);
        // Every edge has a port of its own: a diagonal off the middle of a side that holds other
        // ends takes no bend it could do without.
        let own_ports = if diagonal_path(&s.d.paths[k]) {
            side_ends[k]
                .iter()
                .filter(|&&(v, side, off)| off && held.get(&(v, side)).copied().unwrap_or(0) > 1)
                .count()
        } else {
            0
        };
        let n = n.saturating_sub(usize::from(d15) + own_ports);
        if n > 0 {
            out.push(Found {
                rule: "L2",
                count: n,
                detail: format!(
                    "{}: {n} turns it could do without",
                    edge_name(&s.flow, s.laid[k])
                ),
            });
        }
    }
    out
}

/// Whether `segs` holds a straight piece neither across nor along the flow, as
/// `useless_bends` reads it.
fn diagonal_path(segs: &[Seg]) -> bool {
    runs(segs).into_iter().flatten().any(|piece| match piece {
        Piece::Line(a, b) => (a.0 - b.0).abs() > NEAR && (a.1 - b.1).abs() > NEAR,
        Piece::Curve(..) => false,
    })
}

/// An end on a side of a node: its position along the side, the middle of the side, its edge
/// and whether the edge leaves there.
type SideEnd = (f64, f64, usize, bool);

/// Where the edge `segs` goes across its side after it leaves its start straight out of the
/// side, `normal` the heading out of the side: the far end of its first step or of its first
/// diagonal.
///
/// `None` when the edge first turns by a quarter turn, or runs on without turning.
fn first_shift(segs: &[Seg], normal: P) -> Option<P> {
    let mut at = end_point(segs.first()?);
    let out_of_side = |a: P, b: P| dist(a, b) > NEAR && dot(unit(a, b), normal) > 1.0 - 1e-3;
    let first_step = steps(segs).into_iter().next();
    for s in &segs[1..] {
        match *s {
            Seg::Move(q) | Seg::Line(q) if dist(at, q) <= NEAR || out_of_side(at, q) => at = q,
            Seg::Line(q) => {
                let d = sub(q, at);
                return (d.0.abs() > NEAR && d.1.abs() > NEAR).then_some(q);
            }
            Seg::Move(_) => return None,
            Seg::Curve(..) => {
                return first_step.filter(|t| dist(t.0, at) < NEAR).map(|t| t.1);
            }
        }
    }
    None
}

/// L3: each end alone on its side off the exact middle, each departure of a side of a box that
/// holds departures only off its even place, and each other end of a shared side that does not
/// face what it meets next.
///
/// The ends that share a point count once.
/// The departures of such a side stand evenly along it: departure `k` of `n` at (k + 1) / (n + 1)
/// of the side.
/// An end faces what it meets next when its edge runs straight out of the side.
/// An edge that steps or turns into a diagonal first reaches a position across: when that
/// position lies within the reach of the side, a port gap from its corners, and no other end of
/// the side stands within 1 port gap of it, the end could face it.
fn l3(s: &Sketch) -> Vec<Found> {
    let mut sides: std::collections::BTreeMap<(usize, char), Vec<SideEnd>> =
        std::collections::BTreeMap::new();
    // The path of each end, from that end: the edge and whether it leaves there.
    let mut from_end: std::collections::BTreeMap<(usize, bool), Vec<Seg>> =
        std::collections::BTreeMap::new();
    let paths = s.d.paths.iter().zip(&s.laid).map(|(p, &e)| (p, e)).chain(
        s.loops
            .iter()
            .filter_map(|(e, p)| p.as_ref().map(|p| (p, *e))),
    );
    for (p, e) in paths {
        let edge = &s.flow.edges[e];
        let (Some(first), Some(last)) = (p.first(), p.last()) else {
            continue;
        };
        from_end.insert((e, true), p.clone());
        from_end.insert((e, false), layered::reverse(p));
        for (v, q, leaving) in [
            (edge.from, end_point(first), true),
            (edge.to, end_point(last), false),
        ] {
            let (side, at, middle) = side_of(q, box_of(s, v));
            sides
                .entry((v, side))
                .or_default()
                .push((at, middle, e, leaving));
        }
    }
    let mut out = Vec::new();
    for ((v, side), ends) in sides {
        let mut points: Vec<f64> = ends.iter().map(|e| e.0).collect();
        points.sort_by(f64::total_cmp);
        points.dedup_by(|a, b| (*a - *b).abs() < NEAR);
        let name = node_name(&s.flow, v);
        if points.len() == 1 {
            for &(at, middle, e, _) in &ends {
                let off = (at - middle).abs();
                if off > NEAR {
                    out.push(found(
                        "L3",
                        format!(
                            "{} at {name} side {side}: alone {off:.1} off the middle",
                            edge_name(&s.flow, e)
                        ),
                    ));
                }
            }
            continue;
        }
        let (c, w, h) = box_of(s, v);
        let lengthwise = side == 'n' || side == 's';
        let departures = ends.iter().all(|e| e.3);
        if departures && s.flow.nodes[v].shape == Shape::Rect {
            let (low, length) = if lengthwise {
                (c.0 - w / 2.0, w)
            } else {
                (c.1 - h / 2.0, h)
            };
            let n = points.len();
            for &(at, _, e, _) in &ends {
                let k = points
                    .iter()
                    .position(|&p| (p - at).abs() < NEAR)
                    .unwrap_or(0);
                let even = low + length * (k + 1) as f64 / (n + 1) as f64;
                if (at - even).abs() > NEAR {
                    out.push(found(
                        "L3",
                        format!(
                            "{} at {name} side {side}: departure {} of {n} {:.1} off its even place",
                            edge_name(&s.flow, e),
                            k + 1,
                            (at - even).abs()
                        ),
                    ));
                }
            }
            continue;
        }
        let normal = match side {
            'n' => (0.0, -1.0),
            's' => (0.0, 1.0),
            'w' => (-1.0, 0.0),
            _ => (1.0, 0.0),
        };
        let half = if side == 'n' || side == 's' { w } else { h } / 2.0;
        let reach = half - layered::MIN_GAP;
        let centre = if side == 'n' || side == 's' { c.0 } else { c.1 };
        for &(at, _, e, leaving) in &ends {
            let Some(q) = from_end
                .get(&(e, leaving))
                .and_then(|p| first_shift(p, normal))
            else {
                continue;
            };
            let to = if side == 'n' || side == 's' { q.0 } else { q.1 };
            let free = ends
                .iter()
                .all(|o| (o.2, o.3) == (e, leaving) || (o.0 - to).abs() >= layered::MIN_GAP - NEAR);
            if (to - centre).abs() <= reach + NEAR && free && (to - at).abs() > NEAR {
                out.push(found(
                    "L3",
                    format!(
                        "{} at {name} side {side}: leaves its port {:.1} across from what it meets next",
                        edge_name(&s.flow, e),
                        (to - at).abs()
                    ),
                ));
            }
        }
    }
    out
}

/// The ends of a side of a box of text that do not stand evenly along it: with n places of
/// ends on the side, place k at (k + 1) / (n + 1) of the side, departures and arrivals together.
/// Ends that share a place count once.
fn spread(s: &Sketch) -> Vec<Found> {
    let mut sides: std::collections::BTreeMap<(usize, char), Vec<(f64, usize)>> =
        std::collections::BTreeMap::new();
    for (p, &e) in s.d.paths.iter().zip(&s.laid) {
        let edge = &s.flow.edges[e];
        let (Some(first), Some(last)) = (p.first(), p.last()) else {
            continue;
        };
        for (v, q) in [(edge.from, end_point(first)), (edge.to, end_point(last))] {
            let (side, at, _) = side_of(q, box_of(s, v));
            sides.entry((v, side)).or_default().push((at, e));
        }
    }
    let mut out = Vec::new();
    for ((v, side), ends) in sides {
        if s.flow.nodes[v].shape != Shape::Rect {
            continue;
        }
        let mut points: Vec<f64> = ends.iter().map(|e| e.0).collect();
        points.sort_by(f64::total_cmp);
        points.dedup_by(|a, b| (*a - *b).abs() < NEAR);
        let n = points.len();
        if n < 2 {
            continue;
        }
        let (c, w, h) = box_of(s, v);
        let (low, length) = if side == 'n' || side == 's' {
            (c.0 - w / 2.0, w)
        } else {
            (c.1 - h / 2.0, h)
        };
        for (k, &at) in points.iter().enumerate() {
            let even = low + length * (k + 1) as f64 / (n + 1) as f64;
            if (at - even).abs() > NEAR {
                let e = ends
                    .iter()
                    .find(|o| (o.0 - at).abs() < NEAR)
                    .map_or(0, |o| o.1);
                out.push(found(
                    "spread",
                    format!(
                        "{} at {} side {side}: end {} of {n} {:.1} off its even place",
                        edge_name(&s.flow, e),
                        node_name(&s.flow, v),
                        k + 1,
                        (at - even).abs()
                    ),
                ));
            }
        }
    }
    out
}

/// The pills that come nearer a node than half the rank spacing, the room that a rank keeps
/// from the row of the labels of a gap: inside the span of the node across the flow, nearer
/// along the flow, or nearer anywhere around it.
fn clearance(s: &Sketch) -> Vec<Found> {
    let clear = STYLE.spacing.rank / 2.0;
    let horizontal = matches!(
        s.flow.direction,
        Direction::LeftRight | Direction::RightLeft
    );
    let pills = pills(s);
    let name = |i: usize| {
        pills
            .as_ref()
            .map_or(format!("pill {i}"), |list| edge_name(&s.flow, list[i].0))
    };
    let mut out = Vec::new();
    for (i, r) in s.d.pills.iter().enumerate() {
        for (v, &(c, w, h, _)) in s.d.boxes.iter().enumerate() {
            let b = [c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0];
            let dx = (r[0] - b[2]).max(b[0] - r[2]).max(0.0);
            let dy = (r[1] - b[3]).max(b[1] - r[3]).max(0.0);
            let (across, along) = if horizontal { (dy, dx) } else { (dx, dy) };
            let near = dx.hypot(dy);
            if near < clear - NEAR {
                let how = if across <= 0.0 {
                    format!("{along:.1} along the flow inside its span")
                } else {
                    format!("{near:.1} away")
                };
                out.push(found(
                    "pills",
                    format!(
                        "the pill of {} stands {how} from {}",
                        name(i),
                        node_name(&s.flow, v)
                    ),
                ));
            }
        }
    }
    out
}

/// The side of a node that faces the flow out of it, then its low and its high side across the
/// flow, as `side_of` names them.
fn sides_of(direction: Direction) -> (char, char, char) {
    match direction {
        Direction::TopDown => ('s', 'w', 'e'),
        Direction::BottomUp => ('n', 'w', 'e'),
        Direction::LeftRight => ('e', 'n', 's'),
        Direction::RightLeft => ('w', 'n', 's'),
    }
}

/// L5: each edge off the main path out of a node whose main path leaves it by the side that
/// faces the flow, that leaves by that side too while the side across the flow on its hand holds
/// no end.
///
/// The hand of an edge is the side across where its target stands, else where its port stands
/// beside the port of the main path.
/// An edge into a node of its own rank or of a rank before it is no side branch.
fn l5(s: &Sketch) -> Vec<Found> {
    let horizontal = s.flow.direction.horizontal();
    let (front, low, high) = sides_of(s.flow.direction);
    let rank = ranks(s);
    let mut held: std::collections::BTreeSet<(usize, char)> = std::collections::BTreeSet::new();
    let paths = s.d.paths.iter().zip(&s.laid).map(|(p, &e)| (p, e)).chain(
        s.loops
            .iter()
            .filter_map(|(e, p)| p.as_ref().map(|p| (p, *e))),
    );
    for (p, e) in paths {
        let edge = &s.flow.edges[e];
        if let (Some(first), Some(last)) = (p.first(), p.last()) {
            held.insert((edge.from, side_of(end_point(first), box_of(s, edge.from)).0));
            held.insert((edge.to, side_of(end_point(last), box_of(s, edge.to)).0));
        }
    }
    // Where the edge of path `k` leaves its node: the side and the position along it.
    let leaves = |k: usize| -> Option<(char, f64)> {
        let u = s.flow.edges[s.laid[k]].from;
        let (side, at, _) = side_of(end_point(s.d.paths[k].first()?), box_of(s, u));
        Some((side, at))
    };
    let mut out = Vec::new();
    for (k, &e) in s.laid.iter().enumerate() {
        let edge = &s.flow.edges[e];
        let u = edge.from;
        if s.d.main[e] || rank[edge.to] <= rank[u] {
            continue;
        }
        let main_at = (0..s.laid.len())
            .filter(|&m| s.d.main[s.laid[m]] && s.flow.edges[s.laid[m]].from == u)
            .filter_map(leaves)
            .find(|&(side, _)| side == front)
            .map(|(_, at)| at);
        let (Some(main_at), Some((side, at))) = (main_at, leaves(k)) else {
            continue;
        };
        if side != front {
            continue;
        }
        let centre = across(horizontal, s.d.boxes[u].0);
        let target = across(horizontal, s.d.boxes[edge.to].0);
        let d = if (target - centre).abs() > NEAR {
            target - centre
        } else {
            at - main_at
        };
        if d.abs() <= NEAR {
            continue;
        }
        let hand = if d < 0.0 { low } else { high };
        if !held.contains(&(u, hand)) {
            out.push(found(
                "L5",
                format!(
                    "{}: leaves by side {front} while side {hand} is free",
                    edge_name(&s.flow, e)
                ),
            ));
        }
    }
    out
}

/// D1: each quarter turn whose 2 tangents are not `CORNER` long, and each square turn
/// between 2 lines without a curve.
fn d1(s: &Sketch) -> Vec<Found> {
    let mut out = Vec::new();
    for (k, p) in s.d.paths.iter().enumerate() {
        let name = edge_name(&s.flow, s.laid[k]);
        for run in runs(p) {
            let mut last: Option<P> = None;
            for piece in run {
                match piece {
                    Piece::Line(a, b) => {
                        if dist(a, b) < 1e-6 {
                            continue;
                        }
                        let heading = unit(a, b);
                        if last.is_some_and(|h| dot(h, heading).abs() < 1e-3) {
                            out.push(found("D1", format!("{name}: a square turn of radius 0")));
                        }
                        last = Some(heading);
                    }
                    Piece::Curve(a, c1, c2, b) => {
                        last = None;
                        if bend(a, c1, c2, b) != Bend::Quarter {
                            continue;
                        }
                        let (r0, r1) = tangent_lengths(a, c1, c2, b).unwrap_or((0.0, 0.0));
                        let r = layered::rule::CORNER;
                        if (r0.abs() - r).abs() > EXACT || (r1.abs() - r).abs() > EXACT {
                            out.push(found(
                                "D1",
                                format!("{name}: a quarter turn of {:.1} by {:.1}", r0, r1),
                            ));
                        }
                    }
                }
            }
        }
    }
    out
}

/// D2: each diagonal flatter than `FLATTEST` from the flow.
fn d2(s: &Sketch) -> Vec<Found> {
    let horizontal = s.flow.direction.horizontal();
    let mut out = Vec::new();
    for (k, p) in s.d.paths.iter().enumerate() {
        for piece in runs(p).into_iter().flatten() {
            let Piece::Line(a, b) = piece else { continue };
            let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
            if dx < NEAR || dy < NEAR {
                continue;
            }
            let v = (dx, dy);
            let degrees = across(horizontal, v)
                .atan2(along(horizontal, v))
                .to_degrees();
            if degrees > layered::FLATTEST + NEAR {
                out.push(found(
                    "D2",
                    format!(
                        "{}: a diagonal {degrees:.1} degrees from the flow",
                        edge_name(&s.flow, s.laid[k])
                    ),
                ));
            }
        }
    }
    out
}

/// D3: each edge that holds a diagonal and a line across the flow, as `mixed` counts them.
///
/// `measure` counts the edges, and this check names them.
fn d3(s: &Sketch) -> Vec<Found> {
    let horizontal = s.flow.direction.horizontal();
    let mut out = Vec::new();
    for (k, p) in s.d.paths.iter().enumerate() {
        let (mut diagonal, mut square) = (false, false);
        for piece in runs(p).into_iter().flatten() {
            let Piece::Line(a, b) = piece else { continue };
            let v = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
            if v.0 >= NEAR && v.1 >= NEAR {
                diagonal = true;
            } else if across(horizontal, v) >= NEAR {
                square = true;
            }
        }
        if diagonal && square {
            out.push(found(
                "D3",
                format!(
                    "{}: a diagonal and a run across the flow",
                    edge_name(&s.flow, s.laid[k])
                ),
            ));
        }
    }
    out
}

/// D15: each long arrival at a node that no edge leaves that ends heading along the flow, into
/// the side that faces the flow.
///
/// A long edge spans 2 ranks of nodes or more, the ranks read from the centres of the nodes.
/// The room that the rule asks for is not judged.
fn d15(s: &Sketch) -> Vec<Found> {
    let horizontal = s.flow.direction.horizontal();
    let rank = ranks(s);
    let mut out = Vec::new();
    for (k, p) in s.d.paths.iter().enumerate() {
        if long_into_sink(s, k, &rank) && ends_along(horizontal, p) {
            out.push(found(
                "D15",
                format!(
                    "{}: enters by the side facing the flow",
                    edge_name(&s.flow, s.laid[k])
                ),
            ));
        }
    }
    out
}

/// The distance from `p` to the outline of the pill in the box `r`, negative inside.
/// The pill is a run between 2 half circles of the radius of its smaller half.
fn off_pill(p: P, r: [f64; 4]) -> f64 {
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let radius = w.min(h) / 2.0;
    let c = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let core = (w / 2.0 - radius, h / 2.0 - radius);
    let q = (
        ((p.0 - c.0).abs() - core.0).max(0.0),
        ((p.1 - c.1).abs() - core.1).max(0.0),
    );
    q.0.hypot(q.1) - radius
}

/// The pill of each labelled edge, by the index of the edge.
/// `None` when the drawing does not hold a pill for each label.
fn pills(s: &Sketch) -> Option<Vec<(usize, [f64; 4])>> {
    let labelled: Vec<usize> = (0..s.flow.edges.len())
        .filter(|&e| s.flow.edges[e].label.is_some())
        .collect();
    (labelled.len() == s.d.pills.len())
        .then(|| labelled.into_iter().zip(s.d.pills.clone()).collect())
}

/// The path of edge `e`: its path between 2 nodes, or its loop.
fn path_of(s: &Sketch, e: usize) -> Option<&Vec<Seg>> {
    match s.laid.iter().position(|&f| f == e) {
        Some(k) => Some(&s.d.paths[k]),
        None => s
            .loops
            .iter()
            .find(|(f, _)| *f == e)
            .and_then(|(_, p)| p.as_ref()),
    }
}

/// D16: each label whose edge is not cut where it meets the outline of its pill, and each
/// curve of an edge that comes within `LABEL_CUT` of its own pill.
///
/// An edge to its node itself is not cut by its label.
fn d16(s: &Sketch) -> Vec<Found> {
    let Some(pills) = pills(s) else {
        return vec![found(
            "D16",
            format!(
                "{} pills for {} labels: no pill matched",
                s.d.pills.len(),
                s.flow.edges.iter().filter(|e| e.label.is_some()).count()
            ),
        )];
    };
    let mut out = Vec::new();
    for (e, r) in pills {
        let Some(p) = path_of(s, e) else { continue };
        let name = edge_name(&s.flow, e);
        let edge = &s.flow.edges[e];
        if edge.from != edge.to {
            let cut = (1..p.len()).any(|i| match p[i] {
                Seg::Move(m) => {
                    off_pill(end_point(&p[i - 1]), r).abs() < NEAR && off_pill(m, r).abs() < NEAR
                }
                _ => false,
            });
            if !cut {
                out.push(found("D16", format!("{name}: not cut at its pill")));
            }
        }
        for piece in runs(p).into_iter().flatten() {
            let Piece::Curve(a, c1, c2, b) = piece else {
                continue;
            };
            let segs = [Seg::Move(a), Seg::Curve(c1, c2, b)];
            let under = sample(&segs)
                .into_iter()
                .flatten()
                .any(|q| off_pill(q, r) < layered::rule::LABEL_CUT);
            if under {
                out.push(found("D16", format!("{name}: a corner under its pill")));
            }
        }
    }
    out
}

/// The groups that hold each node, the outer ones too.
fn holds(flow: &Flow) -> Vec<Vec<bool>> {
    let mut holds = vec![vec![false; flow.groups.len()]; flow.nodes.len()];
    for (g, group) in flow.groups.iter().enumerate() {
        for &v in &group.nodes {
            let mut at = Some(g);
            while let Some(c) = at {
                holds[v][c] = true;
                at = flow.groups[c].parent;
            }
        }
    }
    holds
}

/// D17: each node outside the box of a group that holds it or inside the box of one that does
/// not, each frame that reaches past what it holds, and each edge that runs inside a frame
/// without ending in it.
fn d17(s: &Sketch) -> Vec<Found> {
    let mut out = strays(s);
    out.extend(frames(s));
    out
}

/// Each node outside the box of a group that holds it, or inside the box of one that does not,
/// as `strays` of `measure` counts them.
///
/// `strays` is private to `measure` and returns a count, so this check names the nodes.
fn strays(s: &Sketch) -> Vec<Found> {
    let holds = holds(&s.flow);
    let mut out = Vec::new();
    for (v, &(c, w, h, _)) in s.d.boxes.iter().enumerate() {
        let node = [c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0];
        for (g, frame) in s.d.frames.iter().enumerate() {
            let Some(b) = frame else { continue };
            let inside = node[0] >= b[0] && node[1] >= b[1] && node[2] <= b[2] && node[3] <= b[3];
            let apart = node[2] <= b[0] || node[0] >= b[2] || node[3] <= b[1] || node[1] >= b[3];
            let title = s.flow.groups[g].title.join(" ");
            if holds[v][g] && !inside {
                out.push(found(
                    "D17",
                    format!("{} outside its group \"{title}\"", node_name(&s.flow, v)),
                ));
            } else if !holds[v][g] && !apart {
                out.push(found(
                    "D17",
                    format!("{} inside the group \"{title}\"", node_name(&s.flow, v)),
                ));
            }
        }
    }
    out
}

/// Each frame that reaches past what it holds by more than its padding, and each edge that runs
/// inside a frame without ending in it.
///
/// A frame holds its nodes, the frames of its groups, its title, and the paths, loops and pills
/// of the edges between 2 of its nodes.
/// An edge ends in a frame when 1 of its nodes stands in the group.
fn frames(s: &Sketch) -> Vec<Found> {
    let holds = holds(&s.flow);
    let pad = STYLE.spacing.pad;
    let pills = pills(s).unwrap_or_default();
    let mut out = Vec::new();
    for (g, frame) in s.d.frames.iter().enumerate() {
        let Some(b) = *frame else { continue };
        let title = s.flow.groups[g].title.join(" ");
        let mut need = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let mut take = |r: [f64; 4]| {
            need = [
                need[0].min(r[0]),
                need[1].min(r[1]),
                need[2].max(r[2]),
                need[3].max(r[3]),
            ];
        };
        for (v, &(c, w, h, _)) in s.d.boxes.iter().enumerate() {
            if holds[v][g] {
                take([c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0]);
            }
        }
        for (c, inner) in s.flow.groups.iter().enumerate() {
            if inner.parent == Some(g)
                && let Some(r) = s.d.frames[c]
            {
                take(r);
            }
        }
        let inside = |e: usize| {
            let edge = &s.flow.edges[e];
            holds[edge.from][g] && holds[edge.to][g]
        };
        for e in (0..s.flow.edges.len()).filter(|&e| inside(e)) {
            if let Some(p) = path_of(s, e) {
                for q in sample(p).into_iter().flatten() {
                    take([q.0, q.1, q.0, q.1]);
                }
            }
        }
        for &(e, r) in &pills {
            if inside(e) {
                take(r);
            }
        }
        if need[0] > need[2] {
            continue;
        }
        // Along the flow the frame holds the title beside the rest.
        // A title across the flow stands beside the rest across, the gap of 2 edges between
        // them.
        // A title along the flow stands across at the first of its places over the rest that
        // keeps the gap of 2 edges from the edges and labels by the title, else where it
        // stands.
        let horizontal = s.flow.direction.horizontal();
        let (lo, hi) = if horizontal { (0, 2) } else { (1, 3) };
        let (a_lo, a_hi) = if horizontal { (1, 3) } else { (0, 2) };
        let mut along_lo = need[lo];
        let mut along_hi = need[hi];
        let mut width = need[a_hi] - need[a_lo];
        if let Some(r) = s.d.titles[g] {
            along_lo = along_lo.min(r[lo]);
            along_hi = along_hi.max(r[hi]);
            let gap = STYLE.spacing.edge;
            let tw = r[a_hi] - r[a_lo];
            let (c_lo, c_hi) = (need[a_lo], need[a_hi]);
            width = if horizontal {
                c_hi - c_lo + tw + gap
            } else {
                // The stretches across that the edges and labels by the title take.
                let (band_lo, band_hi) = (r[lo] - gap, r[hi] + gap);
                let mut taken: Vec<(f64, f64)> = Vec::new();
                for p in
                    s.d.paths
                        .iter()
                        .chain(s.loops.iter().filter_map(|l| l.1.as_ref()))
                {
                    for q in sample(p).into_iter().flatten() {
                        if along(horizontal, q) > band_lo && along(horizontal, q) < band_hi {
                            taken.push((across(horizontal, q), across(horizontal, q)));
                        }
                    }
                }
                for q in &s.d.pills {
                    if q[lo] < band_hi && q[hi] > band_lo {
                        taken.push((q[a_lo], q[a_hi]));
                    }
                }
                let free = |s0: f64| {
                    taken
                        .iter()
                        .all(|&(t0, t1)| t1 <= s0 - gap + NEAR || t0 >= s0 + tw + gap - NEAR)
                };
                [c_lo, c_hi - tw, (c_lo + c_hi - tw) / 2.0]
                    .into_iter()
                    .filter(|&s0| free(s0))
                    .map(|s0| c_hi.max(s0 + tw) - c_lo.min(s0))
                    .fold(None, |m: Option<f64>, w| Some(m.map_or(w, |m| m.min(w))))
                    .unwrap_or(c_hi.max(r[a_hi]) - c_lo.min(r[a_lo]))
            };
        }
        let past = [
            ("at its low end along the flow", along_lo - pad - b[lo]),
            ("at its high end along the flow", b[hi] - along_hi - pad),
            ("across the flow", b[a_hi] - b[a_lo] - width - 2.0 * pad),
        ];
        for (side, over) in past {
            if over > NEAR {
                out.push(found(
                    "D17",
                    format!("the frame of \"{title}\" reaches {over:.1} past what it holds {side}"),
                ));
            }
        }
        for (k, &e) in s.laid.iter().enumerate() {
            let edge = &s.flow.edges[e];
            if holds[edge.from][g] || holds[edge.to][g] {
                continue;
            }
            let within = sample(&s.d.paths[k]).into_iter().flatten().any(|q| {
                q.0 > b[0] + NEAR && q.0 < b[2] - NEAR && q.1 > b[1] + NEAR && q.1 < b[3] - NEAR
            });
            if within {
                out.push(found(
                    "D17",
                    format!(
                        "{} runs inside the frame of \"{title}\"",
                        edge_name(&s.flow, e)
                    ),
                ));
            }
        }
    }
    out
}

/// The distance from `p` to the box `r`, 0 inside.
fn to_box(p: P, r: [f64; 4]) -> f64 {
    let dx = (r[0] - p.0).max(p.0 - r[2]).max(0.0);
    let dy = (r[1] - p.1).max(p.1 - r[3]).max(0.0);
    dx.hypot(dy)
}

/// The distance from `p` to the line from `a` to `b`.
fn to_line(p: P, a: P, b: P) -> f64 {
    let ab = sub(b, a);
    let len = dot(ab, ab);
    if len < 1e-12 {
        return dist(p, a);
    }
    let t = (dot(sub(p, a), ab) / len).clamp(0.0, 1.0);
    dist(p, (a.0 + ab.0 * t, a.1 + ab.1 * t))
}

/// Whether the lines `a`-`b` and `c`-`d` meet, their ends included.
fn meet(a: P, b: P, c: P, d: P) -> bool {
    let side = |p: P, q: P, r: P| cross(sub(q, p), sub(r, p));
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    (d1 * d2 <= 0.0) && (d3 * d4 <= 0.0) && !(d1 == 0.0 && d2 == 0.0 && d3 == 0.0 && d4 == 0.0)
}

/// The distance from the line `a`-`b` to the box `r`, 0 when it enters the box.
fn line_to_box(a: P, b: P, r: [f64; 4]) -> f64 {
    let corners = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])];
    if to_box(a, r) == 0.0
        || to_box(b, r) == 0.0
        || (0..4).any(|i| meet(a, b, corners[i], corners[(i + 1) % 4]))
    {
        return 0.0;
    }
    corners
        .iter()
        .map(|&c| to_line(c, a, b))
        .fold(to_box(a, r).min(to_box(b, r)), f64::min)
}

/// D18: each edge and each pill nearer to the title of a group than the gap of 2 edges.
///
/// `covered` counts the pieces that enter the title, without the gap: this check adds it.
/// The gap is the one `title_place` keeps, `STYLE.spacing.edge`.
/// A distance is computed from the pieces of the paths: it counts within `EXACT` of the gap.
fn d18(s: &Sketch) -> Vec<Found> {
    let gap = STYLE.spacing.edge;
    let mut out = Vec::new();
    let paths = s.d.paths.iter().zip(&s.laid).map(|(p, &e)| (e, p)).chain(
        s.loops
            .iter()
            .filter_map(|(e, p)| p.as_ref().map(|p| (*e, p))),
    );
    let paths: Vec<(usize, &Vec<Seg>)> = paths.collect();
    let pills = pills(s);
    for (g, title) in s.d.titles.iter().enumerate() {
        let Some(r) = *title else { continue };
        let name = s.flow.groups[g].title.join(" ");
        for &(e, p) in &paths {
            let near = sample(p)
                .iter()
                .flat_map(|run| run.windows(2))
                .map(|w| line_to_box(w[0], w[1], r))
                .fold(f64::INFINITY, f64::min);
            if near < gap - EXACT {
                out.push(found(
                    "D18",
                    format!(
                        "{}: {near:.1} from the title \"{name}\"",
                        edge_name(&s.flow, e)
                    ),
                ));
            }
        }
        for (i, pill) in s.d.pills.iter().enumerate() {
            let dx = (r[0] - pill[2]).max(pill[0] - r[2]).max(0.0);
            let dy = (r[1] - pill[3]).max(pill[1] - r[3]).max(0.0);
            let near = dx.hypot(dy);
            if near < gap - EXACT {
                let owner = pills
                    .as_ref()
                    .map_or(format!("pill {i}"), |list| edge_name(&s.flow, list[i].0));
                out.push(found(
                    "D18",
                    format!("the pill of {owner}: {near:.1} from the title \"{name}\""),
                ));
            }
        }
    }
    out
}

/// P1: each straight run shorter than `MIN_RUN`, corners and heads aside, with no lower bound.
///
/// A run lies between 2 bounds: an end of the edge, a cut at a label, a curve or a square turn
/// without a curve.
/// A run of no length counts.
/// A line against the heading of the curve before it, else after it, counts negative.
/// `straight_runs` of `measure` skips the runs of no length, so this check is written apart.
fn p1(s: &Sketch) -> Vec<Found> {
    let mut out = Vec::new();
    for (k, p) in s.d.paths.iter().enumerate() {
        let edge = &s.flow.edges[s.laid[k]];
        let name = edge_name(&s.flow, s.laid[k]);
        let all = runs(p);
        let count = all.len();
        for (r, run) in all.iter().enumerate() {
            let mut lines: Vec<(P, P)> = Vec::new();
            let mut heading: Option<P> = None;
            let mut from = if r == 0 { "start" } else { "cut" };
            let mut first = r == 0;
            let mut judge = |lines: &[(P, P)],
                             heading: Option<P>,
                             (from, to): (&str, &str),
                             (first, last): (bool, bool)| {
                let heads = if first {
                    head_length(edge.from_end)
                } else {
                    0.0
                } + if last { head_length(edge.to_end) } else { 0.0 };
                // Adding 0 shows a run of no length as 0.0, never -0.0.
                let length = run_length(lines, heading) - heads + 0.0;
                // A run of no length is no run: a corner may turn at the side of its node.
                let none = heads == 0.0 && length.abs() <= EXACT;
                if length < layered::MIN_RUN - EXACT && !none {
                    out.push(found(
                        "P1",
                        format!("{name}: a run of {length:.1} from {from} to {to}"),
                    ));
                }
            };
            for &piece in run {
                match piece {
                    Piece::Line(a, b) => {
                        if dist(a, b) < 1e-6 {
                            continue;
                        }
                        let turn = lines
                            .last()
                            .is_some_and(|&(c, d)| dot(unit(c, d), unit(a, b)) < 1.0 - 1e-6);
                        if turn {
                            judge(&lines, heading, (from, "turn"), (first, false));
                            first = false;
                            lines.clear();
                            heading = None;
                            from = "turn";
                        }
                        lines.push((a, b));
                    }
                    Piece::Curve(a, c1, c2, b) => {
                        let (t0, t1) = tangents(a, c1, c2, b);
                        judge(
                            &lines,
                            heading.or(Some(t0)),
                            (from, "corner"),
                            (first, false),
                        );
                        first = false;
                        lines.clear();
                        heading = Some(t1);
                        from = "corner";
                    }
                }
            }
            let last = r + 1 == count;
            judge(
                &lines,
                heading,
                (from, if last { "end" } else { "cut" }),
                (first, last),
            );
        }
    }
    out
}

/// The length of the straight lines `lines`, a line against `heading` counted negative.
/// Without a heading, the first line gives it.
fn run_length(lines: &[(P, P)], heading: Option<P>) -> f64 {
    let heading = heading.or_else(|| lines.first().map(|&(a, b)| unit(a, b)));
    lines
        .iter()
        .map(|&(a, b)| match heading {
            Some(h) if dot(unit(a, b), h) < 0.0 => -dist(a, b),
            _ => dist(a, b),
        })
        .sum()
}

/// P6: each step whose room along the flow cannot hold its 2 corners and a run of `MIN_RUN`
/// before and after them.
///
/// The room of a step is the length along the flow between the bound before its run before and
/// the bound after its run after: an end of the edge, its head taken off, a cut at a label, or
/// another curve.
fn p6(s: &Sketch) -> Vec<Found> {
    let horizontal = s.flow.direction.horizontal();
    let least = 2.0 * layered::rule::CORNER + 2.0 * layered::MIN_RUN;
    let mut out = Vec::new();
    for (k, p) in s.d.paths.iter().enumerate() {
        let edge = &s.flow.edges[s.laid[k]];
        let all = runs(p);
        let count = all.len();
        // The bounds of each run, in order: its start, the 2 ends of each curve, its end, with
        // the head that an end of the edge takes off.
        let mut bounds: Vec<(P, f64)> = Vec::new();
        for (r, run) in all.iter().enumerate() {
            let Some(first) = run.first() else { continue };
            let start = match *first {
                Piece::Line(a, _) | Piece::Curve(a, ..) => a,
            };
            let tail = if r == 0 {
                head_length(edge.from_end)
            } else {
                0.0
            };
            bounds.push((start, tail));
            let mut end = start;
            for &piece in run {
                match piece {
                    Piece::Line(_, b) => end = b,
                    Piece::Curve(a, _, _, b) => {
                        bounds.push((a, 0.0));
                        bounds.push((b, 0.0));
                        end = b;
                    }
                }
            }
            let head = if r + 1 == count {
                head_length(edge.to_end)
            } else {
                0.0
            };
            bounds.push((end, head));
        }
        for (a, b, _) in steps(p) {
            let Some(i) = bounds.iter().rposition(|&(q, _)| dist(q, a) < EXACT) else {
                continue;
            };
            let Some(j) = bounds.iter().position(|&(q, _)| dist(q, b) < EXACT) else {
                continue;
            };
            let (Some(&(from, tail)), Some(&(to, head))) = (
                i.checked_sub(1).and_then(|i| bounds.get(i)),
                bounds.get(j + 1),
            ) else {
                continue;
            };
            let room = (along(horizontal, to) - along(horizontal, from)).abs() - tail - head;
            if room < least - EXACT {
                out.push(found(
                    "P6",
                    format!(
                        "{}: a step with {room:.1} of room along the flow, {least:.1} needed",
                        edge_name(&s.flow, s.laid[k])
                    ),
                ));
            }
        }
    }
    out
}

/// The half width of the marks of `head` across its edge, read from the marks it draws.
fn head_half(head: Head) -> f64 {
    let marks = head_marks(head, (0.0, 0.0), (1.0, 0.0));
    let mut half: f64 = 0.0;
    for part in marks.split("d=\"").skip(1) {
        let d = part.split('"').next().unwrap_or("");
        let nums: Vec<f64> = d
            .split(['M', 'L', 'Z', ' '])
            .filter_map(|t| t.parse().ok())
            .collect();
        for pair in nums.chunks(2) {
            if let [_, y] = pair {
                half = half.max(y.abs());
            }
        }
    }
    for part in marks.split("<circle").skip(1) {
        let attribute = |key: &str| -> f64 {
            part.split(key)
                .nth(1)
                .and_then(|t| t.split('"').next())
                .and_then(|t| t.parse().ok())
                .unwrap_or(0.0)
        };
        half = half.max(attribute(" cy=\"").abs() + attribute(" r=\""));
    }
    half
}

/// Heads: 2 heads on 1 side of a node closer than their half widths, unless they lie on each
/// other with 1 heading: their edges merge.
fn heads(s: &Sketch) -> Vec<Found> {
    // The node, the tip, the heading, the head and the edge of each head.
    let mut tips: Vec<(usize, P, P, Head, usize)> = Vec::new();
    let paths = s.d.paths.iter().zip(&s.laid).map(|(p, &e)| (p, e)).chain(
        s.loops
            .iter()
            .filter_map(|(e, p)| p.as_ref().map(|p| (p, *e))),
    );
    for (p, e) in paths {
        let edge = &s.flow.edges[e];
        if edge.to_end != Head::None
            && let Some((q, h)) = tip(p, true)
        {
            tips.push((edge.to, q, h, edge.to_end, e));
        }
        if edge.from_end != Head::None
            && let Some((q, h)) = tip(p, false)
        {
            tips.push((edge.from, q, h, edge.from_end, e));
        }
    }
    let mut out = Vec::new();
    for (i, a) in tips.iter().enumerate() {
        for b in &tips[i + 1..] {
            if a.0 != b.0 {
                continue;
            }
            let (sa, sb) = (
                side_of(a.1, box_of(s, a.0)).0,
                side_of(b.1, box_of(s, b.0)).0,
            );
            let gap = dist(a.1, b.1);
            let merged = gap < NEAR && dot(a.2, b.2) > 1.0 - 1e-3;
            if sa == sb && !merged && gap < head_half(a.3) + head_half(b.3) {
                out.push(found(
                    "heads",
                    format!(
                        "{} and {} at {} side {sa}: tips {gap:.1} apart",
                        edge_name(&s.flow, a.4),
                        edge_name(&s.flow, b.4),
                        node_name(&s.flow, a.0)
                    ),
                ));
            }
        }
    }
    out
}

/// Corners: each edge that arrives within `CORNER` of a corner of a box of text.
fn corners(s: &Sketch) -> Vec<Found> {
    let mut out = Vec::new();
    for (k, &e) in s.laid.iter().enumerate() {
        let v = s.flow.edges[e].to;
        let (Some(last), true) = (s.d.paths[k].last(), s.d.boxes[v].3) else {
            continue;
        };
        let (c, w, h) = box_of(s, v);
        let (side, at, middle) = side_of(end_point(last), (c, w, h));
        let half = if side == 'n' || side == 's' { w } else { h } / 2.0;
        let off = half - (at - middle).abs();
        if off < layered::rule::CORNER - NEAR {
            out.push(found(
                "corners",
                format!(
                    "{} at {} side {side}: {off:.1} from a corner",
                    edge_name(&s.flow, e),
                    node_name(&s.flow, v)
                ),
            ));
        }
    }
    out
}

/// Overlaps: each pair of nodes that overlap and each pill over a node, as `overlaps` counts
/// them, then each pair of pills that overlap or touch: their boxes come within `NEAR`.
///
/// `overlaps` is private to `measure` and returns a count, so this check names them.
fn overlaps(s: &Sketch) -> Vec<Found> {
    let mut out = covers(s);
    let pills = pills(s);
    let name = |i: usize| {
        pills
            .as_ref()
            .map_or(format!("pill {i}"), |list| edge_name(&s.flow, list[i].0))
    };
    for (i, a) in s.d.pills.iter().enumerate() {
        for (j, b) in s.d.pills.iter().enumerate().skip(i + 1) {
            let dx = (a[0] - b[2]).max(b[0] - a[2]);
            let dy = (a[1] - b[3]).max(b[1] - a[3]);
            if dx < NEAR && dy < NEAR {
                out.push(found(
                    "overlaps",
                    format!("the pills of {} and {} overlap", name(i), name(j)),
                ));
            }
        }
    }
    out
}

/// The nodes that overlap and the pills over a node, as `overlaps` of `measure` counts them.
fn covers(s: &Sketch) -> Vec<Found> {
    let rects: Vec<[f64; 4]> =
        s.d.boxes
            .iter()
            .map(|&(c, w, h, _)| [c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0])
            .collect();
    let touch =
        |a: &[f64; 4], b: &[f64; 4]| a[2] > b[0] && a[0] < b[2] && a[3] > b[1] && a[1] < b[3];
    let mut out = Vec::new();
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            if touch(&rects[i], &rects[j]) {
                out.push(found(
                    "overlaps",
                    format!(
                        "{} and {} overlap",
                        node_name(&s.flow, i),
                        node_name(&s.flow, j)
                    ),
                ));
            }
        }
    }
    let pills = pills(s);
    for (i, pill) in s.d.pills.iter().enumerate() {
        for (v, r) in rects.iter().enumerate() {
            if touch(pill, r) {
                let owner = pills
                    .as_ref()
                    .map_or(format!("pill {i}"), |list| edge_name(&s.flow, list[i].0));
                out.push(found(
                    "overlaps",
                    format!("the pill of {owner} over {}", node_name(&s.flow, v)),
                ));
            }
        }
    }
    out
}

/// Loops: each edge of a node to itself that is not a square edge.
///
/// A square loop leaves by a side across the flow and comes back by that side.
/// It holds 2 quarter turns of radius `CORNER`, joined by straight lines along or across the
/// flow.
/// The loop is read back from the SVG, so its tolerance is `READ`.
fn loops(s: &Sketch) -> Vec<Found> {
    let horizontal = s.flow.direction.horizontal();
    let mut out = Vec::new();
    for (e, path) in &s.loops {
        let name = edge_name(&s.flow, *e);
        let Some(p) = path else {
            out.push(found("loops", format!("{name}: not found in the SVG")));
            continue;
        };
        let v = s.flow.edges[*e].from;
        let (Some(first), Some(last)) = (p.first(), p.last()) else {
            continue;
        };
        let start = side_of(end_point(first), box_of(s, v)).0;
        let end = side_of(end_point(last), box_of(s, v)).0;
        let across_sides = if horizontal { ['n', 's'] } else { ['w', 'e'] };
        let mut wrong = Vec::new();
        if !across_sides.contains(&start) {
            wrong.push(format!("leaves by side {start}"));
        }
        if end != start {
            wrong.push(format!("comes back by side {end}"));
        }
        let (mut quarters, mut others) = (0, 0);
        for piece in runs(p).into_iter().flatten() {
            match piece {
                Piece::Line(a, b) => {
                    if (a.0 - b.0).abs() > READ && (a.1 - b.1).abs() > READ {
                        wrong.push("a diagonal".to_string());
                    }
                }
                Piece::Curve(a, c1, c2, b) => {
                    let (t0, t1) = tangents(a, c1, c2, b);
                    let r = layered::rule::CORNER;
                    let square = dot(t0, t1).abs() < 0.05
                        && tangent_lengths(a, c1, c2, b)
                            .is_some_and(|(r0, r1)| (r0 - r).abs() < READ && (r1 - r).abs() < READ);
                    if square {
                        quarters += 1;
                    } else {
                        others += 1;
                    }
                }
            }
        }
        if quarters != 2 || others > 0 {
            wrong.push(format!(
                "{quarters} quarter turns of radius CORNER and {others} other curves"
            ));
        }
        if !wrong.is_empty() {
            out.push(found("loops", format!("{name}: {}", wrong.join(", "))));
        }
    }
    out
}

/// The stroked runs of the edges in the SVG body `body`, as pieces from a move.
fn stroked(body: &str) -> Vec<Vec<Seg>> {
    let mut out: Vec<Vec<Seg>> = Vec::new();
    for part in body.split("<path d=\"").skip(1) {
        let Some((d, rest)) = part.split_once('"') else {
            continue;
        };
        if !rest
            .split('>')
            .next()
            .unwrap_or("")
            .contains("stroke-linecap")
        {
            continue;
        }
        let mut command = ' ';
        let mut nums: Vec<f64> = Vec::new();
        let mut token = String::new();
        for c in d.chars().chain(['M']) {
            if c == 'M' || c == 'L' || c == 'C' || c == ' ' {
                if let Ok(n) = token.parse() {
                    nums.push(n);
                }
                token.clear();
                if c == ' ' {
                    continue;
                }
                match (command, nums.as_slice()) {
                    ('M', &[x, y]) => out.push(vec![Seg::Move((x, y))]),
                    ('L', &[x, y]) => {
                        if let Some(run) = out.last_mut() {
                            run.push(Seg::Line((x, y)));
                        }
                    }
                    ('C', &[a, b, c, d, x, y]) => {
                        if let Some(run) = out.last_mut() {
                            run.push(Seg::Curve((a, b), (c, d), (x, y)));
                        }
                    }
                    _ => {}
                }
                nums.clear();
                command = c;
            } else {
                token.push(c);
            }
        }
    }
    out
}

/// The shift from the drawing `d` to its SVG: the margin less the lowest corner of what the
/// drawing holds.
///
/// The loops add nothing left of or above their nodes, so the paths between nodes, the nodes,
/// the groups and the pills give that corner.
fn shift(d: &Drawing) -> P {
    let mut low = (f64::INFINITY, f64::INFINITY);
    let mut points: Vec<P> = d
        .boxes
        .iter()
        .map(|&(c, w, h, _)| (c.0 - w / 2.0, c.1 - h / 2.0))
        .collect();
    points.extend(d.frames.iter().flatten().map(|b| (b[0], b[1])));
    points.extend(d.pills.iter().map(|r| (r[0], r[1])));
    points.extend(d.paths.iter().flat_map(|p| sample(p)).flatten());
    for p in points {
        low = (low.0.min(p.0), low.1.min(p.1));
    }
    (MARGIN - low.0, MARGIN - low.1)
}

/// Moves the end of `segs` forward by `len` along its heading: the length its head took.
fn lengthen(segs: &mut [Seg], last: bool, len: f64) {
    if len <= 0.0 || segs.len() < 2 {
        return;
    }
    let Some((_, d)) = tip(segs, last) else {
        return;
    };
    let on = |p: P| (p.0 + d.0 * len, p.1 + d.1 * len);
    if last {
        let n = segs.len();
        segs[n - 1] = match segs[n - 1] {
            Seg::Line(p) => Seg::Line(on(p)),
            Seg::Curve(a, b, p) => Seg::Curve(a, on(b), on(p)),
            s => s,
        };
    } else {
        if let Seg::Move(p) = segs[0] {
            segs[0] = Seg::Move(on(p));
        }
        if let Seg::Curve(a, b, p) = segs[1] {
            segs[1] = Seg::Curve(on(a), b, p);
        }
    }
}

/// The edges of each node to itself and their paths, read back from the SVG of `d`.
///
/// A loop is a run of 1 move whose 2 ends lie on the box of its node, within the length of its
/// heads, and that starts at no move of a path between 2 nodes.
/// The loops of a node nest, so they take the runs in the order of their reach.
/// A node whose runs do not match its loops in number gets `None` for each.
pub(super) fn loops_of(flow: &Flow, d: &Drawing) -> Vec<(usize, Option<Vec<Seg>>)> {
    let shift = shift(d);
    let moved = |p: P| (p.0 - shift.0, p.1 - shift.1);
    let starts: Vec<P> = d
        .paths
        .iter()
        .flatten()
        .filter_map(|s| match *s {
            Seg::Move(p) => Some(p),
            _ => None,
        })
        .collect();
    let runs: Vec<Vec<Seg>> = stroked(&d.body)
        .into_iter()
        .map(|run| {
            run.into_iter()
                .map(|s| match s {
                    Seg::Move(p) => Seg::Move(moved(p)),
                    Seg::Line(p) => Seg::Line(moved(p)),
                    Seg::Curve(a, b, p) => Seg::Curve(moved(a), moved(b), moved(p)),
                })
                .collect::<Vec<Seg>>()
        })
        .filter(|run| {
            let first = end_point(&run[0]);
            !starts.iter().any(|&q| dist(q, first) < READ)
        })
        .collect();
    let mut out = Vec::new();
    for (v, &(c, w, h, _)) in d.boxes.iter().enumerate() {
        let mine: Vec<usize> = (0..flow.edges.len())
            .filter(|&e| flow.edges[e].from == v && flow.edges[e].to == v)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let room = |heads: fn(&Edge) -> Head| {
            mine.iter()
                .map(|&e| head_length(heads(&flow.edges[e])))
                .fold(0.0, f64::max)
                + 1.0
        };
        let (before, after) = (room(|e| e.from_end), room(|e| e.to_end));
        let on = |p: P, room: f64| {
            (p.0 - c.0).abs() <= w / 2.0 + room && (p.1 - c.1).abs() <= h / 2.0 + room
        };
        let reach = |run: &Vec<Seg>| {
            sample(run)
                .into_iter()
                .flatten()
                .map(|p| ((p.0 - c.0).abs() - w / 2.0).max((p.1 - c.1).abs() - h / 2.0))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let mut found: Vec<&Vec<Seg>> = runs
            .iter()
            .filter(|run| {
                on(end_point(&run[0]), before) && on(end_point(&run[run.len() - 1]), after)
            })
            .collect();
        found.sort_by(|a, b| reach(a).total_cmp(&reach(b)));
        for (k, &e) in mine.iter().enumerate() {
            let path = (found.len() == mine.len()).then(|| {
                let mut path = found[k].clone();
                lengthen(&mut path, true, head_length(flow.edges[e].to_end));
                lengthen(&mut path, false, head_length(flow.edges[e].from_end));
                path
            });
            out.push((e, path));
        }
    }
    out
}

/// A diagram of the report: its name, its direction, and its violations or why it was not
/// drawn.
type Row = (String, &'static str, Result<Vec<Found>, &'static str>);

/// The violations of each diagram of `corpus` laid out by `engine`, and the checks that disagree
/// with `measure`.
fn rows(corpus: &[(String, String)], engine: Engine) -> (Vec<Row>, Vec<String>) {
    let rules = rule_list();
    let mut rows: Vec<Row> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for (name, code) in corpus.iter().cloned() {
        match sketch(&code, engine) {
            Ok(s) => {
                let mut all = Vec::new();
                for (_, take) in &rules {
                    if let Take::Count(check) | Take::Check(check) = take {
                        all.extend(check(&s));
                    }
                }
                // The checks that name what `measure` counts agree with it.
                let tally = |rule: &str| {
                    all.iter()
                        .filter(|f| f.rule == rule)
                        .map(|f| f.count)
                        .sum::<usize>()
                };
                for (rule, ours, theirs) in [
                    ("D3", tally("D3"), s.counted.mixed),
                    ("D17", strays(&s).len(), s.counted.strays),
                    ("overlaps", covers(&s).len(), s.counted.overlaps),
                ] {
                    if ours != theirs {
                        notes.push(format!(
                            "{name}: {rule} finds {ours}, measure counts {theirs}"
                        ));
                    }
                }
                rows.push((name, direction(s.flow.direction), Ok(all)));
            }
            Err(why) => {
                let dir = read(&code).map_or("-", |(f, _)| direction(f.direction));
                rows.push((name, dir, Err(why)));
            }
        }
    }
    (rows, notes)
}

/// How many times the diagrams of `rows` break `rule`, and how many diagrams break it.
fn total(rows: &[Row], rule: &str) -> (usize, usize) {
    let (mut total, mut touched) = (0, 0);
    for (_, _, all) in rows {
        if let Ok(all) = all {
            let n: usize = all.iter().filter(|f| f.rule == rule).map(|f| f.count).sum();
            total += n;
            touched += usize::from(n > 0);
        }
    }
    (total, touched)
}

/// The report of the rules on every diagram of the corpus.
/// A diagram in a file read on the standard input is reported alone.
fn report() -> String {
    let corpus = given().map_or_else(corpus, |d| vec![d]);
    let (rows, notes) = rows(&corpus, layered::layout);
    render(&rows, &notes)
}

/// The report of `rows`: the totals by rule, the counts by diagram and the violations.
fn render(rows: &[Row], notes: &[String]) -> String {
    use std::fmt::Write;
    let rules = rule_list();
    let checked: Vec<&'static str> = rules
        .iter()
        .filter(|(_, t)| matches!(t, Take::Count(_) | Take::Check(_)))
        .map(|(r, _)| *r)
        .collect();
    let count = |all: &[Found], rule: &str| -> usize {
        all.iter().filter(|f| f.rule == rule).map(|f| f.count).sum()
    };
    let mut out = String::new();
    let _ = writeln!(out, "1. Rules\n");
    let _ = writeln!(
        out,
        "{:<9} {:<12} {:>6} {:>9}  why",
        "rule", "status", "total", "diagrams"
    );
    for (rule, take) in &rules {
        match take {
            Take::Count(_) | Take::Check(_) => {
                let status = if matches!(take, Take::Count(_)) {
                    "count"
                } else {
                    "checked"
                };
                let (total, touched) = total(rows, rule);
                let _ = writeln!(out, "{rule:<9} {status:<12} {total:>6} {touched:>9}");
            }
            Take::Not(why) => {
                let _ = writeln!(
                    out,
                    "{rule:<9} {:<12} {:>6} {:>9}  {why}",
                    "not checked", "-", "-"
                );
            }
            Take::Dropped => {
                let _ = writeln!(out, "{rule:<9} {:<12} {:>6} {:>9}", "dropped", "-", "-");
            }
        }
    }
    let width = rows.iter().map(|r| r.0.len()).max().unwrap_or(4).max(7);
    let _ = writeln!(out, "\n2. Diagrams\n");
    let _ = write!(out, "{:<width$} {:<3}", "diagram", "dir");
    for rule in &checked {
        let _ = write!(out, " {rule:>8}");
    }
    let _ = writeln!(out);
    for (name, dir, all) in rows {
        let _ = write!(out, "{name:<width$} {dir:<3}");
        match all {
            Ok(all) => {
                for rule in &checked {
                    let _ = write!(out, " {:>8}", count(all, rule));
                }
                let _ = writeln!(out);
            }
            Err(why) => {
                let _ = writeln!(out, " {why}");
            }
        }
    }
    let _ = writeln!(out, "\n3. Violations\n");
    for (name, dir, all) in rows {
        let Ok(all) = all else { continue };
        if all.is_empty() {
            continue;
        }
        let _ = writeln!(out, "{name} ({dir})");
        for rule in &checked {
            for f in all.iter().filter(|f| f.rule == *rule) {
                let _ = writeln!(out, "  {:<8} {}", f.rule, f.detail);
            }
        }
    }
    if !notes.is_empty() {
        let _ = writeln!(out, "\n4. Checks against measure\n");
        for note in notes.iter() {
            let _ = writeln!(out, "  {note}");
        }
    }
    out
}

#[test]
#[ignore]
fn report_the_rules_on_every_diagram() {
    let report = report();
    assert!(report.contains("2. Diagrams"));
    println!("{report}");
}

/// The diagram of the file that the standard input reads, named as the corpus names it.
/// A terminal or a pipe gives none, so that the tests never wait for input.
pub(super) fn given() -> Option<(String, String)> {
    use std::io::Read;
    if !std::fs::metadata("/dev/stdin").is_ok_and(|m| m.is_file()) {
        return None;
    }
    let mut code = String::new();
    std::io::stdin().read_to_string(&mut code).ok()?;
    (!code.trim().is_empty()).then(|| ("stdin".to_string(), code))
}

/// Prints the totals of each rule on the diagrams of the corpus, drawn by the old layout and by
/// the new one, then the report of the new one.
/// A diagram in a file read on the standard input is reported alone.
#[test]
#[ignore]
fn report_the_rules_of_the_new_engine() {
    use std::fmt::Write;
    let corpus = given().map_or_else(corpus, |d| vec![d]);
    let (old, _) = rows(&corpus, layered::layout);
    let (new, notes) = rows(&corpus, crate::mermaid::vector::engine::layout);
    let mut out = String::new();
    let drawn = |rows: &[Row]| rows.iter().filter(|r| r.2.is_ok()).count();
    let _ = writeln!(
        out,
        "0. Totals on {} diagrams, {} drawn by the old layout and {} by the new\n",
        corpus.len(),
        drawn(&old),
        drawn(&new)
    );
    let _ = writeln!(out, "{:<9} {:>9} {:>9}", "rule", "old", "new");
    for (rule, take) in rule_list() {
        if matches!(take, Take::Count(_) | Take::Check(_)) {
            let (a, b) = (total(&old, rule), total(&new, rule));
            let _ = writeln!(
                out,
                "{rule:<9} {:>4} ({:>2}) {:>4} ({:>2})",
                a.0, a.1, b.0, b.1
            );
        }
    }
    let _ = writeln!(out);
    out.push_str(&render(&new, &notes));
    println!("{out}");
}

/// Prints the SVG that the new layout draws of each diagram of the corpus, between marker lines
/// that name it.
/// A diagram in a file read on the standard input is drawn alone.
#[test]
#[ignore]
fn print_the_drawings_of_the_new_engine() {
    let diagrams = given().map_or_else(corpus, |d| vec![d]);
    for (name, code) in diagrams {
        let Some((flow, kind)) = read(&code) else {
            continue;
        };
        let Some(d) = choose_with(&flow, kind, crate::mermaid::vector::engine::layout) else {
            println!("===== {name}: not drawn =====");
            continue;
        };
        println!("===== begin {name} =====");
        println!(
            "{}{}</svg>",
            crate::mermaid::vector::text::open(d.w, d.h, &code),
            d.body
        );
        println!("===== end {name} =====");
    }
}

#[test]
fn the_new_engine_keeps_its_crossings_corners_runs_steps_squares_and_labels_on_every_diagram() {
    for (name, code) in corpus() {
        let s = sketch(&code, crate::mermaid::vector::engine::layout)
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        let broken: Vec<String> = [
            l1(&s),
            d1(&s),
            d3(&s),
            p1(&s),
            p6(&s),
            d16(&s),
            strays(&s),
            d18(&s),
            overlaps(&s),
        ]
        .into_iter()
        .flatten()
        .map(|f| format!("{} {}", f.rule, f.detail))
        .collect();
        assert!(broken.is_empty(), "{name}: {broken:?}");
    }
}
