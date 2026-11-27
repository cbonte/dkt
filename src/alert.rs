//! The title of an alert: its first line, when that line is wholly in bold.
//!
//! An alert without such a line has no title.
//! The title leaves the body of the alert, so it is never written twice.

use std::collections::HashMap;

use pulldown_cmark::{Event, Tag, TagEnd};

/// The title of an alert, and the events of the body that it takes.
#[derive(Debug, PartialEq, Eq)]
struct Title {
    text: String,
    /// The number of events after the start of the alert that the title takes.
    taken: usize,
    /// Whether the first paragraph goes on after the title, on the next line.
    rest: bool,
}

/// The title of the alert that opens at `events[at]`.
/// It is the text of the first paragraph when that paragraph is wholly in bold.
/// It is the first line of the paragraph when a line break follows the bold.
fn title(events: &[Event], at: usize) -> Option<Title> {
    let mut i = at + 1;
    if !matches!(events.get(i), Some(Event::Start(Tag::Paragraph))) {
        return None;
    }
    i += 1;
    if !matches!(events.get(i), Some(Event::Start(Tag::Strong))) {
        return None;
    }
    i += 1;
    let mut text = String::new();
    loop {
        match events.get(i)? {
            Event::Text(t) | Event::Code(t) => text.push_str(t),
            Event::End(TagEnd::Strong) => break,
            _ => return None,
        }
        i += 1;
    }
    i += 1;
    let rest = match events.get(i)? {
        Event::End(TagEnd::Paragraph) => false,
        Event::SoftBreak | Event::HardBreak => true,
        _ => return None,
    };
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(Title {
        text: text.to_string(),
        taken: i - at,
        rest,
    })
}

/// The events without the titles of their alerts, and each title by the index of the start of its
/// alert in the returned events.
pub fn split(events: Vec<Event<'_>>) -> (Vec<Event<'_>>, HashMap<usize, String>) {
    let mut out = Vec::with_capacity(events.len());
    let mut titles = HashMap::new();
    let mut i = 0;
    while i < events.len() {
        out.push(events[i].clone());
        if matches!(events[i], Event::Start(Tag::BlockQuote(Some(_))))
            && let Some(found) = title(&events, i)
        {
            titles.insert(out.len() - 1, found.text);
            i += found.taken;
            if found.rest {
                out.push(Event::Start(Tag::Paragraph));
            }
        }
        i += 1;
    }
    (out, titles)
}

/// The events of a page of HTML, with the title of each alert as its first paragraph.
/// The title paragraph has the class `markdown-alert-title` and keeps its bold.
pub fn html_titles(events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let (events, titles) = split(events);
    let mut out = Vec::with_capacity(events.len() + titles.len());
    for (n, event) in events.into_iter().enumerate() {
        out.push(event);
        if let Some(text) = titles.get(&n) {
            out.push(Event::Html(
                format!(
                    "<p class=\"markdown-alert-title\"><strong>{}</strong></p>\n",
                    crate::escape::html(text)
                )
                .into(),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parser_options;
    use pulldown_cmark::Parser;

    fn html(md: &str) -> String {
        let events: Vec<Event> = Parser::new_ext(md, parser_options()).collect();
        let mut out = String::new();
        pulldown_cmark::html::push_html(&mut out, html_titles(events).into_iter());
        out
    }

    #[test]
    fn a_first_line_wholly_in_bold_is_the_title() {
        let out = html("> [!WARNING]\n> **Staff only**\n>\n> Text.\n");
        assert_eq!(
            out,
            "<blockquote class=\"markdown-alert-warning\">\n<p class=\"markdown-alert-title\"><strong>Staff only</strong></p>\n<p>Text.</p>\n</blockquote>\n"
        );
    }

    #[test]
    fn the_paragraph_goes_on_after_a_title_on_its_own_line() {
        let out = html("> [!NOTE]\n> **Read first**\n> The text.\n");
        assert!(out.contains("<p class=\"markdown-alert-title\"><strong>Read first</strong></p>\n<p>The text.</p>"), "{out}");
    }

    #[test]
    fn an_alert_without_a_bold_first_line_has_no_title() {
        for md in [
            "> [!TIP]\n> Text.\n",
            "> [!TIP]\n> **Bold** and plain.\n",
            "> [!TIP]\n> Plain **bold**.\n",
        ] {
            let out = html(md);
            assert!(!out.contains("markdown-alert-title"), "{md}: {out}");
        }
        let quote = html("> **Bold**\n");
        assert!(!quote.contains("markdown-alert-title"), "{quote}");
    }

    #[test]
    fn the_title_is_taken_once_and_its_place_is_kept() {
        let md = "Before.\n\n> [!CAUTION]\n> **Careful**\n>\n> - a\n> - b\n\nAfter.\n";
        let events: Vec<Event> = Parser::new_ext(md, parser_options()).collect();
        let (events, titles) = split(events);
        assert_eq!(titles.len(), 1);
        let (&at, text) = titles.iter().next().unwrap();
        assert_eq!(text, "Careful");
        assert!(matches!(events[at], Event::Start(Tag::BlockQuote(Some(_)))));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::Text(t) if t.as_ref() == "Careful"))
        );
    }
}
