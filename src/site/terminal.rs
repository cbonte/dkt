//! A recording of a program that takes the whole screen, for a script that writes it to a terminal
//! screen in the page.
//!
//! The page holds the events of the recording as JSON.
//! A page that loads no script shows the last screen as text.

use anyhow::{Result, bail};

use super::fromfile::{Event, Recording};
use super::snapshots::{IDLE, check_size};
use crate::escape;
use crate::screen::Screen;

/// The most bytes of events a page holds, so that a page stays light.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

/// A time in seconds, rounded to the millisecond.
fn seconds(t: f64) -> f64 {
    (t * 1000.0).round() / 1000.0
}

/// The text of the rows of a screen, without the spaces at their end and without the empty rows
/// at the bottom.
fn last_screen(recording: &Recording) -> Result<String> {
    let mut screen = Screen::new(recording.cols, recording.rows);
    for event in &recording.events {
        match event {
            Event::Output(_, text) => screen.feed(text),
            Event::Resize(_, cols, rows) => {
                check_size(*cols, *rows)?;
                screen.resize(*cols, *rows);
            }
        }
    }
    let mut rows: Vec<String> = screen
        .lines()
        .iter()
        .map(|line| {
            let text: String = line
                .iter()
                .filter(|c| !c.is_continuation())
                .map(|c| format!("{}{}", c.ch, c.extra.as_deref().unwrap_or("")))
                .collect();
            text.trim_end().to_string()
        })
        .collect();
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    Ok(rows
        .iter()
        .map(|r| escape::html(r))
        .collect::<Vec<_>>()
        .join("&#10;"))
}

/// The page markup of a recording: the last screen as text, and the events for the script.
pub fn html(recording: &Recording) -> Result<String> {
    check_size(recording.cols, recording.rows)?;
    if recording.events.is_empty() {
        bail!("the recording has no output");
    }
    let events: Vec<serde_json::Value> = recording
        .events
        .iter()
        .map(|event| match event {
            Event::Output(t, text) => serde_json::json!([seconds(*t), "o", text]),
            Event::Resize(t, cols, rows) => {
                serde_json::json!([seconds(*t), "r", format!("{cols}x{rows}")])
            }
        })
        .collect();
    let cast = serde_json::json!({
        "cols": recording.cols,
        "rows": recording.rows,
        "idle": recording.idle.unwrap_or(IDLE),
        "events": events,
    })
    .to_string();
    if cast.len() > MAX_BYTES {
        bail!("the session is larger than the {MAX_BYTES} bytes a page holds: cut the recording");
    }
    let cast = cast.replace('<', "\\u003c");
    Ok(format!(
        "<div class=\"dkt-term\">\n<pre class=\"dkt-term-last\" aria-label=\"A terminal screen\">{}</pre>\n<script type=\"application/json\" class=\"dkt-term-cast\">{cast}</script>\n</div>\n",
        last_screen(recording)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recording(events: Vec<Event>) -> Recording {
        Recording {
            cols: 10,
            rows: 3,
            idle: None,
            events,
        }
    }

    #[test]
    fn the_events_and_the_last_screen_are_in_the_markup() {
        let html = html(&recording(vec![
            Event::Output(0.0, "ab\r\n".into()),
            Event::Output(0.5, "<c>".into()),
        ]))
        .unwrap();
        assert!(html.contains(
            "<pre class=\"dkt-term-last\" aria-label=\"A terminal screen\">ab&#10;&lt;c&gt;</pre>"
        ));
        assert!(
            html.contains("\"events\":[[0.0,\"o\",\"ab\\r\\n\"],[0.5,\"o\",\"\\u003cc>\"]]"),
            "{html}"
        );
        assert!(!html.contains("\n\n"));
    }

    #[test]
    fn a_script_end_in_the_events_cannot_close_the_script() {
        let html = html(&recording(vec![Event::Output(0.0, "</script>".into())])).unwrap();
        assert_eq!(html.matches("</script>").count(), 1);
    }

    #[test]
    fn a_resize_is_written_as_columns_and_rows() {
        let html = html(&recording(vec![
            Event::Output(0.0, "a".into()),
            Event::Resize(0.1, 20, 5),
        ]))
        .unwrap();
        assert!(html.contains("[0.1,\"r\",\"20x5\"]"));
    }

    #[test]
    fn a_recording_without_output_or_with_a_huge_screen_is_refused() {
        assert!(html(&recording(Vec::new())).is_err());
        let mut big = recording(vec![Event::Output(0.0, "a".into())]);
        big.cols = 100_000;
        assert!(html(&big).is_err());
    }
}
