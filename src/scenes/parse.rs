//! The reader of a scenes file.

use super::ast::{Call, Error, Expr, Program, Scene, Stmt, Value};
use super::lex::{Kind, Token, number_text, tokenize};

/// The words of the language.
/// They name nothing, and neither do the words of the commands.
const WORDS: &[&str] = &[
    "let", "if", "then", "else", "end", "for", "in", "while", "to", "return", "function",
    "parallel", "async", "await", "after", "scene", "and", "or", "not", "true", "false", "none",
    "via", "along", "speed", "laps", "tracked", "by", "each", "say", "busy", "on", "off", "at",
    "all",
];

/// The words that begin a command.
const COMMANDS: &[&str] = &[
    "step",
    "wait",
    "move",
    "compute",
    "wave",
    "grow",
    "light",
    "addClass",
    "removeClass",
    "delete",
    "flash",
    "row",
    "camera",
];

/// Whether `w` is a word of the language.
fn reserved(w: &str) -> bool {
    WORDS.contains(&w) || COMMANDS.contains(&w)
}

/// The words that the language no longer has, and what a story writes in their place.
const RETIRED: &[(&str, &str)] = &[
    ("elif", "else if"),
    ("together", "parallel"),
    ("also", "and"),
    ("start", "async"),
    ("finish", "await"),
    ("later", "after"),
    ("glide", "move"),
    ("add", "addClass"),
    ("drop", "removeClass"),
    ("remove", "delete"),
    ("emit", "flash"),
    ("swell", "grow"),
    ("view", "camera"),
    ("over", "in"),
];

type Parsed<T> = Result<T, Error>;

/// The arguments of a call: the positional ones, then the named ones.
type Args = (Vec<Expr>, Vec<(String, Expr)>);

/// Read a scenes file.
pub fn parse(src: &str) -> Parsed<Program> {
    let mut reader = Reader {
        toks: tokenize(src)?,
        p: 0,
        in_function: 0,
    };
    reader.file()
}

fn fail<T>(line: u32, message: impl Into<String>) -> Parsed<T> {
    Err(Error {
        line,
        message: message.into(),
    })
}

fn lit(v: Value) -> Expr {
    Expr::Lit { v }
}

fn boxed(e: Expr) -> Box<Expr> {
    Box::new(e)
}

/// The number that a literal gives, with its sign.
fn number(e: &Expr) -> Option<f64> {
    match e {
        Expr::Lit {
            v: Value::Number(n),
        } => Some(*n),
        Expr::Neg { a, .. } => number(a).map(|n| -n),
        _ => None,
    }
}

/// Whether `e` is a rectangle `(x, y, w, h)` written with a width or a height of 0 or less.
/// A width or a height computed when the story runs is checked by the page.
fn empty_frame(e: &Expr) -> bool {
    match e {
        Expr::List { items, .. } if items.len() == 4 => {
            items[2..].iter().filter_map(number).any(|n| n <= 0.0)
        }
        _ => false,
    }
}

/// The error for a word that the language no longer has, or `None` for any other word.
fn retired(word: &str, line: u32) -> Option<Error> {
    RETIRED
        .iter()
        .find(|(old, _)| *old == word)
        .map(|(old, new)| Error {
            line,
            message: format!("`{old}` is no longer a word of the language: write `{new}`"),
        })
}

struct Reader {
    toks: Vec<Token>,
    p: usize,
    /// How many functions the statement being read sits in.
    in_function: u32,
}

impl Reader {
    fn peek(&self) -> &Token {
        // The list ends with `Eof`, and the reader never goes past it.
        &self.toks[self.p.min(self.toks.len() - 1)]
    }

    fn next(&mut self) -> Token {
        let t = self.peek().clone();
        self.p += 1;
        t
    }

    fn is_op(&self, v: &str) -> bool {
        matches!(&self.peek().kind, Kind::Op(o) if *o == v)
    }

    fn is_id(&self, v: &str) -> bool {
        matches!(&self.peek().kind, Kind::Id(w) if w == v)
    }

