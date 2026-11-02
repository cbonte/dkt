//! Writes a Markdown document in the storage format of Confluence.

use std::collections::HashMap;

use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Parser, Tag, TagEnd};

use crate::escape;
use crate::parse::parser_options;
use crate::slug::github_anchor;

/// The storage format of the Markdown `md`.
pub fn render(md: &str) -> String {
    let events: Vec<Event> = Parser::new_ext(md, parser_options()).collect();
    let mut w = Writer::default();
    for (i, event) in events.iter().enumerate() {
        w.event(event, events.get(i + 1), events.get(i + 2));
    }
    w.out
}

/// What a closing tag writes, so that a nested element closes the way it opened.
enum Open {
    Plain(&'static str),
    Task,
    Link(bool),
    Quote(bool),
    Nothing,
}

#[derive(Default)]
struct Writer {
    out: String,
    stack: Vec<Open>,
    seen: HashMap<String, usize>,
    /// The output before the open heading, and the plain text of the heading.
    heading: Option<(String, String)>,
    /// The alternative text of the open image.
    image: Option<(String, String)>,
    /// The language and the text of the open code block.
    code: Option<(String, String)>,
    head: bool,
    skipping: bool,
    /// Whether a comment of several lines is open.
    comment: bool,
    /// The label of a footnote whose first paragraph is next.
    note: Option<String>,
}

/// A language of the code macro, from the name a fence gives.
fn language(name: &str) -> Option<&'static str> {
    Some(
        match name.split_whitespace().next()?.to_lowercase().as_str() {
            "bash" | "sh" | "shell" | "console" | "zsh" => "bash",
            "c" => "c",
            "cpp" | "c++" => "cpp",
            "cs" | "csharp" => "csharp",
            "css" => "css",
            "diff" => "diff",
            "go" => "go",
            "html" => "html",
            "java" => "java",
            "js" | "javascript" => "javascript",
            "json" => "json",
            "kotlin" => "kotlin",
            "perl" => "perl",
            "php" => "php",
            "py" | "python" => "python",
            "rb" | "ruby" => "ruby",
            "rs" | "rust" => "rust",
            "scala" => "scala",
            "sql" => "sql",
            "swift" => "swift",
            "ts" | "typescript" => "typescript",
            "xml" => "xml",
            "yml" | "yaml" => "yaml",
            _ => return None,
        },
    )
}

/// The macro of an alert, by the colour Confluence gives the macro.
///
/// | Macro     | Panel   | Colour |
/// | --------- | ------- | ------ |
/// | `info`    | info    | blue   |
/// | `tip`     | success | green  |
/// | `note`    | warning | yellow |
/// | `warning` | error   | red    |
fn macro_of(kind: BlockQuoteKind) -> &'static str {
    match kind {
        BlockQuoteKind::Note | BlockQuoteKind::Important => "info",
        BlockQuoteKind::Tip => "tip",
        BlockQuoteKind::Warning => "note",
        BlockQuoteKind::Caution => "warning",
    }
}

/// The text of a code block, in a section that no `]]>` can close.
fn cdata(text: &str) -> String {
    format!("<![CDATA[{}]]>", text.replace("]]>", "]]]]><![CDATA[>"))
}

/// The text without the escape sequences of a terminal and the controls that XML refuses.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.peek() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' || (c == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\t' | '\n' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// The languages whose block is the source of a drawing.
fn is_drawing(name: &str) -> bool {
    matches!(name, "mermaid" | "diagram" | "dot")
}

fn file_name(url: &str) -> &str {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.rsplit('/').next().unwrap_or(path)
}

fn is_remote(url: &str) -> bool {
    url.contains("://")
}

impl Writer {
    fn push(&mut self, text: &str) {
        self.out.push_str(text);
    }

    fn text(&mut self, text: &str) {
        if let Some((_, alt)) = &mut self.image {
            alt.push_str(text);
            return;
        }
        if let Some((_, plain)) = &mut self.heading {
            plain.push_str(text);
        }
        self.out.push_str(&escape::html(&plain(text)));
    }

