//! Reader conditions: a block, a page or a section shown only to some readers.
//!
//! The properties declare the attributes of a reader in `[reader]`, each condition as an
//! expression in `[conditions]`, and the renders in `[render.NAME]`.
//! A document names conditions, never writes an expression.
//! `<!-- site: if NAME... -->` opens a conditional block, `<!-- site: end if -->` closes it.
//! The key `if` of a `page` annotation names the conditions of the page, and of the pages below
//! an `index.md`.
//!
//! An expression is true, false or unknown for a reader.
//! A list of names is shown when every name is true.
//! A render admits some names at build: what it does not admit is removed from every output.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde_json::{Value, json};

use crate::annotation::{self, Kind};
use crate::parse::parser_options;

/// The words of an expression that are not names.
const KEYWORDS: [&str; 4] = ["or", "and", "not", "in"];

/// The text that stands where a block removed at build was, so that the blocks around it stay apart.
pub const REMOVED: &str = "<!-- dkt -->";

/// True for a name of an attribute or of a condition: `[a-z][a-z0-9_-]*`.
pub fn is_name(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// True for a value written without quotes: `[A-Za-z0-9_.:-]+`.
fn is_bare_value(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.:-".contains(c))
}

/// The names that the `if` of an annotation lists, or the message that refuses an expression.
pub fn names_of(words: &str) -> Result<Vec<String>, String> {
    let list: Vec<&str> = words.split_whitespace().collect();
    if list.is_empty() {
        return Err("'if' needs the name of a condition".to_string());
    }
    if list.iter().all(|w| is_name(w) && !KEYWORDS.contains(w)) {
        let mut out: Vec<String> = Vec::new();
        for word in list {
            if !out.iter().any(|n| n == word) {
                out.push(word.to_string());
            }
        }
        return Ok(out);
    }
    let text = list.join(" ");
    Err(format!(
        "'{text}' is an expression: declare it in [conditions] as NAME = {{ if = \"{}\" }}, and name it here",
        text.replace('"', "\\\"")
    ))
}

/// An expression of `[conditions]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Or(Vec<Expr>),
    And(Vec<Expr>),
    Not(Box<Expr>),
    Eq(String, String),
    Ne(String, String),
    In(String, Vec<String>),
}

/// The value of an expression for a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truth {
    True,
    False,
    Unknown,
}

/// A reader: the values of each attribute it has. An attribute it lacks is absent.
pub type Reader = BTreeMap<String, BTreeSet<String>>;

impl Expr {
    /// The value for `reader`: an atom on an absent attribute is unknown.
    pub fn eval(&self, reader: &Reader) -> Truth {
        let atom = |attr: &str, test: &dyn Fn(&BTreeSet<String>) -> bool| match reader.get(attr) {
            Some(values) if test(values) => Truth::True,
            Some(_) => Truth::False,
            None => Truth::Unknown,
        };
        match self {
            Expr::Eq(a, v) => atom(a, &|set| set.contains(v)),
            Expr::Ne(a, v) => atom(a, &|set| !set.contains(v)),
            Expr::In(a, list) => atom(a, &|set| list.iter().any(|v| set.contains(v))),
            Expr::Not(inner) => match inner.eval(reader) {
                Truth::True => Truth::False,
                Truth::False => Truth::True,
                Truth::Unknown => Truth::Unknown,
            },
            Expr::And(list) => {
                let values: Vec<Truth> = list.iter().map(|e| e.eval(reader)).collect();
                if values.contains(&Truth::False) {
                    Truth::False
                } else if values.contains(&Truth::Unknown) {
                    Truth::Unknown
                } else {
                    Truth::True
                }
            }
            Expr::Or(list) => {
                let values: Vec<Truth> = list.iter().map(|e| e.eval(reader)).collect();
                if values.contains(&Truth::True) {
                    Truth::True
                } else if values.contains(&Truth::Unknown) {
                    Truth::Unknown
                } else {
                    Truth::False
                }
            }
        }
    }

    /// The tree that the manifest writes: `or`, `and`, `not`, `eq`, `ne` and `in`.
    pub fn to_json(&self) -> Value {
        match self {
            Expr::Or(list) => json!({ "or": list.iter().map(Expr::to_json).collect::<Vec<_>>() }),
            Expr::And(list) => json!({ "and": list.iter().map(Expr::to_json).collect::<Vec<_>>() }),
            Expr::Not(inner) => json!({ "not": inner.to_json() }),
            Expr::Eq(a, v) => json!({ "eq": [a, v] }),
            Expr::Ne(a, v) => json!({ "ne": [a, v] }),
            Expr::In(a, list) => json!({ "in": [a, list] }),
        }
    }

