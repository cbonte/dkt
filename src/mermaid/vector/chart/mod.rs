//! Flowcharts, state, class and entity-relationship diagrams drawn as vector graphics on the
//! layered layout.

use super::layered::{
    self, EdgeIn, GroupIn, Input, NodeIn, Outline, Output, P, Seg, Spacing, TitleSide,
};
use super::text::{self, Anchor, LEADING, SIZE, SMALL, num};
use crate::mermaid::canvas::Weight;
use crate::mermaid::graph::{Direction, Flow, Head, Node, Role, Shape};

#[cfg(test)]
mod compare;
#[cfg(test)]
mod fixtures;
mod measure;
mod paint;
#[cfg(test)]
pub(in crate::mermaid::vector) mod rules;

pub use measure::{Counted, measure};
use paint::{head_marks, node_classes, node_text, path, shape_svg};

/// The diagram a graph comes from, which sets how its nodes are drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Flowchart,
    State,
    Class,
    Entity,
}

/// Width that a drawing should keep to, so that it reads at its natural size in a page column.
pub const FIT: f64 = 770.0;
/// Margin around the drawing.
const MARGIN: f64 = 6.0;
/// Narrowest box of a node.
const MIN_W: f64 = 44.0;
/// Space between 2 columns of a table in a node.
const COLUMN_GAP: f64 = 12.0;
/// Room for a turn past the side vertex of a fork, the radius of the turn of an edge.
const CORNER: f64 = 10.0;
/// Size of the title of a group.
const TITLE: f64 = 13.0;

/// Spacings and text widths of a drawing.
#[derive(Clone, Copy)]
struct Style {
    spacing: Spacing,
    /// Widest line of a node and of an edge label before it wraps.
    node_wrap: f64,
    label_wrap: f64,
    /// Space between the text of a node and its border.
    pad_x: f64,
    pad_y: f64,
    /// Most lines of the label of an edge: a longer label widens its lines until it holds in as
    /// many.
    label_lines: usize,
}

/// The condensed style of every drawing.
/// A drawing wider than its column is scaled down by the page.
const STYLE: Style = Style {
    spacing: Spacing {
        node: 14.0,
        rank: 28.0,
        edge: 7.0,
        pad: 7.0,
        outside: 10.0,
        turn: CORNER,
    },
    node_wrap: 72.0,
    label_wrap: 70.0,
    pad_x: 6.0,
    pad_y: 5.0,
    label_lines: MOST_LABEL_LINES,
};

/// Most lines of the text of a node.
/// A longer text widens its lines until it holds in as many.
const MOST_LINES: usize = 3;
/// Most lines of the label of an edge when the drawing stays within the column.
const MOST_LABEL_LINES: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Regular,
    Bold,
    Italic,
}

/// A compartment of a node: rows of cells, centred or in columns from the left.
struct Part {
    rows: Vec<(Vec<String>, Look)>,
    centred: bool,
    /// Width of each column.
    columns: Vec<f64>,
}

impl Part {
    fn lines(lines: Vec<String>, look: Look, centred: bool) -> Part {
        let rows: Vec<(Vec<String>, Look)> = lines.into_iter().map(|l| (vec![l], look)).collect();
        Part::new(rows, centred)
    }

    fn new(rows: Vec<(Vec<String>, Look)>, centred: bool) -> Part {
        let count = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
        let columns = (0..count)
            .map(|c| {
                rows.iter()
                    .filter_map(|(cells, look)| {
                        cells
                            .get(c)
                            .map(|t| text::width(t, SIZE, *look == Look::Bold))
                    })
                    .fold(0.0, f64::max)
            })
            .collect();
        Part {
            rows,
            centred,
            columns,
        }
    }

    fn width(&self) -> f64 {
        let n = self.columns.len();
        self.columns.iter().sum::<f64>() + n.saturating_sub(1) as f64 * COLUMN_GAP
    }

    fn height(&self) -> f64 {
        text::block_height(self.rows.len(), SIZE)
    }
}

/// A node ready to draw: its shape, its size and its text.
struct Shaped {
    shape: Shape,
    w: f64,
    h: f64,
    parts: Vec<Part>,
    /// Space between the text and the border.
    pad_x: f64,
    pad_y: f64,
}