    fn event(&mut self, event: &Event, next: Option<&Event>, after: Option<&Event>) {
        if self.skipping {
            if matches!(event, Event::End(TagEnd::MetadataBlock(_))) {
                self.skipping = false;
            }
            return;
        }
        if let Some((_, body)) = &mut self.code {
            match event {
                Event::Text(t) => body.push_str(t),
                Event::End(TagEnd::CodeBlock) => self.end_code(),
                _ => {}
            }
            return;
        }
        match event {
            Event::Start(tag) => self.start(tag, next, after),
            Event::End(tag) => self.end(tag),
            Event::Text(t) => self.text(t),
            Event::Code(c) => {
                if let Some((_, alt)) = &mut self.image {
                    alt.push_str(c);
                } else {
                    if let Some((_, plain)) = &mut self.heading {
                        plain.push_str(c);
                    }
                    self.out
                        .push_str(&format!("<code>{}</code>", escape::html(c)));
                }
            }
            Event::Html(h) | Event::InlineHtml(h) => {
                let opens = h.trim_start().starts_with("<!--");
                if opens || self.comment {
                    self.comment = !h.contains("-->");
                } else {
                    self.text(h);
                }
            }
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.push("<br />"),
            Event::Rule => self.push("<hr />\n"),
            Event::FootnoteReference(label) => {
                self.push(&format!("<sup>{}</sup>", escape::html(label)));
            }
            _ => {}
        }
    }

    fn end_code(&mut self) {
        let (lang, body) = self.code.take().unwrap_or_default();
        let mut out = String::from("<ac:structured-macro ac:name=\"code\">");
        let word = lang.split_whitespace().next().unwrap_or_default();
        if is_drawing(word) {
            out.push_str(&format!(
                "<ac:parameter ac:name=\"title\">{word}</ac:parameter>"
            ));
        }
        if let Some(name) = language(&lang) {
            out.push_str(&format!(
                "<ac:parameter ac:name=\"language\">{name}</ac:parameter>"
            ));
        }
        out.push_str(&format!(
            "<ac:plain-text-body>{}</ac:plain-text-body></ac:structured-macro>\n",
            cdata(plain(body.trim_end_matches('\n')).as_str())
        ));
        self.push(&out);
    }