    /// The expression that a tree of the manifest stands for.
    pub fn from_json(value: &Value) -> Result<Expr> {
        let Some(object) = value.as_object().filter(|o| o.len() == 1) else {
            bail!("a condition is an object with 1 key: {value}");
        };
        let (key, inner) = object.iter().next().expect("1 key");
        let pair = |inner: &Value| -> Result<(String, Value)> {
            match inner.as_array().map(Vec::as_slice) {
                Some([Value::String(a), v]) => Ok((a.clone(), v.clone())),
                _ => bail!("'{key}' takes an attribute and a value: {inner}"),
            }
        };
        let text = |v: &Value| -> Result<String> {
            v.as_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow::anyhow!("a value is a string: {v}"))
        };
        let list = |inner: &Value| -> Result<Vec<Expr>> {
            inner
                .as_array()
                .ok_or_else(|| anyhow::anyhow!("'{key}' takes a list: {inner}"))?
                .iter()
                .map(Expr::from_json)
                .collect()
        };
        Ok(match key.as_str() {
            "or" => Expr::Or(list(inner)?),
            "and" => Expr::And(list(inner)?),
            "not" => Expr::Not(Box::new(Expr::from_json(inner)?)),
            "eq" => {
                let (a, v) = pair(inner)?;
                Expr::Eq(a, text(&v)?)
            }
            "ne" => {
                let (a, v) = pair(inner)?;
                Expr::Ne(a, text(&v)?)
            }
            "in" => {
                let (a, v) = pair(inner)?;
                let values = v
                    .as_array()
                    .ok_or_else(|| anyhow::anyhow!("'in' takes a list of values: {v}"))?
                    .iter()
                    .map(text)
                    .collect::<Result<Vec<_>>>()?;
                Expr::In(a, values)
            }
            other => bail!("'{other}' is not an operator of a condition"),
        })
    }

    /// Calls `f` with each attribute and the values it is compared with.
    fn atoms(&self, f: &mut impl FnMut(&str, &[String])) {
        match self {
            Expr::Or(list) | Expr::And(list) => list.iter().for_each(|e| e.atoms(f)),
            Expr::Not(inner) => inner.atoms(f),
            Expr::Eq(a, v) | Expr::Ne(a, v) => f(a, std::slice::from_ref(v)),
            Expr::In(a, list) => f(a, list),
        }
    }
}

/// A token of an expression, with the position of its first character from 1.
#[derive(Debug, PartialEq)]
enum Token {
    Open,
    Close,
    Comma,
    Equal,
    NotEqual,
    Word(String),
    Quoted(String),
}

fn tokens(text: &str) -> Result<Vec<(usize, Token)>, (usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let at = i + 1;
        match c {
            c if c.is_whitespace() => i += 1,
            '(' => {
                out.push((at, Token::Open));
                i += 1;
            }
            ')' => {
                out.push((at, Token::Close));
                i += 1;
            }
            ',' => {
                out.push((at, Token::Comma));
                i += 1;
            }
            '=' => {
                out.push((at, Token::Equal));
                i += 1;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                out.push((at, Token::NotEqual));
                i += 2;
            }
            '"' => {
                let end = (i + 1..chars.len())
                    .find(|&k| chars[k] == '"')
                    .ok_or((at, "a quote is never closed".to_string()))?;
                out.push((at, Token::Quoted(chars[i + 1..end].iter().collect())));
                i = end + 1;
            }
            c if c.is_ascii_alphanumeric() || "_.:-".contains(c) => {
                let end = (i..chars.len())
                    .find(|&k| !(chars[k].is_ascii_alphanumeric() || "_.:-".contains(chars[k])))
                    .unwrap_or(chars.len());
                out.push((at, Token::Word(chars[i..end].iter().collect())));
                i = end;
            }
            c => return Err((at, format!("'{c}' is not part of an expression"))),
        }
    }
    Ok(out)
}

/// Reads the grammar of an expression from its tokens.
struct Reading {
    tokens: Vec<(usize, Token)>,
    at: usize,
    end: usize,
}

impl Reading {
    fn position(&self) -> usize {
        self.tokens.get(self.at).map_or(self.end, |(p, _)| *p)
    }

    fn fail<T>(&self, why: &str) -> Result<T, (usize, String)> {
        Err((self.position(), why.to_string()))
    }

