//! Graphviz DOT graphs, read into the graph that the flowchart drawers draw.

use std::collections::HashMap;

use super::canvas::Weight;
use super::graph::{Builder, Direction, Edge, Group, Head, Shape};

/// A word of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    /// A name, a number or a string. `quoted` for a string, which is never a keyword.
    Id { text: String, quoted: bool },
    /// One of `{ } [ ] = ; , :`.
    Punct(char),
    /// `->` when `true`, `--` when `false`.
    Arrow(bool),
}

/// The words of `src`. `None` for a string in HTML, which is not drawn.
fn tokens(src: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            _ if c.is_whitespace() => i += 1,
            '#' if chars[..i]
                .iter()
                .rev()
                .take_while(|&&p| p != '\n')
                .all(|p| p.is_whitespace()) =>
            {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                if i + 1 >= chars.len() {
                    return None;
                }
                i += 2;
            }
            '{' | '}' | '[' | ']' | '=' | ';' | ',' | ':' => {
                out.push(Token::Punct(c));
                i += 1;
            }
            '<' => return None,
            '"' => {
                let (text, next) = string(&chars, i)?;
                let mut text = text;
                i = next;
                // `"a" + "b"` is one string.
                loop {
                    let mut j = i;
                    while j < chars.len() && chars[j].is_whitespace() {
                        j += 1;
                    }
                    if chars.get(j) != Some(&'+') {
                        break;
                    }
                    j += 1;
                    while j < chars.len() && chars[j].is_whitespace() {
                        j += 1;
                    }
                    if chars.get(j) != Some(&'"') {
                        return None;
                    }
                    let (more, next) = string(&chars, j)?;
                    text.push_str(&more);
                    i = next;
                }
                out.push(Token::Id { text, quoted: true });
            }
            '-' if chars.get(i + 1) == Some(&'>') => {
                out.push(Token::Arrow(true));
                i += 2;
            }
            '-' if chars.get(i + 1) == Some(&'-') => {
                out.push(Token::Arrow(false));
                i += 2;
            }
            _ if c.is_alphanumeric() || matches!(c, '_' | '-' | '.') => {
                let start = i;
                i += 1;
                while i < chars.len()
                    && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '.'))
                {
                    i += 1;
                }
                out.push(Token::Id {
                    text: chars[start..i].iter().collect(),
                    quoted: false,
                });
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The string that opens at `chars[start]`, with its escaped quotes, and the index after it.
/// The other escapes stay for the labels to read.
fn string(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut text = String::new();
    let mut i = start + 1;
    while i < chars.len() {
        match chars[i] {
            '"' => return Some((text, i + 1)),
            '\\' if chars.get(i + 1) == Some(&'"') => {
                text.push('"');
                i += 2;
            }
            '\\' if chars.get(i + 1) == Some(&'\n') => i += 2,
            c => {
                text.push(c);
                i += 1;
            }
        }
    }
    None
}

/// The lines of a label: `\n`, `\l` and `\r` end a line, `\N` is the name of the node.
fn lines_of(label: &str, name: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'l' | 'r') => lines.push(String::new()),
                Some('N') => lines.last_mut().unwrap().push_str(name),
                Some(other) => lines.last_mut().unwrap().push(other),
                None => {}
            },
            '\n' => lines.push(String::new()),
            _ => lines.last_mut().unwrap().push(c),
        }
    }
    while lines.len() > 1 && lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if lines == [String::new()] {
        lines.clear();
    }
    lines
}

