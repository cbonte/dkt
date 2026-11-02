//! The inline markup of an AsciiDoc text, written as Markdown.

use std::cell::RefCell;
use std::collections::HashMap;

/// What the text of a document refers to.
#[derive(Default)]
pub struct Refs {
    /// The attributes that the document sets.
    pub attrs: HashMap<String, String>,
    /// The anchor of each id that a title or a block carries, and the text of its title.
    pub anchors: HashMap<String, (String, String)>,
    /// The footnotes in the order they are met, and the number of each named one.
    pub notes: RefCell<Vec<String>>,
    pub named: RefCell<HashMap<String, usize>>,
    /// The level of the last heading, which the tabs that follow sit under.
    pub level: usize,
}

/// How deep markup may nest.
const DEPTH: usize = 6;

/// The text of `md` without its markup, as a title reads in a link to it.
pub fn plain(md: &str) -> String {
    let chars: Vec<char> = md.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '`' | '*' | '\\' => i += 1,
            '<' => match chars[i..].iter().position(|&c| c == '>') {
                Some(n) => i += n + 1,
                None => {
                    out.push('<');
                    i += 1;
                }
            },
            '[' => {
                let close = chars[i..].iter().position(|&c| c == ']').map(|n| i + n);
                match close {
                    Some(j) if chars.get(j + 1) == Some(&'(') => {
                        out.extend(&chars[i + 1..j]);
                        let end = chars[j..]
                            .iter()
                            .position(|&c| c == ')')
                            .map_or(j, |n| j + n);
                        i = end + 1;
                    }
                    _ => {
                        out.push('[');
                        i += 1;
                    }
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The text with each `{name}` that stands for something replaced by it.
pub fn substitute(text: &str, attrs: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let named = after.find('}').map(|n| (&after[..n], &after[n + 1..]));
        match named {
            Some((name, tail))
                if !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '-') =>
            {
                match attrs
                    .get(name)
                    .map(String::as_str)
                    .or_else(|| builtin(name))
                {
                    Some(value) => out.push_str(value),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = tail;
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What the attributes that AsciiDoc defines stand for.
fn builtin(name: &str) -> Option<&'static str> {
    Some(match name {
        "nbsp" => "&nbsp;",
        "empty" | "blank" | "zwsp" | "wj" => "",
        "plus" => "+",
        "amp" => "&amp;",
        "lt" => "&lt;",
        "gt" => "&gt;",
        "startsb" => "[",
        "endsb" => "]",
        "backslash" => "\\",
        "backtick" => "`",
        "caret" => "^",
        "tilde" => "~",
        "asterisk" => "*",
        "underscore" => "_",
        "apos" => "'",
        "quot" => "\"",
        "two-colons" => "::",
        "vbar" => "|",
        "deg" => "\u{b0}",
        "cpp" => "C++",
        _ => return None,
    })
}

/// A text written in AsciiDoc, as Markdown.
pub fn inline(text: &str, refs: &Refs) -> String {
    let mut text = substitute(text, &refs.attrs);
    if text.contains("\"`") && text.contains("`\"") {
        text = text.replace("\"`", "\"").replace("`\"", "\"");
    }
    let chars: Vec<char> = text.chars().collect();
    convert(&chars, refs, 0)
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The index of `needle` in `chars` at or after `from`.
fn find(chars: &[char], from: usize, needle: &str) -> Option<usize> {
    let n: Vec<char> = needle.chars().collect();
    if n.is_empty() || chars.len() < n.len() {
        return None;
    }
    (from..=chars.len() - n.len()).find(|&i| chars[i..i + n.len()] == n[..])
}

fn starts(chars: &[char], at: usize, prefix: &str) -> bool {
    prefix
        .chars()
        .enumerate()
        .all(|(k, c)| chars.get(at + k) == Some(&c))
}

/// A code span, with the backticks that its text allows.
fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(longest + 1);
    if text.starts_with('`') || text.ends_with('`') {
        format!("{ticks} {text} {ticks}")
    } else {
        format!("{ticks}{text}{ticks}")
    }
}

/// The end of a span that `mark` opens at `at`, with the rules of a constrained one: it follows
/// no word and the text inside neither starts nor ends with a space. `None` when it does not close.
fn constrained(chars: &[char], at: usize, mark: char) -> Option<usize> {
    if at > 0 && word(chars[at - 1]) {
        return None;
    }
    let first = *chars.get(at + 1)?;
    if first.is_whitespace() || first == mark {
        return None;
    }
    let mut j = at + 2;
    while j < chars.len() {
        if chars[j] == mark
            && !chars[j - 1].is_whitespace()
            && chars.get(j + 1).is_none_or(|&c| !word(c))
        {
            return Some(j);
        }
        j += 1;
    }
    None
}

/// The end of a span that `mark` repeated twice opens at `at`.
fn unconstrained(chars: &[char], at: usize, mark: char) -> Option<usize> {
    let pair: String = [mark, mark].iter().collect();
    let end = find(chars, at + 2, &pair)?;
    (end > at + 2).then_some(end)
}

/// The text between the brackets that open at `at`, and the index after the closing one.
fn bracketed(chars: &[char], at: usize) -> Option<(String, usize)> {
    if chars.get(at) != Some(&'[') {
        return None;
    }
    let mut depth = 0;
    let mut text = String::new();
    let mut i = at;
    while i < chars.len() {
        match chars[i] {
            '\\' if chars.get(i + 1) == Some(&']') => {
                text.push(']');
                i += 2;
                continue;
            }
            '[' => {
                depth += 1;
                if depth > 1 {
                    text.push('[');
                }
            }
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((text, i + 1));
                }
                text.push(']');
            }
            c => text.push(c),
        }
        i += 1;
    }
    None
}

/// The first of the values of a macro, which the others may follow after a comma.
fn first_value(text: &str) -> String {
    let first = match text.split_once(',') {
        Some((first, rest)) if rest.contains('=') => first,
        _ => text,
    };
    first.trim().trim_matches('"').to_string()
}

/// The link that a reference to `id` makes, with the text that it reads.
fn reference(id: &str, text: &str, refs: &Refs) -> String {
    let (file, anchor) = match id.split_once('#') {
        Some((file, anchor)) => (Some(file), anchor),
        None if id.ends_with(".adoc") || id.ends_with(".asciidoc") || id.ends_with(".asc") => {
            return format!("[{}]({id})", if text.is_empty() { id } else { text });
        }
        None => (None, id),
    };
    let found = refs.anchors.get(anchor);
    let label = if text.is_empty() {
        found.map_or_else(|| anchor.to_string(), |(_, title)| title.clone())
    } else {
        text.to_string()
    };
    let link = match (file, found) {
        (None, Some((anchor, _))) => format!("#{anchor}"),
        (None, None) => format!("#{anchor}"),
        (Some(file), _) => format!("{file}#{anchor}"),
    };
    format!("[{label}]({link})")
}

/// A footnote: the mark in the text, its text kept for the end of the document.
fn footnote(name: &str, text: &str, refs: &Refs) -> String {
    if text.is_empty()
        && let Some(n) = refs.named.borrow().get(name)
    {
        return format!("[^{n}]");
    }
    let mut notes = refs.notes.borrow_mut();
    notes.push(text.to_string());
    let n = notes.len();
    if !name.is_empty() {
        refs.named.borrow_mut().insert(name.to_string(), n);
    }
    format!("[^{n}]")
}

/// The keys of a shortcut, each in a `kbd` element.
fn keys(text: &str) -> String {
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    if parts.len() > 1 && parts.iter().all(|p| !p.is_empty()) {
        parts
            .iter()
            .map(|p| format!("<kbd>{p}</kbd>"))
            .collect::<Vec<_>>()
            .join("+")
    } else {
        format!("<kbd>{}</kbd>", text.trim())
    }
}

/// The name of the macro that stands at `at`, with its target and its text, and the index after
/// it. A macro names a target up to its bracket.
fn macro_at(chars: &[char], at: usize) -> Option<(String, String, String, usize)> {
    if at > 0 && word(chars[at - 1]) {
        return None;
    }
    let names = [
        "link",
        "xref",
        "image",
        "footnote",
        "footnoteref",
        "kbd",
        "btn",
        "menu",
        "mailto",
        "pass",
        "anchor",
        "stem",
        "latexmath",
        "asciimath",
    ];
    let name = names
        .iter()
        .find(|n| starts(chars, at, n) && chars.get(at + n.len()) == Some(&':'))?;
    let mut i = at + name.len() + 1;
    if chars.get(i) == Some(&':') {
        return None;
    }
    let from = i;
    while i < chars.len() && chars[i] != '[' && !chars[i].is_whitespace() {
        i += 1;
    }
    let target: String = chars[from..i].iter().collect();
    let (text, end) = bracketed(chars, i)?;
    Some((name.to_string(), target, text, end))
}

/// The address that starts at `at`, up to the characters that end it.
fn url_at(chars: &[char], at: usize) -> Option<usize> {
    if at > 0 && word(chars[at - 1]) {
        return None;
    }
    let schemes = ["https://", "http://", "ftp://", "irc://", "file://"];
    let scheme = schemes.iter().find(|s| starts(chars, at, s))?;
    let mut end = at + scheme.len();
    while end < chars.len()
        && !chars[end].is_whitespace()
        && !matches!(chars[end], '[' | '<' | '>' | '"')
    {
        end += 1;
    }
    while end > at + scheme.len() && matches!(chars[end - 1], '.' | ',' | ';' | ':' | ')' | '!') {
        end -= 1;
    }
    (end > at + scheme.len()).then_some(end)
}

fn convert(chars: &[char], refs: &Refs, depth: usize) -> String {
    let mut out = String::new();
    let mut i = 0;
    let nested = |inner: &[char]| {
        if depth < DEPTH {
            convert(inner, refs, depth + 1)
        } else {
            inner.iter().collect()
        }
    };
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => match chars.get(i + 1) {
                Some(&n)
                    if matches!(n, '*' | '_' | '`' | '#' | '+' | '^' | '~' | '[' | '<' | '{') =>
                {
                    out.push('\\');
                    out.push(n);
                    i += 2;
                }
                _ => {
                    out.push_str("\\\\");
                    i += 1;
                }
            },
            '`' => {
                if let Some(end) = chars[i + 1..]
                    .iter()
                    .position(|&x| x == '`')
                    .map(|n| i + 1 + n)
                    && end > i + 1
                {
                    let inner: String = chars[i + 1..end].iter().collect();
                    let inner = match inner
                        .strip_prefix('+')
                        .and_then(|s| s.strip_suffix('+'))
                        .filter(|s| !s.is_empty())
                    {
                        Some(literal) => literal.to_string(),
                        None => inner,
                    };
                    out.push_str(&code(&inner));
                    i = end + 1;
                } else {
                    out.push('`');
                    i += 1;
                }
            }
            '+' if starts(chars, i, "+++") => match find(chars, i + 3, "+++") {
                Some(end) => {
                    out.extend(&chars[i + 3..end]);
                    i = end + 3;
                }
                None => {
                    out.push('+');
                    i += 1;
                }
            },
            '+' if starts(chars, i, "++") => match find(chars, i + 2, "++") {
                Some(end) if end > i + 2 => {
                    out.extend(&chars[i + 2..end]);
                    i = end + 2;
                }
                _ => {
                    out.push('+');
                    i += 1;
                }
            },
            '+' => match constrained(chars, i, '+') {
                Some(end) => {
                    out.extend(&chars[i + 1..end]);
                    i = end + 1;
                }
                None => {
                    out.push('+');
                    i += 1;
                }
            },
            '*' | '_' => {
                let (open, close) = if c == '*' { ("**", "**") } else { ("*", "*") };
                let span = if chars.get(i + 1) == Some(&c) {
                    unconstrained(chars, i, c).map(|end| (i + 2, end, end + 2))
                } else {
                    constrained(chars, i, c).map(|end| (i + 1, end, end + 1))
                };
                match span {
                    Some((from, end, next)) => {
                        out.push_str(open);
                        out.push_str(&nested(&chars[from..end]));
                        out.push_str(close);
                        i = next;
                    }
                    None => {
                        out.push(c);
                        i += 1;
                    }
                }
            }
            '#' => {
                let span = if chars.get(i + 1) == Some(&'#') {
                    unconstrained(chars, i, '#').map(|end| (i + 2, end, end + 2))
                } else {
                    constrained(chars, i, '#').map(|end| (i + 1, end, end + 1))
                };
                match span {
                    Some((from, end, next)) => {
                        out.push_str("<mark>");
                        out.push_str(&nested(&chars[from..end]));
                        out.push_str("</mark>");
                        i = next;
                    }
                    None => {
                        out.push('#');
                        i += 1;
                    }
                }
            }
            '^' | '~' => {
                let end = chars[i + 1..]
                    .iter()
                    .position(|&x| x == c)
                    .map(|n| i + 1 + n);
                match end {
                    Some(end)
                        if end > i + 1 && !chars[i + 1..end].iter().any(|x| x.is_whitespace()) =>
                    {
                        let tag = if c == '^' { "sup" } else { "sub" };
                        out.push_str(&format!("<{tag}>{}</{tag}>", nested(&chars[i + 1..end])));
                        i = end + 1;
                    }
                    _ => {
                        out.push(c);
                        i += 1;
                    }
                }
            }
            '<' if starts(chars, i, "<<") => match find(chars, i + 2, ">>") {
                Some(end) if end > i + 2 => {
                    let inner: String = chars[i + 2..end].iter().collect();
                    let (id, text) = inner.split_once(',').unwrap_or((&inner, ""));
                    out.push_str(&reference(id.trim(), text.trim(), refs));
                    i = end + 2;
                }
                _ => {
                    out.push_str("&lt;");
                    i += 1;
                }
            },
            '<' => {
                out.push_str("&lt;");
                i += 1;
            }
            '[' if starts(chars, i, "[[") => match find(chars, i + 2, "]]") {
                Some(end) if end > i + 2 => {
                    let inner: String = chars[i + 2..end].iter().collect();
                    let id = inner.split(',').next().unwrap_or("").trim();
                    out.push_str(&format!("<a id=\"{id}\"></a>"));
                    i = end + 2;
                }
                _ => {
                    out.push('[');
                    i += 1;
                }
            },
            '[' => {
                // A role in front of a span, `[.role]#text#`: the role is dropped.
                match bracketed(chars, i) {
                    Some((role, next)) if matches!(chars.get(next), Some('#')) => {
                        let strike = role.contains("line-through");
                        match constrained(chars, next, '#') {
                            Some(end) => {
                                let inner = nested(&chars[next + 1..end]);
                                if strike {
                                    out.push_str(&format!("~~{inner}~~"));
                                } else {
                                    out.push_str(&inner);
                                }
                                i = end + 1;
                            }
                            None => {
                                out.push('[');
                                i += 1;
                            }
                        }
                    }
                    _ => {
                        out.push('[');
                        i += 1;
                    }
                }
            }
            _ => {
                if let Some(end) = url_at(chars, i) {
                    let url: String = chars[i..end].iter().collect();
                    match bracketed(chars, end) {
                        Some((text, next)) => {
                            let text = first_value(&text);
                            if text.is_empty() {
                                out.push_str(&format!("<{url}>"));
                            } else {
                                out.push_str(&format!(
                                    "[{}]({url})",
                                    nested(&text.chars().collect::<Vec<_>>())
                                ));
                            }
                            i = next;
                        }
                        None => {
                            out.push_str(&format!("<{url}>"));
                            i = end;
                        }
                    }
                    continue;
                }
                if let Some((name, target_text, text, next)) = macro_at(chars, i) {
                    let rendered = match name.as_str() {
                        "link" | "mailto" => {
                            let address = if name == "mailto" {
                                format!("mailto:{target_text}")
                            } else {
                                target_text.clone()
                            };
                            let shown = first_value(&text);
                            let shown = if shown.is_empty() {
                                target_text.clone()
                            } else {
                                shown
                            };
                            format!(
                                "[{}]({address})",
                                nested(&shown.chars().collect::<Vec<_>>())
                            )
                        }
                        "xref" => reference(&target_text, first_value(&text).as_str(), refs),
                        "image" => {
                            let alt = first_value(&text);
                            let alt = if alt.is_empty() {
                                stem(&target_text)
                            } else {
                                alt
                            };
                            format!("![{alt}]({target_text})")
                        }
                        "footnote" | "footnoteref" => footnote(
                            &target_text,
                            &nested(&text.chars().collect::<Vec<_>>()),
                            refs,
                        ),
                        "stem" | "latexmath" | "asciimath" => format!("${text}$"),
                        "kbd" => keys(&text),
                        "btn" => format!("**{}**", text.trim()),
                        "menu" => {
                            let mut parts = vec![format!("**{target_text}**")];
                            parts.extend(
                                text.split('>')
                                    .map(str::trim)
                                    .filter(|p| !p.is_empty())
                                    .map(|p| format!("**{p}**")),
                            );
                            parts.join(" > ")
                        }
                        "anchor" => format!("<a id=\"{target_text}\"></a>"),
                        _ => text.clone(),
                    };
                    out.push_str(&rendered);
                    i = next;
                    continue;
                }
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The name of a file without its directory and its extension.
pub fn stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_string()
}
