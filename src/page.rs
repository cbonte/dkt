//! The page a Markdown document makes: its HTML body, title, description and headings.
//!
//! The body is what pulldown-cmark writes, with two changes.
//! Every heading carries the anchor GitHub gives it, so a link written for GitHub holds.
//! A metadata block at the top of the document is left out.
//! An annotation takes effect: a `page` one sets the title, the description and the rest, and wins
//! over what the text gives. A `figure` one writes its figure, and a `replace` one writes it in
//! place of the blocks up to the next `end`.
//! An `if` one opens a `div` that names its conditions in `data-dkt-if`, closed at its `end if`.

use std::collections::HashMap;

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};

use crate::annotation::{self, Annotation, Kind};
use crate::parse::parser_options;
use crate::slug::github_anchor;

/// What a document makes as a page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// Text of the first level one heading.
    pub title: Option<String>,
    /// Text of the paragraph that directly follows the title.
    pub description: Option<String>,
    /// The body, as HTML.
    pub content: String,
    /// Every heading of the body, in order.
    pub headings: Vec<Heading>,
    /// Short title for a menu, from a `page` annotation.
    pub nav_title: Option<String>,
    /// The template that shows the page, from a `page` annotation.
    pub template: Option<String>,
    /// The data that a `page` annotation gives the template, by the name written after `data-`, a hyphen standing for a dot.
    pub data: std::collections::BTreeMap<String, String>,
    /// Position among its siblings, from a `page` annotation.
    pub weight: Option<i64>,
    /// The day the page was last changed, from a `page` annotation.
    pub updated: Option<String>,
    /// The day the page was last read end to end, from a `page` annotation.
    pub reviewed: Option<String>,
    /// True when a `page` annotation asks to leave the page out of the site.
    pub hidden: bool,
    /// True when a `page` annotation asks to leave the page out of the search.
    pub no_search: bool,
    /// True when a `page` annotation asks to present the page as slides.
    pub slides: bool,
    /// Whether the slides show the parts that a narration frames only once it reaches them.
    pub reveal: bool,
    /// True when a `page` annotation makes the index document of a folder a folder: a title and the
    /// pages below it, with no page of its own.
    pub folder: bool,
    /// The sound theme of the slides, from a `page` annotation.
    pub sound: Option<String>,
    /// The music of the presentation, from a `page` annotation.
    pub music: Option<String>,
    /// What the page asks for and does not hold, which stops the build of a site.
    pub problems: Vec<String>,
    /// The words that `alias` annotations give to sections, in order.
    pub aliases: Vec<Alias>,
    /// What a reader can finish in the widgets of the page: boxes, steps, quizzes and cards.
    pub widgets: Vec<WidgetInfo>,
    /// What the slides speak, in order, each with the id of its clip: `N-1` for the slide `N`, and
    /// `N-(K+1)` for its `K`-th `say`.
    pub voices: Vec<(String, crate::narration::Speech)>,
    /// The conditions that the `if` of a `page` annotation names.
    pub condition: Vec<String>,
    /// The labels that the `labels` of a `page` annotation names, for Confluence.
    pub labels: Vec<String>,
    /// The width that the `width` of a `page` annotation names, for Confluence.
    pub width: Option<String>,
    /// The addresses that the body cites, each with the conditions of the blocks around it.
    pub citations: Vec<(String, Vec<String>)>,
}

/// A widget that a reader can go through, with how many things there are to do in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetInfo {
    pub id: String,
    pub kind: String,
    pub total: usize,
    /// The conditions of the blocks around it, outer first.
    pub cond: Vec<String>,
}

/// The widgets of a page that a reader goes through, in order, with what each one holds.
fn inventory(events: &[Event<'_>]) -> Vec<WidgetInfo> {
    let mut found: Vec<WidgetInfo> = Vec::new();
    let mut position = 0;
    let mut depth = 0usize;
    let mut open = false;
    let mut blocks: Vec<Vec<String>> = Vec::new();
    for event in events {
        match event {
            Event::Html(html) => {
                if let Some(Ok(note)) = annotation::from_html(html) {
                    match note.kind {
                        Kind::If => blocks.push(names(&note)),
                        Kind::EndIf => {
                            blocks.pop();
                        }
                        Kind::Widget => {
                            position += 1;
                            let kind = note.get("widget").unwrap_or_default().to_string();
                            found.push(WidgetInfo {
                                id: note
                                    .get("id")
                                    .map_or_else(|| format!("w{position}"), str::to_string),
                                total: usize::from(kind == "quiz"),
                                kind,
                                cond: crate::conditions::joined(blocks.iter().map(Vec::as_slice)),
                            });
                            open = true;
                        }
                        Kind::End => open = false,
                        _ => {}
                    }
                }
            }
            Event::Start(Tag::List(_)) => depth += 1,
            Event::End(TagEnd::List(_)) => depth = depth.saturating_sub(1),
            Event::Start(Tag::Item) if open && depth == 1 => {
                if let Some(widget) = found.last_mut().filter(|w| w.kind == "steps") {
                    widget.total += 1;
                }
            }
            Event::TaskListMarker(_) if open => {
                if let Some(widget) = found.last_mut().filter(|w| w.kind == "checklist") {
                    widget.total += 1;
                }
            }
            Event::Start(Tag::TableRow) if open => {
                if let Some(widget) = found.last_mut().filter(|w| w.kind == "flashcards") {
                    widget.total += 1;
                }
            }
            _ => {}
        }
    }
    found.retain(|w| {
        w.total > 0 && ["checklist", "steps", "quiz", "flashcards"].contains(&w.kind.as_str())
    });
    found
}

/// The names that an `if` annotation lists.
fn names(note: &Annotation) -> Vec<String> {
    note.get("if")
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

/// Words that find a section in a search, from an `alias` annotation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias {
    /// The id of the heading the annotation was written under, or none before the first heading.
    pub anchor: Option<String>,
    pub words: String,
    /// The conditions of the blocks around the annotation, outer first.
    pub cond: Vec<String>,
}

/// A heading of a page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    pub id: String,
    pub text: String,
    /// Whether the heading names a tab of a `tabs` widget, which no menu of the page lists.
    pub tab: bool,
    /// The conditions of the blocks around the heading, outer first.
    pub cond: Vec<String>,
}

/// What becomes of a link to a page of the site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkFate {
    /// The link is written as it is.
    Keep,
    /// The page is removed at build: the link becomes its text alone.
    Drop,
    /// The page has conditions, space separated: the link is shown to the readers they name, and
    /// its text alone to the others.
    If(String),
}

/// Says what becomes of a link, from its target as written.
pub type Fate<'a> = &'a dyn Fn(&str) -> LinkFate;

/// Rewrites the target of a link or an image, or leaves it as written when it returns `None`.
pub type Rewrite<'a> = &'a dyn Fn(&str) -> Option<String>;