/// The shape that a Graphviz shape stands for. An ellipse, the default, is a rounded box.
/// `None` for a record, which is not drawn.
fn shape_of(name: &str) -> Option<Shape> {
    Some(match name.to_ascii_lowercase().as_str() {
        "record" | "mrecord" => return None,
        "ellipse" | "oval" | "egg" => Shape::Round,
        "circle" | "point" | "mcircle" => Shape::Circle,
        "doublecircle" => Shape::DoubleCircle,
        "diamond" | "mdiamond" => Shape::Diamond,
        "hexagon" | "octagon" | "doubleoctagon" => Shape::Hexagon,
        "cylinder" => Shape::Cylinder,
        "parallelogram" => Shape::Lean(true),
        "trapezium" => Shape::Trapezoid(true),
        "invtrapezium" => Shape::Trapezoid(false),
        _ => Shape::Rect,
    })
}

/// The head that a Graphviz arrow name stands for.
fn head_of(name: &str) -> Head {
    match name {
        "none" => Head::None,
        "empty" | "onormal" | "oinv" => Head::Inherit,
        "diamond" | "ediamond" => Head::Composition,
        "odiamond" => Head::Aggregation,
        "dot" | "odot" => Head::Circle,
        "tee" | "box" | "obox" => Head::Cross,
        _ => Head::Arrow,
    }
}

type Attrs = HashMap<String, String>;

/// A graph or a subgraph being read.
struct Scope {
    /// The defaults of `node [...]` and of `edge [...]`.
    node: Attrs,
    edge: Attrs,
    /// The cluster that holds the nodes named here.
    group: Option<usize>,
    /// Whether this scope is a cluster, and its title.
    cluster: bool,
    label: Option<String>,
    /// The nodes named here and inside the subgraphs here, in order.
    named: Vec<usize>,
}

struct Reader {
    tokens: Vec<Token>,
    at: usize,
    builder: Builder,
    directed: bool,
    strict: bool,
    scopes: Vec<Scope>,
    direction: Direction,
}

/// Parses a `graph` or a `digraph`. `None` for syntax that is not drawn.
pub fn parse(src: &str) -> Option<super::graph::Flow> {
    let tokens = tokens(src)?;
    let mut reader = Reader {
        tokens,
        at: 0,
        builder: Builder::new(Direction::TopDown),
        directed: false,
        strict: false,
        scopes: Vec::new(),
        direction: Direction::TopDown,
    };
    reader.header()?;
    reader.scopes.push(Scope {
        node: Attrs::new(),
        edge: Attrs::new(),
        group: None,
        cluster: false,
        label: None,
        named: Vec::new(),
    });
    reader.statements()?;
    if reader.at != reader.tokens.len() {
        return None;
    }
    let mut flow = reader.builder.flow;
    flow.direction = reader.direction;
    Some(flow)
}

impl Reader {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn punct(&mut self, c: char) -> bool {
        if self.peek() == Some(&Token::Punct(c)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    /// The text of the next token when it is a name, a number or a string.
    fn id(&mut self) -> Option<(String, bool)> {
        match self.peek()? {
            Token::Id { text, quoted } => {
                let found = (text.clone(), *quoted);
                self.at += 1;
                Some(found)
            }
            _ => None,
        }
    }

    /// Whether the next token is the keyword `word`.
    fn keyword(&mut self, word: &str) -> bool {
        match self.peek() {
            Some(Token::Id {
                text,
                quoted: false,
            }) if text.eq_ignore_ascii_case(word) => {
                self.at += 1;
                true
            }
            _ => false,
        }
    }

    /// `strict`, `graph` or `digraph`, an optional name and the opening brace.
    fn header(&mut self) -> Option<()> {
        self.strict = self.keyword("strict");
        if self.keyword("digraph") {
            self.directed = true;
        } else if !self.keyword("graph") {
            return None;
        }
        self.id();
        self.punct('{').then_some(())
    }

    /// The statements up to the closing brace, which they consume.
    fn statements(&mut self) -> Option<()> {
        loop {
            while self.punct(';') {}
            if self.punct('}') {
                return Some(());
            }
            self.statement()?;
        }
    }

    fn scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("a scope is open")
    }

