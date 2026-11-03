//! A page cut into slides, with the header and the footer that the site gives each one.

use std::collections::BTreeMap;

use pulldown_cmark::{CowStr, Event, Tag, TagEnd};
use serde::Deserialize;

/// What a slide shows around its content.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Frame {
    /// The text above the content.
    pub header: Option<String>,
    /// The text under the content.
    pub footer: Option<String>,
    /// The classes added to the slide, for the style of a site to reach it.
    pub class: Option<String>,
}

impl Frame {
    /// This frame, with the settings of `other` where it has them.
    fn over(&self, other: &Frame) -> Frame {
        Frame {
            header: other.header.clone().or_else(|| self.header.clone()),
            footer: other.footer.clone().or_else(|| self.footer.clone()),
            class: other.class.clone().or_else(|| self.class.clone()),
        }
    }
}

/// The `[slides]` table of the properties: the frame of every slide, of the first one, and of the
/// variants that a page or a slide chooses by name.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Slides {
    #[serde(flatten)]
    pub base: Frame,
    #[serde(default)]
    pub cover: Frame,
    #[serde(default)]
    pub variant: BTreeMap<String, Frame>,
}

/// What the frames of a page are read from.
pub struct Context<'a> {
    pub settings: &'a Slides,
    pub title: &'a str,
    pub updated: &'a str,
    /// The variant that the `page` annotation chooses for the slides that choose none.
    pub variant: Option<&'a str>,
}

struct Slide<'a> {
    events: Vec<Event<'a>>,
    variant: Option<String>,
}

fn text(template: &str, context: &Context<'_>, number: usize, total: usize) -> String {
    let filled = template
        .replace("{title}", context.title)
        .replace("{number}", &number.to_string())
        .replace("{total}", &total.to_string())
        .replace("{updated}", context.updated);
    crate::escape::html(&filled)
}

/// The body cut into slides where `cuts` say, each place being a thematic break to drop or not.
/// A block quote that starts with `Notes:` becomes the notes of its slide.
/// `marks` choose the variant of the slide that holds their place.
pub fn cut<'a>(
    body: Vec<Event<'a>>,
    cuts: &[(usize, bool)],
    marks: &[(usize, String)],
    context: &Context<'_>,
) -> Vec<Event<'a>> {
    let mut slides = vec![Slide {
        events: Vec::new(),
        variant: None,
    }];
    let mut notes = false;
    let mut strip = false;
    let mut quote = 0usize;
    // The variant that a mark gave, for the next event that is not a blank.
    let mut chosen: Option<String> = None;
    let mut index = 0;
    while index < body.len() {
        let event = &body[index];
        if let Some((_, rule)) = cuts.iter().find(|(at, _)| *at == index) {
            if slides
                .last()
                .is_some_and(|s| s.events.iter().any(|e| !is_blank(e)))
            {
                slides.push(Slide {
                    events: Vec::new(),
                    variant: None,
                });
            }
            if *rule {
                index += 1;
                continue;
            }
        }
        if let Some((_, name)) = marks.iter().rev().find(|(at, _)| *at == index) {
            chosen = Some(name.clone());
        }
        if chosen.is_some()
            && !is_blank(event)
            && let Some(slide) = slides.last_mut()
        {
            slide.variant = chosen.take();
        }
        let events = &mut slides.last_mut().expect("a slide").events;
        match event {
            Event::Start(Tag::BlockQuote(_)) => {
                quote += 1;
                let first = body.get(index + 2).and_then(|e| match e {
                    Event::Text(t) => Some(t.as_ref()),
                    _ => None,
                });
                if quote == 1 && first.is_some_and(|t| t.starts_with("Notes:")) {
                    notes = true;
                    strip = true;
                    events.push(html("<aside class=\"slide-notes\">\n"));
                } else {
                    events.push(event.clone());
                }
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                quote -= 1;
                if quote == 0 && notes {
                    notes = false;
                    events.push(html("</aside>\n"));
                } else {
                    events.push(event.clone());
                }
            }
            Event::Text(t) if strip => {
                strip = false;
                let rest = t.trim_start_matches("Notes:").trim_start();
                if !rest.is_empty() {
                    events.push(Event::Text(CowStr::from(rest.to_string())));
                }
            }
            _ => events.push(event.clone()),
        }
        index += 1;
    }
    if slides.last().is_some_and(|s| s.events.iter().all(is_blank)) && slides.len() > 1 {
        slides.pop();
    }
    let total = slides.len();
    let mut out = vec![html("<div class=\"dkt-slides\">\n")];
    for (at, slide) in slides.into_iter().enumerate() {
        let variant = slide.variant.as_deref().or(context.variant);
        let mut frame = context.settings.base.clone();
        if at == 0 {
            frame = frame.over(&context.settings.cover);
        }
        if let Some(chosen) = variant.and_then(|name| context.settings.variant.get(name)) {
            frame = frame.over(chosen);
        }
        let mut class = String::from("slide");
        if at == 0 {
            class.push_str(" slide-cover");
        }
        if let Some(extra) = frame.class.as_deref().filter(|c| !c.is_empty()) {
            class.push(' ');
            class.push_str(extra);
        }
        let mut open = format!("<section class=\"{}\"", crate::escape::html(&class));
        if let Some(name) = variant {
            open.push_str(&format!(" data-variant=\"{}\"", crate::escape::html(name)));
        }
        open.push_str(">\n");
        out.push(Event::Html(CowStr::from(open)));
        let part = |tag: &str, template: &Option<String>| {
            template.as_deref().filter(|t| !t.is_empty()).map(|t| {
                let line = text(t, context, at + 1, total);
                Event::Html(CowStr::from(format!(
                    "<{tag} class=\"slide-{}\">{line}</{tag}>\n",
                    if tag == "header" { "head" } else { "foot" }
                )))
            })
        };
        out.extend(part("header", &frame.header));
        out.push(html("<div class=\"slide-body\">\n"));
        out.extend(slide.events);
        out.push(html("</div>\n"));
        out.extend(part("footer", &frame.footer));
        out.push(html("</section>\n"));
    }
    out.push(html("</div>\n"));
    out
}

fn html(text: &'static str) -> Event<'static> {
    Event::Html(CowStr::from(text))
}

/// An event that shows nothing: the wrapper of an HTML block and a blank in it.
fn is_blank(event: &Event<'_>) -> bool {
    match event {
        Event::Html(t) => t.trim().is_empty(),
        Event::Start(Tag::HtmlBlock) | Event::End(TagEnd::HtmlBlock) => true,
        _ => false,
    }
}
