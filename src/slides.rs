//! A page cut into slides, with the header and the footer that the site gives each one.

use std::collections::BTreeMap;

use pulldown_cmark::{CowStr, Event, Tag, TagEnd};

use crate::narration::Speech;

/// What a slide shows around its content.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// The text above the content.
    pub header: Option<String>,
    /// The text under the content.
    pub footer: Option<String>,
    /// The classes added to the slide, for the style of a site to reach it.
    pub class: Option<String>,
}

impl Frame {
    /// The frame that an annotation writes with its `header`, `footer` and `class`.
    pub fn of(note: &crate::annotation::Annotation) -> Frame {
        Frame {
            header: note.get("header").map(str::to_string),
            footer: note.get("footer").map(str::to_string),
            class: note.get("class").map(str::to_string),
        }
    }

    /// Whether the frame sets nothing.
    pub fn is_empty(&self) -> bool {
        self.header.is_none() && self.footer.is_none() && self.class.is_none()
    }

    /// This frame, with the settings of `other` where it has them.
    fn over(&self, other: &Frame) -> Frame {
        Frame {
            header: other.header.clone().or_else(|| self.header.clone()),
            footer: other.footer.clone().or_else(|| self.footer.clone()),
            class: other.class.clone().or_else(|| self.class.clone()),
        }
    }
}

/// What the frames of a page are read from.
pub struct Context<'a> {
    /// The frame that the `page` annotation gives every slide.
    pub frame: &'a Frame,
    pub title: &'a str,
    pub updated: &'a str,
    /// The sound theme of the slides.
    pub sound: Option<&'a str>,
    /// The music of the presentation.
    pub music: Option<&'a str>,
    /// Whether the parts that a narration frames show only once it reaches them.
    pub reveal: bool,
    /// Gives the address of a clip that dkt records, by its id on the page.
    pub clip: Option<crate::narration::ClipHook<'a>>,
}

/// What a narration speaks, and the text that the presentation shows while it plays.
#[derive(Clone, Debug)]
pub struct Voice {
    pub speech: Speech,
    pub caption: Option<String>,
}

impl Voice {
    /// The voice with the address of the file it plays, recorded as `id` in `voices`.
    /// A clip that dkt records and that has no file gives no voice.
    fn resolve(
        self,
        id: String,
        clip: Option<crate::narration::ClipHook<'_>>,
        voices: &mut Vec<(String, Speech)>,
    ) -> Option<Voice> {
        voices.push((id.clone(), self.speech.clone()));
        let file = match &self.speech {
            Speech::File(file) => file.clone(),
            Speech::Text(_) => clip?(&id)?,
        };
        Some(Voice {
            speech: Speech::File(file),
            caption: self.caption,
        })
    }

    /// The address of the file that the voice plays, once resolved.
    fn file(&self) -> &str {
        match &self.speech {
            Speech::File(file) => file,
            Speech::Text(_) => "",
        }
    }
}

/// The slides of a page: their events, what does not hold, and what each slide speaks.
pub struct Cut<'a> {
    pub events: Vec<Event<'a>>,
    /// The words that no slide holds.
    pub problems: Vec<String>,
    /// What the slides speak, in order, each with the id of its clip.
    pub voices: Vec<(String, Speech)>,
}

/// A narration that comes after the one of the slide, the parts of the slide that it speaks of, and
/// the words that it marks inside them.
#[derive(Clone, Debug)]
pub struct Say {
    pub voice: Voice,
    pub focus: Vec<String>,
    pub mark: Vec<String>,
}

struct Slide<'a> {
    events: Vec<Event<'a>>,
    frame: Frame,
    narration: Option<Voice>,
    says: Vec<Say>,
}

/// A part of a slide that a narration frames: its first and last events, and what it says.
struct Unit {
    start: usize,
    end: usize,
    text: String,
    /// A list item or a table row takes the mark in its own tag, the others in a wrapper.
    own_tag: Option<&'static str>,
}