    /// `[a=b, c=d; e=f]` lists, one after the other.
    fn attrs(&mut self) -> Option<Attrs> {
        let mut attrs = Attrs::new();
        while self.punct('[') {
            while !self.punct(']') {
                let (key, _) = self.id()?;
                let value = if self.punct('=') {
                    self.id()?.0
                } else {
                    "true".to_string()
                };
                attrs.insert(key.to_ascii_lowercase(), value);
                if !self.punct(',') {
                    self.punct(';');
                }
            }
        }
        Some(attrs)
    }

    /// A `key = value` of a graph: the direction of the root and the title of a cluster.
    fn graph_attr(&mut self, key: &str, value: &str) {
        if key == "rankdir" && self.scopes.len() == 1 {
            self.direction = match value.to_ascii_uppercase().as_str() {
                "LR" => Direction::LeftRight,
                "RL" => Direction::RightLeft,
                "BT" => Direction::BottomUp,
                _ => Direction::TopDown,
            };
        } else if key == "label" && self.scope().cluster {
            self.scope().label = Some(value.to_string());
        }
    }

    fn statement(&mut self) -> Option<()> {
        for word in ["graph", "node", "edge"] {
            if self.keyword(word) {
                let attrs = self.attrs()?;
                match word {
                    "graph" => {
                        for (key, value) in &attrs {
                            self.graph_attr(key, value);
                        }
                    }
                    "node" => self.scope().node.extend(attrs),
                    _ => self.scope().edge.extend(attrs),
                }
                return Some(());
            }
        }
        // `key = value` sets an attribute of the graph.
        if let (Some(Token::Id { text, .. }), Some(Token::Punct('='))) =
            (self.tokens.get(self.at), self.tokens.get(self.at + 1))
        {
            let key = text.to_ascii_lowercase();
            self.at += 2;
            let (value, _) = self.id()?;
            self.graph_attr(&key, &value);
            return Some(());
        }
        let mut ends = vec![self.endpoint()?];
        let mut arrows = 0;
        while let Some(Token::Arrow(directed)) = self.peek() {
            if *directed != self.directed {
                return None;
            }
            self.at += 1;
            arrows += 1;
            ends.push(self.endpoint()?);
        }
        let attrs = self.attrs()?;
        if arrows == 0 {
            // A node statement: its attributes apply to the node.
            for &node in &ends[0] {
                self.style_node(node, &attrs)?;
            }
            return Some(());
        }
        let mut look = self.scope().edge.clone();
        look.extend(attrs);
        for pair in ends.windows(2) {
            for &from in &pair[0] {
                for &to in &pair[1] {
                    self.edge(from, to, &look);
                }
            }
        }
        Some(())
    }

    /// A node, with its port dropped, or a subgraph: the nodes that it stands for.
    fn endpoint(&mut self) -> Option<Vec<usize>> {
        if matches!(self.peek(), Some(Token::Punct('{'))) || self.keyword("subgraph") {
            let id = match self.peek() {
                Some(Token::Id { .. }) => self.id().map(|(text, _)| text),
                _ => None,
            };
            if !self.punct('{') {
                return None;
            }
            return self.subgraph(id.as_deref());
        }
        let (name, _) = self.id()?;
        // A port: a name, then a compass point.
        for _ in 0..2 {
            if self.punct(':') {
                self.id()?;
            }
        }
        let fresh = !self.builder.has(&name);
        let node = self.builder.node(&name);
        self.builder.named.clear();
        self.scope_named(node);
        if fresh {
            let defaults = self.scope().node.clone();
            self.style_node(node, &defaults)?;
        }
        Some(vec![node])
    }

    fn scope_named(&mut self, node: usize) {
        for scope in self.scopes.iter_mut().rev() {
            if !scope.named.contains(&node) {
                scope.named.push(node);
            }
        }
    }

