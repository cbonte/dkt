//! The days a page was changed and read, and the pages that are overdue.

use crate::annotation::{self, Kind};
use crate::date;

/// The lines of a document whose `page` annotation gives a date older than `limit` days before
/// `today`.
/// The date that counts is the one of the review, or the one of the last change when there is no review.
pub fn stale(text: &str, limit: i64, today: i64) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(c) = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')
            && trimmed.starts_with(&c.to_string().repeat(3))
        {
            fence = match fence {
                Some(open) if open == c => None,
                None => Some(c),
                other => other,
            };
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let Some(Ok(note)) = annotation::comment(line.trim()).and_then(annotation::parse) else {
            continue;
        };
        if note.kind != Kind::Page {
            continue;
        }
        let (key, day) = match (note.get("reviewed"), note.get("updated")) {
            (Some(day), _) => ("reviewed", day),
            (None, Some(day)) => ("updated", day),
            (None, None) => continue,
        };
        let Some(days) = date::parse(day) else {
            continue;
        };
        let age = today - days;
        if age > limit {
            out.push((
                n + 1,
                format!("the page was {key} on {day}, {age} days ago, more than the {limit} days it may go"),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: i64 = 20_395;

    fn on(day: i64) -> String {
        // The day count back to a date, through the same calendar as the parser.
        let mut y = 1970;
        loop {
            for m in 1..=12 {
                for d in 1..=31 {
                    let text = format!("{y}-{m:02}-{d:02}");
                    if date::parse(&text) == Some(day) {
                        return text;
                    }
                }
            }
            y += 1;
        }
    }

    #[test]
    fn an_old_review_is_reported_with_its_line() {
        let text = format!("# T\n\n<!-- site: page reviewed={} -->\n", on(TODAY - 400));
        let found = stale(&text, 365, TODAY);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, 3);
        assert!(found[0].1.contains("reviewed"));
    }

    #[test]
    fn a_recent_review_or_none_is_not_reported() {
        let recent = format!("<!-- site: page updated={} -->\n", on(TODAY - 10));
        assert!(stale(&recent, 365, TODAY).is_empty());
        assert!(stale("# T\n\ntext\n", 365, TODAY).is_empty());
    }

    #[test]
    fn the_review_counts_before_the_change() {
        let text = format!(
            "<!-- site: page updated={} reviewed={} -->\n",
            on(TODAY - 900),
            on(TODAY - 5)
        );
        assert!(stale(&text, 365, TODAY).is_empty());
    }

    #[test]
    fn an_example_in_a_code_block_is_not_read() {
        let text = format!(
            "```\n<!-- site: page reviewed={} -->\n```\n",
            on(TODAY - 900)
        );
        assert!(stale(&text, 365, TODAY).is_empty());
    }
}