    fn eat(&mut self, v: &str) -> bool {
        let found = self.is_op(v);
        if found {
            self.p += 1;
        }
        found
    }

    fn eat_id(&mut self, v: &str) -> bool {
        let found = self.is_id(v);
        if found {
            self.p += 1;
        }
        found
    }

    fn need(&mut self, v: &str) -> Parsed<()> {
        if self.eat(v) {
            Ok(())
        } else {
            fail(self.peek().line, format!("expected {v}"))
        }
    }

    fn need_id(&mut self, v: &str) -> Parsed<()> {
        if self.eat_id(v) {
            Ok(())
        } else {
            fail(self.peek().line, format!("expected {v}"))
        }
    }

    fn skip_nl(&mut self) {
        while self.peek().kind == Kind::Nl {
            self.p += 1;
        }
    }

    fn at_end_of_statement(&self) -> bool {
        matches!(self.peek().kind, Kind::Nl | Kind::Eof)
    }

    fn end_stmt(&mut self) -> Parsed<()> {
        if !self.at_end_of_statement() {
            let t = self.peek();
            return fail(t.line, format!("unexpected {}", t.kind.describe()));
        }
        self.skip_nl();
        Ok(())
    }

    /// A name that no word of the language takes.
    fn ident(&mut self) -> Parsed<String> {
        let t = self.next();
        match t.kind {
            Kind::Id(w) if !reserved(&w) => Ok(w),
            other => fail(
                t.line,
                format!("expected a name, found {}", other.describe()),
            ),
        }
    }

    /// 1 name, or several between brackets.
    fn names(&mut self) -> Parsed<Vec<String>> {
        if !self.eat("[") {
            return Ok(vec![self.ident()?]);
        }
        let mut names = vec![self.ident()?];
        while self.eat(",") {
            names.push(self.ident()?);
        }
        self.need("]")?;
        Ok(names)
    }

    // ---- Expressions, from the loosest to the tightest ------------------------------------------

    fn expr(&mut self) -> Parsed<Expr> {
        let a = self.or_expr()?;
        if self.is_id("if") {
            let line = self.next().line;
            let c = self.or_expr()?;
            if !self.eat_id("else") {
                return fail(line, "a choice needs `else`");
            }
            let b = self.expr()?;
            return Ok(Expr::Cond {
                c: boxed(c),
                a: boxed(a),
                b: boxed(b),
                line,
            });
        }
        Ok(a)
    }

    fn or_expr(&mut self) -> Parsed<Expr> {
        let mut a = self.and_expr()?;
        while self.is_id("or") {
            let line = self.next().line;
            let b = self.and_expr()?;
            a = Expr::Or {
                a: boxed(a),
                b: boxed(b),
                line,
            };
        }
        Ok(a)
    }

    fn and_expr(&mut self) -> Parsed<Expr> {
        let mut a = self.not_expr()?;
        while self.is_id("and") {
            let line = self.next().line;
            let b = self.not_expr()?;
            a = Expr::And {
                a: boxed(a),
                b: boxed(b),
                line,
            };
        }
        Ok(a)
    }

    fn not_expr(&mut self) -> Parsed<Expr> {
        if self.is_id("not") {
            let line = self.next().line;
            let a = self.not_expr()?;
            return Ok(Expr::Not { a: boxed(a), line });
        }
        self.cmp_expr()
    }