    /// The subgraph whose brace was just read, up to its closing brace. Its nodes, in order.
    fn subgraph(&mut self, id: Option<&str>) -> Option<Vec<usize>> {
        let cluster = id.is_some_and(|id| id.to_ascii_lowercase().starts_with("cluster"));
        let parent = self.scopes.last()?;
        let (node, edge, held) = (parent.node.clone(), parent.edge.clone(), parent.group);
        let group = if cluster {
            let index = self.builder.flow.groups.len();
            self.builder.flow.groups.push(Group {
                title: Vec::new(),
                parent: held,
                nodes: Vec::new(),
            });
            Some(index)
        } else {
            held
        };
        self.scopes.push(Scope {
            node,
            edge,
            group,
            cluster,
            label: None,
            named: Vec::new(),
        });
        self.statements()?;
        let closed = self.scopes.pop()?;
        if let (true, Some(index)) = (cluster, group) {
            if let Some(label) = &closed.label {
                self.builder.flow.groups[index].title = lines_of(label, "");
            }
            for &node in &closed.named {
                let flow = &mut self.builder.flow;
                if !flow.groups.iter().any(|g| g.nodes.contains(&node)) {
                    flow.groups[index].nodes.push(node);
                }
            }
        }
        Some(closed.named)
    }

    /// The label and the shape of `node` from `attrs`. `None` for a shape that is not drawn.
    fn style_node(&mut self, node: usize, attrs: &Attrs) -> Option<()> {
        let name = self.builder.flow.nodes[node].lines.join("\\n");
        if let Some(shape) = attrs.get("shape") {
            self.builder.flow.nodes[node].shape = shape_of(shape)?;
        }
        if let Some(label) = attrs.get("label") {
            self.builder.flow.nodes[node].lines = lines_of(label, &name);
        }
        Some(())
    }

