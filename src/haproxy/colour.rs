//! The colours of the code blocks of the documentation of HAProxy.
//!
//! A block of syntax colours what a name stands for: `[optional]`, `{choice}` and `<argument>`.
//! A block of example colours the comments.

/// What a run of text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Optional,
    Choice,
    Argument,
    Comment,
    Deprecated,
}

impl Kind {
    /// The class of the run in a page, empty for plain text.
    pub fn class(self) -> &'static str {
        match self {
            Kind::Plain => "",
            Kind::Optional => "hl-optional",
            Kind::Choice => "hl-choice",
            Kind::Argument => "hl-argument",
            Kind::Comment => "hl-comment",
            Kind::Deprecated => "hl-deprecated",
        }
    }
}

/// The mark that ends the syntax line of a deprecated keyword.
const MARK: &str = "(deprecated)";

/// The language of a block of syntax lines.
pub const SYNTAX: &str = "haproxy-syntax";

/// The language of a block of example lines.
pub const EXAMPLE: &str = "haproxy";

/// The runs of a line of a block in `lang`, or nothing when the language is not one of them.
pub fn runs<'a>(lang: &str, line: &'a str) -> Option<Vec<(Kind, &'a str)>> {
    match lang {
        SYNTAX => Some(deprecated(line)),
        EXAMPLE => Some(comments(line)),
        _ => None,
    }
}

fn opening(c: char) -> Option<(Kind, char)> {
    match c {
        '[' => Some((Kind::Optional, ']')),
        '{' => Some((Kind::Choice, '}')),
        '<' => Some((Kind::Argument, '>')),
        _ => None,
    }
}

/// The text from the first `#`, as a comment.
fn comments(line: &str) -> Vec<(Kind, &str)> {
    match line.find('#') {
        Some(at) if at > 0 => vec![(Kind::Plain, &line[..at]), (Kind::Comment, &line[at..])],
        Some(_) => vec![(Kind::Comment, line)],
        None => vec![(Kind::Plain, line)],
    }
}

/// The brackets of a syntax line, and the mark `(deprecated)` that ends it.
fn deprecated(line: &str) -> Vec<(Kind, &str)> {
    let body = line.trim_end();
    let Some(head) = body.strip_suffix(MARK) else {
        return syntax(line);
    };
    let mut out = syntax(head);
    out.push((Kind::Deprecated, MARK));
    out.push((Kind::Plain, &line[body.len()..]));
    out.retain(|(_, run)| !run.is_empty());
    out
}

/// The text between a bracket and its closing one, brackets included.
/// A bracket nested in another takes its own kind.
/// A bracket that closes nothing stays plain, and one never closed runs to the end.
fn syntax(line: &str) -> Vec<(Kind, &str)> {
    let mut open: Vec<(Kind, char)> = Vec::new();
    let mut out: Vec<(Kind, &str)> = Vec::new();
    let mut start = 0;
    let mut current = Kind::Plain;
    for (at, c) in line.char_indices() {
        let kind = if let Some(tag) = opening(c) {
            open.push(tag);
            tag.0
        } else if let Some(depth) = open.iter().rposition(|&(_, close)| close == c) {
            let kind = open[depth].0;
            open.truncate(depth);
            kind
        } else {
            open.last().map_or(Kind::Plain, |&(kind, _)| kind)
        };
        if kind != current {
            if at > start {
                out.push((current, &line[start..at]));
            }
            start = at;
            current = kind;
        }
    }
    if start < line.len() {
        out.push((current, &line[start..]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(runs: &[(Kind, &str)]) -> String {
        runs.iter().map(|(_, t)| *t).collect()
    }

    #[test]
    fn the_runs_hold_the_whole_line() {
        for line in ["bind <addr> [{a | b}] c]", "", "  x <y", "é<ü>"] {
            assert_eq!(text(&syntax(line)), line);
        }
    }

    #[test]
    fn the_mark_of_a_deprecated_keyword_has_its_own_kind() {
        assert_eq!(
            deprecated("a <b> (deprecated)"),
            [
                (Kind::Plain, "a "),
                (Kind::Argument, "<b>"),
                (Kind::Plain, " "),
                (Kind::Deprecated, "(deprecated)"),
            ]
        );
    }

    #[test]
    fn a_bracket_colours_what_it_holds() {
        assert_eq!(
            syntax("a [b <c> d] e"),
            [
                (Kind::Plain, "a "),
                (Kind::Optional, "[b "),
                (Kind::Argument, "<c>"),
                (Kind::Optional, " d]"),
                (Kind::Plain, " e"),
            ]
        );
    }

    #[test]
    fn a_closing_bracket_with_no_opening_one_stays_plain() {
        assert_eq!(syntax("a ] b"), [(Kind::Plain, "a ] b")]);
    }

    #[test]
    fn an_unclosed_bracket_runs_to_the_end() {
        assert_eq!(
            syntax("a {b c"),
            [(Kind::Plain, "a "), (Kind::Choice, "{b c")]
        );
    }

    #[test]
    fn a_comment_runs_from_the_hash_to_the_end() {
        assert_eq!(
            comments("bind :80 # web"),
            [(Kind::Plain, "bind :80 "), (Kind::Comment, "# web")]
        );
        assert_eq!(comments("# all"), [(Kind::Comment, "# all")]);
    }

    #[test]
    fn only_the_two_languages_have_runs() {
        assert!(runs("haproxy", "a").is_some());
        assert!(runs("haproxy-syntax", "a").is_some());
        assert!(runs("text", "a").is_none());
    }
}
