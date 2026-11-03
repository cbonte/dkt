//! The scenes language: stories told in lines, which a page plays over a drawing.
//!
//! A file holds scenes, and statements shared by all of them.
//! [`parse`] reads a file into a [`Program`] or says where it is wrong.
//! The tree serialises to JSON for the page that plays it.

mod ast;
pub mod figure;
mod lex;
pub mod names;
mod parse;

#[cfg(test)]
mod tests;

pub use ast::{Call, Error, Expr, Program, Scene, Stmt, Value};
pub use parse::parse;
