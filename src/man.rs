//! Writes a Markdown document as a manual page, in roff.

use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

use crate::parse::parser_options;

/// The roff source of a manual page, for the Markdown `md` and the manual `section`.
/// The level 1 heading names the page, the level 2 headings are its sections.
pub fn render(md: &str, section: &str) -> String {
    let mut w = Writer::default();
    for event in Parser::new_ext(md, parser_options()) {
        w.event(event);
    }
    w.finish(section)
}

#[derive(Default)]
struct Writer {
    title: String,
    out: String,
    /// The text of the line being written.
    line: String,
    /// The open lists: the next number of an ordered one, `None` for a bullet list.
    lists: Vec<Option<u64>>,
    in_title: bool,
    in_code: bool,
    in_cell: bool,
    in_head: bool,
    cells: Vec<String>,
    rows: Vec<(bool, Vec<String>)>,
    links: Vec<String>,
    quote: usize,
    item_start: bool,
}

/// Text that roff reads as itself: a backslash, a hyphen and a leading dot or quote are guarded.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\e"),
            '-' => out.push_str("\\-"),
            _ => out.push(c),
        }
    }
    out
}

impl Writer {
    fn text(&mut self, text: &str) {
        if self.in_title {
            self.title.push_str(text);
        } else if self.in_code {
            for line in text.split_inclusive('\n') {
                self.line.push_str(&escape(line.trim_end_matches('\n')));
                if line.ends_with('\n') {
                    self.flush();
                }
            }
        } else {
            self.line.push_str(&escape(text));
        }
    }

    /// Ends the line being written, guarding a leading control character.
    fn flush(&mut self) {
        if self.line.is_empty() {
            return;
        }
        let line = std::mem::take(&mut self.line);
        if line.starts_with(['.', '\'']) {
            self.out.push_str("\\&");
        }
        self.out.push_str(&line);
        self.out.push('\n');
    }

