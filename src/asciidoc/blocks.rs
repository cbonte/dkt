//! The blocks of an AsciiDoc document.

use std::collections::HashMap;

/// A block of the document.
#[derive(Debug, PartialEq, Eq)]
pub enum Block {
    /// A title, `=` for the document, `==` for a section.
    Heading {
        level: usize,
        text: String,
        id: Option<String>,
    },
    Para(String),
    /// Preformatted lines, with the language of a source block.
    Code {
        lang: String,
        lines: Vec<String>,
        /// Whether the attributes are replaced in the lines, by `subs="attributes"`.
        subst: bool,
    },
    List {
        ordered: bool,
        start: usize,
        items: Vec<Item>,
    },
    /// Terms, each with what defines it.
    Defs(Vec<(String, Vec<Block>)>),
    /// A note, a tip, an important, a warning or a caution.
    Admonition {
        kind: String,
        body: Vec<Block>,
    },
    Quote {
        body: Vec<Block>,
        by: Option<String>,
    },
    Verse(String),
    /// Tabs, each with its title and what it holds, from `[tabs]` on an example block.
    Tabs(Vec<(String, Vec<Block>)>),
    /// An example or a sidebar, with its title.
    Boxed {
        title: Option<String>,
        body: Vec<Block>,
    },
    Image {
        src: String,
        alt: String,
        title: Option<String>,
    },
    Table {
        header: bool,
        columns: usize,
        rows: Vec<Vec<String>>,
    },
    /// HTML that a passthrough carries.
    Html(Vec<String>),
    Rule,
    /// Blocks that stand together.
    Group(Vec<Block>),
    /// The title of a block, `.Title`, written before it.
    Caption(String),
    /// An anchor in front of a block that is not a title.
    Anchor(String),
    /// An attribute that the document sets, or unsets with `None`.
    Attr {
        name: String,
        value: Option<String>,
    },
}

/// An item of a list: its first lines, a mark of a task, and the blocks that belong to it.
#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    pub check: Option<bool>,
    pub text: String,
    pub blocks: Vec<Block>,
}

/// The attributes written before a block, `[source,rust]`, and its title.
#[derive(Default, Debug)]
struct Meta {
    positional: Vec<String>,
    named: HashMap<String, String>,
    id: Option<String>,
    options: Vec<String>,
    title: Option<String>,
}

impl Meta {
    fn style(&self) -> &str {
        self.positional.first().map_or("", String::as_str)
    }

    /// Whether the block asks for its attributes to be replaced, `subs="attributes"`.
    fn subs(&self) -> bool {
        self.named
            .get("subs")
            .is_some_and(|v| v.split([',', '+']).any(|s| s == "attributes" || s == "a"))
    }

    /// Whether the block holds a formula.
    fn math(&self) -> bool {
        matches!(self.style(), "stem" | "latexmath" | "asciimath")
    }

    fn option(&self, name: &str) -> bool {
        self.options.iter().any(|o| o == name)
    }

    /// Reads the text between the brackets of an attribute line.
    fn read(&mut self, inner: &str) {
        let mut parts: Vec<String> = Vec::new();
        let mut current = String::new();
        let mut quoted = false;
        for c in inner.chars() {
            match c {
                '"' => quoted = !quoted,
                ',' if !quoted => parts.push(std::mem::take(&mut current)),
                _ => current.push(c),
            }
        }
        parts.push(current);
        for (k, part) in parts.iter().enumerate() {
            let part = part.trim();
            if let Some((key, value)) = part.split_once('=')
                && key
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                && !key.is_empty()
            {
                match key {
                    "id" => self.id = Some(value.to_string()),
                    "options" | "opts" => self
                        .options
                        .extend(value.split(',').map(|o| o.trim().to_string())),
                    _ => {
                        self.named.insert(key.to_string(), value.to_string());
                    }
                }
            } else if k == 0 {
                // The shorthand of the first value: a style, then `#id`, `.role` and `%option`.
                let mut style = String::new();
                let mut kind = ' ';
                let mut token = String::new();
                let flush = |kind: char, token: &mut String, me: &mut Meta| {
                    if token.is_empty() {
                        return;
                    }
                    match kind {
                        '#' => me.id = Some(token.clone()),
                        '%' => me.options.push(token.clone()),
                        _ => {}
                    }
                    token.clear();
                };
                for c in part.chars() {
                    if matches!(c, '#' | '.' | '%') {
                        flush(kind, &mut token, self);
                        kind = c;
                    } else if kind == ' ' {
                        style.push(c);
                    } else {
                        token.push(c);
                    }
                }
                flush(kind, &mut token, self);
                self.positional.push(style);
            } else {
                self.positional.push(part.trim_matches('"').to_string());
            }
        }
    }
}

/// The kind of block that a delimiter opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Delim {
    Listing,
    Literal,
    Example,
    Sidebar,
    Quote,
    Pass,
    Comment,
    Open,
    Table(char),
}