    fn cmp_op(&self) -> Option<&'static str> {
        match &self.peek().kind {
            Kind::Op(o) if ["==", "!=", "<", "<=", ">", ">="].contains(o) => Some(*o),
            _ => None,
        }
    }

    fn cmp_expr(&mut self) -> Parsed<Expr> {
        let first = self.sum_expr()?;
        let mut line = 0;
        let mut rest: Vec<(String, Expr)> = Vec::new();
        while let Some(op) = self.cmp_op() {
            let t = self.next();
            if rest.is_empty() {
                line = t.line;
            }
            rest.push((op.to_string(), self.sum_expr()?));
        }
        Ok(match rest.len() {
            0 => first,
            1 => {
                let (op, b) = rest.remove(0);
                Expr::Bin {
                    op,
                    a: boxed(first),
                    b: boxed(b),
                    line,
                }
            }
            _ => Expr::Chain {
                first: boxed(first),
                rest,
                line,
            },
        })
    }

    fn binary(&mut self, ops: &[&str], operand: fn(&mut Self) -> Parsed<Expr>) -> Parsed<Expr> {
        let mut a = operand(self)?;
        while let Kind::Op(o) = self.peek().kind.clone() {
            if !ops.contains(&o) {
                break;
            }
            let t = self.next();
            let b = operand(self)?;
            a = Expr::Bin {
                op: o.to_string(),
                a: boxed(a),
                b: boxed(b),
                line: t.line,
            };
        }
        Ok(a)
    }

    fn sum_expr(&mut self) -> Parsed<Expr> {
        self.binary(&["+", "-"], Self::mul_expr)
    }

    fn mul_expr(&mut self) -> Parsed<Expr> {
        self.binary(&["*", "/", "%"], Self::unary)
    }

    fn unary(&mut self) -> Parsed<Expr> {
        if self.is_op("-") {
            let line = self.next().line;
            let a = self.unary()?;
            return Ok(Expr::Neg { a: boxed(a), line });
        }
        self.postfix()
    }

    /// The arguments of a call, after its opening parenthesis.
    fn args(&mut self) -> Parsed<Args> {
        let mut list = Vec::new();
        let mut named = Vec::new();
        if !self.is_op(")") {
            loop {
                let is_named = matches!(self.peek().kind, Kind::Id(_))
                    && matches!(
                        self.toks.get(self.p + 1).map(|t| &t.kind),
                        Some(Kind::Op("="))
                    );
                if is_named {
                    let Kind::Id(name) = self.next().kind else {
                        unreachable!("checked as a name above")
                    };
                    self.p += 1;
                    named.push((name, self.expr()?));
                } else {
                    list.push(self.expr()?);
                }
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.need(")")?;
        Ok((list, named))
    }

    fn postfix(&mut self) -> Parsed<Expr> {
        let mut a = self.primary()?;
        loop {
            let line = self.peek().line;
            if self.eat("(") {
                let (list, named) = self.args()?;
                a = Expr::Call(Call {
                    f: boxed(a),
                    list,
                    named,
                    line,
                    stmt: false,
                });
            } else if self.eat(".") {
                let t = self.next();
                let Kind::Id(name) = t.kind else {
                    return fail(
                        t.line,
                        format!("expected a name, found {}", t.kind.describe()),
                    );
                };
                a = Expr::Prop {
                    a: boxed(a),
                    name,
                    line,
                };
            } else if self.eat("[") {
                let mut lo = None;
                let mut hi = None;
                let mut slice = false;
                if !self.is_op(":") {
                    lo = Some(boxed(self.expr()?));
                }
                if self.eat(":") {
                    slice = true;
                    if !self.is_op("]") {
                        hi = Some(boxed(self.expr()?));
                    }
                }
                self.need("]")?;
                a = match (slice, lo) {
                    (true, lo) => Expr::Slice {
                        a: boxed(a),
                        lo,
                        hi,
                        line,
                    },
                    (false, Some(i)) => Expr::Index {
                        a: boxed(a),
                        i,
                        line,
                    },
                    (false, None) => return fail(line, "unexpected ]"),
                };
            } else {
                return Ok(a);
            }
        }
    }

    fn primary(&mut self) -> Parsed<Expr> {
        let t = self.next();
        match t.kind {
            Kind::Num(n) => Ok(lit(Value::Number(n))),
            Kind::Str(s) => Ok(lit(Value::Text(s))),
            Kind::Id(w) => match w.as_str() {
                "true" => Ok(lit(Value::Bool(true))),
                "false" => Ok(lit(Value::Bool(false))),
                "none" => Ok(lit(Value::None)),
                _ if reserved(&w) => fail(t.line, format!("`{w}` is a word of the language")),
                _ => Ok(Expr::Name {
                    name: w,
                    line: t.line,
                }),
            },
            Kind::Op("(") => self.parenthesis(t.line),
            Kind::Op("[") => self.list(t.line),
            Kind::Op("{") => self.object(t.line),
            other => fail(t.line, format!("unexpected {}", other.describe())),
        }
    }

    /// After `(`: a grouped expression, or a point.
    fn parenthesis(&mut self, line: u32) -> Parsed<Expr> {
        let first = self.expr()?;
        if self.eat(",") {
            let mut items = vec![first];
            loop {
                items.push(self.expr()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.need(")")?;
            return Ok(Expr::List { items, line });
        }
        self.need(")")?;
        Ok(first)
    }

    /// After `[`: a list, or a list made by a rule.
    fn list(&mut self, line: u32) -> Parsed<Expr> {
        if self.eat("]") {
            return Ok(Expr::List {
                items: Vec::new(),
                line,
            });
        }
        let first = self.expr()?;
        if self.eat_id("for") {
            let names = self.names()?;
            self.need_id("in")?;
            let src = self.or_expr()?;
            let cond = if self.eat_id("if") {
                Some(boxed(self.or_expr()?))
            } else {
                None
            };
            self.need("]")?;
            return Ok(Expr::Comp {
                e: boxed(first),
                names,
                src: boxed(src),
                cond,
                line,
            });
        }
        let mut items = vec![first];
        while self.eat(",") {
            if self.is_op("]") {
                break;
            }
            items.push(self.expr()?);
        }
        self.need("]")?;
        Ok(Expr::List { items, line })
    }

    /// After `{`: an object.
    /// A key is a name, a text or a number.
    fn object(&mut self, line: u32) -> Parsed<Expr> {
        let mut pairs = Vec::new();
        if !self.is_op("}") {
            loop {
                let k = self.next();
                let key = match k.kind {
                    Kind::Id(w) | Kind::Str(w) => w,
                    Kind::Num(n) => number_text(n),
                    other => {
                        return fail(
                            k.line,
                            format!("expected a name, found {}", other.describe()),
                        );
                    }
                };
                self.need(":")?;
                pairs.push((key, self.expr()?));
                if !(self.eat(",") && !self.is_op("}")) {
                    break;
                }
            }
        }
        self.need("}")?;
        Ok(Expr::Obj { pairs, line })
    }

    // ---- Statements -----------------------------------------------------------------------------

    /// The statements up to a line that begins with 1 of `stops`.
    /// That line stays unread.
    fn block(&mut self, stops: &[&str]) -> Parsed<Vec<Stmt>> {
        let mut body = Vec::new();
        self.skip_nl();
        while !matches!(&self.peek().kind, Kind::Id(w) if stops.contains(&w.as_str())) {
            if self.peek().kind == Kind::Eof {
                return fail(self.peek().line, format!("expected {}", stops.join(" or ")));
            }
            body.push(self.statement()?);
            self.skip_nl();
        }
        Ok(body)
    }

    fn list1(&mut self) -> Parsed<Vec<Expr>> {
        let mut items = vec![self.expr()?];
        while self.eat(",") {
            items.push(self.expr()?);
        }
        Ok(items)
    }

    /// A command is a call to the verb of the host that bears its meaning.
    fn verb(name: &str, line: u32, list: Vec<Expr>) -> Stmt {
        Stmt::Call(Call {
            f: boxed(Expr::Name {
                name: name.to_string(),
                line,
            }),
            list,
            named: Vec::new(),
            line,
            stmt: true,
        })
    }

    fn points(items: Vec<Expr>, line: u32) -> Expr {
        Expr::List { items, line }
    }

    fn statement(&mut self) -> Parsed<Stmt> {
        let line = self.peek().line;
        if let Kind::Id(word) = self.peek().kind.clone() {
            if let Some(stmt) = self.keyword_statement(&word, line)? {
                return Ok(stmt);
            }
            // A line that begins with a retired word and changes or calls nothing used it as a word.
            let names_a_value = matches!(
                self.toks.get(self.p + 1).map(|t| &t.kind),
                Some(Kind::Op("=" | "+=" | "-=" | "(" | "." | "["))
            );
            if !names_a_value && let Some(e) = retired(&word, line) {
                return Err(e);
            }
        }
        // An assignment, or a call used as a statement.
        let target = self.postfix()?;
        let op = match &self.peek().kind {
            Kind::Op(o) if ["=", "+=", "-="].contains(o) => Some(*o),
            _ => None,
        };
        if let Some(op) = op {
            self.p += 1;
            let e = self.expr()?;
            self.end_stmt()?;
            if !matches!(
                target,
                Expr::Name { .. } | Expr::Prop { .. } | Expr::Index { .. }
            ) {
                return fail(line, "this cannot be changed");
            }
            return Ok(Stmt::Set {
                target,
                op: op.to_string(),
                e,
                line,
            });
        }
        self.end_stmt()?;
        match target {
            Expr::Call(call) => Ok(Stmt::Call(Call { stmt: true, ..call })),
            _ => fail(line, "a line must do something"),
        }
    }

    /// A statement that begins with a word of the language, or `None` for any other word.
    fn keyword_statement(&mut self, word: &str, line: u32) -> Parsed<Option<Stmt>> {
        let stmt = match word {
            "let" => {
                self.p += 1;
                let name = self.ident()?;
                self.need("=")?;
                let e = self.expr()?;
                self.end_stmt()?;
                Stmt::Let { name, e, line }
            }
            "if" => self.if_statement(line)?,
            "for" => {
                self.p += 1;
                let names = self.names()?;
                self.need_id("in")?;
                let src = self.expr()?;
                let body = self.closed_block()?;
                Stmt::For {
                    names,
                    src,
                    body,
                    line,
                }
            }
            "while" => {
                self.p += 1;
                let c = self.expr()?;
                let body = self.closed_block()?;
                Stmt::While { c, body, line }
            }
            "function" => self.function_statement(line)?,
            "to" => return fail(line, "`to` no longer begins a function: write `function`"),
            "return" => {
                self.p += 1;
                if self.in_function == 0 {
                    return fail(line, "`return` outside a function");
                }
                let e = if self.at_end_of_statement() {
                    None
                } else {
                    Some(self.expr()?)
                };
                self.end_stmt()?;
                Stmt::Return { e, line }
            }
            "parallel" => self.parallel_statement(line)?,
            "async" => {
                self.p += 1;
                let name = self.ident()?;
                let body = self.closed_block()?;
                Stmt::Async { name, body, line }
            }
            "await" => {
                self.p += 1;
                let name = self.ident()?;
                self.end_stmt()?;
                Stmt::Await { name, line }
            }
            "after" => {
                self.p += 1;
                let ms = self.expr()?;
                let body = self.closed_block()?;
                Stmt::After { ms, body, line }
            }
            _ => return self.command(word, line),
        };
        Ok(Some(stmt))
    }

    /// A block closed by `end`, and the end of its statement.
    fn closed_block(&mut self) -> Parsed<Vec<Stmt>> {
        let body = self.block(&["end"])?;
        self.need_id("end")?;
        self.end_stmt()?;
        Ok(body)
    }

    fn if_statement(&mut self, line: u32) -> Parsed<Stmt> {
        self.p += 1;
        let mut arms = Vec::new();
        let c = self.expr()?;
        self.eat_id("then");
        arms.push((c, self.block(&["else", "end"])?));
        let mut other = None;
        // `else if` on 1 line adds an arm, and `else` alone opens the last block.
        while self.eat_id("else") {
            if self.eat_id("if") {
                let c = self.expr()?;
                self.eat_id("then");
                arms.push((c, self.block(&["else", "end"])?));
            } else {
                other = Some(self.block(&["end"])?);
                break;
            }
        }
        self.need_id("end")?;
        self.end_stmt()?;
        Ok(Stmt::If { arms, other, line })
    }

    fn function_statement(&mut self, line: u32) -> Parsed<Stmt> {
        self.p += 1;
        let name = self.ident()?;
        self.need("(")?;
        let mut params = Vec::new();
        if !self.is_op(")") {
            loop {
                params.push(self.ident()?);
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.need(")")?;
        self.in_function += 1;
        let body = self.closed_block();
        self.in_function -= 1;
        Ok(Stmt::Function {
            name,
            params,
            body: body?,
            line,
        })
    }

    fn parallel_statement(&mut self, line: u32) -> Parsed<Stmt> {
        self.p += 1;
        if self.eat_id("for") {
            let names = self.names()?;
            self.need_id("in")?;
            let src = self.expr()?;
            let body = self.closed_block()?;
            return Ok(Stmt::ParallelFor {
                names,
                src,
                body,
                line,
            });
        }
        // `and` alone on its line separates the branches.
        let mut branches = vec![self.block(&["and", "end"])?];
        while self.eat_id("and") {
            self.end_stmt()?;
            branches.push(self.block(&["and", "end"])?);
        }
        self.need_id("end")?;
        self.end_stmt()?;
        Ok(Stmt::Parallel { branches, line })
    }

    /// The commands, which read like the story.
    /// `None` for a word that is no command.
    fn command(&mut self, word: &str, line: u32) -> Parsed<Option<Stmt>> {
        let stmt = match word {
            "step" | "wait" => {
                self.p += 1;
                let e = self.expr()?;
                self.end_stmt()?;
                Self::verb(word, line, vec![e])
            }
            "say" => {
                self.p += 1;
                let e = self.expr()?;
                let busy = self.eat_id("busy");
                self.end_stmt()?;
                Self::verb("say", line, vec![e, lit(Value::Bool(busy))])
            }
            "move" => {
                self.p += 1;
                let d = self.expr()?;
                if self.eat_id("to") {
                    return self.move_to(d, line).map(Some);
                }
                // Through points, or along a path written as an SVG path.
                let (verb, route) = if self.eat_id("via") {
                    let pts = self.list1()?;
                    ("travel", Self::points(pts, line))
                } else if self.eat_id("along") {
                    ("travelPath", self.expr()?)
                } else {
                    return fail(self.peek().line, "expected to, via or along");
                };
                self.need_id("speed")?;
                let speed = self.expr()?;
                // The number of turns along a route that closes, which may have a fraction.
                let laps = if verb == "travelPath" && self.eat_id("laps") {
                    Some(self.expr()?)
                } else {
                    None
                };
                let tracked = self.eat_id("tracked");
                // The function told which element the dot is near, as `NAME(label, x)`.
                let report = if tracked && self.eat_id("by") {
                    lit(Value::Text(self.ident()?))
                } else {
                    lit(Value::None)
                };
                self.end_stmt()?;
                let mut list = vec![d, route, speed, lit(Value::Bool(tracked)), report];
                if verb == "travelPath" {
                    list.push(laps.unwrap_or_else(|| lit(Value::None)));
                }
                Self::verb(verb, line, list)
            }
            "compute" => {
                self.p += 1;
                let ds = self.list1()?;
                self.need_id("for")?;
                let ms = self.expr()?;
                let text = if self.eat_id("say") {
                    self.expr()?
                } else {
                    lit(Value::None)
                };
                self.end_stmt()?;
                Self::verb("compute", line, vec![Self::points(ds, line), ms, text])
            }
            "wave" => {
                self.p += 1;
                let l = self.expr()?;
                let ms = self.expr()?;
                self.end_stmt()?;
                Self::verb("wave", line, vec![l, ms])
            }
            "grow" => {
                self.p += 1;
                let ds = self.list1()?;
                let on = if self.eat_id("off") {
                    false
                } else {
                    self.need_id("on")?;
                    true
                };
                self.end_stmt()?;
                Self::verb(
                    "grow",
                    line,
                    vec![Self::points(ds, line), lit(Value::Bool(on))],
                )
            }
            "light" => {
                self.p += 1;
                let part = self.expr()?;
                let name = self.expr()?;
                let on = if self.eat_id("off") {
                    lit(Value::Bool(false))
                } else if self.eat_id("on") {
                    lit(Value::Bool(true))
                } else {
                    lit(Value::None)
                };
                let inner = if self.eat_id("in") {
                    self.expr()?
                } else {
                    lit(Value::None)
                };
                self.end_stmt()?;
                Self::verb("light", line, vec![part, name, on, inner])
            }
            "addClass" | "removeClass" => {
                self.p += 1;
                let things = self.list1()?;
                let class = self.expr()?;
                self.end_stmt()?;
                Self::verb(word, line, vec![class, Self::points(things, line)])
            }
            "delete" => {
                self.p += 1;
                let things = self.list1()?;
                self.end_stmt()?;
                Self::verb("delete", line, vec![Self::points(things, line)])
            }
            "flash" => {
                self.p += 1;
                let text = self.expr()?;
                self.need_id("at")?;
                let at = self.expr()?;
                self.end_stmt()?;
                Self::verb("flash", line, vec![at, text])
            }
            "row" => {
                self.p += 1;
                let i = self.expr()?;
                let text = self.expr()?;
                self.end_stmt()?;
                Self::verb("row", line, vec![i, text])
            }
            "camera" => {
                self.p += 1;
                // `all` is the whole figure, given to the verb as `none`.
                let targets = if self.eat_id("all") {
                    lit(Value::None)
                } else {
                    let items = self.list1()?;
                    if items.iter().any(empty_frame) {
                        return fail(line, "a frame needs a width and a height above 0");
                    }
                    Self::points(items, line)
                };
                let ms = if self.eat_id("in") {
                    self.expr()?
                } else {
                    self.refuse_over()?;
                    lit(Value::None)
                };
                self.end_stmt()?;
                Self::verb("camera", line, vec![targets, ms])
            }
            _ => return Ok(None),
        };
        Ok(Some(stmt))
    }

    /// After `move d to`: the moves of several dots at once, then `in` and the time they take.
    fn move_to(&mut self, d: Expr, line: u32) -> Parsed<Stmt> {
        let mut moves = vec![Self::points(vec![d, self.expr()?], line)];
        while self.eat(",") {
            let d = self.expr()?;
            self.need_id("to")?;
            let to = self.expr()?;
            moves.push(Self::points(vec![d, to], line));
        }
        self.refuse_over()?;
        self.need_id("in")?;
        let ms = self.expr()?;
        let each = if self.eat_id("each") {
            self.expr()?
        } else {
            lit(Value::None)
        };
        self.end_stmt()?;
        Ok(Self::verb(
            "move",
            line,
            vec![Self::points(moves, line), ms, each],
        ))
    }

    /// Refuses `over`, which gave the time of a move before `in` did.
    fn refuse_over(&self) -> Parsed<()> {
        match retired("over", self.peek().line) {
            Some(e) if self.is_id("over") => Err(e),
            _ => Ok(()),
        }
    }

    // ---- A file ---------------------------------------------------------------------------------

    fn file(&mut self) -> Parsed<Program> {
        let mut program = Program::default();
        self.skip_nl();
        while self.peek().kind != Kind::Eof {
            if self.eat_id("scene") {
                let line = self.peek().line;
                let key = self.ident()?;
                if let Some(first) = program.scenes.iter().find(|s| s.key == key) {
                    return fail(
                        line,
                        format!("scene {key} is already defined at line {}", first.line),
                    );
                }
                let body = self.block(&["end"])?;
                self.need_id("end")?;
                self.skip_nl();
                program.scenes.push(Scene { key, line, body });
            } else {
                program.shared.push(self.statement()?);
                self.skip_nl();
            }
        }
        Ok(program)
    }
}