fn shaped(node: &Node, kind: Kind, style: &Style) -> Shaped {
    let (wrap, pad_x, pad_y) = (style.node_wrap, style.pad_x, style.pad_y);
    let shape = node.shape;
    if matches!(shape, Shape::Start | Shape::End) {
        let d = if shape == Shape::Start { 14.0 } else { 18.0 };
        return Shaped {
            shape,
            w: d,
            h: d,
            parts: Vec::new(),
            pad_x,
            pad_y,
        };
    }
    let sections = sections(node);
    let parts: Vec<Part> = match kind {
        Kind::Flowchart => {
            let lines = text::wrap_within(&node.lines, SIZE, false, wrap, MOST_LINES);
            vec![Part::lines(lines, Look::Regular, true)]
        }
        Kind::State => sections
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let lines = text::wrap_within(s, SIZE, false, wrap, MOST_LINES);
                Part::lines(lines, if i == 0 { Look::Bold } else { Look::Regular }, true)
            })
            .collect(),
        Kind::Class => sections
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if i == 0 {
                    let rows = s
                        .iter()
                        .map(|l| {
                            let look = if l.starts_with("<<") {
                                Look::Italic
                            } else {
                                Look::Bold
                            };
                            (vec![l.clone()], look)
                        })
                        .collect();
                    Part::new(rows, true)
                } else {
                    Part::lines(s.clone(), Look::Regular, false)
                }
            })
            .collect(),
        Kind::Entity => sections
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if i == 0 {
                    Part::lines(s.clone(), Look::Bold, true)
                } else {
                    let rows = s
                        .iter()
                        .map(|l| {
                            (
                                l.split_whitespace().map(str::to_string).collect(),
                                Look::Regular,
                            )
                        })
                        .collect();
                    Part::new(rows, false)
                }
            })
            .collect(),
    };
    let tw = parts.iter().map(Part::width).fold(0.0, f64::max);
    let parts_h: f64 = parts.iter().map(Part::height).sum();
    let th = parts_h + (parts.len().saturating_sub(1)) as f64 * 2.0 * pad_y;
    let base_h = th + 2.0 * pad_y;
    let (w, h) = match shape {
        Shape::Diamond => {
            let a = tw / 2.0 + th * 1.5 + 4.0;
            let b = (th / 2.0) / (1.0 - (tw / 2.0) / a) + 4.0;
            (2.0 * a, 2.0 * b)
        }
        Shape::Circle | Shape::DoubleCircle => {
            let d = (tw * tw + th * th).sqrt() + 12.0;
            let d = d.max(40.0)
                + if shape == Shape::DoubleCircle {
                    8.0
                } else {
                    0.0
                };
            (d, d)
        }
        Shape::Stadium => (tw + base_h + 4.0, base_h),
        Shape::Hexagon => (tw + 2.0 * pad_x + base_h / 2.0, base_h),
        Shape::Asymmetric => (tw + 2.0 * pad_x + base_h / 3.0, base_h),
        Shape::Lean(_) | Shape::Trapezoid(_) => (tw + 2.0 * pad_x + base_h * 0.7, base_h),
        Shape::Subroutine => (tw + 2.0 * pad_x + 14.0, base_h),
        Shape::Cylinder => {
            let w = (tw + 2.0 * pad_x).max(MIN_W);
            (w, base_h + 2.0 * cylinder_ry(w))
        }
        _ => (tw + 2.0 * pad_x, base_h),
    };
    Shaped {
        shape,
        w: w.max(MIN_W),
        h,
        parts,
        pad_x,
        pad_y,
    }
}

fn cylinder_ry(w: f64) -> f64 {
    (w * 0.08).clamp(4.0, 9.0)
}

/// The lines of a node split at its dividers.
fn sections(node: &Node) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut start = 0;
    for &d in node
        .dividers
        .iter()
        .chain(std::iter::once(&node.lines.len()))
    {
        if d >= start && d <= node.lines.len() {
            out.push(node.lines[start..d].to_vec());
            start = d;
        }
    }
    out.retain(|s| !s.is_empty());
    if out.is_empty() {
        out.push(Vec::new());
    }
    out
}

/// Whether a node of `shape` is a box of text, which shares its length along the flow with the
/// boxes of its rank.
fn boxy(shape: Shape) -> bool {
    !matches!(
        shape,
        Shape::Diamond | Shape::Circle | Shape::DoubleCircle | Shape::Start | Shape::End
    )
}

/// How the outline of a node of `s` meets an edge that arrives along the flow.
fn outline(s: &Shaped, horizontal: bool) -> Outline {
    match s.shape {
        Shape::Diamond => Outline::Diamond,
        Shape::Circle | Shape::DoubleCircle | Shape::Start | Shape::End | Shape::Stadium => {
            Outline::Round
        }
        Shape::Hexagon if horizontal => Outline::Hexagon(s.h / 4.0),
        Shape::Cylinder if !horizontal => Outline::Cylinder(cylinder_ry(s.w)),
        Shape::Lean(_) | Shape::Trapezoid(_) if !horizontal => Outline::Narrow(s.h * 0.35),
        _ => Outline::Rect,
    }
}

/// A drawing: its elements and its size.
struct Drawing {
    body: String,
    w: f64,
    h: f64,
    /// The path of each edge between 2 nodes, on the page.
    paths: Vec<Vec<Seg>>,
    /// The centre, width and height of the 2 nodes of each of those edges.
    ends: Vec<[(P, f64, f64); 2]>,
    /// Each node: its centre, its width and height, and whether it is a box of text.
    boxes: Vec<(P, f64, f64, bool)>,
    /// The box of each group and the box of its title: left, top, right, bottom.
    frames: Vec<Option<[f64; 4]>>,
    titles: Vec<Option<[f64; 4]>>,
    /// The box of each label pill.
    pills: Vec<[f64; 4]>,
    /// Whether each edge of the graph carries the main path.
    /// Only the rules report reads it.
    #[cfg(test)]
    main: Vec<bool>,
}

/// Maps the space of the ranks to the page.
struct Frame {
    direction: Direction,
}

impl Frame {
    fn to_page(&self, (a, l): P) -> P {
        match self.direction {
            Direction::TopDown => (a, l),
            Direction::BottomUp => (a, -l),
            Direction::LeftRight => (l, a),
            Direction::RightLeft => (-l, a),
        }
    }

    fn seg(&self, s: Seg) -> Seg {
        match s {
            Seg::Move(p) => Seg::Move(self.to_page(p)),
            Seg::Line(p) => Seg::Line(self.to_page(p)),
            Seg::Curve(a, b, p) => Seg::Curve(self.to_page(a), self.to_page(b), self.to_page(p)),
        }
    }
}

/// Draws `flow` as an SVG element that holds `source`. `None` when the layout fails.
pub fn svg(flow: &Flow, kind: Kind, source: &str) -> Option<String> {
    let d = choose(flow, kind)?;
    Some(format!("{}{}</svg>", text::open(d.w, d.h, source), d.body))
}

/// A layout: the positions and the routes of a graph in the space of its ranks.
type Engine = fn(&Input) -> Option<Output>;

/// The drawing of `flow` in the condensed style, in the direction of the source.
/// Its labels hold in `MOST_LABEL_LINES` lines when the drawing stays within `FIT`.
/// Else they hold in `MOST_LINES` lines.
fn choose(flow: &Flow, kind: Kind) -> Option<Drawing> {
    choose_with(flow, kind, layered::layout)
}

