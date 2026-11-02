//! Markdown from the blocks of an AsciiDoc document.

use std::collections::HashMap;

use super::blocks::{Block, Item};
use super::inline::{Refs, inline, plain, substitute};
use crate::slug::github_anchor;

/// The mark of a hard break, until the text is converted.
const BREAK: char = '\u{1}';

/// The id that a title gets when it has none: `_` and its words, in lower case, joined by `_`.
fn generated_id(text: &str) -> String {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    format!("_{}", words.join("_"))
}

/// Calls `visit` on every block, the ones inside others included, in the order of the document.
fn walk<'a>(blocks: &'a [Block], visit: &mut dyn FnMut(&'a Block)) {
    for block in blocks {
        visit(block);
        match block {
            Block::Admonition { body, .. }
            | Block::Quote { body, .. }
            | Block::Boxed { body, .. }
            | Block::Group(body) => walk(body, visit),
            Block::Tabs(tabs) => tabs.iter().for_each(|(_, body)| walk(body, visit)),
            Block::List { items, .. } => items.iter().for_each(|i| walk(&i.blocks, visit)),
            Block::Defs(items) => items.iter().for_each(|(_, body)| walk(body, visit)),
            _ => {}
        }
    }
}

/// The anchors of the titles and the anchors written in the text, with the attributes in the
/// state they have where each title stands.
fn collect(blocks: &[Block]) -> HashMap<String, (String, String)> {
    let mut attrs: HashMap<String, String> = HashMap::new();
    let mut anchors = HashMap::new();
    let mut seen = HashMap::new();
    walk(blocks, &mut |block| match block {
        Block::Attr { name, value } => match value {
            Some(v) => {
                attrs.insert(name.clone(), v.clone());
            }
            None => {
                attrs.remove(name);
            }
        },
        Block::Heading { text, id, .. } => {
            let text = substitute(text, &attrs);
            let throwaway = Refs {
                attrs: attrs.clone(),
                ..Refs::default()
            };
            let shown = plain(&inline(&text, &throwaway));
            let anchor = github_anchor(&shown, &mut seen);
            anchors.insert(generated_id(&shown), (anchor.clone(), shown.clone()));
            if let Some(id) = id {
                anchors.insert(id.clone(), (anchor, shown));
            }
        }
        Block::Anchor(id) => {
            anchors.insert(id.clone(), (id.clone(), String::new()));
        }
        _ => {}
    });
    anchors
}

/// The Markdown of a document.
pub fn render(blocks: &[Block]) -> String {
    let mut refs = Refs {
        anchors: collect(blocks),
        ..Refs::default()
    };
    let body = blocks_md(blocks, &mut refs);
    let notes = refs.notes.borrow();
    if notes.is_empty() {
        return format!("{body}\n");
    }
    let defs: Vec<String> = notes
        .iter()
        .enumerate()
        .map(|(k, text)| format!("[^{}]: {text}", k + 1))
        .collect();
    format!("{body}\n\n{}\n", defs.join("\n"))
}

fn blocks_md(blocks: &[Block], refs: &mut Refs) -> String {
    let mut parts: Vec<String> = Vec::new();
    for block in blocks {
        let md = block_md(block, refs);
        if !md.is_empty() {
            parts.push(md);
        }
    }
    parts.join("\n\n")
}

/// A paragraph, its lines that end with ` +` as hard breaks.
fn paragraph(text: &str, refs: &Refs) -> String {
    let marked: Vec<String> = text
        .lines()
        .map(|line| match line.strip_suffix(" +") {
            Some(rest) => format!("{rest}{BREAK}"),
            None => line.to_string(),
        })
        .collect();
    inline(&marked.join("\n"), refs).replace(BREAK, "\\")
}

fn fence(lang: &str, lines: &[String]) -> String {
    let longest = lines
        .iter()
        .map(|l| l.chars().take_while(|c| *c == '`').count())
        .max()
        .unwrap_or(0);
    let ticks = "`".repeat(longest.max(2) + 1);
    format!("{ticks}{lang}\n{}\n{ticks}", lines.join("\n"))
}

