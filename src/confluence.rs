//! Writes a Markdown document in the storage format of Confluence.
//!
//! A conditional block that the render admits is written as the content it holds.
//! On a page of a site without a render, no conditional block is written.
//! Outside a site, every conditional block is written.
//!
//! On a page of a site, a diagram that dkt draws becomes an SVG attachment shown as an image.
//! A diagram that dkt does not draw, or any diagram outside a site, stays a `code` macro of its source.

use std::collections::HashMap;

use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Parser, Tag, TagEnd};

pub mod api;
pub mod check;
pub mod credentials;
pub mod export;
pub mod settings;
pub mod sync;
mod table;

use crate::drawing::Diagram;
use crate::escape;
use crate::parse::parser_options;
use crate::slug::github_anchor;

/// Where a page sits among the pages of its site, so that its links and images resolve.
pub struct Context<'a> {
    /// The path of the document from the properties file.
    pub from: &'a str,
    /// The title of each page of the site, by the path of its document.
    pub titles: &'a HashMap<String, String>,
    /// Whether the conditional blocks are written, as the content they hold.
    pub conditions: bool,
    /// The text of each heading of each page of the site, by the path of its document and the
    /// anchor that GitHub gives the heading.
    pub headings: Option<&'a HashMap<String, HashMap<String, String>>>,
    /// The width of the page, which sets the widths of the columns of its tables.
    /// None writes the tables without widths.
    pub tables: Option<settings::Width>,
    /// The levels that a table of contents tag lists, the defaults of `dkt toc` when none.
    pub toc: Option<&'a crate::toc::TocOptions>,
}

