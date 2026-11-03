//! The words of a scenes file.
//!
//! A statement ends at the end of a line, except inside a bracket.
//! A comment runs from `#` to the end of the line.

use super::ast::Error;

/// What a word is.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Kind {
    /// A number.
    /// A duration is already in milliseconds.
    Num(f64),
    Str(String),
    Id(String),
    Op(&'static str),
    /// The end of a statement.
    Nl,
    Eof,
}

/// A word and the line it is on.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Token {
    pub kind: Kind,
    pub line: u32,
}

impl Kind {
    /// How a word reads in a message.
    pub(super) fn describe(&self) -> String {
        match self {
            Kind::Num(n) => number_text(*n),
            Kind::Str(s) | Kind::Id(s) => s.clone(),
            Kind::Op(o) => (*o).to_string(),
            Kind::Nl => "nl".to_string(),
            Kind::Eof => "eof".to_string(),
        }
    }
}

/// A number as the page writes it: no fraction when it has none.
pub(super) fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// The signs, the longest first.
const OPS: [&str; 23] = [
    "==", "!=", "<=", ">=", "+=", "-=", "-", "+", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",",
    ".", ":", "=", "<", ">",
];

fn fail(line: u32, message: &str) -> Error {
    Error {
        line,
        message: message.to_string(),
    }
}

/// Cut a file into words.
pub(super) fn tokenize(src: &str) -> Result<Vec<Token>, Error> {
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut i = 0;
    let mut line: u32 = 1;
    let mut depth: i32 = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            if depth == 0 {
                out.push(Token {
                    kind: Kind::Nl,
                    line,
                });
            }
            line += 1;
            i += 1;
            continue;
        }
        if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
            continue;
        }
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '"' {
            let (text, next) = read_text(&chars, i, line)?;
            out.push(Token {
                kind: Kind::Str(text),
                line,
            });
            i = next;
            continue;
        }
        let after_value = matches!(
            out.last().map(|t| &t.kind),
            Some(Kind::Num(_) | Kind::Id(_) | Kind::Str(_) | Kind::Op(")" | "]"))
        );
        let starts_number =
            c.is_ascii_digit() || (c == '.' && !after_value && next_is_digit(&chars, i + 1));
        if starts_number {
            let (n, next) = read_number(&chars, i);
            out.push(Token {
                kind: Kind::Num(n),
                line,
            });
            i = next;
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(Token {
                kind: Kind::Id(chars[start..i].iter().collect()),
                line,
            });
            continue;
        }
        let Some(&op) = OPS.iter().find(|o| starts_with(&chars, i, o)) else {
            return Err(fail(line, &format!("unexpected character {c}")));
        };
        match op {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
        out.push(Token {
            kind: Kind::Op(op),
            line,
        });
        i += op.len();
    }
    out.push(Token {
        kind: Kind::Nl,
        line,
    });
    out.push(Token {
        kind: Kind::Eof,
        line,
    });
    Ok(out)
}

fn starts_with(chars: &[char], at: usize, word: &str) -> bool {
    word.chars()
        .enumerate()
        .all(|(k, w)| chars.get(at + k) == Some(&w))
}

fn next_is_digit(chars: &[char], at: usize) -> bool {
    chars.get(at).is_some_and(char::is_ascii_digit)
}

/// A text between quotes.
/// `\n` is a line break and a backslash gives the next character.
fn read_text(chars: &[char], open: usize, line: u32) -> Result<(String, usize), Error> {
    let unclosed = || fail(line, "a text is not closed");
    let mut text = String::new();
    let mut j = open + 1;
    loop {
        match chars.get(j) {
            None | Some('\n') => return Err(unclosed()),
            Some('"') => return Ok((text, j + 1)),
            Some('\\') => {
                j += 1;
                match chars.get(j) {
                    None | Some('\n') => return Err(unclosed()),
                    Some('n') => text.push('\n'),
                    Some(&other) => text.push(other),
                }
            }
            Some(&other) => text.push(other),
        }
        j += 1;
    }
}

/// Digits with an optional fraction, then an optional unit: `ms` or `s`.
fn read_number(chars: &[char], start: usize) -> (f64, usize) {
    let mut j = start;
    while chars.get(j).is_some_and(char::is_ascii_digit) {
        j += 1;
    }
    if chars.get(j) == Some(&'.') && next_is_digit(chars, j + 1) {
        j += 1;
        while chars.get(j).is_some_and(char::is_ascii_digit) {
            j += 1;
        }
    }
    let digits: String = chars[start..j].iter().collect();
    let value: f64 = digits.parse().unwrap_or(0.0);
    if starts_with(chars, j, "ms") {
        (value, j + 2)
    } else if starts_with(chars, j, "s") {
        (value * 1000.0, j + 1)
    } else {
        (value, j)
    }
}