fn quoted(text: &str) -> String {
    text.lines()
        .map(|l| {
            if l.is_empty() {
                ">".to_string()
            } else {
                format!("> {l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn indent_lines(text: &str, first: &str, rest: &str) -> String {
    let mut out = Vec::new();
    for (k, line) in text.lines().enumerate() {
        let pad = if k == 0 { first } else { rest };
        out.push(if line.is_empty() {
            pad.trim_end().to_string()
        } else {
            format!("{pad}{line}")
        });
    }
    out.join("\n")
}

fn item_md(item: &Item, refs: &mut Refs) -> String {
    let mark = match item.check {
        Some(true) => "[x] ",
        Some(false) => "[ ] ",
        None => "",
    };
    let mut text = format!("{mark}{}", paragraph(&item.text, refs));
    for block in &item.blocks {
        let md = block_md(block, refs);
        if md.is_empty() {
            continue;
        }
        text.push_str(if matches!(block, Block::List { .. }) {
            "\n"
        } else {
            "\n\n"
        });
        text.push_str(&md);
    }
    text
}

fn block_md(block: &Block, refs: &mut Refs) -> String {
    match block {
        Block::Attr { name, value } => {
            match value {
                Some(v) => {
                    refs.attrs.insert(name.clone(), v.clone());
                }
                None => {
                    refs.attrs.remove(name);
                }
            }
            String::new()
        }
        Block::Heading { level, text, .. } => {
            refs.level = *level;
            format!("{} {}", "#".repeat(*level), paragraph(text, refs))
        }
        Block::Tabs(tabs) => {
            if tabs.is_empty() {
                return String::new();
            }
            let hashes = "#".repeat((refs.level + 1).clamp(2, 6));
            let mut md = String::from("<!-- site: widget tabs -->\n\n");
            for (title, body) in tabs {
                md.push_str(&format!(
                    "{hashes} {}\n\n{}\n\n",
                    inline(title, refs),
                    blocks_md(body, refs)
                ));
            }
            md.push_str("<!-- site: end -->");
            md
        }
        Block::Para(text) => paragraph(text, refs),
        Block::Caption(text) => format!("**{}**", inline(text, refs)),
        Block::Anchor(id) => format!("<a id=\"{id}\"></a>"),
        Block::Code { lang, lines, subst } => {
            if *subst {
                let lines: Vec<String> = lines.iter().map(|l| substitute(l, &refs.attrs)).collect();
                fence(lang, &lines)
            } else {
                fence(lang, lines)
            }
        }
        Block::Html(lines) => lines.join("\n"),
        Block::Rule => "---".to_string(),
        Block::Verse(text) => text
            .lines()
            .map(|l| inline(l, refs))
            .collect::<Vec<_>>()
            .join("\\\n"),
        Block::Image { src, alt, title } => match title {
            Some(t) => format!("![{alt}]({src} \"{}\")", t.replace('"', "'")),
            None => format!("![{alt}]({src})"),
        },
        Block::Group(body) => blocks_md(body, refs),
        Block::Admonition { kind, body } => {
            let inner = blocks_md(body, refs);
            quoted(&format!("[!{kind}]\n{inner}"))
        }
        Block::Quote { body, by } => {
            let mut inner = blocks_md(body, refs);
            if let Some(by) = by {
                inner.push_str(&format!("\n\n-- {}", inline(by, refs)));
            }
            quoted(&inner)
        }
        Block::Boxed { title, body } => {
            let inner = blocks_md(body, refs);
            match title {
                Some(t) => quoted(&format!("**{}**\n\n{inner}", inline(t, refs))),
                None => quoted(&inner),
            }
        }
        Block::List {
            ordered,
            start,
            items,
        } => {
            let mut out = Vec::new();
            for (k, item) in items.iter().enumerate() {
                let marker = if *ordered {
                    format!("{}. ", start + k)
                } else {
                    "- ".to_string()
                };
                let pad = " ".repeat(marker.len());
                out.push(indent_lines(&item_md(item, refs), &marker, &pad));
            }
            out.join("\n")
        }
        Block::Defs(items) => {
            let mut out = Vec::new();
            for (term, body) in items {
                let term = format!("**{}**", inline(term, refs));
                let inner = blocks_md(body, refs);
                let single = !inner.is_empty() && !inner.contains('\n');
                let text = if inner.is_empty() {
                    term
                } else if single {
                    format!("{term}: {inner}")
                } else {
                    format!("{term}\n\n{inner}")
                };
                out.push(indent_lines(&text, "- ", "  "));
            }
            out.join("\n")
        }
        Block::Table {
            header,
            columns,
            rows,
        } => table(*header, *columns, rows, refs),
    }
}

/// A cell, on one line.
fn cell(text: &str, refs: &Refs) -> String {
    inline(text, refs)
        .replace('|', "\\|")
        .replace("\n\n", "<br><br>")
        .replace('\n', " ")
        .replace('\u{2}', "<br>")
}

fn table(header: bool, columns: usize, rows: &[Vec<String>], refs: &Refs) -> String {
    let line = |cells: Vec<String>| format!("| {} |", cells.join(" | "));
    let mut out = Vec::new();
    let mut body = rows.iter();
    let head: Vec<String> = if header {
        body.next()
            .map(|r| r.iter().map(|c| cell(c, refs)).collect())
            .unwrap_or_default()
    } else {
        vec![String::new(); columns]
    };
    out.push(line(head));
    out.push(line(vec!["---".to_string(); columns]));
    for row in body {
        out.push(line(row.iter().map(|c| cell(c, refs)).collect()));
    }
    out.join("\n")
}