/// What a caller can change in the way a page is rendered.
#[derive(Clone, Copy, Default)]
pub struct Hooks<'a> {
    pub rewrite: Option<Rewrite<'a>>,
    /// Gives the address of a clip that dkt records, by its id on the page.
    pub clip: Option<crate::narration::ClipHook<'a>>,
    /// Says what becomes of a link to a page that has conditions or that is removed.
    pub fate: Option<Fate<'a>>,
    /// The levels that a table of contents tag lists, the defaults of `dkt toc` when none.
    pub toc: Option<&'a crate::toc::TocOptions>,
}

/// Plain text of the events of an inline run, with breaks as spaces.
fn plain_text(events: &[Event<'_>]) -> String {
    let mut out = String::new();
    for event in events {
        match event {
            Event::Text(t) | Event::Code(t) => out.push_str(t),
            Event::SoftBreak | Event::HardBreak => out.push(' '),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// True for a character that draws a line, a corner, a block or an arrow head in a text.
fn is_box(c: char) -> bool {
    ('\u{2500}'..='\u{25ff}').contains(&c)
}

/// True when the code block that starts at `from` holds characters that draw boxes.
fn draws_boxes(events: &[Event<'_>], from: usize) -> bool {
    events[from + 1..]
        .iter()
        .take_while(|e| !matches!(e, Event::End(TagEnd::CodeBlock)))
        .any(|e| matches!(e, Event::Text(t) if t.chars().any(is_box)))
}

/// Index of the first event from `from` on that satisfies `is_end`.
fn find_end(events: &[Event<'_>], from: usize, is_end: impl Fn(&Event<'_>) -> bool) -> usize {
    (from..events.len())
        .find(|&i| is_end(&events[i]))
        .unwrap_or(events.len() - 1)
}

fn target<'a>(dest: &CowStr<'a>, rewrite: Option<Rewrite<'_>>) -> CowStr<'a> {
    rewrite
        .and_then(|f| f(dest))
        .map(CowStr::from)
        .unwrap_or_else(|| dest.clone())
}

/// The figure of an annotation, with its images at the addresses that `rewrite` gives them.
fn figure_of(note: &annotation::Annotation, rewrite: Option<Rewrite<'_>>) -> Option<String> {
    let moved = |path: &str| target(&CowStr::from(path.to_string()), rewrite).to_string();
    note.with_images(moved(note.get("src")?), note.get("dark").map(moved))
        .figure()
}

/// The tag that opens a widget. The script of the theme builds the component from what it holds.
/// A widget with no `id` is named by its place on the page.
/// A carousel is cut into its slides here, so that the page scrolls them without the script.
fn widget_open(note: &Annotation, position: usize) -> String {
    let name = note.get("widget").unwrap_or_default();
    let id = note
        .get("id")
        .map(str::to_string)
        .unwrap_or_else(|| format!("w{position}"));
    let mut tag = format!("<div class=\"dkt-widget\" data-widget=\"{name}\" data-id=\"{id}\"");
    // What the annotation gives is checked, and the script reads it from the attributes.
    for (key, value) in &note.args {
        if !matches!(key.as_str(), "widget" | "id" | "show") {
            tag.push_str(&format!(" data-{key}=\"{}\"", crate::escape::html(value)));
        }
    }
    for flag in &note.flags {
        tag.push_str(&format!(" data-{flag}"));
    }
    if name != "carousel" {
        tag.push_str(">\n");
        return tag;
    }
    let shown = shown(note);
    tag.push_str(&format!(
        " data-show=\"{} {} {}\"",
        shown[0], shown[1], shown[2]
    ));
    tag.push_str(&format!(
        " style=\"--dkt-show:{};--dkt-show-m:{};--dkt-show-l:{}\">\n<div class=\"dkt-track\" tabindex=\"0\">\n<div class=\"dkt-slide\">\n",
        shown[0], shown[1], shown[2]
    ));
    tag
}

/// The tags that close a carousel: its slide, its track and the carousel.
const CAROUSEL_CLOSE: &str = "</div>\n</div>\n</div>\n";

/// The tag that opens a `fold` widget: a block that the reader opens, closed at first, with its
/// title as its header.
fn fold_open(note: &Annotation) -> String {
    let id = note
        .get("id")
        .map(|id| format!(" id=\"{}\"", crate::escape::html(id)))
        .unwrap_or_default();
    format!(
        "<details class=\"dkt-fold\"{id}>\n<summary>{}</summary>\n\n",
        crate::escape::html(note.get("title").unwrap_or_default())
    )
}

/// The figure, its image loaded on request when it comes after the slides that a carousel shows at once.
fn lazy_after(figure: String, carousel: Option<(usize, usize)>) -> String {
    match carousel {
        Some((slide, most)) if slide > most => figure.replace("<img ", "<img loading=\"lazy\" "),
        _ => figure,
    }
}

/// How many slides a carousel shows at the 3 widths of page: the count that each width gets, the
/// last one given standing for the widths after it.
fn shown(note: &Annotation) -> [usize; 3] {
    let given: Vec<usize> = note
        .get("show")
        .unwrap_or("1")
        .split_whitespace()
        .filter_map(|n| n.parse().ok())
        .collect();
    let at = |k: usize| given.get(k).or(given.last()).copied().unwrap_or(1);
    [at(0), at(1), at(2)]
}

/// Renders `md` as a page. `rewrite` sees the target of every link and image.
pub fn render(md: &str, rewrite: Option<Rewrite<'_>>) -> Page {
    render_with(
        md,
        &Hooks {
            rewrite,
            ..Hooks::default()
        },
    )
}

/// The addresses that a run of HTML cites: the values that start with `/` after a quote, a
/// parenthesis, a sign equal, a comma or a space.
pub fn urls_in(html: &str) -> Vec<String> {
    let bytes = html.as_bytes();
    let mut out = Vec::new();
    for (at, _) in html.match_indices('/') {
        let before = if at == 0 { b' ' } else { bytes[at - 1] };
        if !matches!(before, b'"' | b'\'' | b'(' | b'=' | b',' | b' ' | b'\n') {
            continue;
        }
        let rest = &html[at..];
        let end = rest
            .find(|c: char| c.is_whitespace() || "\"'()<>,?#".contains(c))
            .unwrap_or(rest.len());
        if end > 1 && !rest[1..].starts_with('/') {
            out.push(rest[..end].to_string());
        }
    }
    out
}

/// The addresses that an event of the body cites.
fn cited(event: &Event<'_>) -> Vec<String> {
    match event {
        Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
            let url = dest_url.split(['?', '#']).next().unwrap_or_default();
            vec![url.to_string()]
        }
        Event::Html(html) | Event::InlineHtml(html) => urls_in(html),
        _ => Vec::new(),
    }
}

/// The events of the inline run of a link with conditions: the link for the readers its
/// conditions name, then its text alone for the others.
fn conditional_link<'a>(
    dest: &str,
    title: &str,
    names: &str,
    inner: &[Event<'a>],
    rewrite: Option<Rewrite<'_>>,
) -> Vec<Event<'a>> {
    let inner: Vec<Event<'a>> = inner
        .iter()
        .map(|e| match e {
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => Event::Start(Tag::Image {
                link_type: *link_type,
                dest_url: target(dest_url, rewrite),
                title: title.clone(),
                id: id.clone(),
            }),
            other => other.clone(),
        })
        .collect();
    let names = crate::escape::html(names);
    let title = if title.is_empty() {
        String::new()
    } else {
        format!(" title=\"{}\"", crate::escape::html(title))
    };
    let mut out = vec![Event::InlineHtml(CowStr::from(format!(
        "<a href=\"{}\"{title} data-dkt-if=\"{names}\">",
        crate::escape::html(dest)
    )))];
    out.extend(inner.iter().cloned());
    out.push(Event::InlineHtml(CowStr::from(format!(
        "</a><span data-dkt-unless=\"{names}\">"
    ))));
    out.extend(inner);
    out.push(Event::InlineHtml(CowStr::from("</span>")));
    out
}

/// The events of a heading that holds a link, each link to a removed page as its text alone and
/// each link to a page with conditions as a pair.
fn heading_links<'a>(events: &[Event<'a>], hooks: &Hooks<'_>) -> Vec<Event<'a>> {
    let Some(fate) = hooks.fate else {
        return events.to_vec();
    };
    let mut out = Vec::with_capacity(events.len());
    let mut i = 0;
    while i < events.len() {
        if let Event::Start(Tag::Link {
            dest_url, title, ..
        }) = &events[i]
        {
            let end = find_end(events, i + 1, |e| matches!(e, Event::End(TagEnd::Link)));
            match fate(dest_url) {
                LinkFate::Keep => {}
                LinkFate::Drop => {
                    out.extend(events[i + 1..end].iter().cloned());
                    i = end + 1;
                    continue;
                }
                LinkFate::If(names) => {
                    let dest = target(dest_url, hooks.rewrite);
                    out.extend(conditional_link(
                        &dest,
                        title,
                        &names,
                        &events[i + 1..end],
                        hooks.rewrite,
                    ));
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push(events[i].clone());
        i += 1;
    }
    out
}

/// Renders `md` as a page, with the changes the hooks ask for.
pub fn render_with(md: &str, hooks: &Hooks<'_>) -> Page {
    let rewrite = hooks.rewrite;
    let defaults = crate::toc::TocOptions::default();
    let md = crate::toc::expand(md, hooks.toc.unwrap_or(&defaults));
    let events: Vec<Event<'_>> =
        Parser::new_ext(&md, parser_options() | Options::ENABLE_MATH).collect();
    let mut page = Page {
        widgets: inventory(&events),
        ..Page::default()
    };
    let mut body: Vec<Event<'_>> = Vec::with_capacity(events.len());
    let mut seen = HashMap::new();
    let mut page_notes = Vec::new();
    let mut under: Option<String> = None;
    let mut widgets = 0;
    // The carousel that is open, with the number of its slides and the most it shows at once.
    let mut carousel: Option<(usize, usize)> = None;
    let mut open_widgets = 0;
    // The tag that closes each open widget, the innermost last.
    let mut closers: Vec<&'static str> = Vec::new();
    // The `tabs` widgets that are open: how deep each one is, and where its headings start.
    let mut tabs_open: Vec<(usize, usize)> = Vec::new();
    // Where a slide may end: a place in the body, and whether a thematic break sits there.
    let mut cuts: Vec<(usize, bool)> = Vec::new();
    // The slides that give a frame: a place in the body and the frame.
    let mut marks: Vec<(usize, crate::slides::Frame)> = Vec::new();
    let mut narrations: Vec<(usize, crate::slides::Voice)> = Vec::new();
    let mut says: Vec<(usize, crate::slides::Say)> = Vec::new();
    // The names of the conditional blocks that are open, outer first.
    let mut blocks: Vec<Vec<String>> = Vec::new();
    // The ends of the links to removed pages, which are left out.
    let mut skip_ends: Vec<usize> = Vec::new();
    // The place in the body from which the events have the conditions of the blocks open there.
    let mut spans: Vec<(usize, Vec<String>)> = Vec::new();
    let mut i = 0;
    while i < events.len() {
        let open = crate::conditions::joined(blocks.iter().map(Vec::as_slice));
        if spans.last().is_none_or(|(_, m)| *m != open) {
            spans.push((body.len(), open));
        }
        match &events[i] {
            Event::Start(Tag::MetadataBlock(_)) => {
                i = find_end(&events, i, |e| {
                    matches!(e, Event::End(TagEnd::MetadataBlock(_)))
                }) + 1;
            }
            Event::Start(Tag::Heading {
                level,
                classes,
                attrs,
                ..
            }) => {
                let end = find_end(&events, i + 1, |e| {
                    matches!(e, Event::End(TagEnd::Heading(_)))
                });
                let text = plain_text(&events[i + 1..end]);
                let id = github_anchor(&text, &mut seen);
                let level_number = *level as u8;
                if level_number == 2 && open_widgets == 0 {
                    cuts.push((body.len(), false));
                }
                body.push(Event::Start(Tag::Heading {
                    level: *level,
                    id: Some(CowStr::from(id.clone())),
                    classes: classes.clone(),
                    attrs: attrs.clone(),
                }));
                // A heading below the title is a link to itself, unless it holds a link already.
                let linked = events[i + 1..end]
                    .iter()
                    .any(|e| matches!(e, Event::Start(Tag::Link { .. })));
                if level_number >= 2 && !linked {
                    body.push(Event::Start(Tag::Link {
                        link_type: pulldown_cmark::LinkType::Inline,
                        dest_url: CowStr::from(format!("#{id}")),
                        title: CowStr::from(""),
                        id: CowStr::from(""),
                    }));
                    body.extend(events[i + 1..end].iter().cloned());
                    body.push(Event::End(TagEnd::Link));
                    body.push(events[end].clone());
                } else {
                    body.extend(heading_links(&events[i + 1..end], hooks));
                    body.push(events[end].clone());
                }
                if level_number == 1 && page.title.is_none() {
                    page.title = Some(text.clone());
                    if matches!(events.get(end + 1), Some(Event::Start(Tag::Paragraph))) {
                        let stop = find_end(&events, end + 2, |e| {
                            matches!(e, Event::End(TagEnd::Paragraph))
                        });
                        page.description = Some(plain_text(&events[end + 2..stop]));
                    }
                }
                under = Some(id.clone());
                page.headings.push(Heading {
                    level: level_number,
                    id,
                    text,
                    tab: false,
                    cond: crate::conditions::joined(blocks.iter().map(Vec::as_slice)),
                });
                i = end + 1;
            }
            // The mark of a block removed at build leaves nothing.
            Event::Html(html) if html.trim() == crate::conditions::REMOVED => {
                i += 1;
            }
            Event::Html(html) if annotation::from_html(html).is_some() => {
                i += 1;
                // The addresses that an annotation names, such as the audio of a slide, are cited
                // under the blocks open where it stands.
                let open = crate::conditions::joined(blocks.iter().map(Vec::as_slice));
                page.citations
                    .extend(urls_in(html).into_iter().map(|url| (url, open.clone())));
                let Some(Ok(note)) = annotation::from_html(html) else {
                    body.push(Event::Html(html.clone()));
                    continue;
                };
                match note.kind {
                    Kind::Page => {
                        page_notes.push(note);
                    }
                    Kind::If => {
                        let list = names(&note);
                        body.push(Event::Html(CowStr::from(format!(
                            "<div data-dkt-if=\"{}\">\n",
                            crate::escape::html(&list.join(" "))
                        ))));
                        blocks.push(list);
                    }
                    Kind::EndIf => {
                        if blocks.pop().is_some() {
                            body.push(Event::Html(CowStr::from("</div>\n")));
                        }
                    }
                    Kind::Figure => {
                        if let Some(figure) = figure_of(&note, rewrite) {
                            body.push(Event::Html(CowStr::from(lazy_after(figure, carousel))));
                        }
                    }
                    Kind::Replace => {
                        let end = (i..events.len()).find(|&j| {
                            matches!(&events[j], Event::Html(h)
                                if matches!(annotation::from_html(h), Some(Ok(n)) if n.kind == Kind::End))
                        });
                        if let Some(figure) = figure_of(&note, rewrite) {
                            body.push(Event::Html(CowStr::from(figure)));
                        }
                        if let Some(end) = end {
                            i = end + 1;
                        }
                    }
                    Kind::Widget => {
                        widgets += 1;
                        open_widgets += 1;
                        if note.get("widget") == Some("tabs") {
                            tabs_open.push((open_widgets, page.headings.len()));
                        }
                        if note.get("widget") == Some("carousel") {
                            let most = shown(&note).into_iter().max().unwrap_or(1);
                            carousel = Some((1, most));
                        }
                        if note.get("widget") == Some("fold") {
                            body.push(Event::Html(CowStr::from(fold_open(&note))));
                            closers.push("</details>\n");
                        } else {
                            body.push(Event::Html(CowStr::from(widget_open(&note, widgets))));
                            closers.push(if note.get("widget") == Some("carousel") {
                                CAROUSEL_CLOSE
                            } else {
                                "</div>\n"
                            });
                        }
                    }
                    Kind::End => {
                        // The shallowest headings of a `tabs` widget are its tabs.
                        if let Some(&(depth, from)) = tabs_open.last()
                            && depth == open_widgets
                        {
                            tabs_open.pop();
                            let tabs = &mut page.headings[from..];
                            if let Some(shallowest) = tabs.iter().map(|h| h.level).min() {
                                for h in tabs.iter_mut().filter(|h| h.level == shallowest) {
                                    h.tab = true;
                                }
                            }
                        }
                        if let Some(close) = closers.pop() {
                            open_widgets -= 1;
                            if close == CAROUSEL_CLOSE {
                                carousel = None;
                            }
                            body.push(Event::Html(CowStr::from(close)));
                        }
                    }
                    // What a step of a scene lights is read by the site before the page.
                    Kind::Light => {}
                    Kind::Slide => {
                        let frame = crate::slides::Frame::of(&note);
                        if !frame.is_empty() {
                            marks.push((body.len(), frame));
                        }
                        if let Some(speech) = note.speech() {
                            narrations.push((
                                body.len(),
                                crate::slides::Voice {
                                    speech,
                                    caption: note.get("caption").map(str::to_string),
                                },
                            ));
                        }
                    }
                    Kind::Say => {
                        if let Some(speech) = note.speech() {
                            let focus = note
                                .get("focus")
                                .map(|words| {
                                    words.split('|').map(|w| w.trim().to_string()).collect()
                                })
                                .unwrap_or_default();
                            says.push((
                                body.len(),
                                crate::slides::Say {
                                    voice: crate::slides::Voice {
                                        speech,
                                        caption: note.get("caption").map(str::to_string),
                                    },
                                    focus,
                                    mark: note
                                        .get("mark")
                                        .map(|words| {
                                            words.split('|').map(|w| w.trim().to_string()).collect()
                                        })
                                        .unwrap_or_default(),
                                },
                            ));
                        }
                    }
                    Kind::Alias => {
                        if let Some(words) = note.get("words") {
                            page.aliases.push(Alias {
                                anchor: under.clone(),
                                words: words.trim().to_string(),
                                cond: crate::conditions::joined(blocks.iter().map(Vec::as_slice)),
                            });
                        }
                    }
                }
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info.split_whitespace().next() == Some("diagram") =>
            {
                let end = find_end(&events, i + 1, |e| {
                    matches!(e, Event::End(TagEnd::CodeBlock))
                });
                let text: String = events[i + 1..end]
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(t) => Some(t.as_ref()),
                        _ => None,
                    })
                    .collect();
                body.push(Event::Html(CowStr::from(crate::diagram::to_svg(&text))));
                i = end + 1;
            }
            // A block of the documentation of HAProxy has its brackets and its comments coloured.
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info
                    .split_whitespace()
                    .next()
                    .is_some_and(|lang| crate::haproxy::colour::runs(lang, "").is_some()) =>
            {
                let end = find_end(&events, i + 1, |e| {
                    matches!(e, Event::End(TagEnd::CodeBlock))
                });
                let text: String = events[i + 1..end]
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(t) => Some(t.as_ref()),
                        _ => None,
                    })
                    .collect();
                let lang = info.split_whitespace().next().unwrap_or_default();
                body.push(Event::Html(CowStr::from(coloured_block(lang, &text))));
                i = end + 1;
            }
            // A thematic break cuts the slides of a carousel.
            Event::Rule if carousel.is_some() => {
                if let Some((slide, _)) = carousel.as_mut() {
                    *slide += 1;
                }
                body.push(Event::Html(CowStr::from(
                    "</div>\n<div class=\"dkt-slide\">\n",
                )));
                i += 1;
            }
            Event::Rule if open_widgets == 0 => {
                cuts.push((body.len(), true));
                body.push(Event::Rule);
                i += 1;
            }
            // Text with the escape sequences of a terminal keeps its colours.
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info.split_whitespace().next() == Some("ansi") =>
            {
                let end = find_end(&events, i + 1, |e| {
                    matches!(e, Event::End(TagEnd::CodeBlock))
                });
                let text: String = events[i + 1..end]
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(t) => Some(t.as_ref()),
                        _ => None,
                    })
                    .collect();
                let class = if text.chars().any(is_box) {
                    "ansi box"
                } else {
                    "ansi"
                };
                body.push(Event::Html(CowStr::from(format!(
                    "<pre class=\"{class}\"><code class=\"language-ansi\">{}</code></pre>\n",
                    crate::ansi_html::to_html(&text)
                ))));
                i = end + 1;
            }
            // A formula is written as MathML, a `math` block on its own line.
            Event::InlineMath(t) => {
                body.push(Event::Html(CowStr::from(crate::math::mathml(t, false))));
                i += 1;
            }
            Event::DisplayMath(t) => {
                body.push(Event::Html(CowStr::from(crate::math::mathml(t, true))));
                i += 1;
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info.split_whitespace().next() == Some("math") =>
            {
                let end = find_end(&events, i + 1, |e| {
                    matches!(e, Event::End(TagEnd::CodeBlock))
                });
                let text: String = events[i + 1..end]
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(t) => Some(t.as_ref()),
                        _ => None,
                    })
                    .collect();
                body.push(Event::Html(CowStr::from(format!(
                    "{}\n",
                    crate::math::mathml(&text, true)
                ))));
                i = end + 1;
            }
            // A Mermaid diagram is drawn as an SVG figure, as GitHub draws it, and so is a
            // Graphviz DOT graph. One that is not drawn stays a code block.
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if matches!(
                    info.split_whitespace().next(),
                    Some("mermaid" | "dot" | "graphviz" | "gv")
                ) =>
            {
                let end = find_end(&events, i + 1, |e| {
                    matches!(e, Event::End(TagEnd::CodeBlock))
                });
                let text: String = events[i + 1..end]
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(t) => Some(t.as_ref()),
                        _ => None,
                    })
                    .collect();
                let drawn = if info.split_whitespace().next() == Some("mermaid") {
                    crate::mermaid::svg(&text)
                } else {
                    crate::mermaid::svg_dot(&text)
                };
                match drawn {
                    Some(svg) => {
                        body.push(Event::Html(CowStr::from(format!(
                            "<figure class=\"diagram\">{svg}</figure>\n"
                        ))));
                        i = end + 1;
                    }
                    None => {
                        body.push(events[i].clone());
                        i += 1;
                    }
                }
            }
            // A block that draws with box characters is marked, so that a theme can close the gaps
            // between its lines.
            Event::Start(Tag::CodeBlock(kind)) if draws_boxes(&events, i) => {
                let end = find_end(&events, i + 1, |e| {
                    matches!(e, Event::End(TagEnd::CodeBlock))
                });
                let text: String = events[i + 1..end]
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(t) => Some(t.as_ref()),
                        _ => None,
                    })
                    .collect();
                let class = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .map(|lang| format!(" class=\"language-{}\"", crate::escape::html(lang)))
                        .unwrap_or_default(),
                    CodeBlockKind::Indented => String::new(),
                };
                body.push(Event::Html(CowStr::from(format!(
                    "<pre class=\"box\"><code{class}>{}</code></pre>\n",
                    crate::escape::html(&text)
                ))));
                i = end + 1;
            }
            // A table that is wider than the page scrolls inside its own box.
            Event::Start(Tag::Table(_)) => {
                body.push(Event::Html(CowStr::from("<div class=\"table-wrap\">")));
                body.push(events[i].clone());
                i += 1;
            }
            Event::End(TagEnd::Table) => {
                body.push(events[i].clone());
                body.push(Event::Html(CowStr::from("</div>\n")));
                i += 1;
            }
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) if hooks
                .fate
                .is_some_and(|fate| fate(dest_url) != LinkFate::Keep) =>
            {
                let end = find_end(&events, i + 1, |e| matches!(e, Event::End(TagEnd::Link)));
                let fate = hooks.fate.map(|f| f(dest_url)).unwrap_or(LinkFate::Keep);
                match fate {
                    LinkFate::If(names) => {
                        let dest = target(dest_url, rewrite);
                        body.extend(conditional_link(
                            &dest,
                            title,
                            &names,
                            &events[i + 1..end],
                            rewrite,
                        ));
                        i = end + 1;
                    }
                    _ => {
                        // A link to a removed page keeps its text, which the next events give.
                        skip_ends.push(end);
                        i += 1;
                    }
                }
            }
            Event::End(TagEnd::Link) if skip_ends.contains(&i) => {
                i += 1;
            }
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                body.push(Event::Start(Tag::Link {
                    link_type: *link_type,
                    dest_url: target(dest_url, rewrite),
                    title: title.clone(),
                    id: id.clone(),
                }));
                i += 1;
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                body.push(Event::Start(Tag::Image {
                    link_type: *link_type,
                    dest_url: target(dest_url, rewrite),
                    title: title.clone(),
                    id: id.clone(),
                }));
                i += 1;
            }
            other => {
                body.push(other.clone());
                i += 1;
            }
        }
    }
    let mut page_frame = crate::slides::Frame::default();
    for note in page_notes {
        if let Some(title) = note.get("title") {
            page.title = Some(title.to_string());
        }
        if let Some(description) = note.get("description") {
            page.description = Some(description.to_string());
        }
        if let Some(nav_title) = note.get("nav-title") {
            page.nav_title = Some(nav_title.to_string());
        }
        if let Some(template) = note.get("template") {
            page.template = Some(template.to_string());
        }
        for (key, value) in &note.args {
            if let Some(name) = key.strip_prefix("data-") {
                page.data.insert(name.replace('-', "."), value.clone());
            }
        }
        if let Some(weight) = note.get("weight") {
            page.weight = weight.parse().ok();
        }
        if let Some(updated) = note.get("updated") {
            page.updated = Some(updated.to_string());
        }
        if let Some(reviewed) = note.get("reviewed") {
            page.reviewed = Some(reviewed.to_string());
        }
        page.hidden |= note.has("hide");
        page.no_search |= note.has("no-search");
        page.slides |= note.has("slides");
        page.reveal |= note.has("reveal");
        page.folder |= note.has("folder");
        let frame = crate::slides::Frame::of(&note);
        if !frame.is_empty() {
            page_frame = frame;
        }
        if let Some(sound) = note.get("sound") {
            page.sound = Some(sound.to_string());
        }
        if let Some(music) = note.get("music") {
            page.music = Some(music.to_string());
        }
        page.condition =
            crate::conditions::joined([page.condition.as_slice(), names(&note).as_slice()]);
        if let Some(labels) = note.get("labels") {
            page.labels
                .extend(labels.split_whitespace().map(str::to_string));
        }
        if let Some(width) = note.get("width") {
            page.width = Some(width.to_string());
        }
    }
    drop(events);
    for (n, event) in body.iter().enumerate() {
        let at = spans.partition_point(|(start, _)| *start <= n);
        let cond = at.checked_sub(1).map(|k| &spans[k].1);
        for url in cited(event) {
            page.citations
                .push((url, cond.cloned().unwrap_or_default()));
        }
    }
    if page.slides {
        let cut = crate::slides::cut(
            body,
            &cuts,
            &marks,
            &narrations,
            &says,
            &crate::slides::Context {
                frame: &page_frame,
                title: page.title.as_deref().unwrap_or_default(),
                updated: page.updated.as_deref().unwrap_or_default(),
                sound: page.sound.as_deref(),
                music: page.music.as_deref(),
                reveal: page.reveal,
                clip: hooks.clip,
            },
        );
        body = cut.events;
        page.problems = cut.problems;
        page.voices = cut.voices;
    }
    html::push_html(
        &mut page.content,
        crate::alert::html_titles(body).into_iter(),
    );
    page
}