/// The delimiter that `line` is, and nothing else.
fn delimiter(line: &str) -> Option<Delim> {
    let t = line.trim_end();
    if t == "--" {
        return Some(Delim::Open);
    }
    if let Some(rest) = ["|===", ",===", ":===", "!==="]
        .iter()
        .find_map(|d| t.strip_prefix(d))
        && rest.chars().all(|c| c == '=')
    {
        return Some(Delim::Table(t.chars().next()?));
    }
    let first = t.chars().next()?;
    if t.chars().count() < 4 || !t.chars().all(|c| c == first) {
        return None;
    }
    Some(match first {
        '-' => Delim::Listing,
        '.' => Delim::Literal,
        '=' => Delim::Example,
        '*' => Delim::Sidebar,
        '_' => Delim::Quote,
        '+' => Delim::Pass,
        '/' => Delim::Comment,
        _ => return None,
    })
}

/// The level and the text of a title line.
fn heading(line: &str) -> Option<(usize, String)> {
    let first = line.chars().next()?;
    if first != '=' && first != '#' {
        return None;
    }
    let level = line.chars().take_while(|&c| c == first).count();
    let rest = line[level..].strip_prefix(' ')?;
    if level > 6 {
        return None;
    }
    let text = rest.trim().trim_end_matches(first).trim_end();
    (!text.is_empty()).then(|| (level, text.to_string()))
}

/// The name and the value of an attribute entry, or the name that `:name!:` unsets.
fn attribute(line: &str) -> Option<(String, Option<String>)> {
    let rest = line.strip_prefix(':')?;
    let (name, value) = rest.split_once(':')?;
    let (name, unset) = match (name.strip_suffix('!'), name.strip_prefix('!')) {
        (Some(n), _) | (_, Some(n)) => (n, true),
        _ => (name, false),
    };
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    if !value.is_empty() && !value.starts_with(' ') {
        return None;
    }
    Some((name.to_string(), (!unset).then(|| value.trim().to_string())))
}

/// The id and the text of an anchor line, `[[id]]` or `[[id,text]]`.
fn anchor_line(line: &str) -> Option<String> {
    let inner = line.strip_prefix("[[")?.strip_suffix("]]")?;
    let id = inner.split(',').next()?.trim();
    (!id.is_empty() && !id.contains(char::is_whitespace)).then(|| id.to_string())
}

/// The text of a line of attributes, `[source,rust]`.
fn attribute_line(line: &str) -> Option<&str> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    (!inner.starts_with('[')).then_some(inner)
}

/// The marker of an item of a list: the kind, its key, and the text after it.
#[derive(Debug, PartialEq, Eq)]
struct Marker {
    ordered: bool,
    key: String,
    number: Option<usize>,
    text: String,
}

fn list_marker(line: &str) -> Option<Marker> {
    let t = line.trim_start();
    let run = |c: char| t.chars().take_while(|&x| x == c).count();
    for c in ['*', '-', '.'] {
        let n = run(c);
        if n == 0 || n > 5 || (c == '-' && n > 1) {
            continue;
        }
        let rest = t[n..].strip_prefix(' ')?;
        let ordered = c == '.';
        return Some(Marker {
            ordered,
            key: c.to_string().repeat(n),
            number: None,
            text: rest.trim().to_string(),
        });
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits > 0
        && let Some(rest) = t[digits..].strip_prefix(". ")
    {
        return Some(Marker {
            ordered: true,
            key: "1.".to_string(),
            number: t[..digits].parse().ok(),
            text: rest.trim().to_string(),
        });
    }
    None
}

/// The term, the marker and the text of an item of a description list.
fn def_marker(line: &str) -> Option<(String, String, String)> {
    let t = line.trim_end();
    if t.starts_with(char::is_whitespace) || t.starts_with(['[', '|', '/', '.']) {
        return None;
    }
    for marker in ["::::", ":::", "::", ";;"] {
        let mut from = 0;
        while let Some(at) = t[from..].find(marker) {
            let at = from + at;
            let after = &t[at + marker.len()..];
            if at > 0 && (after.is_empty() || after.starts_with(' ')) && !t[..at].ends_with(':') {
                let term = t[..at].trim();
                if !term.is_empty() && !term.contains("://") {
                    return Some((
                        term.to_string(),
                        marker.to_string(),
                        after.trim().to_string(),
                    ));
                }
            }
            from = at + marker.len();
        }
    }
    None
}

const ADMONITIONS: [&str; 5] = ["NOTE", "TIP", "IMPORTANT", "WARNING", "CAUTION"];

/// The name, the target and the text of a block macro such as `image::a.png[alt]`.
fn block_macro(line: &str) -> Option<(String, String, String)> {
    let t = line.trim_end();
    let (name, rest) = t.split_once("::")?;
    if name.is_empty() || !name.chars().all(char::is_alphanumeric) {
        return None;
    }
    let open = rest.find('[')?;
    let inner = rest[open + 1..].strip_suffix(']')?;
    Some((
        name.to_string(),
        rest[..open].to_string(),
        inner.to_string(),
    ))
}

/// Whether `line` ends a paragraph that it follows.
fn breaks_paragraph(line: &str) -> bool {
    line.trim().is_empty()
        || delimiter(line).is_some()
        || attribute_line(line.trim_end()).is_some()
        || anchor_line(line.trim_end()).is_some()
}

struct Parser<'a> {
    lines: &'a [String],
    at: usize,
}