    fn keyword(&mut self, word: &str) -> bool {
        if matches!(self.tokens.get(self.at), Some((_, Token::Word(w))) if w == word) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn take(&mut self, token: &Token) -> bool {
        if self.tokens.get(self.at).is_some_and(|(_, t)| t == token) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn or(&mut self) -> Result<Expr, (usize, String)> {
        let mut list = vec![self.and()?];
        while self.keyword("or") {
            list.push(self.and()?);
        }
        Ok(if list.len() == 1 {
            list.remove(0)
        } else {
            Expr::Or(list)
        })
    }

    fn and(&mut self) -> Result<Expr, (usize, String)> {
        let mut list = vec![self.not()?];
        while self.keyword("and") {
            list.push(self.not()?);
        }
        Ok(if list.len() == 1 {
            list.remove(0)
        } else {
            Expr::And(list)
        })
    }

    fn not(&mut self) -> Result<Expr, (usize, String)> {
        if self.keyword("not") {
            return Ok(Expr::Not(Box::new(self.not()?)));
        }
        self.atom()
    }

    fn value(&mut self) -> Result<String, (usize, String)> {
        match self.tokens.get(self.at) {
            Some((_, Token::Word(w))) if is_bare_value(w) => {
                let w = w.clone();
                self.at += 1;
                Ok(w)
            }
            Some((_, Token::Quoted(q))) => {
                let q = q.clone();
                self.at += 1;
                Ok(q)
            }
            _ => self.fail("a value is expected"),
        }
    }

    fn atom(&mut self) -> Result<Expr, (usize, String)> {
        if self.take(&Token::Open) {
            let inner = self.or()?;
            if !self.take(&Token::Close) {
                return self.fail("a ) is expected");
            }
            return Ok(inner);
        }
        let attr = match self.tokens.get(self.at) {
            Some((_, Token::Word(w))) if is_name(w) && !KEYWORDS.contains(&w.as_str()) => w.clone(),
            _ => return self.fail("an attribute is expected"),
        };
        self.at += 1;
        if self.take(&Token::Equal) {
            return Ok(Expr::Eq(attr, self.value()?));
        }
        if self.take(&Token::NotEqual) {
            return Ok(Expr::Ne(attr, self.value()?));
        }
        if self.keyword("in") {
            if !self.take(&Token::Open) {
                return self.fail("a ( is expected after in");
            }
            let mut values = vec![self.value()?];
            while self.take(&Token::Comma) {
                values.push(self.value()?);
            }
            if !self.take(&Token::Close) {
                return self.fail("a ) is expected");
            }
            return Ok(Expr::In(attr, values));
        }
        self.fail("=, != or in is expected")
    }
}

/// Parses an expression. An error gives the position of the character, from 1, and why.
pub fn parse(text: &str) -> Result<Expr, (usize, String)> {
    let tokens = tokens(text)?;
    let mut reading = Reading {
        tokens,
        at: 0,
        end: text.chars().count() + 1,
    };
    let expr = reading.or()?;
    if reading.at < reading.tokens.len() {
        return reading.fail("the expression ends before this");
    }
    Ok(expr)
}

/// The values an attribute of `[reader]` allows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Allowed {
    Any,
    Values(Vec<String>),
}

/// A condition of `[conditions]`.
#[derive(Clone, Debug)]
pub struct Condition {
    pub expr: Expr,
}

/// The tables of the properties, checked.
#[derive(Clone, Debug, Default)]
pub struct Declared {
    pub reader: Option<BTreeMap<String, Allowed>>,
    pub conditions: BTreeMap<String, Condition>,
    /// The names each render admits, or none for a render without `conditions`.
    pub renders: BTreeMap<String, Option<Vec<String>>>,
}

impl Declared {
    /// Checks the tables `[reader]`, `[conditions]` and `[render.NAME]`.
    pub fn from_config(cfg: &crate::site::config::Config) -> Result<Declared> {
        Declared::from_tables(cfg.reader.as_ref(), &cfg.conditions, &cfg.render)
    }

    /// Checks the tables `[reader]`, `[conditions]` and `[render.NAME]`, given each.
    pub fn from_tables(
        reader: Option<&toml::Table>,
        declared: &BTreeMap<String, crate::site::config::ConditionDecl>,
        render: &BTreeMap<String, crate::site::config::RenderDecl>,
    ) -> Result<Declared> {
        let reader = match reader {
            None => None,
            Some(table) => {
                let mut out = BTreeMap::new();
                for (name, value) in table {
                    if !is_name(name) {
                        bail!(
                            "[reader]: '{name}' is not the name of an attribute, written [a-z][a-z0-9_-]*"
                        );
                    }
                    let allowed = match value {
                        toml::Value::String(s) if s == "*" => Allowed::Any,
                        toml::Value::Array(list) => Allowed::Values(
                            list.iter()
                                .map(|v| {
                                    v.as_str().map(str::to_string).ok_or_else(|| {
                                        anyhow::anyhow!(
                                            "[reader]: the values of '{name}' are strings"
                                        )
                                    })
                                })
                                .collect::<Result<_>>()?,
                        ),
                        _ => {
                            bail!("[reader]: '{name}' is a list of values, or \"*\" for any value")
                        }
                    };
                    out.insert(name.clone(), allowed);
                }
                Some(out)
            }
        };
        let mut conditions = BTreeMap::new();
        for (name, decl) in declared {
            if !is_name(name) || KEYWORDS.contains(&name.as_str()) {
                bail!(
                    "[conditions]: '{name}' is not the name of a condition, written [a-z][a-z0-9_-]*"
                );
            }
            let expr = parse(&decl.expr).map_err(|(at, why)| {
                anyhow::anyhow!(
                    "[conditions]: the condition '{name}' does not parse at position {at}: {why}"
                )
            })?;
            let Some(reader) = &reader else {
                bail!(
                    "[conditions]: the condition '{name}' needs a [reader] table that declares its attributes"
                );
            };
            let mut problem = None;
            expr.atoms(&mut |attr, values| {
                if problem.is_some() {
                    return;
                }
                match reader.get(attr) {
                    None => {
                        problem = Some(format!(
                            "[conditions]: the condition '{name}' reads '{attr}', which [reader] does not declare"
                        ))
                    }
                    Some(Allowed::Values(allowed)) => {
                        if let Some(v) = values.iter().find(|v| !allowed.contains(v)) {
                            problem = Some(format!(
                                "[conditions]: the condition '{name}' compares '{attr}' with '{v}', which [reader] does not list"
                            ));
                        }
                    }
                    Some(Allowed::Any) => {}
                }
            });
            if let Some(problem) = problem {
                bail!("{problem}");
            }
            conditions.insert(name.clone(), Condition { expr });
        }
        let mut renders = BTreeMap::new();
        for (name, decl) in render {
            if let Some(list) = &decl.conditions {
                for n in list.iter().filter(|n| *n != "*") {
                    if !conditions.contains_key(n) {
                        bail!(
                            "[render.{name}]: '{n}' is not a condition that [conditions] declares"
                        );
                    }
                }
            }
            renders.insert(name.clone(), decl.conditions.clone());
        }
        Ok(Declared {
            reader,
            conditions,
            renders,
        })
    }