/// The drawing of `flow` as `choose` makes it, laid out by `engine`.
fn choose_with(flow: &Flow, kind: Kind, engine: Engine) -> Option<Drawing> {
    let drawing = draw(flow, kind, &STYLE, flow.direction, engine)?;
    if drawing.w <= FIT {
        return Some(drawing);
    }
    let condensed = Style {
        label_lines: MOST_LINES,
        ..STYLE
    };
    draw(flow, kind, &condensed, flow.direction, engine)
}

/// Unit vector from `a` to `b`.
fn unit(a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 {
        (0.0, 1.0)
    } else {
        (dx / len, dy / len)
    }
}

fn end_point(s: &Seg) -> P {
    match *s {
        Seg::Move(p) | Seg::Line(p) | Seg::Curve(_, _, p) => p,
    }
}

/// Length that a head takes from the end of its edge.
fn head_length(head: Head) -> f64 {
    match head {
        Head::None | Head::One | Head::OneMany => 0.0,
        Head::Arrow => 8.0,
        Head::Circle => 9.0,
        Head::Cross => 5.0,
        Head::Inherit => 13.0,
        Head::Composition | Head::Aggregation => 17.0,
        Head::ZeroOne => 18.0,
        Head::ZeroMany => 19.0,
    }
}

/// The tip and the heading of the end of `segs`, at the last point or at the first.
fn tip(segs: &[Seg], last: bool) -> Option<(P, P)> {
    if last {
        let n = segs.len();
        let end = end_point(segs.last()?);
        let from = match segs[n - 1] {
            Seg::Curve(c1, c2, p) => {
                if (c2.0 - p.0).abs() + (c2.1 - p.1).abs() > 1e-6 {
                    c2
                } else {
                    c1
                }
            }
            _ => end_point(segs.get(n.checked_sub(2)?)?),
        };
        Some((end, unit(from, end)))
    } else {
        let start = end_point(segs.first()?);
        let next = match *segs.get(1)? {
            Seg::Curve(c1, _, _) => c1,
            s => end_point(&s),
        };
        Some((start, unit(next, start)))
    }
}

/// Pulls the end of `segs` back by `len` along its heading.
fn shorten(segs: &mut [Seg], last: bool, len: f64) {
    if len <= 0.0 || segs.len() < 2 {
        return;
    }
    let Some((_, d)) = tip(segs, last) else {
        return;
    };
    let back = |p: P| (p.0 - d.0 * len, p.1 - d.1 * len);
    if last {
        let n = segs.len();
        segs[n - 1] = match segs[n - 1] {
            Seg::Line(p) => Seg::Line(back(p)),
            Seg::Curve(a, b, p) => Seg::Curve(a, back(b), back(p)),
            s => s,
        };
    } else {
        if let Seg::Move(p) = segs[0] {
            segs[0] = Seg::Move(back(p));
        }
        if let Seg::Curve(a, b, p) = segs[1] {
            segs[1] = Seg::Curve(back(a), b, p);
        }
    }
}

/// Points along `segs`, the curves cut into short lines.
fn sample(segs: &[Seg]) -> Vec<Vec<P>> {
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
                        let x = u * u * u * at.0
                            + 3.0 * u * u * t * a.0
                            + 3.0 * u * t * t * b.0
                            + t * t * t * p.0;
                        let y = u * u * u * at.1
                            + 3.0 * u * u * t * a.1
                            + 3.0 * u * t * t * b.1
                            + t * t * t * p.1;
                        r.push((x, y));
                    }
                }
                at = p;
            }
        }
    }
    runs
}

/// Whether a line from `a` to `b` crosses the box `r`: left, top, right, bottom.
fn crosses(a: P, b: P, r: [f64; 4]) -> bool {
    let steps = 12;
    (0..=steps).any(|k| {
        let t = f64::from(k) / f64::from(steps);
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        x > r[0] && x < r[2] && y > r[1] && y < r[3]
    })
}

/// Distance from the top of a group box to the top of its title.
pub(super) const TITLE_TOP: f64 = 5.0;

/// Where the title of size `size` starts across the top of the group box `b` of padding
/// `pad`: at the left, at the right or in the middle, the first place that no run of `runs` nor
/// pill of `pills` comes within `gap` of. `None` when every place is taken.
fn title_place(
    b: [f64; 4],
    size: (f64, f64),
    (pad, gap): (f64, f64),
    runs: &[Vec<P>],
    pills: &[[f64; 4]],
) -> Option<f64> {
    let (tw, th) = size;
    let top = b[1] + TITLE_TOP;
    // The title keeps a margin, within the room that the layout keeps for it.
    let bottom = (top + th + 2.0).min(b[1] + pad + th);
    [b[0] + pad, b[2] - pad - tw, (b[0] + b[2]) / 2.0 - tw / 2.0]
        .into_iter()
        .find(|&left| {
            let r = [left - gap, top - 2.0, left + tw + gap, bottom];
            !runs
                .iter()
                .any(|run| run.windows(2).any(|s| crosses(s[0], s[1], r)))
                && pills
                    .iter()
                    .all(|p| p[2] <= r[0] || p[0] >= r[2] || p[3] <= r[1] || p[1] >= r[3])
        })
}