/// Parses the lines of a document.
pub fn parse(lines: &[String]) -> Vec<Block> {
    let mut parser = Parser { lines, at: 0 };
    let mut blocks = parser.header();
    blocks.extend(parser.blocks(None));
    blocks
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.lines.get(self.at).map(String::as_str)
    }

    fn skip_blank(&mut self) {
        while self.peek().is_some_and(|l| l.trim().is_empty()) {
            self.at += 1;
        }
    }

    /// The title of the document and the lines that go with it, up to the first blank line.
    fn header(&mut self) -> Vec<Block> {
        let mut out = Vec::new();
        // Comments and attributes may stand before the title.
        let start = self.at;
        loop {
            self.skip_blank();
            match self.peek() {
                Some(l) if l.starts_with("//") && !l.starts_with("////") => self.at += 1,
                Some(l) if attribute(l.trim_end()).is_some() => {
                    let (name, value) = attribute(l.trim_end()).expect("checked");
                    out.push(Block::Attr { name, value });
                    self.at += 1;
                }
                _ => break,
            }
        }
        let title = self
            .peek()
            .and_then(|l| heading(l.trim_end()))
            .filter(|(level, _)| *level == 1);
        let Some((_, text)) = title else {
            self.at = start;
            return Vec::new();
        };
        self.at += 1;
        out.push(Block::Heading {
            level: 1,
            text,
            id: None,
        });
        while let Some(line) = self.peek() {
            let t = line.trim_end();
            if t.is_empty() {
                break;
            }
            if let Some((name, value)) = attribute(t) {
                out.push(Block::Attr { name, value });
            }
            self.at += 1;
        }
        out
    }

    /// The blocks up to the line `stop`, which is consumed, or up to the end.
    fn blocks(&mut self, stop: Option<&str>) -> Vec<Block> {
        let mut out = Vec::new();
        let mut meta = Meta::default();
        while let Some(line) = self.peek() {
            let t = line.trim_end();
            if stop == Some(t) {
                self.at += 1;
                break;
            }
            if t.is_empty() {
                self.at += 1;
                continue;
            }
            if self.comment(t) {
                continue;
            }
            if let Some((name, value)) = attribute(t) {
                out.push(Block::Attr { name, value });
                self.at += 1;
                continue;
            }
            if let Some(id) = anchor_line(t) {
                meta.id = Some(id);
                self.at += 1;
                continue;
            }
            if let Some(inner) = attribute_line(t) {
                meta.read(inner);
                self.at += 1;
                continue;
            }
            if let Some(title) = t.strip_prefix('.')
                && !title.starts_with(['.', ' '])
                && !title.is_empty()
            {
                meta.title = Some(title.trim().to_string());
                self.at += 1;
                continue;
            }
            if t == "+" {
                self.at += 1;
                continue;
            }
            let taken = std::mem::take(&mut meta);
            if let Some(block) = self.block(t, taken, &mut out) {
                out.push(block);
            }
        }
        out
    }

    /// Skips a comment, a line or a block, and tells whether there was one.
    fn comment(&mut self, t: &str) -> bool {
        if delimiter(t) == Some(Delim::Comment) {
            self.at += 1;
            while let Some(line) = self.peek() {
                self.at += 1;
                if line.trim_end() == t {
                    break;
                }
            }
            return true;
        }
        if t.starts_with("//") && !t.starts_with("///") {
            self.at += 1;
            return true;
        }
        false
    }

    /// One block, from the line `t` where it starts, with the attributes written before it.
    fn block(&mut self, t: &str, meta: Meta, out: &mut Vec<Block>) -> Option<Block> {
        if let Some((level, text)) = heading(t)
            && level >= 1
        {
            self.at += 1;
            return Some(Block::Heading {
                level,
                text,
                id: meta.id,
            });
        }
        if let Some(title) = &meta.title
            && !matches!(delimiter(t), Some(Delim::Example | Delim::Sidebar))
            && block_macro(t).is_none_or(|(name, ..)| name != "image")
        {
            out.push(Block::Caption(title.clone()));
        }
        if let Some(id) = &meta.id {
            out.push(Block::Anchor(id.clone()));
        }
        if let Some(delim) = delimiter(t) {
            self.at += 1;
            return self.delimited(delim, t, &meta);
        }
        if matches!(t, "'''" | "---" | "***" | "- - -" | "* * *") {
            self.at += 1;
            return Some(Block::Rule);
        }
        if t == "<<<" {
            self.at += 1;
            return None;
        }
        if let Some((name, target, text)) = block_macro(t) {
            self.at += 1;
            return match name.as_str() {
                "image" => {
                    let mut parts = text.split(',');
                    let alt = parts.next().unwrap_or("").trim().to_string();
                    let alt = if alt.is_empty() {
                        super::inline::stem(&target)
                    } else {
                        alt
                    };
                    Some(Block::Image {
                        src: target,
                        alt,
                        title: meta.title,
                    })
                }
                "toc" => None,
                "video" | "audio" => {
                    let url = if text.contains("youtube") {
                        format!("https://www.youtube.com/watch?v={target}")
                    } else if text.contains("vimeo") {
                        format!("https://vimeo.com/{target}")
                    } else {
                        target.clone()
                    };
                    Some(Block::Html(vec![format!("[{name}]({url})")]))
                }
                _ => Some(Block::Para(t.to_string())),
            };
        }
        if line_is_indented(t, self.peek()) {
            return Some(self.literal_paragraph());
        }
        if list_marker(t).is_some() {
            return Some(self.list(&meta));
        }
        if def_marker(t).is_some() {
            return Some(self.defs());
        }
        Some(self.paragraph(&meta))
    }

    /// The lines of a paragraph, up to what ends it.
    fn paragraph_lines(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        while let Some(line) = self.peek() {
            if !lines.is_empty() && breaks_paragraph(line) {
                break;
            }
            if line.trim().is_empty() {
                break;
            }
            if !lines.is_empty() && line.trim_end() == "+" {
                break;
            }
            lines.push(line.trim_end().to_string());
            self.at += 1;
        }
        lines
    }

    fn paragraph(&mut self, meta: &Meta) -> Block {
        let lines = self.paragraph_lines();
        let style = meta.style();
        match style {
            "source" | "listing" | "literal" => {
                let lang = if style == "source" {
                    meta.positional.get(1).cloned().unwrap_or_default()
                } else {
                    String::new()
                };
                return Block::Code {
                    lang,
                    lines,
                    subst: meta.subs(),
                };
            }
            "verse" => return Block::Verse(lines.join("\n")),
            "quote" => {
                return Block::Quote {
                    body: vec![Block::Para(lines.join("\n"))],
                    by: attribution(meta),
                };
            }
            "pass" => return Block::Html(lines),
            _ if meta.math() => {
                return Block::Code {
                    lang: "math".to_string(),
                    lines,
                    subst: false,
                };
            }
            _ => {}
        }
        let upper = style.to_uppercase();
        if ADMONITIONS.contains(&upper.as_str()) {
            return Block::Admonition {
                kind: upper,
                body: vec![Block::Para(lines.join("\n"))],
            };
        }
        if let Some(first) = lines.first()
            && let Some((label, text)) = first.split_once(": ")
            && ADMONITIONS.contains(&label)
        {
            let mut body = vec![text.to_string()];
            body.extend(lines[1..].iter().cloned());
            return Block::Admonition {
                kind: label.to_string(),
                body: vec![Block::Para(body.join("\n"))],
            };
        }
        let mut lines = lines;
        if meta.option("hardbreaks") {
            let last = lines.len().saturating_sub(1);
            for line in lines.iter_mut().take(last) {
                line.push_str(" +");
            }
        }
        Block::Para(lines.join("\n"))
    }

    /// A paragraph whose lines start with a space.
    fn literal_paragraph(&mut self) -> Block {
        let mut lines = Vec::new();
        while let Some(line) = self.peek() {
            if line.trim().is_empty() {
                break;
            }
            lines.push(line.trim_end().to_string());
            self.at += 1;
        }
        let indent = lines
            .iter()
            .map(|l| l.len() - l.trim_start().len())
            .min()
            .unwrap_or(0);
        Block::Code {
            lang: String::new(),
            lines: lines.iter().map(|l| l[indent..].to_string()).collect(),
            subst: false,
        }
    }

    /// The lines up to the closing delimiter `close`, which is consumed.
    fn until(&mut self, close: &str) -> Vec<String> {
        let mut inner = Vec::new();
        while let Some(line) = self.peek() {
            self.at += 1;
            if line.trim_end() == close {
                break;
            }
            inner.push(line.to_string());
        }
        inner
    }

    fn delimited(&mut self, delim: Delim, open: &str, meta: &Meta) -> Option<Block> {
        let inner = self.until(open.trim_end());
        let compound = |inner: &[String]| parse_inner(inner);
        let style = meta.style();
        let upper = style.to_uppercase();
        match delim {
            Delim::Comment => None,
            Delim::Listing => {
                let lang = if style == "source" {
                    meta.positional.get(1).cloned().unwrap_or_default()
                } else {
                    String::new()
                };
                Some(Block::Code {
                    lang,
                    lines: inner,
                    subst: meta.subs(),
                })
            }
            Delim::Literal => Some(Block::Code {
                lang: String::new(),
                lines: inner,
                subst: meta.subs(),
            }),
            Delim::Pass if meta.math() => Some(Block::Code {
                lang: "math".to_string(),
                lines: inner,
                subst: false,
            }),
            Delim::Pass => Some(Block::Html(inner)),
            Delim::Table(sep) => Some(table(&inner, sep, meta)),
            Delim::Quote | Delim::Example | Delim::Sidebar | Delim::Open => {
                if ADMONITIONS.contains(&upper.as_str()) {
                    return Some(Block::Admonition {
                        kind: upper,
                        body: compound(&inner),
                    });
                }
                match delim {
                    Delim::Example if style == "tabs" => {
                        let mut parts = compound(&inner);
                        match parts.as_mut_slice() {
                            [Block::Defs(items)] => Some(Block::Tabs(std::mem::take(items))),
                            _ => Some(Block::Group(parts)),
                        }
                    }
                    Delim::Quote if style == "verse" => Some(Block::Verse(inner.join("\n"))),
                    Delim::Quote => Some(Block::Quote {
                        body: compound(&inner),
                        by: attribution(meta),
                    }),
                    Delim::Example | Delim::Sidebar => Some(Block::Boxed {
                        title: meta.title.clone(),
                        body: compound(&inner),
                    }),
                    _ => Some(Block::Group(compound(&inner))),
                }
            }
        }
    }

    /// A list that starts at the current line, with its items and what they hold.
    fn list(&mut self, meta: &Meta) -> Block {
        let first = self
            .peek()
            .and_then(list_marker)
            .expect("a marker starts the list");
        let start = meta
            .named
            .get("start")
            .and_then(|s| s.parse().ok())
            .or(first.number)
            .unwrap_or(1);
        self.list_at(&mut Vec::new(), start)
    }

    fn list_at(&mut self, parents: &mut Vec<String>, start: usize) -> Block {
        let first = self
            .peek()
            .and_then(list_marker)
            .expect("a marker starts the list");
        let (ordered, key) = (first.ordered, first.key.clone());
        parents.push(key.clone());
        let mut items: Vec<Item> = Vec::new();
        while let Some(marker) = self.peek().and_then(list_marker) {
            if marker.key != key {
                if parents[..parents.len() - 1].contains(&marker.key) {
                    break;
                }
                // A deeper list belongs to the item before it.
                let nested = self.list_at(parents, 1);
                if let Some(last) = items.last_mut() {
                    last.blocks.push(nested);
                }
                continue;
            }
            self.at += 1;
            let (check, text) = task(&marker.text);
            let mut item = Item {
                check,
                text,
                blocks: Vec::new(),
            };
            // The lines that go on with the text of the item.
            while let Some(line) = self.peek() {
                let t = line.trim_end();
                if t.is_empty() || t == "+" || list_marker(t).is_some() || breaks_paragraph(t) {
                    break;
                }
                item.text.push('\n');
                item.text.push_str(t.trim_start());
                self.at += 1;
            }
            // What the item holds: blocks joined by a continuation.
            loop {
                if self.peek().map(str::trim_end) == Some("+") {
                    self.at += 1;
                    self.skip_blank();
                    let meta = self.leading_meta();
                    let Some(line) = self.peek().map(|l| l.trim_end().to_string()) else {
                        break;
                    };
                    let mut extra = Vec::new();
                    if let Some(block) = self.block(&line, meta, &mut extra) {
                        item.blocks.extend(extra);
                        item.blocks.push(block);
                    }
                    continue;
                }
                break;
            }
            items.push(item);
            // The list goes on past blank lines when an item or a continuation follows.
            let save = self.at;
            self.skip_blank();
            match self.peek() {
                Some(l) if list_marker(l).is_some() => {}
                Some(l) if l.trim_end() == "+" && self.at > save => {
                    self.at = save;
                    break;
                }
                _ => {
                    self.at = save;
                    break;
                }
            }
        }
        parents.pop();
        Block::List {
            ordered,
            start,
            items,
        }
    }

    /// The attribute lines before the next block, read and consumed.
    fn leading_meta(&mut self) -> Meta {
        let mut meta = Meta::default();
        while let Some(line) = self.peek() {
            let t = line.trim_end();
            if let Some(id) = anchor_line(t) {
                meta.id = Some(id);
            } else if let Some(inner) = attribute_line(t) {
                meta.read(inner);
            } else if let Some(title) = t.strip_prefix('.')
                && !title.starts_with(['.', ' '])
                && !title.is_empty()
            {
                meta.title = Some(title.trim().to_string());
            } else {
                break;
            }
            self.at += 1;
        }
        meta
    }

    /// A description list: its terms and what defines each.
    fn defs(&mut self) -> Block {
        let mut items: Vec<(String, Vec<Block>)> = Vec::new();
        let level = |marker: &str| match marker {
            "::" => 0,
            ":::" => 1,
            "::::" => 2,
            _ => 3,
        };
        let base = self
            .peek()
            .and_then(def_marker)
            .map_or(0, |(_, m, _)| level(&m));
        while let Some((term, marker, text)) = self.peek().and_then(def_marker) {
            if level(&marker) < base {
                break;
            }
            if level(&marker) > base {
                let nested = self.defs();
                if let Some((_, body)) = items.last_mut() {
                    body.push(nested);
                }
                continue;
            }
            self.at += 1;
            let mut lines = Vec::new();
            if !text.is_empty() {
                lines.push(text);
            }
            while let Some(line) = self.peek() {
                let t = line.trim_end();
                if t.is_empty() || t == "+" || def_marker(t).is_some() || breaks_paragraph(t) {
                    break;
                }
                lines.push(t.trim_start().to_string());
                self.at += 1;
            }
            let mut body = Vec::new();
            if !lines.is_empty() {
                body.push(Block::Para(lines.join("\n")));
            }
            while self.peek().map(str::trim_end) == Some("+") {
                self.at += 1;
                self.skip_blank();
                let meta = self.leading_meta();
                let Some(line) = self.peek().map(|l| l.trim_end().to_string()) else {
                    break;
                };
                let mut extra = Vec::new();
                if let Some(block) = self.block(&line, meta, &mut extra) {
                    body.extend(extra);
                    body.push(block);
                }
            }
            items.push((term, body));
            let save = self.at;
            self.skip_blank();
            if !self.peek().is_some_and(|l| def_marker(l).is_some()) {
                self.at = save;
                break;
            }
        }
        Block::Defs(items)
    }
}