    fn start(&mut self, tag: &Tag, next: Option<&Event>, after: Option<&Event>) {
        let open = match tag {
            Tag::Paragraph => {
                match self.note.take() {
                    Some(label) => self.push(&format!("<p><sup>{label}</sup> ")),
                    None => self.push("<p>"),
                }
                Open::Plain("</p>\n")
            }
            Tag::Heading { level, .. } => {
                let n = *level as usize;
                self.heading = Some((std::mem::take(&mut self.out), String::new()));
                self.push(&format!("<h{n}>"));
                Open::Plain(match level {
                    HeadingLevel::H1 => "</h1>\n",
                    HeadingLevel::H2 => "</h2>\n",
                    HeadingLevel::H3 => "</h3>\n",
                    HeadingLevel::H4 => "</h4>\n",
                    HeadingLevel::H5 => "</h5>\n",
                    HeadingLevel::H6 => "</h6>\n",
                })
            }
            Tag::BlockQuote(kind) => match kind {
                Some(kind) => {
                    self.push(&format!(
                        "<ac:structured-macro ac:name=\"{}\"><ac:rich-text-body>",
                        macro_of(*kind)
                    ));
                    Open::Quote(true)
                }
                None => {
                    self.push("<blockquote>");
                    Open::Quote(false)
                }
            },
            Tag::CodeBlock(kind) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(name) => name.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((lang, String::new()));
                Open::Nothing
            }
            Tag::List(first) => {
                let task = matches!(next, Some(Event::Start(Tag::Item)))
                    && matches!(after, Some(Event::TaskListMarker(_)));
                if task {
                    self.push("<ac:task-list>\n");
                    Open::Plain("</ac:task-list>\n")
                } else if first.is_some() {
                    self.push("<ol>\n");
                    Open::Plain("</ol>\n")
                } else {
                    self.push("<ul>\n");
                    Open::Plain("</ul>\n")
                }
            }
            Tag::Item => match next {
                Some(Event::TaskListMarker(done)) => {
                    let status = if *done { "complete" } else { "incomplete" };
                    self.push(&format!(
                        "<ac:task><ac:task-status>{status}</ac:task-status><ac:task-body>"
                    ));
                    Open::Task
                }
                _ => {
                    self.push("<li>");
                    Open::Plain("</li>\n")
                }
            },
            Tag::Table(_) => {
                self.push("<table><tbody>\n");
                Open::Plain("</tbody></table>\n")
            }
            Tag::TableHead => {
                self.head = true;
                self.push("<tr>");
                Open::Plain("</tr>\n")
            }
            Tag::TableRow => {
                self.push("<tr>");
                Open::Plain("</tr>\n")
            }
            Tag::TableCell => {
                let head = self.head;
                self.push(if head { "<th>" } else { "<td>" });
                Open::Plain(if head { "</th>" } else { "</td>" })
            }
            Tag::Emphasis => {
                self.push("<em>");
                Open::Plain("</em>")
            }
            Tag::Strong => {
                self.push("<strong>");
                Open::Plain("</strong>")
            }
            Tag::Strikethrough => {
                self.push("<s>");
                Open::Plain("</s>")
            }
            Tag::Link { dest_url, .. } => {
                if let Some(anchor) = dest_url.strip_prefix('#') {
                    self.push(&format!(
                        "<ac:link ac:anchor=\"{}\"><ac:link-body>",
                        escape::html(anchor)
                    ));
                    Open::Link(true)
                } else {
                    self.push(&format!("<a href=\"{}\">", escape::html(dest_url)));
                    Open::Link(false)
                }
            }
            Tag::Image { dest_url, .. } => {
                self.image = Some((dest_url.to_string(), String::new()));
                Open::Nothing
            }
            Tag::FootnoteDefinition(label) => {
                self.note = Some(escape::html(label));
                Open::Nothing
            }
            Tag::MetadataBlock(_) => {
                self.skipping = true;
                return;
            }
            _ => Open::Nothing,
        };
        self.stack.push(open);
    }

    fn end(&mut self, tag: &TagEnd) {
        if matches!(tag, TagEnd::Image) {
            self.end_image();
            return;
        }
        match self.stack.pop() {
            Some(Open::Plain(close)) => self.push(close),
            Some(Open::Task) => self.push("</ac:task-body></ac:task>\n"),
            Some(Open::Link(true)) => self.push("</ac:link-body></ac:link>"),
            Some(Open::Link(false)) => self.push("</a>"),
            Some(Open::Quote(true)) => self.push("</ac:rich-text-body></ac:structured-macro>\n"),
            Some(Open::Quote(false)) => self.push("</blockquote>\n"),
            Some(Open::Nothing) | None => {}
        }
        match tag {
            TagEnd::Heading(_) => self.end_heading(),
            TagEnd::TableHead => self.head = false,
            _ => {}
        }
    }

    fn end_image(&mut self) {
        self.stack.pop();
        let Some((url, alt)) = self.image.take() else {
            return;
        };
        let target = if is_remote(&url) {
            format!("<ri:url ri:value=\"{}\" />", escape::html(&url))
        } else {
            format!(
                "<ri:attachment ri:filename=\"{}\" />",
                escape::html(file_name(&url))
            )
        };
        let alt = if alt.is_empty() {
            String::new()
        } else {
            format!(" ac:alt=\"{}\"", escape::html(&alt))
        };
        self.push(&format!("<ac:image{alt}>{target}</ac:image>"));
    }

    /// Puts the anchor macro of the heading before it.
    fn end_heading(&mut self) {
        let Some((before, plain)) = self.heading.take() else {
            return;
        };
        let heading = std::mem::replace(&mut self.out, before);
        let anchor = github_anchor(&plain, &mut self.seen);
        self.push(&format!(
            "<ac:structured-macro ac:name=\"anchor\"><ac:parameter ac:name=\"\">{}</ac:parameter></ac:structured-macro>\n",
            escape::html(&anchor)
        ));
        self.push(&heading);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_follows_its_anchor_and_a_duplicate_is_numbered() {
        let out = render("# A b\n\n# A b\n");
        assert!(out.contains(
            "<ac:parameter ac:name=\"\">a-b</ac:parameter></ac:structured-macro>\n<h1>A b</h1>\n"
        ));
        assert!(out.contains("<ac:parameter ac:name=\"\">a-b-1</ac:parameter>"));
    }

    #[test]
    fn the_inline_styles_keep_their_tags() {
        let out = render("*a* **b** ~~c~~ `d<e>`\n");
        assert_eq!(
            out,
            "<p><em>a</em> <strong>b</strong> <s>c</s> <code>d&lt;e&gt;</code></p>\n"
        );
    }

    #[test]
    fn a_link_to_a_heading_is_an_anchor_link() {
        let out = render("[x](#top) [y](https://e.org/?a=1&b=2)\n");
        assert!(
            out.contains("<ac:link ac:anchor=\"top\"><ac:link-body>x</ac:link-body></ac:link>")
        );
        assert!(out.contains("<a href=\"https://e.org/?a=1&amp;b=2\">y</a>"));
    }

    #[test]
    fn an_alert_is_the_macro_of_its_colour() {
        let macro_of = |alert: &str| {
            let out = render(&format!("> [!{alert}]\n> Text.\n"));
            let name = out.split('"').nth(1).unwrap_or_default().to_string();
            assert!(
                out.starts_with(&format!(
                    "<ac:structured-macro ac:name=\"{name}\"><ac:rich-text-body>"
                )),
                "{out}"
            );
            name
        };
        assert_eq!(macro_of("NOTE"), "info");
        assert_eq!(macro_of("IMPORTANT"), "info");
        assert_eq!(macro_of("TIP"), "tip");
        assert_eq!(macro_of("WARNING"), "note");
        assert_eq!(macro_of("CAUTION"), "warning");
    }

    #[test]
    fn a_code_block_is_a_macro_with_a_language_it_knows() {
        let out = render("```sh\necho ]]>\n```\n\n```mermaid\nA\n```\n");
        assert!(out.contains("<ac:parameter ac:name=\"language\">bash</ac:parameter>"));
        assert!(out.contains("echo ]]]]><![CDATA[>"));
        assert_eq!(out.matches("language").count(), 1);
    }

    #[test]
    fn a_task_list_is_a_list_of_tasks() {
        let out = render("- [x] a\n- [ ] b\n");
        assert!(
            out.starts_with("<ac:task-list>\n<ac:task><ac:task-status>complete</ac:task-status>")
        );
        assert!(out.contains("<ac:task-status>incomplete</ac:task-status><ac:task-body>b"));
    }

    #[test]
    fn an_image_is_an_attachment_or_an_address() {
        let out = render("![one](img/a.png) ![two](https://e.org/b.png)\n");
        assert!(out.contains(
            "<ac:image ac:alt=\"one\"><ri:attachment ri:filename=\"a.png\" /></ac:image>"
        ));
        assert!(out.contains(
            "<ac:image ac:alt=\"two\"><ri:url ri:value=\"https://e.org/b.png\" /></ac:image>"
        ));
    }

    #[test]
    fn a_table_has_a_header_row() {
        let out = render("| a | b |\n|---|---|\n| 1 | 2 |\n");
        assert!(out.contains("<tr><th>a</th><th>b</th></tr>\n<tr><td>1</td><td>2</td></tr>\n"));
    }

    #[test]
    fn a_comment_and_a_front_matter_are_left_out() {
        let out = render("---\ntitle: t\n---\n\n<!-- site: x -->\n\ntext\n");
        assert_eq!(out, "<p>text</p>\n");
    }

    #[test]
    fn a_footnote_ends_the_page_with_its_number() {
        let out = render("A[^1]\n\n[^1]: Note.\n");
        assert_eq!(out, "<p>A<sup>1</sup></p>\n<p><sup>1</sup> Note.</p>\n");
    }

    #[test]
    fn a_comment_of_several_lines_is_left_out() {
        assert_eq!(render("<!-- a\nb -->\n\ntext\n"), "<p>text</p>\n");
    }

    #[test]
    fn a_block_of_a_terminal_loses_its_escape_sequences() {
        let out =
            render("```ansi\n\u{1b}[31mred\u{1b}[0m \u{1b}]8;;x\u{7}link\u{1b}]8;;\u{7}\n```\n");
        assert!(out.contains("<![CDATA[red link]]>"), "{out}");
    }

    #[test]
    fn the_source_of_a_drawing_is_titled_with_its_language() {
        let out = render("```mermaid\nA-->B\n```\n");
        assert!(out.contains("<ac:parameter ac:name=\"title\">mermaid</ac:parameter>"));
        assert!(!out.contains("name=\"language\""));
    }

    #[test]
    fn a_widget_is_written_as_the_blocks_it_holds() {
        let out = render("<!-- site: widget tabs -->\n### A\n\ntext\n<!-- site: end -->\n");
        assert!(out.contains("<h3>A</h3>\n<p>text</p>\n"));
        assert!(!out.contains("site"));
    }
}