fn draw(
    flow: &Flow,
    kind: Kind,
    style: &Style,
    direction: Direction,
    engine: Engine,
) -> Option<Drawing> {
    let horizontal = direction.horizontal();
    let frame = Frame { direction };
    let mut shapes: Vec<Shaped> = flow.nodes.iter().map(|n| shaped(n, kind, style)).collect();
    // A side that may hold n ports, a gap from each other and from the corners, is at least
    // (n + 1) gaps long: the edges in and the edges out of a node across the flow.
    let mut ins = vec![0usize; flow.nodes.len()];
    let mut outs = vec![0usize; flow.nodes.len()];
    for e in flow.edges.iter().filter(|e| e.from != e.to) {
        outs[e.from] += 1;
        ins[e.to] += 1;
    }
    for (v, s) in shapes.iter_mut().enumerate() {
        if s.parts.is_empty() {
            continue;
        }
        let need = (ins[v].max(outs[v]) + 1) as f64 * layered::MIN_GAP;
        if horizontal {
            s.h = s.h.max(need);
        } else {
            s.w = s.w.max(need);
        }
    }
    let label_lines: Vec<Option<Vec<String>>> = flow
        .edges
        .iter()
        .map(|e| {
            let lines: Vec<String> = e.label.as_ref()?.split('\n').map(str::to_string).collect();
            Some(text::wrap_within(
                &lines,
                SMALL,
                false,
                style.label_wrap,
                style.label_lines,
            ))
        })
        .collect();
    let label_size = |lines: &Vec<String>| {
        (
            text::block_width(lines, SMALL, false) + 8.0,
            text::block_height(lines.len(), SMALL) + 2.0,
        )
    };
    // The edges from each node to itself, nested from the inner one, and the room they take
    // beside the node across the flow: the loops, then their labels side by side along the flow
    // in a horizontal drawing, one above the other in a vertical one.
    let mut loops: Vec<Vec<usize>> = vec![Vec::new(); flow.nodes.len()];
    for (e, edge) in flow.edges.iter().enumerate() {
        if edge.from == edge.to {
            loops[edge.from].push(e);
        }
    }
    // A loop is a square edge: out of its side, 1 corner, a run along the flow, 1 corner and
    // back into its side.
    // Its runs out and back hold `MIN_RUN` and the longer head of its loops past the corner, its
    // run along holds `MIN_RUN` between the corners.
    // The k-th loop of a node stands 1 port gap further out than the one before it, at both ends
    // and across.
    let loop_heads: Vec<f64> = loops
        .iter()
        .map(|list| {
            list.iter()
                .map(|&e| {
                    let edge = &flow.edges[e];
                    head_length(edge.from_end).max(head_length(edge.to_end))
                })
                .fold(0.0, f64::max)
        })
        .collect();
    let corner = layered::CORNER;
    let loop_port = |k: usize| corner + layered::MIN_RUN / 2.0 + layered::MIN_GAP * k as f64;
    let loop_depth = |v: usize, k: usize| {
        corner + layered::MIN_RUN + loop_heads[v] + layered::MIN_GAP * k as f64
    };
    // The labels of the loops stand past the outer loop, half an edge gap from its run.
    let loop_gap = style.spacing.edge / 2.0;
    let loop_room: Vec<f64> = loops
        .iter()
        .enumerate()
        .map(|(v, list)| {
            let Some(last) = list.len().checked_sub(1) else {
                return 0.0;
            };
            let sizes: Vec<(f64, f64)> = list
                .iter()
                .filter_map(|&e| label_lines[e].as_ref().map(label_size))
                .collect();
            let labels = if sizes.is_empty() {
                0.0
            } else if horizontal {
                loop_gap + sizes.iter().map(|l| l.1).sum::<f64>()
            } else {
                loop_gap + sizes.iter().map(|l| l.0).fold(0.0, f64::max)
            };
            loop_depth(v, last) + labels
        })
        .collect();
    // A node with loops is long enough along the flow for the ports of its outer loop, 1 port
    // gap from its corners.
    for (v, list) in loops.iter().enumerate() {
        let Some(last) = list.len().checked_sub(1) else {
            continue;
        };
        let need = 2.0 * (loop_port(last) + layered::MIN_GAP);
        let s = &mut shapes[v];
        if horizontal {
            s.w = s.w.max(need);
        } else {
            s.h = s.h.max(need);
        }
    }
    let nodes: Vec<NodeIn> = shapes
        .iter()
        .zip(&loop_room)
        .map(|(s, &room)| {
            let (across, along) = if horizontal { (s.h, s.w) } else { (s.w, s.h) };
            NodeIn {
                lo: across / 2.0,
                hi: across / 2.0 + room,
                along,
                outline: outline(s, horizontal),
                boxy: boxy(s.shape),
            }
        })
        .collect();
    let laid: Vec<usize> = (0..flow.edges.len())
        .filter(|&e| flow.edges[e].from != flow.edges[e].to)
        .collect();
    let edges: Vec<EdgeIn> = laid
        .iter()
        .map(|&e| {
            let edge = &flow.edges[e];
            let label = label_lines[e].as_ref().map(|l| {
                let (w, h) = label_size(l);
                if horizontal { (h, w) } else { (w, h) }
            });
            EdgeIn {
                from: edge.from,
                to: edge.to,
                label,
                heads: (head_length(edge.from_end), head_length(edge.to_end)),
                look: edge.look(&flow.edges),
                minor: edge.weight == Weight::Dotted,
            }
        })
        .collect();
    let titles: Vec<Vec<String>> = flow
        .groups
        .iter()
        .map(|g| text::wrap(&g.title, TITLE, true, style.node_wrap * 1.5))
        .collect();
    let groups: Vec<GroupIn> = flow
        .groups
        .iter()
        .zip(&titles)
        .map(|(g, t)| {
            let (w, h) = (
                text::bold_block_width(t, TITLE),
                text::block_height(t.len(), TITLE),
            );
            GroupIn {
                parent: g.parent,
                nodes: g.nodes.clone(),
                title: if horizontal { (h, w) } else { (w, h) },
                clear: false,
            }
        })
        .collect();
    let title_side = match direction {
        Direction::TopDown => TitleSide::AlongLow,
        Direction::BottomUp => TitleSide::AlongHigh,
        _ => TitleSide::AcrossLow,
    };
    let mut input = Input {
        under_parents: true,
        nodes,
        edges,
        groups,
        title_side,
        #[cfg(test)]
        reversed: matches!(direction, Direction::BottomUp | Direction::RightLeft),
        spacing: style.spacing,
    };
    let page_box = |b: [f64; 4]| {
        let (p, q) = (frame.to_page((b[0], b[1])), frame.to_page((b[2], b[3])));
        [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)]
    };
    let title_size = |g: usize| {
        (
            text::bold_block_width(&titles[g], TITLE),
            text::block_height(titles[g].len(), TITLE),
        )
    };
    let (pad, gap) = (style.spacing.pad, style.spacing.edge);
    // A group whose title has no place free of edges keeps its title clear, and the layout
    // runs again.
    let out = loop {
        let out = engine(&input)?;
        let runs: Vec<Vec<P>> = out
            .edges
            .iter()
            .flat_map(|segs| sample(&segs.iter().map(|&s| frame.seg(s)).collect::<Vec<_>>()))
            .collect();
        let pills: Vec<[f64; 4]> = out
            .labels
            .iter()
            .zip(&input.edges)
            .filter_map(|(p, e)| {
                let (c, (a, l)) = (frame.to_page((*p)?), e.label?);
                let (w, h) = if horizontal { (l, a) } else { (a, l) };
                Some([c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0])
            })
            .collect();
        let mut again = false;
        for (g, b) in out.groups.iter().enumerate() {
            let Some(b) = *b else { continue };
            if out.titles[g].is_none()
                && !input.groups[g].clear
                && title_place(page_box(b), title_size(g), (pad, gap), &runs, &pills).is_none()
            {
                input.groups[g].clear = true;
                again = true;
            }
        }
        if !again {
            break out;
        }
    };
    // A node that grew to hold the edges on its sides, or to merge edges under its parents.
    for ((s, &along), &lo) in shapes.iter_mut().zip(&out.along).zip(&out.lo) {
        if horizontal {
            s.w = s.w.max(along);
            s.h = s.h.max(2.0 * lo);
        } else {
            s.h = s.h.max(along);
            s.w = s.w.max(2.0 * lo);
        }
    }

    // Everything on the page, before the margin is added.
    let centres: Vec<P> = out.nodes.iter().map(|&p| frame.to_page(p)).collect();
    let mut paths: Vec<(usize, Vec<Seg>)> = Vec::new();
    let mut main = vec![false; flow.edges.len()];
    for (k, &e) in laid.iter().enumerate() {
        main[e] = out.main.get(k).copied().unwrap_or(false);
        let segs: Vec<Seg> = out.edges[k].iter().map(|&s| frame.seg(s)).collect();
        paths.push((e, segs));
    }
    for (e, edge) in flow.edges.iter().enumerate() {
        if edge.from != edge.to {
            continue;
        }
        let c = centres[edge.from];
        let s = &shapes[edge.from];
        let k = loops[edge.from].iter().position(|&f| f == e).unwrap_or(0);
        let port = loop_port(k);
        let r = layered::CORNER;
        let j = r * (1.0 - layered::ARC);
        // The loop runs along the flow past the side across the flow of the box.
        let side = if horizontal { s.h } else { s.w } / 2.0;
        let run = side + loop_depth(edge.from, k);
        let start = |a: f64| {
            if horizontal {
                (
                    c.0 + a,
                    c.1 + layered::reach(outline(s, false), s.w, s.h, a),
                )
            } else {
                (c.0 + layered::reach(outline(s, true), s.h, s.w, a), c.1 + a)
            }
        };
        // A point `a` along the flow and `o` out of the side, from the centre.
        let at = |a: f64, o: f64| {
            if horizontal {
                (c.0 + a, c.1 + o)
            } else {
                (c.0 + o, c.1 + a)
            }
        };
        let segs = vec![
            Seg::Move(start(-port)),
            Seg::Line(at(-port, run - r)),
            Seg::Curve(at(-port, run - j), at(-port + j, run), at(-port + r, run)),
            Seg::Line(at(port - r, run)),
            Seg::Curve(at(port - j, run), at(port, run - j), at(port, run - r)),
            Seg::Line(start(port)),
        ];
        paths.push((e, segs));
    }
    paths.sort_by_key(|p| p.0);
    let between: Vec<Vec<Seg>> = paths
        .iter()
        .filter(|(e, _)| flow.edges[*e].from != flow.edges[*e].to)
        .map(|(_, s)| s.clone())
        .collect();
    let ends: Vec<[(P, f64, f64); 2]> = paths
        .iter()
        .filter(|(e, _)| flow.edges[*e].from != flow.edges[*e].to)
        .map(|(e, _)| {
            let node = |v: usize| (centres[v], shapes[v].w, shapes[v].h);
            [node(flow.edges[*e].from), node(flow.edges[*e].to)]
        })
        .collect();
    let mut labels: Vec<Option<P>> = vec![None; flow.edges.len()];
    for (k, &e) in laid.iter().enumerate() {
        labels[e] = out.labels[k].map(|p| frame.to_page(p));
    }
    for (e, edge) in flow.edges.iter().enumerate() {
        if edge.from == edge.to
            && let Some(lines) = &label_lines[e]
        {
            let c = centres[edge.from];
            let s = &shapes[edge.from];
            let (w, h) = label_size(lines);
            // The labels start past the outer loop of the node, in the order of the loops.
            let list = &loops[edge.from];
            let far = loop_depth(edge.from, list.len() - 1) + loop_gap;
            let before: Vec<(f64, f64)> = list
                .iter()
                .take_while(|&&f| f != e)
                .filter_map(|&f| label_lines[f].as_ref().map(label_size))
                .collect();
            labels[e] = Some(if horizontal {
                let above: f64 = before.iter().map(|l| l.1).sum();
                (c.0, c.1 + s.h / 2.0 + far + above + h / 2.0)
            } else {
                let all: Vec<f64> = list
                    .iter()
                    .filter_map(|&f| label_lines[f].as_ref().map(|l| label_size(l).1))
                    .collect();
                let total: f64 = all.iter().sum();
                let above: f64 = before.iter().map(|l| l.1).sum();
                let y = c.1 - total / 2.0 + above + h / 2.0;
                (c.0 + s.w / 2.0 + far + w / 2.0, y)
            });
        }
    }
    let boxes: Vec<Option<[f64; 4]>> = out.groups.iter().map(|b| b.map(page_box)).collect();

    // Bounds.
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    let mut grow = |x: f64, y: f64| {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    };
    for (c, s) in centres.iter().zip(&shapes) {
        grow(c.0 - s.w / 2.0, c.1 - s.h / 2.0);
        grow(c.0 + s.w / 2.0, c.1 + s.h / 2.0);
    }
    for b in boxes.iter().flatten() {
        grow(b[0], b[1]);
        grow(b[2], b[3]);
    }
    for (_, segs) in &paths {
        for run in sample(segs) {
            for p in run {
                grow(p.0, p.1);
            }
        }
    }
    for (e, l) in labels.iter().enumerate() {
        if let (Some(c), Some(lines)) = (l, &label_lines[e]) {
            let (w, h) = label_size(lines);
            grow(c.0 - w / 2.0, c.1 - h / 2.0);
            grow(c.0 + w / 2.0, c.1 + h / 2.0);
        }
    }
    if !(x0.is_finite() && y0.is_finite()) {
        return None;
    }
    let (dx, dy) = (MARGIN - x0, MARGIN - y0);
    let (w, h) = (x1 - x0 + 2.0 * MARGIN, y1 - y0 + 2.0 * MARGIN);

    let mut body = String::new();
    // Group boxes, outer first, with their titles where no edge runs.
    let mut titles_svg = String::new();
    let mut title_rects: Vec<Option<[f64; 4]>> = vec![None; boxes.len()];
    let samples: Vec<Vec<P>> = paths.iter().flat_map(|(_, s)| sample(s)).collect();
    let pill_boxes: Vec<[f64; 4]> = labels
        .iter()
        .zip(&label_lines)
        .filter_map(|(c, lines)| {
            let (c, (w, h)) = ((*c)?, label_size(lines.as_ref()?));
            Some([c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0])
        })
        .collect();
    if boxes.iter().any(Option::is_some) {
        body.push_str(
            "<g class=\"dkt-tint dkt-group\" fill=\"currentColor\" fill-opacity=\"0.035\" stroke-opacity=\"0.5\">",
        );
        for (g, b) in boxes.iter().enumerate() {
            let Some(b) = b else { continue };
            body.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\"/>",
                num(b[0] + dx),
                num(b[1] + dy),
                num(b[2] - b[0]),
                num(b[3] - b[1])
            ));
            let (tw, th) = title_size(g);
            // The layout places the title, or the first free place across the top takes it.
            let rect = match out.titles[g] {
                Some(r) => page_box(r),
                None => {
                    let x = title_place(*b, (tw, th), (pad, gap), &samples, &pill_boxes)
                        .unwrap_or(b[0] + pad);
                    [x, b[1] + TITLE_TOP, x + tw, b[1] + TITLE_TOP + th]
                }
            };
            let x = rect[0];
            titles_svg.push_str(&text::text(
                &titles[g],
                x + dx,
                rect[1] + th / 2.0 + dy,
                TITLE,
                Anchor::Start,
                " font-weight=\"bold\"",
            ));
            title_rects[g] = Some(rect);
        }
        body.push_str("</g>");
    }
    // Edges by weight, the main path apart, then their heads.
    let mut strokes: [[String; 2]; 3] = Default::default();
    let mut heads: [String; 2] = Default::default();
    for (e, segs) in &mut paths {
        let edge = &flow.edges[*e];
        let start = tip(segs, false);
        let end = tip(segs, true);
        shorten(segs, true, head_length(edge.to_end));
        shorten(segs, false, head_length(edge.from_end));
        let slot = match edge.weight {
            Weight::Normal => 0,
            Weight::Thick => 1,
            Weight::Dotted => 2,
        };
        let spine = usize::from(main[*e]);
        strokes[slot][spine].push_str(&path(segs, dx, dy));
        let moved = |(p, d): (P, P)| ((p.0 + dx, p.1 + dy), d);
        if let Some((p, d)) = end.map(moved) {
            heads[spine].push_str(&head_marks(edge.to_end, p, d));
        }
        if let Some((p, d)) = start.map(moved) {
            heads[spine].push_str(&head_marks(edge.from_end, p, d));
        }
    }
    // The main path is drawn a little wider, in the accent colour.
    let widths = [["1.3", "1.7"], ["2.6", "3"], ["1.3", "1.7"]];
    let classes = ["", " class=\"dkt-line dkt-accent\""];
    for (slot, pair) in strokes.iter().enumerate() {
        for (spine, d) in pair.iter().enumerate() {
            if d.is_empty() {
                continue;
            }
            let dash = if slot == 2 {
                " stroke-dasharray=\"4 3\""
            } else {
                ""
            };
            body.push_str(&format!(
                "<path d=\"{d}\"{} stroke-width=\"{}\"{dash} stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                classes[spine], widths[slot][spine]
            ));
        }
    }
    let head_classes = ["", " class=\"dkt-head dkt-accent\""];
    for (spine, h) in heads.iter().enumerate() {
        if !h.is_empty() {
            body.push_str(&format!(
                "<g{} stroke-width=\"1.3\" stroke-linejoin=\"round\">{h}</g>",
                head_classes[spine]
            ));
        }
    }
    // Nodes, then all the text.
    body.push_str("<g fill=\"currentColor\" fill-opacity=\"0.08\" stroke-width=\"1.3\">");
    let mut words = String::new();
    let mut rules = String::new();
    // In a flowchart with a decision, a node that no edge leaves is an end.
    let decides =
        kind == Kind::Flowchart && flow.nodes.iter().any(|n| n.shape.role() == Role::Decision);
    for (k, ((c, s), node)) in centres.iter().zip(&shapes).zip(&flow.nodes).enumerate() {
        let end = decides && !flow.edges.iter().any(|e| e.from == k);
        body.push_str(&format!(
            "<g class=\"{}\">{}</g>",
            node_classes(node, end),
            shape_svg(s, *c, dx, dy, kind)
        ));
        let (t, r) = node_text(s, *c, dx, dy);
        words.push_str(&t);
        rules.push_str(&r);
    }
    body.push_str("</g>");
    if !rules.is_empty() {
        body.push_str(&format!("<path d=\"{rules}\" stroke-width=\"1\"/>"));
    }
    // A tinted pill under each label of an edge.
    let mut pills = String::new();
    for (e, l) in labels.iter().enumerate() {
        if let (Some(c), Some(lines)) = (l, &label_lines[e]) {
            let (w, h) = label_size(lines);
            pills.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\"/>",
                num(c.0 + dx - w / 2.0),
                num(c.1 + dy - h / 2.0),
                num(w),
                num(h),
                num(h.min(w) / 2.0)
            ));
        }
    }
    if !pills.is_empty() {
        body.push_str(&format!(
            "<g class=\"dkt-pill dkt-accent\" stroke=\"none\">{pills}</g>"
        ));
    }
    for (e, l) in labels.iter().enumerate() {
        if let (Some(c), Some(lines)) = (l, &label_lines[e]) {
            words.push_str(&text::text(
                lines,
                c.0 + dx,
                c.1 + dy,
                SMALL,
                Anchor::Middle,
                "",
            ));
        }
    }
    body.push_str(&format!(
        "<g fill=\"currentColor\" stroke=\"none\">{titles_svg}{words}</g>"
    ));
    Some(Drawing {
        body,
        w,
        h,
        paths: between,
        ends,
        boxes: centres
            .iter()
            .zip(&shapes)
            .map(|(&c, s)| (c, s.w, s.h, boxy(s.shape)))
            .collect(),
        frames: boxes,
        titles: title_rects,
        pills: pill_boxes,
        #[cfg(test)]
        main,
    })
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::mermaid::parse::parse;

    #[test]
    fn a_chain_has_no_bend() {
        let flow = parse(CHAIN).unwrap();
        let counted = measure(&flow, Kind::Flowchart).unwrap();
        assert_eq!((counted.crossings, counted.bends), (0, 0));
    }

    /// The point where each end of each edge meets its node, with the node: centre, width,
    /// height, and whether the edge meets it on a side across the flow.
    fn meets(d: &Drawing) -> Vec<(P, P, f64, f64, bool)> {
        let mut out = Vec::new();
        for (segs, ends) in d.paths.iter().zip(&d.ends) {
            let first = end_point(&segs[0]);
            let next = match segs.get(1) {
                Some(Seg::Curve(c1, _, _)) => *c1,
                Some(s) => end_point(s),
                None => first,
            };
            let last = end_point(&segs[segs.len() - 1]);
            let before = match segs[segs.len() - 1] {
                Seg::Curve(_, c2, _) => c2,
                _ => end_point(&segs[segs.len() - 2]),
            };
            let (c0, w0, h0) = ends[0];
            let (c1, w1, h1) = ends[1];
            out.push((first, c0, w0, h0, (next.1 - first.1).abs() < 1e-6));
            out.push((last, c1, w1, h1, (before.1 - last.1).abs() < 1e-6));
        }
        out
    }

    #[test]
    fn a_decision_goes_on_down_and_branches_across() {
        // The edge toward the longer chain carries on down from the bottom vertex, straight; the
        // other leaf stands beside the diamond, reached across from a side vertex.
        let flow = parse(DECISION).unwrap();
        let d = choose(&flow, Kind::Flowchart).unwrap();
        let ends = meets(&d);
        // yes: from the side vertex, horizontal, to a node in the same row.
        let (p, c, w, _, across) = ends[0];
        assert!(across && (p.1 - c.1).abs() < 0.5 && ((p.0 - c.0).abs() - w / 2.0).abs() < 0.5);
        let (q, t, _, _, _) = ends[1];
        assert!(
            (q.1 - p.1).abs() < 0.5 && (t.1 - c.1).abs() < 0.5,
            "{q:?} {t:?}"
        );
        // no: from the bottom vertex, straight down to the node under it.
        let (p, c, _, h, across) = ends[2];
        assert!(!across && (p.0 - c.0).abs() < 0.5 && ((p.1 - c.1) - h / 2.0).abs() < 0.5);
        let (q, t, _, _, _) = ends[3];
        assert!(
            (q.0 - p.0).abs() < 0.5 && (t.0 - c.0).abs() < 0.5,
            "{q:?} {t:?}"
        );
    }

    #[test]
    fn a_single_successor_sits_under_its_parent() {
        let flow = parse(SUCCESSOR).unwrap();
        let d = choose(&flow, Kind::Flowchart).unwrap();
        for (a, b) in d.ends.iter().map(|e| (e[0].0, e[1].0)) {
            assert!((a.0 - b.0).abs() < 0.5, "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_merge_off_the_main_path_has_no_step() {
        // The main path runs R, P, Q, W; A and B branch off it and meet again in M. Each edge
        // into M runs straight or turns once, by a side of M.
        let flow = parse(SIDE_MERGE).unwrap();
        let d = choose(&flow, Kind::Flowchart).unwrap();
        for k in [5usize, 6] {
            let mut at = (0.0, 0.0);
            for s in &d.paths[k] {
                if let Seg::Curve(c1, c2, q) = *s {
                    let (a, b) = ((c1.0 - at.0, c1.1 - at.1), (q.0 - c2.0, q.1 - c2.1));
                    let step = (q.0 - at.0).abs() > 0.5
                        && (q.1 - at.1).abs() > 0.5
                        && (a.0 * b.1 - a.1 * b.0).abs() < 1e-6;
                    assert!(!step, "edge {k}: {:?}", d.paths[k]);
                }
                at = end_point(s);
            }
        }
    }

    #[test]
    fn the_main_path_runs_straight() {
        // R branches; the edge toward the longest chain carries the main path, straight down
        // through every node of it, a merge included.
        let flow = parse(MAIN_MERGE).unwrap();
        let d = choose(&flow, Kind::Flowchart).unwrap();
        let main = [1usize, 2, 3];
        for k in main {
            let (a, b) = (d.ends[k][0].0, d.ends[k][1].0);
            let p = &d.paths[k];
            let (s, e) = (end_point(&p[0]), end_point(&p[p.len() - 1]));
            assert!(
                (s.0 - e.0).abs() < 0.5,
                "edge {k}: {p:?} from {a:?} to {b:?}"
            );
        }
    }

    #[test]
    fn arrows_on_a_wide_side_run_straight() {
        // A fork of 3 meeting again in a target wide enough for the 3 to arrive from above.
        let flow = parse(WIDE_TARGET).unwrap();
        let d = choose(&flow, Kind::Flowchart).unwrap();
        for k in 3..6 {
            let p = &d.paths[k];
            let (s, e) = (end_point(&p[0]), end_point(&p[p.len() - 1]));
            assert!((s.0 - e.0).abs() < 0.5, "edge {k}: {p:?}");
        }
    }

    /// The first and the last point of an edge.
    fn ends_of(p: &[Seg]) -> (P, P) {
        (end_point(&p[0]), end_point(&p[p.len() - 1]))
    }

    /// The first and the last point of each run of the stroked paths of an SVG: the ends of the
    /// edges and of the loops as drawn, and the cuts around their labels.
    fn svg_ends(svg: &str) -> Vec<P> {
        let body = svg.split("</desc>").nth(1).unwrap_or(svg);
        let mut out = Vec::new();
        for part in body.split("<path d=\"").skip(1) {
            let (d, rest) = part.split_once('"').unwrap();
            if !rest.split('>').next().unwrap().contains("stroke-linecap") {
                continue;
            }
            for run in d.split('M').filter(|r| !r.is_empty()) {
                let nums: Vec<f64> = run
                    .split(['L', 'C', ' '])
                    .filter(|t| !t.is_empty())
                    .map(|t| t.parse().unwrap())
                    .collect();
                let n = nums.len();
                out.push((nums[0], nums[1]));
                out.push((nums[n - 2], nums[n - 1]));
            }
        }
        out
    }

    #[test]
    fn a_solid_edge_carries_the_main_path_before_a_dotted_one() {
        let flow = parse(SOLID).unwrap();
        let d = choose(&flow, Kind::Flowchart).unwrap();
        let (s, e) = ends_of(&d.paths[0]);
        assert!((s.0 - e.0).abs() < 0.5, "{:?}", d.paths[0]);
    }

    #[test]
    fn of_2_orders_with_as_many_crossings_the_one_with_fewer_bends_then_narrower_wins() {
        // Swapping 2 children of the fork keeps its crossings and centres the fork.
        let text = WIDE_TARGET;
        let flow = parse(text).unwrap();
        assert_eq!(measure(&flow, Kind::Flowchart).unwrap().crossings, 0);
        // The middle child stands under the fork, its edge straight.
        let d = choose(&flow, Kind::Flowchart).unwrap();
        let (s, e) = ends_of(&d.paths[1]);
        assert!((s.0 - e.0).abs() < 0.5, "{:?}", d.paths[1]);
    }

    /// Each line of the stroked paths of an SVG, from its start to its end, with whether its path
    /// is dotted.
    fn svg_lines(svg: &str) -> Vec<(P, P, bool)> {
        let body = svg.split("</desc>").nth(1).unwrap_or(svg);
        let mut out = Vec::new();
        for part in body.split("<path d=\"").skip(1) {
            let (d, rest) = part.split_once('"').unwrap();
            let attrs = rest.split('>').next().unwrap();
            if !attrs.contains("stroke-linecap") {
                continue;
            }
            let dotted = attrs.contains("stroke-dasharray");
            let mut at = (0.0, 0.0);
            let mut command = 'M';
            let mut nums: Vec<f64> = Vec::new();
            let mut flush = |command: char, nums: &mut Vec<f64>, at: &mut P| {
                if let Some(q) =
                    (nums.len() >= 2).then(|| (nums[nums.len() - 2], nums[nums.len() - 1]))
                {
                    if command == 'L' {
                        out.push((*at, q, dotted));
                    }
                    *at = q;
                }
                nums.clear();
            };
            let mut token = String::new();
            for c in d.chars().chain([' ']) {
                if c == 'M' || c == 'L' || c == 'C' || c == ' ' {
                    if !token.is_empty() {
                        nums.push(token.parse().unwrap());
                        token.clear();
                    }
                    if c != ' ' {
                        flush(command, &mut nums, &mut at);
                        command = c;
                    }
                } else {
                    token.push(c);
                }
            }
            flush(command, &mut nums, &mut at);
        }
        out
    }

    /// Where the last line of `p` meets the vertical at `x`: the tip of its head.
    fn tip_at(p: &[Seg], x: f64) -> P {
        let (a, b) = match p[p.len() - 1] {
            Seg::Curve(_, c2, q) => (c2, q),
            s => (end_point(&p[p.len() - 2]), end_point(&s)),
        };
        if (b.0 - a.0).abs() < 1e-9 {
            return b;
        }
        (x, b.1 + (x - b.0) * (b.1 - a.1) / (b.0 - a.0))
    }

    /// Whether `p` holds a line that is neither along nor across the flow.
    fn diagonal(p: &[Seg]) -> bool {
        p.windows(2).any(|w| match w[1] {
            Seg::Line(q) => {
                let a = end_point(&w[0]);
                (q.0 - a.0).abs() >= 0.5 && (q.1 - a.1).abs() >= 0.5
            }
            _ => false,
        })
    }
}