/// Whether the line `t` is indented, and so a literal paragraph, at the start of a block.
fn line_is_indented(t: &str, _next: Option<&str>) -> bool {
    t.starts_with(' ') || t.starts_with('\t')
}

/// Parses the lines inside a delimited block.
fn parse_inner(lines: &[String]) -> Vec<Block> {
    let mut parser = Parser { lines, at: 0 };
    parser.blocks(None)
}

/// The mark of a task at the start of an item, and the text after it.
fn task(text: &str) -> (Option<bool>, String) {
    for (mark, state) in [
        ("[x] ", true),
        ("[X] ", true),
        ("[*] ", true),
        ("[ ] ", false),
    ] {
        if let Some(rest) = text.strip_prefix(mark) {
            return (Some(state), rest.to_string());
        }
    }
    (None, text.to_string())
}

/// Who a quote is by, `[quote, Author, Source]`.
fn attribution(meta: &Meta) -> Option<String> {
    let parts: Vec<&str> = meta
        .positional
        .iter()
        .skip(1)
        .map(String::as_str)
        .filter(|p| !p.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// A column of a table, or the number that a `cols` value gives.
fn column_count(cols: &str) -> usize {
    cols.split(',')
        .map(|spec| match spec.trim().split_once('*') {
            Some((n, _)) => n.parse::<usize>().unwrap_or(1),
            None => 1,
        })
        .sum()
}

/// A cell and the number of columns it spans.
struct Cell {
    spec: Spec,
    text: String,
}

/// The style of a cell: the columns it spans, and whether it holds blocks.
#[derive(Clone, Copy)]
struct Spec {
    span: usize,
    rich: bool,
}

const PLAIN: Spec = Spec {
    span: 1,
    rich: false,
};

/// The style that ends a cell text and applies to the next one: `2+`, `a`, `^` and the like.
fn split_spec(text: &str) -> (String, Spec) {
    // A style touches its separator: a space before the separator makes it text.
    if text.ends_with(char::is_whitespace) {
        return (text.to_string(), PLAIN);
    }
    let trimmed = text;
    let spec_start = trimmed
        .rfind(|c: char| c.is_whitespace())
        .map_or(0, |n| n + 1);
    let spec = &trimmed[spec_start..];
    let valid = !spec.is_empty()
        && spec.chars().all(|c| {
            c.is_ascii_digit()
                || matches!(
                    c,
                    '+' | '*'
                        | '.'
                        | '<'
                        | '^'
                        | '>'
                        | 'a'
                        | 'd'
                        | 'e'
                        | 'h'
                        | 'l'
                        | 'm'
                        | 's'
                        | 'v'
                )
        })
        && spec
            .chars()
            .any(|c| matches!(c, '+' | '*' | '<' | '^' | '>') || spec == "a" || spec == "h");
    if !valid {
        return (text.to_string(), PLAIN);
    }
    let span = spec
        .split_once('+')
        .and_then(|(n, _)| n.trim_start_matches('.').parse::<usize>().ok())
        .unwrap_or(1);
    let rich = spec.ends_with('a');
    (trimmed[..spec_start].to_string(), Spec { span, rich })
}

/// The cells of a line, split at the unescaped separators.
fn split_cells(line: &str, sep: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&sep) {
            parts.last_mut().expect("a part").push(sep);
            chars.next();
        } else if c == sep {
            parts.push(String::new());
        } else {
            parts.last_mut().expect("a part").push(c);
        }
    }
    parts
}