    /// What the render `name` admits. No render admits nothing.
    pub fn admit(&self, render: Option<&str>) -> Result<Admit> {
        let Some(name) = render else {
            return Ok(Admit::Nothing);
        };
        let Some(list) = self.renders.get(name) else {
            bail!(
                "the render '{name}' is not declared: add a table [render.{name}] to the properties"
            );
        };
        Ok(match list {
            None => Admit::Nothing,
            Some(list) if list.iter().any(|n| n == "*") => Admit::All,
            Some(list) => Admit::Names(list.iter().cloned().collect()),
        })
    }

    /// The first name of `names` that `[conditions]` does not declare.
    pub fn unknown<'a>(&self, names: &'a [String]) -> Option<&'a str> {
        names
            .iter()
            .find(|n| !self.conditions.contains_key(*n))
            .map(String::as_str)
    }

    /// The table `reader` of the manifest.
    pub fn reader_json(&self) -> Value {
        let mut out = serde_json::Map::new();
        for (name, allowed) in self.reader.iter().flatten() {
            out.insert(
                name.clone(),
                match allowed {
                    Allowed::Any => json!("*"),
                    Allowed::Values(list) => json!(list),
                },
            );
        }
        Value::Object(out)
    }

    /// The table `conditions` of the manifest: the conditions that `admit` admits, as trees.
    pub fn conditions_json(&self, admit: &Admit) -> Value {
        let mut out = serde_json::Map::new();
        for (name, condition) in &self.conditions {
            if admit.admits(std::slice::from_ref(name)) {
                out.insert(name.clone(), condition.expr.to_json());
            }
        }
        Value::Object(out)
    }
}

/// The conditions that a render admits at build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admit {
    Nothing,
    All,
    Names(BTreeSet<String>),
}

impl Admit {
    /// Whether every name of `list` is admitted. An empty list always is.
    pub fn admits(&self, list: &[String]) -> bool {
        list.iter().all(|n| match self {
            Admit::Nothing => false,
            Admit::All => true,
            Admit::Names(set) => set.contains(n),
        })
    }
}

/// Whether a list of names is shown to a reader: every name is a condition that is true.
pub fn shown(list: &[String], conditions: &BTreeMap<String, Expr>, reader: &Reader) -> bool {
    list.iter().all(|n| {
        conditions
            .get(n)
            .is_some_and(|e| e.eval(reader) == Truth::True)
    })
}

/// The names of `parts`, each once, in the order they come.
pub fn joined<'a>(parts: impl IntoIterator<Item = &'a [String]>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in parts {
        for name in part {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
    }
    out
}

/// A conditional block of a document, from its `if` to its `end if`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The names its `if` lists.
    pub names: Vec<String>,
    /// The names of the blocks around it, outer first, then its own.
    pub full: Vec<String>,
    /// The bytes from the start of its `if` to the end of its `end if`.
    pub range: std::ops::Range<usize>,
}

/// What a document says of its conditions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// The names that the `if` of its `page` annotations lists.
    pub page: Vec<String>,
    /// Its conditional blocks, in the order they open.
    pub blocks: Vec<Block>,
}

impl Scan {
    /// Every name the document uses.
    pub fn names(&self) -> Vec<String> {
        joined(
            std::iter::once(self.page.as_slice())
                .chain(self.blocks.iter().map(|b| b.names.as_slice())),
        )
    }
}

/// A problem of a document, with the byte where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub offset: usize,
    pub message: String,
}

/// What a line of HTML says of a condition.
enum Marker {
    If(Result<Vec<String>, String>),
    EndIf,
}

/// The marker of a condition that `html` is, when it is one.
fn marker(html: &str) -> Option<Marker> {
    let body = annotation::comment(html)?;
    let rest = body.trim().strip_prefix("site:")?.trim_start();
    let mut words = rest.split_whitespace();
    match words.next()? {
        "if" => Some(Marker::If(match annotation::from_html(html)? {
            Ok(note) => Ok(note
                .get("if")
                .unwrap_or_default()
                .split_whitespace()
                .map(str::to_string)
                .collect()),
            Err(why) => Err(why),
        })),
        "end" if words.next() == Some("if") => Some(Marker::EndIf),
        _ => None,
    }
}