/// The paragraphs, headings, code blocks, list items and table rows of `events`, with their text.
/// A paragraph that fills a list item gives way to the item.
fn units(events: &[Event<'_>]) -> Vec<Unit> {
    let mut open: Vec<(usize, &'static str, String)> = Vec::new();
    let mut out = Vec::new();
    for (at, event) in events.iter().enumerate() {
        match event {
            Event::Start(tag) => {
                let kind = match tag {
                    Tag::Item => Some("li"),
                    Tag::TableRow => Some("tr"),
                    Tag::Paragraph
                        if open
                            .last()
                            .is_some_and(|(_, k, _)| matches!(*k, "li" | "quote")) =>
                    {
                        None
                    }
                    Tag::BlockQuote(_) => Some("quote"),
                    Tag::Paragraph | Tag::Heading { .. } | Tag::CodeBlock(_) => Some("block"),
                    _ => None,
                };
                if let Some(kind) = kind {
                    open.push((at, kind, String::new()));
                }
            }
            Event::End(end) => {
                let closes = matches!(
                    end,
                    TagEnd::Item
                        | TagEnd::TableRow
                        | TagEnd::CodeBlock
                        | TagEnd::Heading(_)
                        | TagEnd::BlockQuote(_)
                ) || (matches!(end, TagEnd::Paragraph)
                    && open.last().is_some_and(|(start, k, _)| {
                        *k == "block" && matches!(events[*start], Event::Start(Tag::Paragraph))
                    }));
                if closes && let Some((start, kind, text)) = open.pop() {
                    out.push(Unit {
                        start,
                        end: at,
                        text,
                        own_tag: (kind != "block" && kind != "quote").then_some(kind),
                    });
                }
            }
            Event::Text(t) | Event::Code(t) => {
                for (_, _, text) in &mut open {
                    text.push_str(t);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                for (_, _, text) in &mut open {
                    text.push(' ');
                }
            }
            _ => {}
        }
    }
    out
}

/// Writes `data-say` on the parts of a slide that the `says` name by their words.
/// A word that no part holds is a problem.
fn frame_says(
    events: &mut Vec<Event<'_>>,
    says: &[Say],
    number: usize,
    problems: &mut Vec<String>,
) {
    let parts = units(events);
    let mut marks: BTreeMap<usize, (usize, Option<&'static str>, Vec<usize>)> = BTreeMap::new();
    for (k, say) in says.iter().enumerate() {
        for word in &say.focus {
            let word = word.trim();
            let found = parts
                .iter()
                .filter(|u| u.text.contains(word))
                .min_by_key(|u| u.end - u.start);
            let Some(unit) = found else {
                problems.push(format!(
                    "slide {number}: the words '{word}' of a say are not on the slide"
                ));
                continue;
            };
            let entry = marks
                .entry(unit.start)
                .or_insert((unit.end, unit.own_tag, Vec::new()));
            if !entry.2.contains(&(k + 1)) {
                entry.2.push(k + 1);
            }
        }
    }
    for (start, (end, own_tag, ks)) in marks.into_iter().rev() {
        let list = ks
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        match own_tag {
            Some(tag) => {
                events[start] = Event::Html(CowStr::from(format!("<{tag} data-say=\"{list}\">")))
            }
            None => {
                events.insert(end + 1, html("</div>\n"));
                events.insert(
                    start,
                    Event::Html(CowStr::from(format!(
                        "<div class=\"slide-say\" data-say=\"{list}\">\n"
                    ))),
                );
            }
        }
    }
    for (k, say) in says.iter().enumerate() {
        for word in &say.mark {
            let word = word.trim();
            if !mark_word(events, word, k + 1) {
                problems.push(format!(
                    "slide {number}: the words '{word}' of a say are not in one text of the slide"
                ));
            }
        }
    }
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
/// `marks` give the frame of the slide that holds their place, and `narrations` its narration.
/// `says` add narrations to the slide, each framing the parts that hold its words.
/// A narration that dkt records takes the address that `context.clip` gives its id, and is left out
/// when it has none.
pub fn cut<'a>(
    body: Vec<Event<'a>>,
    cuts: &[(usize, bool)],
    marks: &[(usize, Frame)],
    narrations: &[(usize, Voice)],
    says: &[(usize, Say)],
    context: &Context<'_>,
) -> Cut<'a> {
    let mut problems = Vec::new();
    let mut slides = vec![Slide {
        events: Vec::new(),
        frame: Frame::default(),
        narration: None,
        says: Vec::new(),
    }];
    let mut notes = false;
    let mut strip = false;
    let mut quote = 0usize;
    // The frame that a mark gave, for the next event that is not a blank.
    let mut chosen: Option<Frame> = None;
    let mut spoken: Option<Voice> = None;
    let mut added: Vec<Say> = Vec::new();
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
                    frame: Frame::default(),
                    narration: None,
                    says: Vec::new(),
                });
            }
            if *rule {
                index += 1;
                continue;
            }
        }
        if let Some((_, frame)) = marks.iter().rev().find(|(at, _)| *at == index) {
            chosen = Some(frame.clone());
        }
        if let Some((_, file)) = narrations.iter().rev().find(|(at, _)| *at == index) {
            spoken = Some(file.clone());
        }
        added.extend(
            says.iter()
                .filter(|(at, _)| *at == index)
                .map(|(_, say)| say.clone()),
        );
        if (chosen.is_some() || spoken.is_some() || !added.is_empty())
            && !is_blank(event)
            && let Some(slide) = slides.last_mut()
        {
            if chosen.is_some() {
                slide.frame = chosen.take().unwrap_or_default();
            }
            if spoken.is_some() {
                slide.narration = spoken.take();
            }
            slide.says.append(&mut added);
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
    let mut voices = Vec::new();
    for (at, slide) in slides.iter_mut().enumerate() {
        let number = at + 1;
        let said = std::mem::take(&mut slide.says);
        // The words of every say are looked for, whether its voice has a file or not.
        frame_says(&mut slide.events.clone(), &said, number, &mut problems);
        slide.narration = slide
            .narration
            .take()
            .and_then(|voice| voice.resolve(format!("{number}-1"), context.clip, &mut voices));
        let mut kept = Vec::new();
        for (k, say) in said.into_iter().enumerate() {
            let id = format!("{number}-{}", k + 2);
            if let Some(voice) = say.voice.clone().resolve(id, context.clip, &mut voices) {
                kept.push(Say { voice, ..say });
            }
        }
        frame_says(&mut slide.events, &kept, number, &mut Vec::new());
        slide.says = kept;
    }
    let mut open = String::from("<div class=\"dkt-slides\"");
    if let Some(theme) = context.sound {
        open.push_str(&format!(" data-sound=\"{}\"", crate::escape::html(theme)));
    }
    if let Some(file) = context.music {
        open.push_str(&format!(" data-music=\"{}\"", crate::escape::html(file)));
    }
    if context.reveal {
        open.push_str(" data-reveal");
    }
    open.push_str(">\n");
    let mut out = vec![Event::Html(CowStr::from(open))];
    for (at, slide) in slides.into_iter().enumerate() {
        let frame = context.frame.over(&slide.frame);
        let mut class = String::from("slide");
        if at == 0 {
            class.push_str(" slide-cover");
        }
        if let Some(extra) = frame.class.as_deref().filter(|c| !c.is_empty()) {
            class.push(' ');
            class.push_str(extra);
        }
        let mut open = format!("<section class=\"{}\"", crate::escape::html(&class));
        if let Some(voice) = &slide.narration {
            open.push_str(&format!(
                " data-narration=\"{}\"",
                crate::escape::html(voice.file())
            ));
            if let Some(caption) = &voice.caption {
                open.push_str(&format!(
                    " data-caption=\"{}\"",
                    crate::escape::html(caption)
                ));
            }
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
        for (k, say) in slide.says.iter().enumerate() {
            let caption = say.voice.caption.as_deref().map_or_else(String::new, |c| {
                format!(" data-caption=\"{}\"", crate::escape::html(c))
            });
            out.push(Event::Html(CowStr::from(format!(
                "<span class=\"slide-voice\" data-voice=\"{}\" data-file=\"{}\"{caption} hidden></span>\n",
                k + 1,
                crate::escape::html(say.voice.file())
            ))));
        }
        out.extend(part("footer", &frame.footer));
        out.push(html("</section>\n"));
    }
    out.push(html("</div>\n"));
    Cut {
        events: out,
        problems,
        voices,
    }
}

/// Wraps the first text of `events` that holds `word` in a `mark` that the narration `k` lights.
/// The text before and after it stay as they are.
fn mark_word(events: &mut Vec<Event<'_>>, word: &str, k: usize) -> bool {
    let found = events.iter().position(|e| match e {
        Event::Text(t) => t.contains(word),
        _ => false,
    });
    let Some(at) = found else {
        return false;
    };
    let Event::Text(text) = &events[at] else {
        return false;
    };
    let text = text.to_string();
    let Some(from) = text.find(word) else {
        return false;
    };
    let (before, rest) = text.split_at(from);
    let (inside, after) = rest.split_at(word.len());
    let pieces = [
        Event::Text(CowStr::from(before.to_string())),
        Event::Html(CowStr::from(format!(
            "<mark class=\"slide-mark\" data-say=\"{k}\">"
        ))),
        Event::Text(CowStr::from(inside.to_string())),
        Event::Html(CowStr::from("</mark>")),
        Event::Text(CowStr::from(after.to_string())),
    ];
    events.splice(at..=at, pieces);
    true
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
