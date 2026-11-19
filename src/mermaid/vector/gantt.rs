//! Gantt charts drawn as vector graphics: a band per section, a bar per task on a time axis,
//! a diamond per milestone, and the ticks of the axis under them.

use super::chart::FIT;
use super::text::{self, Anchor, LEADING, SIZE, SMALL, num};
use crate::mermaid::gantt::{Gantt, Role, parse, ticks};

/// Margin around the drawing.
const MARGIN: f64 = 8.0;
/// Height of the row of a task, and of its bar.
const ROW_H: f64 = 26.0;
const BAR_H: f64 = 17.0;
/// Space between the section names and the time area, on each side of a name.
const NAME_PAD: f64 = 10.0;
/// Widest line of a section name before it wraps.
const NAME_WRAP: f64 = 150.0;
/// Narrowest time area.
const MIN_TIME: f64 = 360.0;
/// Space between a task name and the end of its bar, inside or outside it.
const LABEL_PAD: f64 = 6.0;
/// Space kept between 2 labels of the axis.
const TICK_ROOM: f64 = 18.0;
/// Length of a tick mark, and the height of the axis under the rows.
const TICK: f64 = 5.0;
const AXIS_H: f64 = 26.0;

/// The colour class of a task of `role`.
fn role_class(role: Role) -> &'static str {
    match role {
        Role::Task => "dkt-step",
        Role::Done => "dkt-group",
        Role::Active => "dkt-store",
        Role::Crit => "dkt-danger",
        Role::Milestone => "dkt-decision",
    }
}

/// Draws a `gantt` block. `None` when it does not read.
pub fn svg(code: &str) -> Option<String> {
    let gantt = parse(code)?;
    let (body, w, h) = draw(&gantt);
    Some(format!("{}{body}</svg>", text::open(w, h, code)))
}

fn draw(g: &Gantt) -> (String, f64, f64) {
    let names: Vec<Vec<String>> = g
        .sections
        .iter()
        .map(|s| text::wrap(&s.name, SMALL, true, NAME_WRAP))
        .collect();
    let widest = names
        .iter()
        .map(|l| text::block_width(l, SMALL, true))
        .fold(0.0, f64::max);
    let left = if widest > 0.0 {
        widest + 2.0 * NAME_PAD
    } else {
        0.0
    };
    let time_w = (FIT - left - 2.0 * MARGIN).max(MIN_TIME);
    let width = left + time_w + 2.0 * MARGIN;
    let title_h = if g.title.is_empty() {
        0.0
    } else {
        text::block_height(g.title.len(), SIZE) + 10.0
    };
    let x0 = MARGIN + left;
    let (lo, hi) = g.span();
    let x_of = |t: i64| x0 + (t - lo) as f64 / (hi - lo) as f64 * time_w;
    let top = MARGIN + title_h;
    // Each section takes its rows, and at least the height of its name.
    let heights: Vec<f64> = g
        .sections
        .iter()
        .zip(&names)
        .map(|(s, n)| (s.rows as f64 * ROW_H).max(text::block_height(n.len(), SMALL) + 8.0))
        .collect();
    let rows_h: f64 = heights.iter().sum();
    let bottom = top + rows_h;
    let height = bottom + AXIS_H + MARGIN;

    let mut bands = String::new();
    let mut words = String::new();
    let mut bars: Vec<(&str, String)> = Vec::new();
    let mut y = top;
    for (k, ((section, name), h)) in g.sections.iter().zip(&names).zip(&heights).enumerate() {
        // Every other section lies on a faint band.
        if k % 2 == 0 {
            bands.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
                num(MARGIN),
                num(y),
                num(width - 2.0 * MARGIN),
                num(*h)
            ));
        }
        words.push_str(&text::text(
            name,
            MARGIN + NAME_PAD,
            y + h / 2.0,
            SMALL,
            Anchor::Start,
            " font-weight=\"bold\"",
        ));
        let pad = (h - section.rows as f64 * ROW_H) / 2.0;
        for task in &section.tasks {
            let cy = y + pad + (task.row as f64 + 0.5) * ROW_H;
            let class = role_class(task.tags.role());
            let (a, b) = (x_of(task.start), x_of(task.end));
            let (shape, from, to) = if task.tags.milestone {
                let (cx, r) = ((a + b) / 2.0, BAR_H / 2.0);
                let diamond = format!(
                    "<polygon points=\"{},{} {},{} {},{} {},{}\"/>",
                    num(cx),
                    num(cy - r),
                    num(cx + r),
                    num(cy),
                    num(cx),
                    num(cy + r),
                    num(cx - r),
                    num(cy)
                );
                (diamond, cx - r, cx + r)
            } else {
                let w = (b - a).max(1.0);
                let rect = format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\"/>",
                    num(a),
                    num(cy - BAR_H / 2.0),
                    num(w),
                    num(BAR_H),
                );
                (rect, a, a + w)
            };
            match bars.iter_mut().find(|(c, _)| *c == class) {
                Some((_, shapes)) => shapes.push_str(&shape),
                None => bars.push((class, shape)),
            }
            words.push_str(&label(
                &task.name,
                from,
                to,
                cy,
                x0,
                x0 + time_w,
                task.tags.milestone,
            ));
        }
        y += h;
    }

    let mut grid = String::new();
    let mut axis = format!("M{} {}H{}", num(x0), num(bottom), num(x0 + time_w));
    let ticks = ticks(lo, hi, &g.axis, time_w, TICK_ROOM, |s| {
        text::width(s, SMALL, false)
    });
    for (t, label) in &ticks {
        let x = x_of(*t);
        grid.push_str(&format!("M{} {}V{}", num(x), num(top), num(bottom)));
        axis.push_str(&format!(
            "M{} {}V{}",
            num(x),
            num(bottom),
            num(bottom + TICK)
        ));
        // A label keeps within the time area.
        let half = text::width(label, SMALL, false) / 2.0;
        let cx = x.clamp(x0 + half, x0 + time_w - half);
        words.push_str(&text::text(
            std::slice::from_ref(label),
            cx,
            bottom + TICK + SMALL * LEADING / 2.0 + 2.0,
            SMALL,
            Anchor::Middle,
            "",
        ));
    }
    let title = text::text(
        &g.title,
        width / 2.0,
        MARGIN + title_h / 2.0 - 3.0,
        SIZE,
        Anchor::Middle,
        " font-weight=\"bold\"",
    );

    let mut body = String::new();
    if !bands.is_empty() {
        body.push_str(&format!(
            "<g fill=\"currentColor\" fill-opacity=\"0.045\" stroke=\"none\">{bands}</g>"
        ));
    }
    body.push_str(&format!(
        "<path class=\"dkt-grid\" d=\"{grid}\" stroke-width=\"1\"/>"
    ));
    body.push_str(&format!(
        "<path d=\"{axis}\" stroke-width=\"1\" stroke-opacity=\"0.6\"/>"
    ));
    for (class, shapes) in &bars {
        body.push_str(&format!(
            "<g class=\"dkt-bar {class}\" stroke-width=\"1\">{shapes}</g>"
        ));
    }
    body.push_str(&format!(
        "<g fill=\"currentColor\" stroke=\"none\">{title}{words}</g>"
    ));
    (body, width, height)
}