/// The text of each heading of the Markdown `md`, by the anchor that GitHub gives it.
/// A link to `#anchor` points at the heading of that text, which Confluence anchors by its text.
pub fn heading_texts(md: &str) -> HashMap<String, String> {
    let mut seen = HashMap::new();
    let mut out = HashMap::new();
    let mut open: Option<String> = None;
    for event in Parser::new_ext(md, parser_options()) {
        match event {
            Event::Start(Tag::Heading { .. }) => open = Some(String::new()),
            Event::Text(t) | Event::Code(t) => {
                if let Some(text) = &mut open {
                    text.push_str(&t);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(text) = open.take() {
                    let anchor = github_anchor(&text, &mut seen);
                    out.entry(anchor).or_insert_with(|| text.trim().to_string());
                }
            }
            _ => {}
        }
    }
    out
}

/// The end of a macro with a rich text body.
pub const MACRO_CLOSE: &str = "</ac:rich-text-body></ac:structured-macro>\n";

/// The comment that stands for a table of contents tag while the page is rendered.
const TOC_MARK: &str = "<!-- dkt toc -->";

/// The `toc` macro, over the levels of `opts`.
fn toc(opts: &crate::toc::TocOptions) -> String {
    format!(
        "<ac:structured-macro ac:name=\"toc\">\
         <ac:parameter ac:name=\"minLevel\">{}</ac:parameter>\
         <ac:parameter ac:name=\"maxLevel\">{}</ac:parameter>\
         </ac:structured-macro>\n",
        opts.min_depth, opts.max_depth,
    )
}

/// The number of hexadecimal digits of the SHA-256 of a diagram in the name of its attachment.
const DIAGRAM_HASH: usize = 12;

/// A `note` macro of `body`, in the storage format, under the title `title` when there is one.
pub fn note(title: Option<&str>, body: &str) -> String {
    let title = title
        .map(|t| {
            format!(
                "<ac:parameter ac:name=\"title\">{}</ac:parameter>",
                escape::html(t)
            )
        })
        .unwrap_or_default();
    format!(
        "<ac:structured-macro ac:name=\"note\">{title}<ac:rich-text-body>{body}</ac:rich-text-body></ac:structured-macro>\n"
    )
}

/// The paragraph of the sentence `sentence`, where `{path}` becomes the path `path` linked to `url`.
pub fn banner(sentence: &str, path: &str, url: &str) -> String {
    let (before, after) = sentence
        .split_once(settings::PATH)
        .unwrap_or((sentence, ""));
    format!(
        "<p>{}<a href=\"{}\">{}</a>{}</p>",
        escape::html(before),
        escape::html(url),
        escape::html(path),
        escape::html(after)
    )
}

/// A page in the storage format, with the files its images name.
pub struct Rendered {
    pub body: String,
    /// The paths of the image files from the properties file, each once.
    pub images: Vec<String>,
    /// The targets of the links to files that no page of the site holds, each once.
    pub unresolved: Vec<String>,
    /// The diagrams drawn as SVG files, each with the name of its attachment, in their order.
    pub diagrams: Vec<(String, String)>,
}

/// The storage format of the Markdown `md`.
pub fn render(md: &str) -> String {
    render_in(md, None).body
}

/// The storage format of the Markdown `md`, a page of a site when `context` is given.
/// A link to another document of the site becomes a link to its page.
pub fn render_in(md: &str, context: Option<&Context>) -> Rendered {
    let public;
    let md = if context.is_none_or(|c| c.conditions) {
        md
    } else {
        public = crate::conditions::public(md);
        public.as_str()
    };
    let md = crate::toc::replace_tags(md, TOC_MARK);
    let md = md.as_ref();
    let events: Vec<Event> = Parser::new_ext(md, parser_options()).collect();
    let (events, alerts) = crate::alert::split(events);
    let mut w = Writer {
        context,
        alerts,
        anchors: heading_texts(md),
        ..Writer::default()
    };
    for i in 0..events.len() {
        w.event(&events, i);
    }
    Rendered {
        body: w.out,
        images: w.images,
        unresolved: w.unresolved,
        diagrams: w.diagrams,
    }
}

/// The path of the file that `target` names from the document `from`, without `..` and `.`.
/// A target that leaves the tree has none.
pub fn resolve(from: &str, target: &str) -> Option<String> {
    let path = target.split(['?', '#']).next().unwrap_or(target);
    let mut parts: Vec<&str> = match from.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').collect(),
        None => Vec::new(),
    };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// How a list is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ListMode {
    /// A list of items.
    Plain,
    /// A list whose items are all tasks.
    Tasks,
    /// A list where only some items are tasks, written with their marker as text.
    Mixed,
}

/// The mode of the list that starts at `at`.
fn list_mode(events: &[Event], at: usize) -> ListMode {
    let (mut depth, mut tasks, mut others) = (0, 0, 0);
    for (k, event) in events.iter().enumerate().skip(at) {
        match event {
            Event::Start(Tag::List(_)) => depth += 1,
            Event::End(TagEnd::List(_)) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Event::Start(Tag::Item) if depth == 1 => {
                if matches!(events.get(k + 1), Some(Event::TaskListMarker(_))) {
                    tasks += 1;
                } else {
                    others += 1;
                }
            }
            _ => {}
        }
    }
    match (tasks, others) {
        (0, _) => ListMode::Plain,
        (_, 0) => ListMode::Tasks,
        _ => ListMode::Mixed,
    }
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
struct Writer<'a> {
    context: Option<&'a Context<'a>>,
    images: Vec<String>,
    unresolved: Vec<String>,
    out: String,
    stack: Vec<Open>,
    /// The text of each heading of the document, by the anchor that GitHub gives it.
    anchors: HashMap<String, String>,
    /// The output before the open heading, and the plain text of the heading.
    heading: Option<(String, String)>,
    /// The alternative text of the open image.
    image: Option<(String, String)>,
    /// The language and the text of the open code block.
    code: Option<(String, String)>,
    head: bool,
    /// The mode of each open list.
    lists: Vec<ListMode>,
    skipping: bool,
    /// Whether a comment of several lines is open.
    comment: bool,
    /// The label of a footnote whose first paragraph is next.
    note: Option<String>,
    /// Whether each open widget is a `fold`, which opened an `expand` macro.
    widgets: Vec<bool>,
    /// The title of each alert, by the index of its start among the events.
    alerts: HashMap<usize, String>,
    /// The diagrams drawn, with the name of their attachment, each name once.
    diagrams: Vec<(String, String)>,
    /// Whether a heading was met.
    headed: bool,
    /// Whether the open heading is the title of a page of a site, which the body leaves out.
    title: bool,
}

