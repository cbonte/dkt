//! Table of contents generation and insertion between HTML comment markers.
//!
//! A paragraph that holds only the GitLab tag `[[_TOC_]]` or `[TOC]` asks for the table at its place.

use std::borrow::Cow;
use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag};

use crate::model::Document;
use crate::options::RenderOptions;
use crate::parse::parser_options;
use crate::slug::{self, Entry};

/// The tags that ask for the table, in lower case: GitLab reads them in any case.
const TAGS: [&str; 2] = ["[[_toc_]]", "[toc]"];

pub mod defaults {
    /// Shallowest heading level listed; the document title is usually the only level 1.
    pub const MIN_DEPTH: u8 = 2;
    pub const MAX_DEPTH: u8 = 4;
    pub const BULLET: char = '-';
    /// Name used in the opening and closing markers.
    pub const MARKER: &str = "toc";
    /// Columns of indentation per level.
    pub const INDENT: usize = 2;
}

#[derive(Clone, Debug)]
pub struct TocOptions {
    pub min_depth: u8,
    pub max_depth: u8,
    pub bullet: char,
    pub marker: String,
}

impl Default for TocOptions {
    fn default() -> TocOptions {
        TocOptions {
            min_depth: defaults::MIN_DEPTH,
            max_depth: defaults::MAX_DEPTH,
            bullet: defaults::BULLET,
            marker: defaults::MARKER.to_string(),
        }
    }
}

impl TocOptions {
    /// The options that the table `[toc]` of a properties file sets, the defaults for the rest.
    pub fn of(toc: &crate::project::Toc) -> TocOptions {
        TocOptions {
            min_depth: toc.min_depth.unwrap_or(defaults::MIN_DEPTH),
            max_depth: toc.max_depth.unwrap_or(defaults::MAX_DEPTH),
            bullet: toc.bullet.unwrap_or(defaults::BULLET),
            marker: toc
                .marker
                .clone()
                .unwrap_or_else(|| defaults::MARKER.to_string()),
        }
    }

    pub fn open_marker(&self) -> String {
        format!("<!-- {} -->", self.marker)
    }

    pub fn close_marker(&self) -> String {
        format!("<!-- /{} -->", self.marker)
    }
}

/// Markdown list of the headings within the depth range, as nested links.
pub fn generate(doc: &Document, opts: &TocOptions) -> String {
    let entries: Vec<Entry> = slug::outline(doc)
        .into_iter()
        .filter(|e| e.level >= opts.min_depth && e.level <= opts.max_depth)
        .collect();
    let top = entries
        .iter()
        .map(|e| e.level)
        .min()
        .unwrap_or(opts.min_depth);
    let mut out = String::new();
    for entry in &entries {
        let indent = usize::from(entry.level - top) * defaults::INDENT;
        let text = escape_link_text(&entry.text);
        out.push_str(&" ".repeat(indent));
        out.push(opts.bullet);
        out.push_str(&format!(" [{}](#{})\n", text, entry.anchor));
    }
    out
}

/// Whether the text of a paragraph is a tag alone.
pub fn is_tag(text: &str) -> bool {
    TAGS.contains(&text.trim().to_ascii_lowercase().as_str())
}

/// The byte ranges of the paragraphs of `src` that hold only a tag.
/// A paragraph inside a quote, a list or a table is not a tag.
fn tags(src: &str) -> Vec<Range<usize>> {
    if !src.to_ascii_lowercase().contains("toc") {
        return Vec::new();
    }
    let mut depth = 0usize;
    let mut found = Vec::new();
    for (event, range) in Parser::new_ext(src, parser_options()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                let alone =
                    depth == 0 && matches!(tag, Tag::Paragraph) && is_tag(&src[range.clone()]);
                if alone {
                    found.push(range);
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    found
}

/// `src` with each tag replaced by `with`.
pub fn replace_tags<'a>(src: &'a str, with: &str) -> Cow<'a, str> {
    let tags = tags(src);
    if tags.is_empty() {
        return Cow::Borrowed(src);
    }
    let mut out = String::with_capacity(src.len() + with.len() * tags.len());
    let mut at = 0;
    for range in tags {
        out.push_str(&src[at..range.start]);
        out.push_str(with);
        at = range.end;
    }
    out.push_str(&src[at..]);
    Cow::Owned(out)
}

/// `src` with each tag replaced by the table that `generate` writes with `opts`.
pub fn expand<'a>(src: &'a str, opts: &TocOptions) -> Cow<'a, str> {
    if tags(src).is_empty() {
        return Cow::Borrowed(src);
    }
    let table = generate(&crate::document(src, &RenderOptions::default()), opts);
    replace_tags(src, &table)
}

