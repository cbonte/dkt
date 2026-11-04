//! The tree that the reader of a scenes file gives.
//!
//! The tree serialises to the same JSON as the reader of the page, so that a page can play it.
//! Every node has a kind in `k` and the line it began on in `line`, except a literal.

use serde::Serialize;

/// The value of a literal.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Text(String),
    Bool(bool),
    None,
}

/// An expression.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Expr {
    Lit {
        v: Value,
    },
    Name {
        name: String,
        line: u32,
    },
    List {
        items: Vec<Expr>,
        line: u32,
    },
    Obj {
        pairs: Vec<(String, Expr)>,
        line: u32,
    },
    Neg {
        a: Box<Expr>,
        line: u32,
    },
    Not {
        a: Box<Expr>,
        line: u32,
    },
    And {
        a: Box<Expr>,
        b: Box<Expr>,
        line: u32,
    },
    Or {
        a: Box<Expr>,
        b: Box<Expr>,
        line: u32,
    },
    Cond {
        c: Box<Expr>,
        a: Box<Expr>,
        b: Box<Expr>,
        line: u32,
    },
    /// An arithmetic operation, or 1 comparison.
    Bin {
        op: String,
        a: Box<Expr>,
        b: Box<Expr>,
        line: u32,
    },
    /// 2 or more comparisons in a row.
    /// Each holds between neighbours.
    Chain {
        first: Box<Expr>,
        rest: Vec<(String, Expr)>,
        line: u32,
    },
    Prop {
        a: Box<Expr>,
        name: String,
        line: u32,
    },
    Index {
        a: Box<Expr>,
        i: Box<Expr>,
        line: u32,
    },
    Slice {
        a: Box<Expr>,
        lo: Option<Box<Expr>>,
        hi: Option<Box<Expr>>,
        line: u32,
    },
    Comp {
        e: Box<Expr>,
        names: Vec<String>,
        src: Box<Expr>,
        cond: Option<Box<Expr>>,
        line: u32,
    },
    Call(Call),
}

/// A call, in an expression or as a statement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Call {
    pub f: Box<Expr>,
    pub list: Vec<Expr>,
    pub named: Vec<(String, Expr)>,
    pub line: u32,
    /// True when the call is a statement.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stmt: bool,
}

/// A statement.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Stmt {
    Let {
        name: String,
        e: Expr,
        line: u32,
    },
    Set {
        target: Expr,
        op: String,
        e: Expr,
        line: u32,
    },
    If {
        arms: Vec<(Expr, Vec<Stmt>)>,
        other: Option<Vec<Stmt>>,
        line: u32,
    },
    For {
        names: Vec<String>,
        src: Expr,
        body: Vec<Stmt>,
        line: u32,
    },
    While {
        c: Expr,
        body: Vec<Stmt>,
        line: u32,
    },
    Function {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        line: u32,
    },
    Return {
        e: Option<Expr>,
        line: u32,
    },
    Parallel {
        branches: Vec<Vec<Stmt>>,
        line: u32,
    },
    ParallelFor {
        names: Vec<String>,
        src: Expr,
        body: Vec<Stmt>,
        line: u32,
    },
    Async {
        name: String,
        body: Vec<Stmt>,
        line: u32,
    },
    Await {
        name: String,
        line: u32,
    },
    After {
        ms: Expr,
        body: Vec<Stmt>,
        line: u32,
    },
    Call(Call),
}

/// A scene: a key and the statements that tell it.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub key: String,
    pub line: u32,
    pub body: Vec<Stmt>,
}

/// A file: the shared statements, then the scenes in the order they are written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    pub shared: Vec<Stmt>,
    pub scenes: Vec<Scene>,
}

impl Program {
    /// The tree as JSON: `{"shared": [...], "scenes": {"key": [...]}}`.
    pub fn to_json(&self) -> serde_json::Value {
        let scenes: serde_json::Map<String, serde_json::Value> = self
            .scenes
            .iter()
            .map(|s| (s.key.clone(), json_of(&s.body)))
            .collect();
        serde_json::json!({ "shared": json_of(&self.shared), "scenes": scenes })
    }
}

fn json_of(body: &[Stmt]) -> serde_json::Value {
    // A statement holds only strings, numbers and nested nodes, which always serialise.
    serde_json::to_value(body).unwrap_or(serde_json::Value::Null)
}

/// A mistake in a scenes file, at a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: u32,
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Error {}