    fn request(&mut self, text: &str) {
        self.flush();
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) if !self.in_cell => {
                self.text(&t)
            }
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                self.line.push_str(&escape(&t));
            }
            Event::Code(c) => {
                self.line.push_str(&format!("\\fB{}\\fP", escape(&c)));
            }
            Event::SoftBreak => {
                if self.in_code {
                    self.flush();
                } else {
                    self.line.push(' ');
                }
            }
            Event::HardBreak => self.request(".br"),
            Event::Rule => self.request(".sp\n.ce\n\\(em\\(em\\(em"),
            Event::TaskListMarker(done) => self.line.push_str(if done { "[x] " } else { "[ ] " }),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { level, .. } => {
                self.flush();
                match level {
                    HeadingLevel::H1 => self.in_title = true,
                    HeadingLevel::H2 => self.out.push_str(".SH \""),
                    _ => self.out.push_str(".SS \""),
                }
            }
            Tag::Paragraph => {
                if !self.item_start {
                    self.request(if self.quote > 0 { ".sp" } else { ".PP" });
                }
                self.item_start = false;
            }
            Tag::List(first) => {
                self.flush();
                if !self.lists.is_empty() {
                    self.out.push_str(".RS\n");
                }
                self.lists.push(first);
            }
            Tag::Item => {
                let marker = match self.lists.last_mut() {
                    Some(Some(n)) => {
                        let m = format!("{n}.");
                        *n += 1;
                        m
                    }
                    _ => "\\(bu".to_string(),
                };
                self.request(&format!(".IP {marker} 3"));
                self.item_start = true;
            }
            Tag::BlockQuote(_) => {
                self.request(".RS");
                self.quote += 1;
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.out.push_str(".PP\n.RS\n.nf\n");
                self.in_code = true;
            }
            Tag::Table(_) => self.flush(),
            Tag::TableHead => self.in_head = true,
            Tag::TableRow => self.cells.clear(),
            Tag::TableCell => {
                self.in_cell = true;
                self.line.clear();
            }
            Tag::Emphasis => self.line.push_str("\\fI"),
            Tag::Strong => self.line.push_str("\\fB"),
            Tag::Link { dest_url, .. } => self.links.push(dest_url.to_string()),
            Tag::Image { dest_url, .. } => self.links.push(dest_url.to_string()),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(level) => {
                if level == HeadingLevel::H1 {
                    self.in_title = false;
                } else {
                    let name = std::mem::take(&mut self.line);
                    self.out.push_str(&name);
                    self.out.push_str("\"\n");
                }
            }
            TagEnd::Paragraph => self.flush(),
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
                if !self.lists.is_empty() {
                    self.out.push_str(".RE\n");
                }
            }
            TagEnd::Item => self.flush(),
            TagEnd::BlockQuote(_) => {
                self.request(".RE");
                self.quote = self.quote.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                self.flush();
                self.out.push_str(".fi\n.RE\n");
                self.in_code = false;
            }
            TagEnd::TableCell => {
                self.cells.push(std::mem::take(&mut self.line));
                self.in_cell = false;
            }
            TagEnd::TableHead => {
                self.rows.push((true, std::mem::take(&mut self.cells)));
                self.in_head = false;
            }
            TagEnd::TableRow => self.rows.push((false, std::mem::take(&mut self.cells))),
            TagEnd::Table => self.table(),
            TagEnd::Emphasis | TagEnd::Strong => self.line.push_str("\\fP"),
            TagEnd::Link | TagEnd::Image => {
                if let Some(url) = self.links.pop() {
                    self.line.push_str(&format!(" <{}>", escape(&url)));
                }
            }
            _ => {}
        }
    }

    fn table(&mut self) {
        let rows = std::mem::take(&mut self.rows);
        let columns = rows.iter().map(|(_, cells)| cells.len()).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        self.out.push_str(".PP\n.TS\nallbox;\n");
        self.out.push_str(&vec!["l"; columns].join(" "));
        self.out.push_str(".\n");
        for (head, cells) in rows {
            let cells: Vec<String> = cells
                .iter()
                .map(|c| {
                    let c = c.replace('\n', " ");
                    if head { format!("\\fB{c}\\fP") } else { c }
                })
                .collect();
            self.out.push_str(&cells.join("\t"));
            self.out.push('\n');
        }
        self.out.push_str(".TE\n");
    }

    fn finish(mut self, section: &str) -> String {
        self.flush();
        let title = if self.title.is_empty() {
            "DOCUMENT".to_string()
        } else {
            self.title.to_uppercase()
        };
        format!(
            ".TH \"{}\" {}\n{}",
            escape(&title).replace('"', ""),
            section,
            self.out
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_and_the_sections_are_requests() {
        let out = render("# tool\n\n## Name\n\n### Detail\n", "1");
        assert_eq!(out, ".TH \"TOOL\" 1\n.SH \"Name\"\n.SS \"Detail\"\n");
    }

    #[test]
    fn a_paragraph_keeps_its_inline_styles() {
        let out = render("# t\n\nA *soft*, **hard** and `code` word.\n", "1");
        assert!(
            out.contains(".PP\nA \\fIsoft\\fP, \\fBhard\\fP and \\fBcode\\fP word.\n"),
            "{out}"
        );
    }

    #[test]
    fn a_hyphen_a_backslash_and_a_leading_dot_are_guarded() {
        let out = render("# t\n\n.dot a-b c\\d\n", "1");
        assert!(out.contains("\\&.dot a\\-b c\\ed\n"), "{out}");
    }

    #[test]
    fn lists_nest_and_number() {
        let out = render("# t\n\n- a\n  1. x\n  2. y\n- b\n", "1");
        assert!(
            out.contains(".IP \\(bu 3\na\n.RS\n.IP 1. 3\nx\n.IP 2. 3\ny\n.RE\n.IP \\(bu 3\nb\n"),
            "{out}"
        );
    }

    #[test]
    fn a_code_block_is_not_filled() {
        let out = render("# t\n\n```\nline 1\nline 2\n```\n", "1");
        assert!(out.contains(".nf\nline 1\nline 2\n.fi\n"), "{out}");
    }

    #[test]
    fn a_table_is_a_tbl_block_with_a_bold_header() {
        let out = render("# t\n\n| a | b |\n|---|---|\n| 1 | 2 |\n", "1");
        assert!(
            out.contains(".TS\nallbox;\nl l.\n\\fBa\\fP\t\\fBb\\fP\n1\t2\n.TE\n"),
            "{out}"
        );
    }

    #[test]
    fn a_link_shows_its_address() {
        let out = render("# t\n\n[docs](https://example.org/a)\n", "1");
        assert!(out.contains("docs <https://example.org/a>"), "{out}");
    }
}