/// A language of the code macro, from the name a fence gives.
/// A name that Confluence does not list is kept as the fence writes it.
fn language(name: &str) -> Option<String> {
    let word = name.split_whitespace().next()?;
    Some(
        match word.to_lowercase().as_str() {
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
            _ => word,
        }
        .to_string(),
    )
}

/// Whether an HTML tag is a line break: `<br>`, `<br/>` or `<br />`, in any case.
fn is_br(html: &str) -> bool {
    let tag: String = html.chars().filter(|c| !c.is_whitespace()).collect();
    matches!(tag.to_lowercase().as_str(), "<br>" | "<br/>")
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

impl Writer<'_> {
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

    fn event(&mut self, events: &[Event], at: usize) {
        let event = &events[at];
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
            Event::Start(tag) => self.start(tag, events, at),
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
            Event::Html(h) if self.widget(h) => {}
            Event::Html(h) if h.trim() == TOC_MARK => {
                let defaults = crate::toc::TocOptions::default();
                self.push(&toc(self.context.and_then(|c| c.toc).unwrap_or(&defaults)));
            }
            Event::InlineHtml(h) if !self.comment && is_br(h) => self.push("<br />"),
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
            Event::TaskListMarker(done) if self.lists.last() == Some(&ListMode::Mixed) => {
                self.push(if *done { "[x] " } else { "[ ] " });
            }
            Event::FootnoteReference(label) => {
                self.push(&format!("<sup>{}</sup>", escape::html(label)));
            }
            _ => {}
        }
    }

    /// Opens or closes the `expand` macro of a `fold` widget, when `html` is a widget or its end.
    /// Every other widget is written as the blocks it holds.
    fn widget(&mut self, html: &str) -> bool {
        use crate::annotation::Kind;
        let Some(Ok(note)) = crate::annotation::from_html(html) else {
            return false;
        };
        match note.kind {
            Kind::Widget => {
                let fold = note.get("widget") == Some("fold");
                if fold {
                    self.push(&format!(
                        "<ac:structured-macro ac:name=\"expand\"><ac:parameter ac:name=\"title\">{}</ac:parameter><ac:rich-text-body>\n",
                        escape::html(note.get("title").unwrap_or_default())
                    ));
                }
                self.widgets.push(fold);
                true
            }
            Kind::End => {
                if self.widgets.pop() == Some(true) {
                    self.push(MACRO_CLOSE);
                }
                true
            }
            _ => false,
        }
    }

    /// The image of the attachment of a diagram that dkt draws, on a page of a site.
    /// The name of the attachment is `diagram-HASH.svg`.
    /// `HASH` is the start of the SHA-256 of the language and the text of the block.
    /// The name depends on neither the document, nor the place of the block, nor the drawing.
    /// 2 identical blocks of a page share 1 attachment.
    fn drawn(&mut self, word: &str, body: &str) -> Option<String> {
        self.context?;
        let kind = Diagram::named(word)?;
        let svg = kind.file(body)?;
        let hash = export::sha256(format!("{word}\n{body}").as_bytes());
        let name = format!("diagram-{}.svg", &hash[..DIAGRAM_HASH]);
        let image = format!(
            "<p><ac:image ac:alt=\"{}\"><ri:attachment ri:filename=\"{}\" /></ac:image></p>\n",
            escape::html(word),
            escape::html(&name)
        );
        if !self.diagrams.iter().any(|(n, _)| *n == name) {
            self.diagrams.push((name, svg));
        }
        Some(image)
    }

    fn end_code(&mut self) {
        let (lang, body) = self.code.take().unwrap_or_default();
        let word = lang.split_whitespace().next().unwrap_or_default();
        if let Some(image) = self.drawn(word, &body) {
            self.push(&image);
            return;
        }
        let mut out = String::from("<ac:structured-macro ac:name=\"code\">");
        if is_drawing(word) {
            out.push_str(&format!(
                "<ac:parameter ac:name=\"title\">{word}</ac:parameter>"
            ));
        }
        if !is_drawing(word)
            && let Some(name) = language(&lang)
        {
            out.push_str(&format!(
                "<ac:parameter ac:name=\"language\">{}</ac:parameter>",
                escape::html(&name)
            ));
        }
        out.push_str(&format!(
            "<ac:plain-text-body>{}</ac:plain-text-body></ac:structured-macro>\n",
            cdata(plain(body.trim_end_matches('\n')).as_str())
        ));
        self.push(&out);
    }

    fn start(&mut self, tag: &Tag, events: &[Event], at: usize) {
        let open = match tag {
            Tag::Paragraph => {
                match self.note.take() {
                    Some(label) => self.push(&format!("<p><sup>{label}</sup> ")),
                    None => self.push("<p>"),
                }
                Open::Plain("</p>\n")
            }
            Tag::Heading { level, .. } => {
                // A page of a site takes its first heading of level 1 as its title.
                self.title = self.context.is_some() && !self.headed && *level == HeadingLevel::H1;
                self.headed = true;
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
                    let title = self.alerts.get(&at).map_or_else(String::new, |t| {
                        format!(
                            "<ac:parameter ac:name=\"title\">{}</ac:parameter>",
                            escape::html(t)
                        )
                    });
                    self.push(&format!(
                        "<ac:structured-macro ac:name=\"{}\">{title}<ac:rich-text-body>",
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
                let mode = list_mode(events, at);
                self.lists.push(mode);
                match mode {
                    ListMode::Tasks => {
                        self.push("<ac:task-list>\n");
                        Open::Plain("</ac:task-list>\n")
                    }
                    _ if first.is_some() => {
                        self.push("<ol>\n");
                        Open::Plain("</ol>\n")
                    }
                    _ => {
                        self.push("<ul>\n");
                        Open::Plain("</ul>\n")
                    }
                }
            }
            Tag::Item => match (self.lists.last(), events.get(at + 1)) {
                (Some(ListMode::Tasks), Some(Event::TaskListMarker(done))) => {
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
                match self.context.and_then(|c| c.tables) {
                    Some(page) => self.push(&table::open(events, at, page)),
                    None => self.push("<table><tbody>\n"),
                }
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
                let page = self.page_of(dest_url);
                if let Some((title, anchor)) = page {
                    let anchor = anchor.map_or(String::new(), |a| {
                        format!(" ac:anchor=\"{}\"", escape::html(&a))
                    });
                    self.push(&format!(
                        "<ac:link{anchor}><ri:page ri:content-title=\"{}\" /><ac:link-body>",
                        escape::html(&title)
                    ));
                    Open::Link(true)
                } else if self.is_unresolved(dest_url) {
                    if !self.unresolved.contains(&dest_url.to_string()) {
                        self.unresolved.push(dest_url.to_string());
                    }
                    Open::Nothing
                } else if let Some(anchor) = dest_url.strip_prefix('#') {
                    let target = self.anchors.get(anchor).map_or(anchor, String::as_str);
                    self.push(&format!(
                        "<ac:link ac:anchor=\"{}\"><ac:link-body>",
                        escape::html(target)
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
            TagEnd::List(_) => {
                self.lists.pop();
            }
            TagEnd::Heading(_) => self.end_heading(),
            TagEnd::TableHead => self.head = false,
            _ => {}
        }
    }

    /// Whether a link of a page of a site names a file that no page of the site holds.
    fn is_unresolved(&self, url: &str) -> bool {
        self.context.is_some()
            && !url.starts_with('#')
            && !is_remote(url)
            && !url.starts_with("mailto:")
    }

    /// The title of the page that a link names, and the text of the heading it asks for.
    /// An anchor that names no heading of the page is kept as written.
    fn page_of(&self, url: &str) -> Option<(String, Option<String>)> {
        let context = self.context?;
        if url.starts_with('#') || is_remote(url) || url.starts_with("mailto:") {
            return None;
        }
        let path = resolve(context.from, url)?;
        let title = context.titles.get(&path)?;
        let anchor = url
            .split_once('#')
            .map(|(_, a)| a)
            .filter(|a| !a.is_empty())
            .map(|a| {
                context
                    .headings
                    .and_then(|h| h.get(&path))
                    .and_then(|h| h.get(a))
                    .cloned()
                    .unwrap_or_else(|| a.to_string())
            });
        Some((title.clone(), anchor))
    }

    fn end_image(&mut self) {
        self.stack.pop();
        let Some((url, alt)) = self.image.take() else {
            return;
        };
        if let Some(context) = self.context
            && !is_remote(&url)
            && let Some(path) = resolve(context.from, &url)
            && !self.images.contains(&path)
        {
            self.images.push(path);
        }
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

    /// Writes the heading, which Confluence gives its own anchor by its text.
    /// The title of a page of a site leaves its heading out.
    fn end_heading(&mut self) {
        let Some((before, _)) = self.heading.take() else {
            return;
        };
        let heading = std::mem::replace(&mut self.out, before);
        if !std::mem::take(&mut self.title) {
            self.push(&heading);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_of_contents_tag_becomes_the_toc_macro() {
        let out = render("# T\n\n[[_TOC_]]\n\n## A\n\nRead [TOC] here.\n");
        assert!(out.starts_with("<h1>T</h1>\n<ac:structured-macro ac:name=\"toc\">"));
        assert!(out.contains("<p>Read [TOC] here.</p>"));
        assert_eq!(out.matches("ac:name=\"toc\"").count(), 1);
        assert!(!render("# T\n\n## A\n").contains("ac:name=\"toc\""));
    }

    #[test]
    fn the_toc_macro_lists_the_levels_of_the_options() {
        let titles = HashMap::new();
        let opts = crate::toc::TocOptions {
            min_depth: 1,
            max_depth: 3,
            ..crate::toc::TocOptions::default()
        };
        let context = Context {
            from: "a.md",
            titles: &titles,
            conditions: true,
            headings: None,
            tables: None,
            toc: Some(&opts),
        };
        let out = render_in("[TOC]\n\n## A\n", Some(&context)).body;
        assert!(
            out.contains("<ac:parameter ac:name=\"minLevel\">1</ac:parameter><ac:parameter ac:name=\"maxLevel\">3</ac:parameter>"),
            "{out}"
        );
    }

    #[test]
    fn a_heading_takes_no_anchor_macro() {
        let out = render("# A b\n\n## C `d`\n");
        assert_eq!(out, "<h1>A b</h1>\n<h2>C <code>d</code></h2>\n");
        assert!(!out.contains("ac:name=\"anchor\""));
    }

    #[test]
    fn a_link_to_a_section_of_the_page_names_the_text_of_its_heading() {
        let out = render("## Install it\n\nSee [this](#install-it).\n");
        assert!(
            out.contains(
                "<ac:link ac:anchor=\"Install it\"><ac:link-body>this</ac:link-body></ac:link>"
            ),
            "{out}"
        );
        let texts = heading_texts("# A b\n\n# A b\n\n## `x` y\n");
        assert_eq!(texts["a-b"], "A b");
        assert_eq!(texts["a-b-1"], "A b");
        assert_eq!(texts["x-y"], "x y");
    }

    #[test]
    fn a_link_to_a_section_of_another_page_names_the_text_of_its_heading() {
        let titles = HashMap::from([("docs/b.md".to_string(), "Page B".to_string())]);
        let headings = HashMap::from([(
            "docs/b.md".to_string(),
            HashMap::from([("set-it-up".to_string(), "Set it up".to_string())]),
        )]);
        let context = Context {
            from: "docs/a.md",
            titles: &titles,
            conditions: false,
            headings: Some(&headings),
            tables: None,
            toc: None,
        };
        let out = render_in("[x](b.md#set-it-up) [y](b.md#gone)\n", Some(&context)).body;
        assert!(
            out.contains(
                "<ac:link ac:anchor=\"Set it up\"><ri:page ri:content-title=\"Page B\" />"
            ),
            "{out}"
        );
        assert!(out.contains("<ac:link ac:anchor=\"gone\">"), "{out}");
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
        let titled = render("> [!WARNING]\n> **Staff only**\n>\n> Text.\n");
        assert_eq!(
            titled,
            "<ac:structured-macro ac:name=\"note\"><ac:parameter ac:name=\"title\">Staff only</ac:parameter><ac:rich-text-body><p>Text.</p>\n</ac:rich-text-body></ac:structured-macro>\n"
        );
    }

    #[test]
    fn a_code_block_is_a_macro_with_its_language() {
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
    fn a_table_of_a_page_takes_the_widths_of_its_columns() {
        let titles = HashMap::new();
        let context = Context {
            from: "a.md",
            titles: &titles,
            conditions: false,
            headings: None,
            tables: Some(settings::Width::Full),
            toc: None,
        };
        let md = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let out = render_in(md, Some(&context)).body;
        assert!(out.starts_with("<table data-layout=\"center\" data-table-width=\"1800\"><colgroup><col style=\"width: 900.0px;\" /><col style=\"width: 900.0px;\" /></colgroup><tbody>\n<tr><th>a</th>"), "{out}");
        assert!(out.ends_with("</tbody></table>\n"), "{out}");
        assert!(render(md).starts_with("<table><tbody>\n"));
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
    fn a_fold_is_an_expand_macro() {
        let md = "<!-- site: widget fold title=\"A & B\" -->\n| a |\n|---|\n| 1 |\n\nAfter.\n<!-- site: end -->\n\nOut.\n";
        assert_eq!(
            render(md),
            "<ac:structured-macro ac:name=\"expand\"><ac:parameter ac:name=\"title\">A &amp; B</ac:parameter><ac:rich-text-body>\n<table><tbody>\n<tr><th>a</th></tr>\n<tr><td>1</td></tr>\n</tbody></table>\n<p>After.</p>\n</ac:rich-text-body></ac:structured-macro>\n<p>Out.</p>\n"
        );
        let nested = render(
            "<!-- site: widget fold title=\"t\" -->\n<!-- site: widget steps -->\n1. a\n<!-- site: end -->\n<!-- site: end -->\n",
        );
        assert!(
            nested.ends_with("</ol>\n</ac:rich-text-body></ac:structured-macro>\n"),
            "{nested}"
        );
    }

    #[test]
    fn a_widget_is_written_as_the_blocks_it_holds() {
        let out = render("<!-- site: widget tabs -->\n### A\n\ntext\n<!-- site: end -->\n");
        assert!(out.contains("<h3>A</h3>\n<p>text</p>\n"));
        assert!(!out.contains("site"));
    }

    #[test]
    fn a_target_is_resolved_from_the_document() {
        assert_eq!(resolve("docs/a.md", "b.md#x").as_deref(), Some("docs/b.md"));
        assert_eq!(resolve("docs/a.md", "../c/d.md").as_deref(), Some("c/d.md"));
        assert_eq!(
            resolve("a.md", "./img/p.png?v=1").as_deref(),
            Some("img/p.png")
        );
        assert_eq!(resolve("a.md", "../out.md"), None);
    }

    #[test]
    fn a_link_to_a_page_of_the_site_names_the_page() {
        let titles = HashMap::from([("docs/b.md".to_string(), "Bee".to_string())]);
        let context = Context {
            from: "docs/a.md",
            titles: &titles,
            conditions: false,
            headings: None,
            tables: None,
            toc: None,
        };
        let out = render_in("[x](b.md) [y](c.md)\n", Some(&context)).body;
        assert!(out.contains("<ri:page ri:content-title=\"Bee\" /><ac:link-body>x</ac:link-body>"));
        assert!(out.contains(" y"));
        assert!(!out.contains("href"));
    }

    #[test]
    fn a_link_to_a_file_that_the_site_lacks_is_text_and_is_reported() {
        let titles = HashMap::new();
        let context = Context {
            from: "docs/a.md",
            titles: &titles,
            conditions: false,
            headings: None,
            tables: None,
            toc: None,
        };
        let out = render_in("[y](c.md) [z](https://e.org) [y](c.md)\n", Some(&context));
        assert_eq!(out.body, "<p>y <a href=\"https://e.org\">z</a> y</p>\n");
        assert_eq!(out.unresolved, ["c.md"]);
    }

    #[test]
    fn an_admitted_block_is_written_as_its_content_and_a_site_without_a_render_writes_none() {
        let titles = HashMap::new();
        let site = |conditions| Context {
            from: "docs/a.md",
            titles: &titles,
            conditions,
            headings: None,
            tables: None,
            toc: None,
        };
        let md =
            "Open\n\n<!-- site: if admin beta -->\n\nSecret\n\n<!-- site: end if -->\n\nAfter\n";
        let all = "<p>Open</p>\n<p>Secret</p>\n<p>After</p>\n";
        let out = render_in(md, Some(&site(true))).body;
        assert_eq!(out, all);
        assert!(!out.contains("ac:name=\"panel\""));
        assert_eq!(
            render_in(md, Some(&site(false))).body,
            "<p>Open</p>\n<p>After</p>\n"
        );
        assert_eq!(render(md), all, "outside a site, every block is written");
    }

    #[test]
    fn a_drawn_diagram_of_a_page_is_an_attachment_and_another_stays_code() {
        let titles = HashMap::new();
        let context = Context {
            from: "docs/flow.md",
            titles: &titles,
            conditions: false,
            headings: None,
            tables: None,
            toc: None,
        };
        let md = "```mermaid\nflowchart LR\n  A --> B\n```\n\n```mermaid\nnot a diagram\n```\n\n```dot\ndigraph { a -> b }\n```\n";
        let out = render_in(md, Some(&context));
        let names: Vec<&str> = out.diagrams.iter().map(|(n, _)| n.as_str()).collect();
        let first = format!(
            "diagram-{}.svg",
            &export::sha256(b"mermaid\nflowchart LR\n  A --> B\n")[..DIAGRAM_HASH]
        );
        assert_eq!(names.len(), 2);
        assert_eq!(names[0], first);
        assert!(names[1].starts_with("diagram-") && names[1] != first);
        assert!(out.diagrams[0].1.starts_with("<svg"));
        assert!(out.diagrams[0].1.contains("svg:root"));
        assert!(out.body.starts_with(
            &format!("<p><ac:image ac:alt=\"mermaid\"><ri:attachment ri:filename=\"{first}\" /></ac:image></p>\n")
        ));
        assert!(out.body.contains("<![CDATA[not a diagram]]>"));
        assert!(out.body.contains(&format!("ri:filename=\"{}\"", names[1])));
        assert!(out.images.is_empty());
        let alone = render(md);
        assert!(!alone.contains("ac:image"), "{alone}");
    }

    #[test]
    fn the_name_of_a_drawn_diagram_follows_its_text_alone() {
        let titles = HashMap::new();
        let at = |from| Context {
            from,
            titles: &titles,
            conditions: false,
            headings: None,
            tables: None,
            toc: None,
        };
        let flow = "```mermaid\nflowchart LR\n  A --> B\n```\n";
        let names = |md: &str, from| {
            render_in(md, Some(&at(from)))
                .diagrams
                .into_iter()
                .map(|(n, _)| n)
                .collect::<Vec<_>>()
        };
        let alone = names(flow, "docs/flow.md");
        assert_eq!(alone.len(), 1);
        assert_eq!(names(flow, "docs/01-renamed.md"), alone);
        let other = "```mermaid\nflowchart LR\n  C --> D\n```\n";
        let inserted = names(&format!("{other}\n{flow}"), "docs/flow.md");
        assert_eq!(inserted[1], alone[0], "a diagram put before keeps the name");
        assert_eq!(names(&format!("{flow}\n{flow}"), "docs/flow.md"), alone);
    }

    #[test]
    fn a_page_of_a_site_leaves_its_title_out_of_its_body() {
        let titles = HashMap::new();
        let context = Context {
            from: "docs/a.md",
            titles: &titles,
            conditions: false,
            headings: None,
            tables: None,
            toc: None,
        };
        let md = "# T\n\nText.\n\n# U\n";
        let page = render_in(md, Some(&context)).body;
        assert!(!page.contains("<h1>T</h1>"), "{page}");
        assert!(!page.contains("ac:name=\"anchor\""), "{page}");
        assert!(page.contains("<h1>U</h1>"), "{page}");
        assert!(render(md).contains("<h1>T</h1>"));
    }

    #[test]
    fn a_language_that_confluence_does_not_list_is_kept() {
        let out = render("```hcl\na = 1\n```\n\n```sh\nls\n```\n");
        assert!(out.contains("<ac:parameter ac:name=\"language\">hcl</ac:parameter>"));
        assert!(out.contains("<ac:parameter ac:name=\"language\">bash</ac:parameter>"));
    }

    #[test]
    fn a_br_tag_in_a_table_cell_breaks_the_line() {
        let out = render("| A |\n|---|\n| <b>x</b><br>y<BR/>z |\n");
        assert!(out.contains("y<br />z"), "{out}");
        assert!(out.contains("<br />y"), "{out}");
    }

    #[test]
    fn a_banner_links_the_path_of_the_source() {
        let out = note(
            None,
            &banner(
                "Page générée depuis {path}. Modifier la source, pas cette page.",
                "docs/a&b.md",
                "https://e.org/blob/docs/a%26b.md",
            ),
        );
        assert_eq!(
            out,
            "<ac:structured-macro ac:name=\"note\"><ac:rich-text-body><p>Page générée depuis <a href=\"https://e.org/blob/docs/a%26b.md\">docs/a&amp;b.md</a>. Modifier la source, pas cette page.</p></ac:rich-text-body></ac:structured-macro>\n"
        );
    }

    #[test]
    fn a_note_takes_its_title() {
        assert_eq!(
            note(Some("A & B"), "<p>x</p>"),
            "<ac:structured-macro ac:name=\"note\"><ac:parameter ac:name=\"title\">A &amp; B</ac:parameter><ac:rich-text-body><p>x</p></ac:rich-text-body></ac:structured-macro>\n"
        );
    }

    #[test]
    fn a_list_of_some_tasks_keeps_the_marker_as_text() {
        let out = render("- [x] a\n- b\n");
        assert_eq!(out, "<ul>\n<li>[x] a</li>\n<li>b</li>\n</ul>\n");
    }

    #[test]
    fn a_nested_list_has_its_own_mode() {
        let out = render("- a\n  - [ ] b\n  - [x] c\n");
        assert!(out.contains("<ac:task-list>"), "{out}");
        assert!(out.starts_with("<ul>\n<li>a"));
    }
}