/// Whether `html` starts a comment that opens or closes a condition, whole or not.
fn names_a_condition(html: &str) -> bool {
    let Some(rest) = html.trim_start().strip_prefix("<!--") else {
        return false;
    };
    let Some(rest) = rest.trim_start().strip_prefix("site:") else {
        return false;
    };
    let mut words = rest.split_whitespace();
    match words.next() {
        Some("if") => true,
        Some("end") => words
            .next()
            .is_some_and(|w| w.trim_end_matches("-->") == "if"),
        _ => false,
    }
}

/// Reads the conditions of a document, and checks how its blocks are written.
///
/// A block opens and closes in the same container, and nests with the widgets.
/// The `h1` of a page and a `page` annotation stay out of a block.
/// A page of slides holds no cut, `slide` or `say` inside a block.
pub fn scan(md: &str) -> Result<Scan, Problem> {
    let mut out = Scan::default();
    // What is open: a block with its names, start, container and depth, or a widget.
    enum Open {
        Block(Vec<String>, usize, usize),
        Widget,
    }
    let mut open: Vec<Open> = Vec::new();
    // The containers that are open, each by the place of its start.
    let mut containers: Vec<usize> = Vec::new();
    let mut slides = false;
    let mut cut_inside: Option<usize> = None;
    let fail = |offset: usize, message: String| Err(Problem { offset, message });
    let in_block = |open: &[Open]| open.iter().any(|o| matches!(o, Open::Block(..)));
    let widgets_open = |open: &[Open]| open.iter().any(|o| matches!(o, Open::Widget));
    for (n, (event, range)) in Parser::new_ext(md, parser_options())
        .into_offset_iter()
        .enumerate()
    {
        match &event {
            Event::Start(Tag::HtmlBlock) | Event::End(TagEnd::HtmlBlock) => {}
            Event::Start(Tag::Heading { level, .. }) => {
                let level = *level as u8;
                if level == 1 && in_block(&open) {
                    return fail(
                        range.start,
                        "the h1 of the page is inside a conditional block: the title of a page is shown to every reader of the page".to_string(),
                    );
                }
                if level == 2 && in_block(&open) && !widgets_open(&open) {
                    cut_inside.get_or_insert(range.start);
                }
                containers.push(n);
            }
            Event::Start(_) => containers.push(n),
            Event::End(_) => {
                containers.pop();
            }
            Event::Rule if in_block(&open) && !widgets_open(&open) => {
                cut_inside.get_or_insert(range.start);
            }
            Event::InlineHtml(html) if names_a_condition(html) => {
                return fail(
                    range.start,
                    "a condition stands on a line of its own, never inside a line".to_string(),
                );
            }
            Event::Html(html) => {
                if let Some(marker) = marker(html) {
                    let container = containers.last().copied().unwrap_or(usize::MAX);
                    match marker {
                        Marker::If(Err(why)) => return fail(range.start, why),
                        Marker::If(Ok(names)) => {
                            open.push(Open::Block(names, range.start, container));
                        }
                        Marker::EndIf => match open.pop() {
                            Some(Open::Block(names, start, at)) if at == container => {
                                let full = joined(
                                    open.iter()
                                        .filter_map(|o| match o {
                                            Open::Block(n, ..) => Some(n.as_slice()),
                                            Open::Widget => None,
                                        })
                                        .chain(std::iter::once(names.as_slice())),
                                );
                                let place = out
                                    .blocks
                                    .iter()
                                    .position(|b| b.range.start > start)
                                    .unwrap_or(out.blocks.len());
                                out.blocks.insert(
                                    place,
                                    Block {
                                        names,
                                        full,
                                        range: start..range.end,
                                    },
                                );
                            }
                            Some(Open::Block(..)) => {
                                return fail(
                                    range.start,
                                    "this end if is not in the same block as its if: open and close a condition at the same level".to_string(),
                                );
                            }
                            Some(Open::Widget) => {
                                return fail(
                                    range.start,
                                    "this end if closes a widget: close the widget with an end first".to_string(),
                                );
                            }
                            None => {
                                return fail(
                                    range.start,
                                    "an end if with no if before it".to_string(),
                                );
                            }
                        },
                    }
                    continue;
                }
                if names_a_condition(html) {
                    return fail(
                        range.start,
                        "a condition is written in 1 comment on 1 line".to_string(),
                    );
                }
                let Some(parsed) = annotation::from_html(html) else {
                    continue;
                };
                let note = match parsed {
                    Ok(note) => note,
                    Err(why) if html.contains("site: page") && html.contains(" if=") => {
                        return fail(range.start, why);
                    }
                    Err(_) => continue,
                };
                match note.kind {
                    Kind::Page => {
                        if in_block(&open) {
                            return fail(
                                range.start,
                                "a page annotation is inside a conditional block: write it outside, it applies to the whole page".to_string(),
                            );
                        }
                        if let Some(names) = note.get("if") {
                            out.page = joined([
                                out.page.as_slice(),
                                &names
                                    .split_whitespace()
                                    .map(str::to_string)
                                    .collect::<Vec<_>>(),
                            ]);
                        }
                        slides |= note.has("slides");
                    }
                    Kind::Replace | Kind::Widget => open.push(Open::Widget),
                    Kind::End => match open.pop() {
                        Some(Open::Block(_, start, _)) => {
                            return fail(
                                start,
                                "this conditional block holds the end of a widget that opens before it: close the block first".to_string(),
                            );
                        }
                        Some(Open::Widget) | None => {}
                    },
                    Kind::Slide | Kind::Say if in_block(&open) => {
                        cut_inside.get_or_insert(range.start);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if let Some(Open::Block(_, start, _)) = open.iter().find(|o| matches!(o, Open::Block(..))) {
        return fail(*start, "this if is never closed by an end if".to_string());
    }
    if slides && let Some(at) = cut_inside {
        return fail(
            at,
            "a page of slides holds a cut, a slide or a say inside a conditional block: a block stays inside 1 slide".to_string(),
        );
    }
    Ok(out)
}

/// The line, from 1, of the byte `offset` of `text`.
pub fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count() + 1
}

/// The Markdown without the blocks that `admit` refuses, and the text of those blocks.
/// A removed block leaves a mark that keeps the blocks around it apart.
pub fn keep(md: &str, scan: &Scan, admit: &Admit) -> (String, String) {
    let mut kept = String::with_capacity(md.len());
    let mut removed = String::new();
    let mut at = 0;
    for block in &scan.blocks {
        if block.range.start < at || admit.admits(&block.full) {
            continue;
        }
        kept.push_str(&md[at..block.range.start]);
        kept.push_str(REMOVED);
        kept.push('\n');
        removed.push_str(&md[block.range.clone()]);
        removed.push_str("\n\n");
        at = block.range.end;
    }
    kept.push_str(&md[at..]);
    (kept, removed)
}

/// The tables of a properties file that the conditions read. The other tables are left aside.
#[derive(serde::Deserialize)]
struct Tables {
    reader: Option<toml::Table>,
    #[serde(default)]
    conditions: BTreeMap<String, crate::site::config::ConditionDecl>,
    #[serde(default)]
    render: BTreeMap<String, crate::site::config::RenderDecl>,
}

/// The properties file of the folder `dir`, or of the nearest folder above it.
pub fn find_properties(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .map(|d| d.join(crate::site::DEFAULT_CONFIG))
        .find(|p| p.is_file())
}

/// The Markdown `md` of the document `src` with the conditional blocks that the render `name` of
/// the properties file `config` admits.
/// The other conditional blocks are removed.
/// A name that `[conditions]` does not declare stops, as on a site.
pub fn apply_render(md: &str, src: &str, config: &Path, name: &str) -> Result<String> {
    let text = std::fs::read_to_string(config)
        .with_context(|| format!("cannot read {}", config.display()))?;
    let text = crate::site::include::expand(text, config)?;
    let tables: Tables = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))?;
    let declared =
        Declared::from_tables(tables.reader.as_ref(), &tables.conditions, &tables.render)?;
    let admit = declared.admit(Some(name))?;
    let found =
        scan(md).map_err(|p| anyhow::anyhow!("{src}:{}: {}", line_of(md, p.offset), p.message))?;
    let names = found.names();
    if let Some(unknown) = declared.unknown(&names) {
        bail!(
            "{src}: the condition '{unknown}' is not declared in [conditions] of {}",
            config.display()
        );
    }
    Ok(keep(md, &found, &admit).0)
}

/// The Markdown of a document with the conditional blocks that the render `name` admits, all of
/// them without a render.
/// `file` is the document, none for the standard input.
/// The properties file is searched from the folder of the document, or from the current folder
/// for the standard input.
pub fn for_render(markdown: String, file: Option<&Path>, name: Option<&str>) -> Result<String> {
    let Some(name) = name else {
        return Ok(markdown);
    };
    let start = match file.and_then(Path::parent) {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let start = std::fs::canonicalize(&start)
        .with_context(|| format!("cannot read the folder {}", start.display()))?;
    let Some(config) = find_properties(&start) else {
        bail!(
            "--render {name}: no {} in {} or in a folder above it",
            crate::site::DEFAULT_CONFIG,
            start.display()
        );
    };
    let src = file.map_or_else(|| "the input".to_string(), |p| p.display().to_string());
    apply_render(&markdown, &src, &config, name)
}

/// The Markdown without any conditional block: what every reader sees.
pub fn public(md: &str) -> String {
    match scan(md) {
        Ok(found) => keep(md, &found, &Admit::Nothing).0,
        Err(_) => String::new(),
    }
}

/// The reader that a file of `dkt prune` describes: each attribute with a list of values.
pub fn reader_from_json(value: &Value) -> Result<Reader> {
    let Some(object) = value.as_object() else {
        bail!("a reader is an object, such as {{\"role\": [\"staff\"]}}");
    };
    let mut out = Reader::new();
    for (name, values) in object {
        let Some(list) = values.as_array() else {
            bail!("the attribute '{name}' of the reader is a list of values");
        };
        let mut set = BTreeSet::new();
        for v in list {
            let Some(v) = v.as_str() else {
                bail!("the values of '{name}' are strings");
            };
            set.insert(v.to_string());
        }
        out.insert(name.clone(), set);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(pairs: &[(&str, &[&str])]) -> Reader {
        pairs
            .iter()
            .map(|(a, vs)| (a.to_string(), vs.iter().map(|v| v.to_string()).collect()))
            .collect()
    }

    fn value(text: &str, r: &Reader) -> Truth {
        parse(text).expect("an expression").eval(r)
    }

    #[test]
    fn the_grammar_reads_the_operators_with_their_precedence() {
        assert_eq!(
            parse("role = staff or role = superuser").unwrap(),
            Expr::Or(vec![
                Expr::Eq("role".into(), "staff".into()),
                Expr::Eq("role".into(), "superuser".into())
            ])
        );
        assert_eq!(
            parse("not a = x and b != \"y z\" or c in (1, 2.5)").unwrap(),
            Expr::Or(vec![
                Expr::And(vec![
                    Expr::Not(Box::new(Expr::Eq("a".into(), "x".into()))),
                    Expr::Ne("b".into(), "y z".into()),
                ]),
                Expr::In("c".into(), vec!["1".into(), "2.5".into()]),
            ])
        );
        assert_eq!(
            parse("not (a=x or b=y)").unwrap(),
            Expr::Not(Box::new(Expr::Or(vec![
                Expr::Eq("a".into(), "x".into()),
                Expr::Eq("b".into(), "y".into())
            ])))
        );
    }

    #[test]
    fn an_expression_that_does_not_parse_gives_its_position() {
        assert_eq!(parse("role = ").unwrap_err().0, 8);
        assert_eq!(parse("role staff").unwrap_err().0, 6);
        assert_eq!(parse("(a = x").unwrap_err().0, 7);
        assert_eq!(parse("a = x b = y").unwrap_err().0, 7);
        assert_eq!(parse("a = \"x").unwrap_err().0, 5);
        assert_eq!(parse("a in x").unwrap_err().0, 6);
        assert_eq!(parse("Role = x").unwrap_err().0, 1);
        assert_eq!(parse("a = x; b").unwrap_err().0, 6);
        assert!(parse("OR = x").is_err());
    }

    #[test]
    fn the_atoms_are_unknown_on_an_absent_attribute_and_the_empty_set_is_present() {
        let none = reader(&[]);
        let empty = reader(&[("role", &[])]);
        let staff = reader(&[("role", &["staff", "beta"])]);
        for text in ["role = staff", "role != staff", "role in (staff, x)"] {
            assert_eq!(value(text, &none), Truth::Unknown, "{text}");
        }
        assert_eq!(value("role = staff", &empty), Truth::False);
        assert_eq!(value("role != staff", &empty), Truth::True);
        assert_eq!(value("role in (staff, x)", &empty), Truth::False);
        assert_eq!(value("role = staff", &staff), Truth::True);
        assert_eq!(value("role != staff", &staff), Truth::False);
        assert_eq!(value("role in (x, beta)", &staff), Truth::True);
    }

    #[test]
    fn the_three_values_follow_the_table() {
        use Truth::*;
        // a = t is true, b = t is false, c = t is unknown.
        let r = reader(&[("a", &["t"]), ("b", &["f"])]);
        let of = |name: &str| match name {
            "T" => "a = t",
            "F" => "b = t",
            _ => "c = t",
        };
        let cases = [
            ("T", "T", True, True),
            ("T", "F", False, True),
            ("T", "U", Unknown, True),
            ("F", "F", False, False),
            ("F", "U", False, Unknown),
            ("U", "U", Unknown, Unknown),
        ];
        for (x, y, and, or) in cases {
            for (p, q) in [(x, y), (y, x)] {
                let text = format!("({}) and ({})", of(p), of(q));
                assert_eq!(value(&text, &r), and, "{text}");
                let text = format!("({}) or ({})", of(p), of(q));
                assert_eq!(value(&text, &r), or, "{text}");
            }
        }
        assert_eq!(value("not a = t", &r), False);
        assert_eq!(value("not b = t", &r), True);
        assert_eq!(value("not c = t", &r), Unknown);
    }

    #[test]
    fn a_list_is_shown_when_every_name_is_true() {
        let conditions: BTreeMap<String, Expr> = [("t", "a = t"), ("f", "b = t"), ("u", "c = t")]
            .iter()
            .map(|(n, e)| (n.to_string(), parse(e).unwrap()))
            .collect();
        let r = reader(&[("a", &["t"]), ("b", &["f"])]);
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert!(shown(&list(&["t"]), &conditions, &r));
        assert!(!shown(&list(&["t", "f"]), &conditions, &r));
        assert!(!shown(&list(&["u"]), &conditions, &r));
        assert!(!shown(&list(&["missing"]), &conditions, &r));
    }

    #[test]
    fn a_tree_of_the_manifest_reads_back_as_the_expression() {
        let expr = parse("not (a = x and b != y) or c in (1, 2)").unwrap();
        assert_eq!(Expr::from_json(&expr.to_json()).unwrap(), expr);
        assert_eq!(
            parse("a = x or a = y").unwrap().to_json(),
            json!({"or": [{"eq": ["a", "x"]}, {"eq": ["a", "y"]}]})
        );
        assert!(Expr::from_json(&json!({"xor": []})).is_err());
    }

    #[test]
    fn the_admission_of_a_render() {
        let names = |l: &[&str]| l.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert!(Admit::Nothing.admits(&[]));
        assert!(!Admit::Nothing.admits(&names(&["a"])));
        assert!(Admit::All.admits(&names(&["a", "b"])));
        let some = Admit::Names(["a".to_string()].into());
        assert!(some.admits(&names(&["a"])));
        assert!(!some.admits(&names(&["a", "b"])));
    }

    #[test]
    fn the_names_of_an_if_refuse_an_expression() {
        assert_eq!(names_of("admin beta admin").unwrap(), ["admin", "beta"]);
        let why = names_of("role = staff").unwrap_err();
        assert!(why.contains("declare it in [conditions]"), "{why}");
        assert!(why.contains("if = \"role = staff\""), "{why}");
        assert!(names_of("admin or beta").is_err());
        assert!(names_of("Admin").is_err());
        assert!(names_of("").is_err());
    }

    #[test]
    fn the_blocks_of_a_document_are_read_with_their_lists() {
        let md = "<!-- site: page if=\"p\" -->\n\n# T\n\nA\n\n<!-- site: if a -->\n\nB\n\n<!-- site: if b a -->\n\nC\n\n<!-- site: end if -->\n<!-- site: end if -->\n\nD\n";
        let s = scan(md).expect("a scan");
        assert_eq!(s.page, ["p"]);
        assert_eq!(s.blocks.len(), 2);
        assert_eq!(s.blocks[0].names, ["a"]);
        assert_eq!(s.blocks[1].full, ["a", "b"]);
        assert!(md[s.blocks[0].range.clone()].ends_with("<!-- site: end if -->\n"));
        assert_eq!(s.names(), ["p", "a", "b"]);
        let (kept, removed) = keep(md, &s, &Admit::Names(["a".to_string()].into()));
        assert!(kept.contains("B") && !kept.contains("C") && kept.contains("D"));
        assert!(removed.contains("C") && !removed.contains("B"));
        let (none, _) = keep(md, &s, &Admit::Nothing);
        assert!(!none.contains("B") && !none.contains("C") && none.contains("D"));
        assert!(none.contains(REMOVED));
        assert_eq!(public(md), none);
    }

    #[test]
    fn an_example_in_a_code_block_is_not_a_condition() {
        let md = "# T\n\n```\n<!-- site: if admin -->\n```\n\n`<!-- site: end if -->`\n";
        assert_eq!(scan(md).unwrap().blocks, []);
    }

    #[test]
    fn the_mistakes_of_a_document_stop_the_build() {
        let why = |md: &str| scan(md).expect_err("a problem").message;
        assert!(why("<!-- site: if a -->\n\nx\n").contains("never closed"));
        assert!(why("x\n\n<!-- site: end if -->\n").contains("no if before"));
        assert!(why("<!-- site: if a -->\n\n# T\n\n<!-- site: end if -->\n").contains("h1"));
        assert!(why("<!-- site: if role = staff -->\n").contains("declare it in [conditions]"));
        assert!(why("<!-- site: page if=\"a or b\" -->\n").contains("[conditions]"));
        assert!(why("text <!-- site: if a --> more\n").contains("own"));
        assert!(
            why("- a\n\n  <!-- site: if a -->\n\n  x\n\n<!-- site: end if -->\n")
                .contains("same block")
        );
        assert!(why("<!-- site: widget tabs -->\n\n<!-- site: if a -->\n\n<!-- site: end -->\n\n<!-- site: end if -->\n").contains("close the block first"));
        assert!(
            why("<!-- site: if a -->\n\n<!-- site: page title=x -->\n\n<!-- site: end if -->\n")
                .contains("page annotation")
        );
        assert!(why("<!-- site: page slides -->\n\n# T\n\n<!-- site: if a -->\n\n## S\n\n<!-- site: end if -->\n").contains("slides"));
        assert!(scan("<!-- site: page slides -->\n\n# T\n\n## S\n\n<!-- site: if a -->\n\nx\n\n<!-- site: end if -->\n").is_ok());
    }

    #[test]
    fn a_block_removed_from_a_list_item_leaves_the_list_whole() {
        let md = "- one\n\n  <!-- site: if a -->\n\n  secret\n\n  <!-- site: end if -->\n\n  after\n- two\n";
        let found = scan(md).expect("a scan");
        let (kept, _) = keep(md, &found, &Admit::Nothing);
        let html = crate::page::render(&kept, None).content;
        assert_eq!(html.matches("<ul>").count(), 1, "{kept:?} {html}");
        assert!(html.contains("after") && !html.contains("secret"), "{html}");
        assert!(!html.contains("dkt"), "{html}");
    }
}