/// For each column of a `cols` value, whether its style is `a`, which holds blocks.
fn rich_columns(cols: &str) -> Vec<bool> {
    cols.split(',')
        .flat_map(|spec| {
            let spec = spec.trim();
            let times = spec
                .split_once('*')
                .and_then(|(n, _)| n.parse::<usize>().ok())
                .unwrap_or(1);
            vec![spec.ends_with('a'); times]
        })
        .collect()
}

/// The text of a cell that holds blocks, on one line: the breaks of its lines are marked for the
/// renderer, and a list item gets a bullet.
fn rich_text(text: &str) -> String {
    text.lines()
        .map(|line| {
            let t = line.trim();
            match t.split_once(' ') {
                Some((mark, rest))
                    if !mark.is_empty() && mark.chars().all(|c| c == '*' || c == '-') =>
                {
                    format!("\u{2022} {rest}")
                }
                _ => t.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\u{2}")
}

/// A table from the lines between its delimiters.
fn table(lines: &[String], delim: char, meta: &Meta) -> Block {
    let sep = if delim == '!' { '!' } else { delim };
    let mut cells: Vec<Cell> = Vec::new();
    let mut first_row: Option<usize> = None;
    let mut blank_after_first = false;
    let mut columns = meta
        .named
        .get("cols")
        .map(|c| column_count(c))
        .filter(|&n| n > 0);
    for line in lines {
        let line = line.trim_end();
        if line.is_empty() {
            if first_row.is_some() && !blank_after_first && !cells.is_empty() {
                blank_after_first = first_row == Some(cells.len());
            }
            continue;
        }
        if delim != '|' && delim != '!' {
            // CSV and DSV: a line is a row.
            let row = split_cells(line, delim);
            if columns.is_none() {
                columns = Some(row.len());
            }
            if first_row.is_none() {
                first_row = Some(row.len());
            }
            cells.extend(row.into_iter().map(|t| Cell {
                spec: PLAIN,
                text: t.trim().trim_matches('"').to_string(),
            }));
            continue;
        }
        let parts = split_cells(line, sep);
        if parts.len() == 1 {
            if let Some(last) = cells.last_mut() {
                last.text.push('\n');
                last.text.push_str(line.trim());
            }
            continue;
        }
        let (head, spec) = split_spec(&parts[0]);
        if !head.trim().is_empty()
            && let Some(last) = cells.last_mut()
        {
            last.text.push('\n');
            last.text.push_str(head.trim());
        }
        let mut pending = spec;
        for (k, part) in parts.iter().enumerate().skip(1) {
            let (text, next) = if k + 1 < parts.len() {
                split_spec(part)
            } else {
                (part.clone(), PLAIN)
            };
            cells.push(Cell {
                spec: pending,
                text: text.trim().to_string(),
            });
            pending = next;
        }
        if columns.is_none() {
            columns = Some(parts.len() - 1);
        }
        if first_row.is_none() {
            first_row = Some(cells.len());
        }
    }
    let columns = columns.unwrap_or(1).max(1);
    let styled = meta
        .named
        .get("cols")
        .map(|c| rich_columns(c))
        .unwrap_or_default();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    for cell in cells {
        let rich = cell.spec.rich || styled.get(row.len()).copied().unwrap_or(false);
        row.push(if rich {
            rich_text(&cell.text)
        } else {
            cell.text
        });
        for _ in 1..cell.spec.span.min(columns) {
            row.push(String::new());
        }
        if row.len() >= columns {
            rows.push(std::mem::take(&mut row));
        }
    }
    if !row.is_empty() {
        row.resize(columns, String::new());
        rows.push(row);
    }
    let header = meta.option("header")
        || meta
            .named
            .get("options")
            .is_some_and(|o| o.contains("header"))
        || (blank_after_first && !meta.option("noheader"));
    Block::Table {
        header,
        columns,
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(text: &str) -> Vec<Block> {
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        parse(&lines)
    }

    #[test]
    fn the_shorthand_of_an_attribute_line_gives_style_id_and_options() {
        let mut meta = Meta::default();
        meta.read("source#code%linenums,rust,cols=\"1,2\"");
        assert_eq!(meta.style(), "source");
        assert_eq!(meta.positional[1], "rust");
        assert_eq!(meta.id.as_deref(), Some("code"));
        assert!(meta.option("linenums"));
        assert_eq!(meta.named["cols"], "1,2");
    }

    #[test]
    fn a_title_line_gives_its_level_and_drops_the_closing_marks() {
        assert_eq!(heading("== Part =="), Some((2, "Part".to_string())));
        assert_eq!(heading("=Part"), None);
        assert_eq!(heading("===="), None);
    }

    #[test]
    fn an_attribute_entry_sets_or_unsets_a_name() {
        assert_eq!(
            attribute(":version: 1.2"),
            Some(("version".to_string(), Some("1.2".to_string())))
        );
        assert_eq!(attribute(":toc!:"), Some(("toc".to_string(), None)));
        assert_eq!(attribute(":a:b"), None);
        assert_eq!(attribute("text: more"), None);
    }

    #[test]
    fn the_document_header_ends_at_its_first_blank_line() {
        let found = blocks("= Guide\nAda Lovelace\nv1.0\n:lang: en\n\nBody\n");
        assert!(matches!(&found[0], Block::Heading { level: 1, text, .. } if text == "Guide"));
        assert!(
            found
                .iter()
                .any(|b| matches!(b, Block::Attr { name, .. } if name == "lang"))
        );
        assert!(
            found
                .iter()
                .any(|b| matches!(b, Block::Para(text) if text == "Body"))
        );
    }

    #[test]
    fn nested_markers_nest_the_lists() {
        let found = blocks("* one\n** two\n*** three\n* four\n");
        let Block::List { items, .. } = &found[0] else {
            panic!("{found:?}");
        };
        assert_eq!(items.len(), 2);
        assert!(matches!(&items[0].blocks[0], Block::List { items, .. } if items.len() == 1));
    }

    #[test]
    fn an_ordered_list_keeps_its_first_number_and_a_task_its_mark() {
        let found = blocks("3. a\n4. b\n\ntext\n\n* [x] done\n* [ ] open\n");
        assert!(matches!(
            &found[0],
            Block::List {
                ordered: true,
                start: 3,
                ..
            }
        ));
        let Block::List { items, .. } = &found[2] else {
            panic!("{found:?}");
        };
        assert_eq!(items[0].check, Some(true));
        assert_eq!(items[1].check, Some(false));
    }

    #[test]
    fn a_continuation_attaches_a_block_to_an_item() {
        let found = blocks("* one\n+\n----\ncode\n----\n* two\n");
        let Block::List { items, .. } = &found[0] else {
            panic!("{found:?}");
        };
        assert!(matches!(&items[0].blocks[0], Block::Code { .. }));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn delimited_blocks_read_their_kind_from_the_delimiter_and_the_style() {
        let found = blocks(
            "[source,rust]\n----\nfn main() {}\n----\n\n[NOTE]\n====\ncareful\n====\n\n____\nquoted\n____\n",
        );
        assert!(matches!(&found[0], Block::Code { lang, .. } if lang == "rust"));
        assert!(matches!(&found[1], Block::Admonition { kind, .. } if kind == "NOTE"));
        assert!(matches!(&found[2], Block::Quote { .. }));
    }

    #[test]
    fn a_paragraph_that_starts_with_a_label_is_an_admonition() {
        let found = blocks("TIP: Use it.\nAlways.\n");
        assert!(matches!(&found[0], Block::Admonition { kind, .. } if kind == "TIP"));
    }

    #[test]
    fn a_table_reads_its_cells_by_the_columns_and_its_header() {
        let found = blocks("[%header,cols=2*]\n|===\n|A |B\n|1 |2\n|3\n|4\n|===\n");
        let Block::Table {
            header,
            rows,
            columns,
        } = &found[0]
        else {
            panic!("{found:?}");
        };
        assert!(*header);
        assert_eq!(*columns, 2);
        assert_eq!(rows, &[vec!["A", "B"], vec!["1", "2"], vec!["3", "4"]]);
    }

    #[test]
    fn a_blank_line_after_the_first_row_makes_it_the_header() {
        let found = blocks("|===\n|A |B\n\n|1 |2\n|===\n");
        assert!(matches!(&found[0], Block::Table { header: true, .. }));
    }

    #[test]
    fn a_column_span_fills_the_row() {
        let found = blocks("|===\n|A |B |C\n2+|wide |x\n|===\n");
        let Block::Table { rows, .. } = &found[0] else {
            panic!("{found:?}");
        };
        assert_eq!(rows[1], ["wide", "", "x"]);
    }

    #[test]
    fn a_description_list_holds_its_terms_and_their_text() {
        let found = blocks("CPU:: The processor.\nRAM:: The memory\nover 2 lines.\n");
        let Block::Defs(items) = &found[0] else {
            panic!("{found:?}");
        };
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].0, "CPU");
    }

    #[test]
    fn comments_and_a_block_title_are_read() {
        let found = blocks("// gone\n////\nblock\n////\n.Caption\nText\n");
        assert!(matches!(&found[0], Block::Caption(c) if c == "Caption"));
        assert!(matches!(&found[1], Block::Para(text) if text == "Text"));
    }

    #[test]
    fn an_indented_paragraph_is_a_literal_block() {
        let found = blocks("text\n\n  literal\n    more\n");
        assert!(matches!(&found[1], Block::Code { lines, .. } if lines == &["literal", "  more"]));
    }
}