/// The name of a task whose bar runs from `from` to `to` on the row centred on `cy`: inside the
/// bar when it fits, else after it, else before it, within the time area from `lo` to `hi`.
/// A milestone keeps its name beside its diamond.
fn label(
    lines: &[String],
    from: f64,
    to: f64,
    cy: f64,
    lo: f64,
    hi: f64,
    milestone: bool,
) -> String {
    let w = text::block_width(lines, SMALL, false);
    if !milestone && w + 2.0 * LABEL_PAD <= to - from {
        return text::text(lines, (from + to) / 2.0, cy, SMALL, Anchor::Middle, "");
    }
    if to + LABEL_PAD + w <= hi || from - LABEL_PAD - w < lo {
        return text::text(lines, to + LABEL_PAD, cy, SMALL, Anchor::Start, "");
    }
    text::text(
        lines,
        from - LABEL_PAD,
        cy,
        SMALL,
        Anchor::Start,
        " text-anchor=\"end\"",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_milestone_is_a_diamond_and_names_break_at_br() {
        let svg = svg(
            "gantt\n dateFormat YYYY-MM-DD\n section Plan<br/>2024\n Build<br/>and test :active, 2024-01-01, 10d\n \
             Ship :milestone, 2024-01-11, 0d\n",
        )
        .unwrap();
        assert!(svg.contains("<polygon"), "{svg}");
        assert!(svg.contains("class=\"dkt-bar dkt-store\""), "{svg}");
        assert!(
            svg.contains(">Plan</tspan>") && svg.contains(">2024</tspan>"),
            "{svg}"
        );
        assert!(
            svg.contains(">Build</tspan>") && svg.contains(">and test</tspan>"),
            "{svg}"
        );
        assert!(
            !svg.split("</desc>").nth(1).unwrap().contains("br"),
            "{svg}"
        );
    }

    #[test]
    fn what_does_not_read_has_no_svg() {
        assert!(svg("gantt\n title A\n").is_none());
        assert!(svg("gantt\n A :tomorrow, 1d\n").is_none());
    }
}