    fn edge(&mut self, from: usize, to: usize, look: &Attrs) {
        let style = look.get("style").map_or("", String::as_str);
        if style.contains("invis") {
            return;
        }
        let weight = if style.contains("dashed") || style.contains("dotted") {
            Weight::Dotted
        } else if style.contains("bold")
            || look
                .get("penwidth")
                .and_then(|p| p.parse::<f64>().ok())
                .is_some_and(|p| p >= 2.0)
        {
            Weight::Thick
        } else {
            Weight::Normal
        };
        let dir = look
            .get("dir")
            .map_or(if self.directed { "forward" } else { "none" }, |d| {
                d.as_str()
            });
        let head = |attr: &str| look.get(attr).map_or(Head::Arrow, |a| head_of(a));
        let (from_end, to_end) = match dir {
            "both" => (head("arrowtail"), head("arrowhead")),
            "back" => (head("arrowtail"), Head::None),
            "forward" => (Head::None, head("arrowhead")),
            _ => (Head::None, Head::None),
        };
        if self.strict
            && self.builder.flow.edges.iter().any(|e| {
                (e.from, e.to) == (from, to) || (!self.directed && (e.from, e.to) == (to, from))
            })
        {
            return;
        }
        let label = look
            .get("label")
            .map(|l| lines_of(l, "").join("\n"))
            .filter(|l| !l.is_empty());
        self.builder.flow.edges.push(Edge {
            from,
            to,
            from_end,
            to_end,
            weight,
            label,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::graph::Flow;

    fn flow(src: &str) -> Flow {
        parse(src).unwrap()
    }

    #[test]
    fn a_digraph_chain_has_arrow_heads() {
        let f = flow("digraph G { a -> b -> c; }");
        assert_eq!(f.nodes.len(), 3);
        assert_eq!(f.edges.len(), 2);
        assert!(f.edges.iter().all(|e| e.to_end == Head::Arrow));
        assert_eq!((f.edges[0].from, f.edges[0].to), (0, 1));
        assert_eq!(f.direction, Direction::TopDown);
    }

    #[test]
    fn a_graph_has_plain_edges_and_refuses_an_arrow() {
        let f = flow("graph { a -- b }");
        assert_eq!(f.edges[0].to_end, Head::None);
        assert!(parse("graph { a -> b }").is_none());
        assert!(parse("digraph { a -- b }").is_none());
    }

    #[test]
    fn rankdir_sets_the_direction() {
        assert_eq!(
            flow("digraph { rankdir=LR; a -> b }").direction,
            Direction::LeftRight
        );
        assert_eq!(
            flow("digraph { graph [rankdir=\"BT\"]; a -> b }").direction,
            Direction::BottomUp
        );
    }

    #[test]
    fn labels_shapes_and_styles_are_read() {
        let f = flow(
            "digraph { node [shape=box]; a [label=\"Write\\nit\" shape=diamond]; b; \
             a -> b [label=\"yes\", style=dashed]; b -> a [style=bold dir=both] }",
        );
        assert_eq!(f.nodes[0].lines, ["Write", "it"]);
        assert_eq!(f.nodes[0].shape, Shape::Diamond);
        assert_eq!(f.nodes[1].shape, Shape::Rect);
        assert_eq!(f.edges[0].label.as_deref(), Some("yes"));
        assert_eq!(f.edges[0].weight, Weight::Dotted);
        assert_eq!(f.edges[1].weight, Weight::Thick);
        assert_eq!(f.edges[1].from_end, Head::Arrow);
    }

    #[test]
    fn the_default_shape_is_a_rounded_box_with_the_name() {
        let f = flow("digraph { a [shape=ellipse]; b }");
        assert_eq!(f.nodes[0].shape, Shape::Round);
        assert_eq!(f.nodes[1].lines, ["b"]);
    }

    #[test]
    fn a_cluster_is_a_group_with_its_label() {
        let f = flow(
            "digraph { subgraph cluster_a { label=\"Front\"; x -> y } z; \
             subgraph cluster_b { subgraph cluster_c { w } } x -> z }",
        );
        assert_eq!(f.groups.len(), 3);
        assert_eq!(f.groups[0].title, ["Front"]);
        assert_eq!(f.groups[0].nodes, [0, 1]);
        assert_eq!(f.groups[2].parent, Some(1));
        assert_eq!(f.groups[2].nodes.len(), 1);
    }

    #[test]
    fn a_set_of_nodes_makes_every_edge() {
        let f = flow("digraph { a -> {b c}; {a b} -> d }");
        assert_eq!(f.edges.len(), 2 + 2);
        let both = flow("digraph { subgraph { a b } -> subgraph { c } }");
        assert_eq!(both.edges.len(), 2);
    }

    #[test]
    fn comments_ports_quotes_and_semicolons_are_read() {
        let f = flow(
            "// a comment\n# another\ndigraph \"G\" { /* block */ \"a b\":n -> c:out:s; \
             c -> \"a b\" ; }",
        );
        assert_eq!(f.nodes[0].lines, ["a b"]);
        assert_eq!(f.edges.len(), 2);
    }

    #[test]
    fn a_strict_graph_keeps_one_edge() {
        let f = flow("strict digraph { a -> b; a -> b }");
        assert_eq!(f.edges.len(), 1);
    }

    #[test]
    fn an_invisible_edge_is_not_drawn_and_its_nodes_stay() {
        let f = flow("digraph { a -> b [style=invis] }");
        assert!(f.edges.is_empty());
        assert_eq!(f.nodes.len(), 2);
    }

    #[test]
    fn what_is_not_drawn_is_refused() {
        assert!(parse("digraph { a [label=<<b>x</b>>] }").is_none());
        assert!(parse("digraph { a [shape=record label=\"x|y\"] }").is_none());
        assert!(parse("digraph { a -> }").is_none());
        assert!(parse("digraph { a -> b").is_none());
        assert!(parse("flowchart LR\n a --> b").is_none());
        assert!(parse("digraph { a } extra").is_none());
    }
}