/// Whether a document holds nothing besides its first heading of level 1, its comments, its
/// metadata block and links.
/// A comment holds the annotations, which a reader does not see.
/// The links order the entries of the folder, alone or in a list, with nothing but spaces around
/// their text.
pub fn only_title_and_links(markdown: &str) -> bool {
    let mut titled = false;
    let mut inside = false;
    let mut metadata = false;
    let mut link = 0usize;
    for event in Parser::new_ext(markdown, parser_options()) {
        match event {
            Event::Start(Tag::MetadataBlock(_)) => metadata = true,
            Event::End(TagEnd::MetadataBlock(_)) => metadata = false,
            _ if metadata => {}
            Event::Start(Tag::Heading {
                level: pulldown_cmark::HeadingLevel::H1,
                ..
            }) if !titled => {
                titled = true;
                inside = true;
            }
            Event::End(TagEnd::Heading(pulldown_cmark::HeadingLevel::H1)) if inside => {
                inside = false
            }
            _ if inside => {}
            Event::Start(Tag::Link { .. }) => link += 1,
            Event::End(TagEnd::Link) => link = link.saturating_sub(1),
            _ if link > 0 => {}
            Event::Start(Tag::List(_) | Tag::Item | Tag::Paragraph)
            | Event::End(TagEnd::List(_) | TagEnd::Item | TagEnd::Paragraph)
            | Event::SoftBreak => {}
            Event::Text(text) if text.trim().is_empty() => {}
            Event::Start(Tag::HtmlBlock) | Event::End(TagEnd::HtmlBlock) => {}
            Event::Html(html) | Event::InlineHtml(html)
                if html.trim().is_empty() || annotation::comment(&html).is_some() => {}
            _ => return false,
        }
    }
    true
}