/// Escapes the characters that would break a link label.
fn escape_link_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '[' || c == ']' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Where the marker block sits in the source: the line ranges to keep around it.
struct Markers {
    /// Byte offset just after the opening marker line.
    body_start: usize,
    /// Byte offset of the closing marker line.
    body_end: usize,
}

fn find_markers(src: &str, opts: &TocOptions) -> Option<Markers> {
    let open = opts.open_marker();
    let close = opts.close_marker();
    let open_at = src.lines().scan(0usize, |pos, line| {
        let start = *pos;
        *pos += line.len() + 1;
        Some((start, line))
    });
    let mut body_start = None;
    for (start, line) in open_at {
        let trimmed = line.trim();
        if body_start.is_none() && trimmed == open {
            body_start = Some(start + line.len() + 1);
        } else if body_start.is_some() && trimmed == close {
            return Some(Markers {
                body_start: body_start.expect("set above"),
                body_end: start,
            });
        }
    }
    None
}

/// Text of the document with the marker block filled with `toc`.
/// Returns `None` when the markers are missing.
pub fn insert(src: &str, toc: &str, opts: &TocOptions) -> Option<String> {
    let markers = find_markers(src, opts)?;
    let mut out = String::with_capacity(src.len() + toc.len());
    out.push_str(&src[..markers.body_start]);
    if !toc.is_empty() {
        out.push('\n');
        out.push_str(toc);
        out.push('\n');
    }
    out.push_str(&src[markers.body_end..]);
    Some(out)
}

/// Source with the marker block emptied, so headings inside it never reach the outline.
pub fn without_toc(src: &str, opts: &TocOptions) -> String {
    match find_markers(src, opts) {
        Some(m) => {
            let mut out = String::with_capacity(src.len());
            out.push_str(&src[..m.body_start]);
            out.push_str(&src[m.body_end..]);
            out
        }
        None => src.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::RenderOptions;

    fn doc(md: &str) -> Document {
        crate::document(md, &RenderOptions::plain(80))
    }

    #[test]
    fn nested_list_skips_the_title() {
        let d = doc("# Title\n\n## One\n\n### Deep\n\n#### Deeper\n\n##### Too deep\n\n## Two\n");
        let toc = generate(&d, &TocOptions::default());
        assert_eq!(
            toc,
            "- [One](#one)\n  - [Deep](#deep)\n    - [Deeper](#deeper)\n- [Two](#two)\n"
        );
    }

    #[test]
    fn brackets_in_a_heading_are_escaped() {
        let d = doc("## A [b] c\n");
        assert_eq!(
            generate(&d, &TocOptions::default()),
            "- [A \\[b\\] c](#a-b-c)\n"
        );
    }

    #[test]
    fn insertion_replaces_the_marker_body() {
        let opts = TocOptions::default();
        let src = "# T\n\n<!-- toc -->\nold\ncontent\n<!-- /toc -->\n\n## One\n";
        let out = insert(src, "- [One](#one)\n", &opts).expect("markers found");
        assert_eq!(
            out,
            "# T\n\n<!-- toc -->\n\n- [One](#one)\n\n<!-- /toc -->\n\n## One\n"
        );
        // Inserting again is stable.
        assert_eq!(
            insert(&out, "- [One](#one)\n", &opts).expect("markers"),
            out
        );
        assert!(insert("# T\n", "x", &opts).is_none());
    }

    #[test]
    fn a_tag_becomes_the_table() {
        for tag in ["[[_TOC_]]", "[TOC]", "[toc]"] {
            let src = format!("# T\n\n{tag}\n\n## One\n\n### Deep\n");
            assert_eq!(
                expand(&src, &TocOptions::default()),
                "# T\n\n- [One](#one)\n  - [Deep](#deep)\n\n## One\n\n### Deep\n"
            );
        }
    }

    #[test]
    fn a_tag_lists_the_levels_of_the_options() {
        let opts = TocOptions {
            max_depth: 2,
            ..TocOptions::default()
        };
        assert_eq!(
            expand("[TOC]\n\n## One\n\n### Deep\n", &opts),
            "- [One](#one)\n\n## One\n\n### Deep\n"
        );
    }

    #[test]
    fn a_tag_inside_text_a_quote_or_code_stays() {
        for src in [
            "Read [TOC] first.\n\n## One\n",
            "> [TOC]\n\n## One\n",
            "```\n[TOC]\n```\n\n## One\n",
            "[TOC]: https://example.org\n\n## One\n",
        ] {
            assert_eq!(expand(src, &TocOptions::default()), src);
        }
    }

    #[test]
    fn headings_inside_the_markers_are_ignored() {
        let opts = TocOptions::default();
        let src = "<!-- toc -->\n## Stale\n<!-- /toc -->\n\n## Real\n";
        let stripped = without_toc(src, &opts);
        let toc = generate(&doc(&stripped), &opts);
        assert_eq!(toc, "- [Real](#real)\n");
    }
}
