//! The names a scenes file may use.
//!
//! A name is defined by a `let`, a loop, a function of the story, a parameter, a function built into the
//! language or a name that the figure offers.
//! The check does not follow the order of the lines: a name defined anywhere in the file is known.

use std::collections::BTreeSet;

use super::ast::{Call, Error, Expr, Program, Stmt};

/// The functions built into the language.
pub const BUILTINS: &[&str] = &[
    "range",
    "len",
    "floor",
    "ceil",
    "round",
    "abs",
    "min",
    "max",
    "enumerate",
    "num",
    "trim",
    "sortBy",
    "hypot",
    "sin",
    "cos",
    "sqrt",
    "random",
    "str",
    "join",
    "fixed",
    "log",
];

/// What the figures offer to a story: values, verbs and functions.
pub const FIGURE_NAMES: &[&str] = &[
    "layers",
    "base",
    "top",
    "z",
    "step",
    "wait",
    "clock",
    "key",
    "cue",
    "tone",
    "noise",
    "hum",
    "hiss",
    "sound",
    "loop",
    "fade",
    "say",
    "stepText",
    "restText",
    "focus",
    "sentence",
    "label",
    "labelAt",
    "dot",
    "dotAt",
    "shape",
    "move",
    "moveAll",
    "follow",
    "travel",
    "travelPath",
    "compute",
    "wave",
    "grow",
    "light",
    "flash",
    "row",
    "rowNote",
    "plan",
    "delete",
    "addClass",
    "removeClass",
    "contains",
    "attr",
    "setAttr",
    "data",
    "retext",
    "style",
    "pos",
    "centre",
    "select",
    "query",
    "textWidth",
    "box",
    "named",
    "startOf",
    "lengthOf",
    "backwards",
    "sprite",
    "camera",
];

/// The names that nothing defines, as errors at the line of their first use.
pub fn unknown(program: &Program) -> Vec<Error> {
    let mut walk = Walk::default();
    walk.block(&program.shared);
    for scene in &program.scenes {
        walk.block(&scene.body);
    }
    let known: BTreeSet<&str> = BUILTINS.iter().chain(FIGURE_NAMES).copied().collect();
    let mut seen = BTreeSet::new();
    walk.used
        .into_iter()
        .filter(|(name, _)| !known.contains(name.as_str()) && !walk.defined.contains(name))
        .filter(|(name, _)| seen.insert(name.clone()))
        .map(|(name, line)| Error {
            line,
            message: format!("unknown name {name}"),
        })
        .collect()
}

#[derive(Default)]
struct Walk {
    defined: BTreeSet<String>,
    used: Vec<(String, u32)>,
}

impl Walk {
    fn block(&mut self, body: &[Stmt]) {
        body.iter().for_each(|s| self.stmt(s));
    }

    fn define(&mut self, names: &[String]) {
        self.defined.extend(names.iter().cloned());
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { name, e, .. } => {
                self.defined.insert(name.clone());
                self.expr(e);
            }
            Stmt::Set { target, e, .. } => {
                self.expr(target);
                self.expr(e);
            }
            Stmt::If { arms, other, .. } => {
                for (c, body) in arms {
                    self.expr(c);
                    self.block(body);
                }
                if let Some(body) = other {
                    self.block(body);
                }
            }
            Stmt::For {
                names, src, body, ..
            }
            | Stmt::ParallelFor {
                names, src, body, ..
            } => {
                self.define(names);
                self.expr(src);
                self.block(body);
            }
            Stmt::While { c, body, .. } => {
                self.expr(c);
                self.block(body);
            }
            Stmt::Function {
                name, params, body, ..
            } => {
                self.defined.insert(name.clone());
                self.define(params);
                self.block(body);
            }
            Stmt::Return { e, .. } => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            Stmt::Parallel { branches, .. } => branches.iter().for_each(|b| self.block(b)),
            Stmt::Async { body, .. } => self.block(body),
            Stmt::Await { .. } => {}
            Stmt::After { ms, body, .. } => {
                self.expr(ms);
                self.block(body);
            }
            Stmt::Call(c) => self.call(c),
        }
    }

    fn call(&mut self, c: &Call) {
        self.expr(&c.f);
        c.list.iter().for_each(|e| self.expr(e));
        c.named.iter().for_each(|(_, e)| self.expr(e));
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Lit { .. } => {}
            Expr::Name { name, line } => self.used.push((name.clone(), *line)),
            Expr::List { items, .. } => items.iter().for_each(|e| self.expr(e)),
            Expr::Obj { pairs, .. } => pairs.iter().for_each(|(_, e)| self.expr(e)),
            Expr::Neg { a, .. } | Expr::Not { a, .. } | Expr::Prop { a, .. } => self.expr(a),
            Expr::And { a, b, .. } | Expr::Or { a, b, .. } | Expr::Bin { a, b, .. } => {
                self.expr(a);
                self.expr(b);
            }
            Expr::Cond { c, a, b, .. } => {
                self.expr(c);
                self.expr(a);
                self.expr(b);
            }
            Expr::Chain { first, rest, .. } => {
                self.expr(first);
                rest.iter().for_each(|(_, e)| self.expr(e));
            }
            Expr::Index { a, i, .. } => {
                self.expr(a);
                self.expr(i);
            }
            Expr::Slice { a, lo, hi, .. } => {
                self.expr(a);
                if let Some(lo) = lo {
                    self.expr(lo);
                }
                if let Some(hi) = hi {
                    self.expr(hi);
                }
            }
            Expr::Comp {
                e,
                names,
                src,
                cond,
                ..
            } => {
                self.define(names);
                self.expr(e);
                self.expr(src);
                if let Some(c) = cond {
                    self.expr(c);
                }
            }
            Expr::Call(c) => self.call(c),
        }
    }
}