/// A code block of the documentation of HAProxy, each run of a line in a `span` of its class.
fn coloured_block(lang: &str, text: &str) -> String {
    let mut out = format!(
        "<pre><code class=\"language-{}\">",
        crate::escape::html(lang)
    );
    for line in text.lines() {
        for (kind, run) in crate::haproxy::colour::runs(lang, line).unwrap_or_default() {
            match kind.class() {
                "" => out.push_str(&crate::escape::html(run)),
                class => out.push_str(&format!(
                    "<span class=\"{class}\">{}</span>",
                    crate::escape::html(run)
                )),
            }
        }
        out.push('\n');
    }
    out.push_str("</code></pre>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_of_contents_tag_becomes_a_list_of_links() {
        let page = render("# T\n\n[TOC]\n\n## One\n\n### Deep\n", None);
        assert!(page.content.contains("<li><a href=\"#one\">One</a>"));
        assert!(page.content.contains("<li><a href=\"#deep\">Deep</a></li>"));
        assert!(!page.content.contains("[TOC]"));
    }

    #[test]
    fn a_folder_holds_its_title_its_comments_its_metadata_and_links_only() {
        let folder =
            "---\nkey: v\n---\n<!-- site: page folder -->\n<!-- a note -->\n\n# Poc & *Design*\n";
        assert!(only_title_and_links(folder));
        assert!(render(folder, None).folder);
        assert!(only_title_and_links(
            "# T\n\n- [2026](2026/)\n- [The *API*](api.md)\n\n[Old](old/)\n"
        ));
        assert!(!only_title_and_links(
            "<!-- site: page folder -->\n# T\n\nText.\n"
        ));
        assert!(!only_title_and_links("# T\n\n# Again\n"));
        assert!(!only_title_and_links("# T\n\n<div>shown</div>\n"));
        assert!(!only_title_and_links("# T\n\n- item\n"));
        assert!(!only_title_and_links("# T\n\n- [a](a.md), then b\n"));
        assert!(!render("# T\n", None).folder);
    }

    #[test]
    fn a_conditional_block_is_a_div_that_names_its_conditions() {
        let md = "# T\n\nOpen\n\n<!-- site: if a -->\n\n## Hidden\n\n<!-- site: alias words=w -->\n\n<!-- site: if b a -->\n\n<!-- site: widget quiz answer=1 -->\n\n- x\n\n<!-- site: end -->\n\n<!-- site: end if -->\n\n<!-- site: end if -->\n\n## After\n";
        let page = render(md, None);
        assert!(
            page.content
                .contains("<div data-dkt-if=\"a\">\n<h2 id=\"hidden\">"),
            "{}",
            page.content
        );
        assert!(page.content.contains("<div data-dkt-if=\"b a\">"));
        assert_eq!(
            page.content.matches("</div>").count(),
            3,
            "{}",
            page.content
        );
        let conds: Vec<&[String]> = page.headings.iter().map(|h| h.cond.as_slice()).collect();
        assert_eq!(conds, [&[][..], &["a".to_string()], &[]]);
        assert_eq!(page.aliases[0].cond, ["a"]);
        assert_eq!(page.widgets[0].cond, ["a", "b"]);
        let page = render("<!-- site: page if=\"a b\" -->\n\n# T\n", None);
        assert_eq!(page.condition, ["a", "b"]);
    }

    #[test]
    fn the_labels_of_a_page_annotation_are_kept_in_order() {
        let page = render(
            "<!-- site: page labels=\"pastry baking\" -->\n<!-- site: page labels=doc -->\n\n# T\n",
            None,
        );
        assert_eq!(page.labels, ["pastry", "baking", "doc"]);
        assert!(!page.content.contains("labels"));
    }

    #[test]
    fn the_width_of_a_page_annotation_is_kept_out_of_the_page() {
        let page = render("<!-- site: page width=\"full\" -->\n\n# T\n", None);
        assert_eq!(page.width.as_deref(), Some("full"));
        assert!(!page.content.contains("width"), "{}", page.content);
    }

    #[test]
    fn a_link_to_a_removed_page_is_its_text_and_to_a_page_with_conditions_a_pair() {
        let fate = |target: &str| match target {
            "gone.md" => LinkFate::Drop,
            "kept.md" => LinkFate::If("a b".to_string()),
            _ => LinkFate::Keep,
        };
        let rewrite = |target: &str| Some(format!("/s/{}/", target.trim_end_matches(".md")));
        let page = render_with(
            "# T\n\nSee [gone](gone.md), [kept *page*](kept.md \"K\") and [open](open.md).\n\n## [Head](gone.md)\n",
            &Hooks {
                rewrite: Some(&rewrite),
                fate: Some(&fate),
                ..Hooks::default()
            },
        );
        assert!(
            page.content.contains("<p>See gone, <a href=\"/s/kept/\" title=\"K\" data-dkt-if=\"a b\">kept <em>page</em></a><span data-dkt-unless=\"a b\">kept <em>page</em></span> and <a href=\"/s/open/\">open</a>.</p>"),
            "{}",
            page.content
        );
        assert!(
            page.content.contains("<h2 id=\"head\">Head</h2>"),
            "{}",
            page.content
        );
    }

    #[test]
    fn the_body_cites_its_files_with_the_conditions_around_them() {
        let md = "![a](/s/a.png)\n\n<!-- site: if x -->\n\n<img src=\"/s/b.png\">\n\n<!-- site: end if -->\n";
        let page = render(md, None);
        assert_eq!(
            page.citations,
            [
                ("/s/a.png".to_string(), Vec::new()),
                ("/s/b.png".to_string(), vec!["x".to_string()])
            ]
        );
    }

    #[test]
    fn an_annotation_cites_the_addresses_it_names() {
        let md = "<!-- site: page slides music=\"/s/pad.ogg?v=1\" -->\n\n# T\n\n<!-- site: if x -->\n\n<!-- site: figure src=\"/s/f.png\" -->\n\n<!-- site: end if -->\n";
        let page = render(md, None);
        let x = vec!["x".to_string()];
        assert!(
            page.citations
                .contains(&("/s/pad.ogg".to_string(), Vec::new())),
            "{:?}",
            page.citations
        );
        assert!(
            page.citations.contains(&("/s/f.png".to_string(), x)),
            "{:?}",
            page.citations
        );
    }

    #[test]
    fn a_block_of_haproxy_syntax_has_its_brackets_coloured() {
        let page = render(
            "```haproxy-syntax\nbind [<a>] x\n```\n\n```haproxy\nb # c\n```\n",
            None,
        );
        assert!(
            page.content
                .contains("<span class=\"hl-optional\">[</span>"),
            "{}",
            page.content
        );
        assert!(
            page.content
                .contains("<span class=\"hl-argument\">&lt;a&gt;</span>")
        );
        assert!(
            page.content
                .contains("b <span class=\"hl-comment\"># c</span>")
        );
    }

    #[test]
    fn a_fold_is_a_closed_details_block_with_its_title() {
        let md = "<!-- site: widget fold title=\"A & B\" id=f -->\n| a |\n|---|\n| 1 |\n\nAfter.\n<!-- site: end -->\n\nOut.\n";
        let page = render(md, None);
        assert!(
            page.content.starts_with(
                "<details class=\"dkt-fold\" id=\"f\">\n<summary>A &amp; B</summary>\n\n<div class=\"table-wrap\"><table>"
            ),
            "{}",
            page.content
        );
        assert!(
            page.content
                .contains("<p>After.</p>\n</details>\n<p>Out.</p>"),
            "{}",
            page.content
        );
        assert!(!page.content.contains("data-widget"));
    }

    #[test]
    fn the_headings_of_the_tabs_are_marked_and_the_others_are_not() {
        let md = "# Page\n\n## Before\n\n<!-- site: widget tabs id=t -->\n\n### One\n\ntext\n\n#### Deeper\n\n### Other\n\ntext\n\n<!-- site: end -->\n\n## After\n\n### Plain\n";
        let page = render(md, None);
        let flags: Vec<(&str, bool)> = page
            .headings
            .iter()
            .map(|h| (h.text.as_str(), h.tab))
            .collect();
        assert_eq!(
            flags,
            [
                ("Page", false),
                ("Before", false),
                ("One", true),
                ("Deeper", false),
                ("Other", true),
                ("After", false),
                ("Plain", false),
            ]
        );
    }

    #[test]
    fn a_page_with_slides_is_cut_at_its_headings_and_its_breaks() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\nIntro\n\n## One\n\ntext\n\n---\n\nmore\n\n> Notes: say it\n\n## Two\n\nend\n";
        let html = render(md, None).content;
        assert_eq!(html.matches("<section class=\"slide").count(), 4);
        assert!(html.contains("<aside class=\"slide-notes\">\n<p>say it</p>"));
        assert!(!html.contains("<hr"));
    }

    #[test]
    fn the_sound_theme_of_a_page_with_slides_is_written_on_its_slides() {
        let html = render(
            "<!-- site: page slides sound=soft -->\n\n# Talk\n\n## One\n",
            None,
        )
        .content;
        assert!(
            html.contains("<div class=\"dkt-slides\" data-sound=\"soft\">"),
            "{html}"
        );
        let html = render("<!-- site: page slides -->\n\n# Talk\n\n## One\n", None).content;
        assert!(html.contains("<div class=\"dkt-slides\">"));
    }

    #[test]
    fn the_music_and_the_narrations_of_slides_are_written_on_them() {
        let md = "<!-- site: page slides music=pad.ogg -->\n\n# Talk\n\n<!-- site: slide audio=a.mp3 -->\n\n## One\n\ntext\n\n## Two\n\n<!-- site: slide footer=quiet audio=b.mp3 -->\n\n## Three\n";
        let html = render(md, None).content;
        assert!(
            html.contains("<div class=\"dkt-slides\" data-music=\"pad.ogg\">"),
            "{html}"
        );
        assert!(html.contains("data-narration=\"a.mp3\""), "{html}");
        assert!(
            html.contains("<section class=\"slide\" data-narration=\"b.mp3\">"),
            "{html}"
        );
        assert_eq!(html.matches("data-narration").count(), 2, "{html}");
    }

    #[test]
    fn a_recorded_clip_plays_from_the_address_the_hook_gives_and_a_missing_one_is_silent() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\n<!-- site: slide narration caption=\"Hello.\" -->\n<!-- site: say narration=\"First the apple.\" focus=apple -->\n<!-- site: say narration=\"Then the pear.\" focus=pear -->\n\n## Fruit\n\n- an apple\n- a pear\n\n## Two\n\n<!-- site: slide audio=two.mp3 -->\n\ntext\n";
        let clip = |id: &str| (id != "2-2").then(|| format!("/n/talk-{id}.mp3?v=0"));
        let page = render_with(
            md,
            &Hooks {
                rewrite: None,
                clip: Some(&clip),
                fate: None,
                toc: None,
            },
        );
        let html = &page.content;
        assert!(page.problems.is_empty(), "{:?}", page.problems);
        assert!(
            html.contains("data-narration=\"/n/talk-2-1.mp3?v=0\" data-caption=\"Hello.\""),
            "{html}"
        );
        assert!(
            html.contains("data-voice=\"1\" data-file=\"/n/talk-2-3.mp3?v=0\""),
            "{html}"
        );
        assert!(!html.contains("talk-2-2"), "{html}");
        assert!(html.contains("<li data-say=\"1\">a pear"), "{html}");
        assert!(html.contains("data-narration=\"two.mp3\""), "{html}");
        let ids: Vec<&str> = page.voices.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["2-1", "2-2", "2-3", "3-1"]);
        let silent = render(md, None).content;
        assert_eq!(silent.matches("data-narration").count(), 1, "{silent}");
        assert!(!silent.contains("slide-voice"), "{silent}");
    }

    #[test]
    fn a_say_frames_the_parts_that_hold_its_words() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\n<!-- site: slide audio=a.mp3 -->\n<!-- site: say audio=b.mp3 focus=\"red apple|blue pear\" -->\n<!-- site: say audio=c.mp3 focus=\"green|a code line\" -->\n\n## Fruit\n\n- a red apple\n- a blue pear\n- a *green* plum\n\n```\na code line\n```\n";
        let page = render(md, None);
        let html = &page.content;
        assert!(page.problems.is_empty(), "{:?}", page.problems);
        assert!(html.contains("<li data-say=\"1\">a red apple"), "{html}");
        assert!(html.contains("<li data-say=\"1\">a blue pear"), "{html}");
        assert!(
            html.contains("<li data-say=\"2\">a <em>green</em> plum"),
            "{html}"
        );
        assert!(
            html.contains("<div class=\"slide-say\" data-say=\"2\">\n<pre>"),
            "{html}"
        );
        assert!(
            html.contains("data-voice=\"1\" data-file=\"b.mp3\" hidden"),
            "{html}"
        );
        assert!(
            html.contains("data-voice=\"2\" data-file=\"c.mp3\" hidden"),
            "{html}"
        );
    }

    #[test]
    fn a_say_marks_words_and_carries_a_caption() {
        let md = "<!-- site: page slides reveal -->\n\n# Talk\n\n<!-- site: slide audio=a.mp3 caption=\"Hello there\" -->\n<!-- site: say audio=b.mp3 caption=\"The key word\" mark=\"key word\" -->\n\n## One\n\nthe key word is here\n";
        let page = render(md, None);
        let html = &page.content;
        assert!(page.problems.is_empty(), "{:?}", page.problems);
        assert!(
            html.contains("<div class=\"dkt-slides\" data-reveal>"),
            "{html}"
        );
        assert!(html.contains("data-caption=\"Hello there\""), "{html}");
        assert!(
            html.contains("data-caption=\"The key word\" hidden"),
            "{html}"
        );
        assert!(
            html.contains("the <mark class=\"slide-mark\" data-say=\"1\">key word</mark> is here"),
            "{html}"
        );
    }

    #[test]
    fn a_mark_and_a_frame_on_the_same_part_keep_their_tags_whole() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\n<!-- site: say audio=b.mp3 focus=\"the key\" mark=\"key\" -->\n\n## One\n\nthe key word is here\n\n- an item\n";
        let page = render(md, None);
        let html = &page.content;
        assert!(page.problems.is_empty(), "{:?}", page.problems);
        assert!(
            html.contains("<div class=\"slide-say\" data-say=\"1\">\n<p>the <mark class=\"slide-mark\" data-say=\"1\">key</mark> word is here</p>\n</div>"),
            "{html}"
        );
    }

    #[test]
    fn a_marked_word_that_no_text_holds_is_a_problem() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\n<!-- site: say audio=b.mp3 mark=\"nothing here\" -->\n\n## One\n\ntext\n";
        let page = render(md, None);
        assert_eq!(page.problems.len(), 1, "{:?}", page.problems);
    }

    #[test]
    fn words_that_no_part_of_the_slide_holds_are_a_problem() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\n<!-- site: say audio=b.mp3 focus=\"absent words\" -->\n\n## One\n\ntext\n";
        let page = render(md, None);
        assert_eq!(page.problems.len(), 1, "{:?}", page.problems);
        assert!(page.problems[0].contains("absent words"));
    }

    #[test]
    fn a_page_without_the_flag_keeps_its_breaks() {
        let html = render("# Talk\n\n## One\n\n---\n\n> Notes: x\n", None).content;
        assert!(html.contains("<hr"));
        assert!(!html.contains("slide"));
    }

    #[test]
    fn a_heading_inside_a_widget_does_not_cut_a_slide() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\n<!-- site: widget tabs id=t -->\n\n## A\n\nx\n\n## B\n\ny\n\n<!-- site: end -->\n";
        let html = render(md, None).content;
        assert_eq!(html.matches("<section class=\"slide").count(), 1);
    }

    fn framed(md: &str) -> String {
        render(md, None).content
    }

    #[test]
    fn the_slides_get_the_header_and_the_footer_of_the_page() {
        let html = framed(
            "<!-- site: page slides header=\"{title}\" footer=\"{number} / {total}\" -->\n\n# Talk\n\n## One\n\nx\n",
        );
        assert!(html.contains("<section class=\"slide slide-cover\">\n<header"));
        assert!(html.contains("<header class=\"slide-head\">Talk</header>"));
        assert!(html.contains("<footer class=\"slide-foot\">1 / 2</footer>"));
        assert!(html.contains("<footer class=\"slide-foot\">2 / 2</footer>"));
    }

    #[test]
    fn a_slide_frames_itself_over_the_page() {
        let md = "<!-- site: page slides header=\"{title}\" footer=\"{number} / {total}\" -->\n\n<!-- site: slide header=\"\" class=big -->\n\n# Talk\n\n## One\n\nx\n\n<!-- site: slide footer=\"\" class=night -->\n\n## Two\n\ny\n";
        let html = framed(md);
        assert!(
            html.contains("<section class=\"slide slide-cover big\">\n<div"),
            "{html}"
        );
        assert!(
            html.contains("<footer class=\"slide-foot\">2 / 3</footer>"),
            "{html}"
        );
        assert!(
            html.contains("<section class=\"slide night\">\n<header"),
            "{html}"
        );
        assert!(!html.contains("slide-foot\">3 / 3"), "{html}");
    }
}
