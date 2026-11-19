//! Entity-relationship diagrams: parsed into the graph drawn by the flowchart layout.

use std::collections::HashMap;

use super::canvas::Weight;
use super::graph::{Builder, Direction, Edge, Flow, Head, label_lines, label_text};

struct Parser {
    b: Builder,
    attributes: HashMap<usize, Vec<Vec<String>>>,
}

/// Name of an entity: a word, or a quoted text.
fn entity_name(token: &str) -> Option<&str> {
    let name = token
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or(token);
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    (!name.is_empty() && (token.len() != name.len() || name.chars().all(word))).then_some(name)
}

/// Cardinality written next to an entity.
fn cardinality(token: &str) -> Option<Head> {
    match token {
        "||" => Some(Head::One),
        "|o" | "o|" => Some(Head::ZeroOne),
        "}o" | "o{" => Some(Head::ZeroMany),
        "}|" | "|{" => Some(Head::OneMany),
        _ => None,
    }
}

impl Parser {
    /// The node of an entity, its name broken at each `<br>`.
    fn entity(&mut self, token: &str) -> Option<usize> {
        let name = entity_name(token)?;
        let index = self.b.node(name);
        let lines = label_lines(name);
        if !lines.is_empty() {
            self.b.flow.nodes[index].lines = lines;
        }
        Some(index)
    }

    /// `A ||--o{ B : places`
    fn relation(&mut self, line: &str) -> Option<()> {
        let (head, label) = match line.split_once(':') {
            Some((head, label)) => (head, label.trim().trim_matches('"').trim()),
            None => (line, ""),
        };
        let mut tokens = head.split_whitespace();
        let (a, rel, b) = (tokens.next()?, tokens.next()?, tokens.next()?);
        if tokens.next().is_some() || !rel.is_ascii() || rel.len() != 6 {
            return None;
        }
        let dotted = match &rel[2..4] {
            "--" => false,
            ".." => true,
            _ => return None,
        };
        let (left, right) = (cardinality(&rel[..2])?, cardinality(&rel[4..])?);
        let (from, to) = (self.entity(a)?, self.entity(b)?);
        self.b.flow.edges.push(Edge {
            from,
            to,
            from_end: left,
            to_end: right,
            weight: if dotted {
                Weight::Dotted
            } else {
                Weight::Normal
            },
            label: label_text(label),
        });
        Some(())
    }

    /// `string name PK "comment"`: the type, the name and the keys.
    fn attribute(&mut self, index: usize, line: &str) -> Option<()> {
        let line = line.split('"').next().unwrap_or("");
        let mut words = line.split_whitespace();
        let (kind, name) = (words.next()?, words.next()?);
        let keys: Vec<&str> = words.collect();
        self.attributes.entry(index).or_default().push(vec![
            kind.to_string(),
            name.to_string(),
            keys.join(","),
        ]);
        Some(())
    }
}

/// Parses an `erDiagram` block. `None` for another diagram type and for syntax that is not drawn.
pub fn parse(src: &str) -> Option<Flow> {
    let mut lines = src
        .lines()
        .map(|l| l.trim().trim_end_matches(';').trim_end())
        .filter(|l| !l.is_empty() && !l.starts_with("%%"));
    if lines.next()? != "erDiagram" {
        return None;
    }
    let mut parser = Parser {
        b: Builder::new(Direction::TopDown),
        attributes: HashMap::new(),
    };
    let mut open: Option<usize> = None;
    for line in lines {
        if let Some(index) = open {
            if line == "}" {
                open = None;
            } else {
                parser.attribute(index, line)?;
            }
            continue;
        }
        let word = line.split_whitespace().next().unwrap_or("");
        if matches!(word, "title" | "accTitle" | "accDescr") {
            continue;
        }
        if let Some(name) = line.strip_suffix('{') {
            open = Some(parser.entity(name.trim())?);
        } else if line.split_whitespace().count() == 1 {
            parser.entity(line)?;
        } else {
            parser.relation(line)?;
        }
    }
    if open.is_some() {
        return None;
    }
    let mut flow = parser.b.flow;
    for (index, rows) in parser.attributes {
        let widths: Vec<usize> = (0..3)
            .map(|c| rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0))
            .collect();
        let node = &mut flow.nodes[index];
        node.dividers = vec![node.lines.len()];
        node.lines.extend(rows.iter().map(|r| {
            let line = format!(
                "{:<w0$} {:<w1$} {}",
                r[0],
                r[1],
                r[2],
                w0 = widths[0],
                w1 = widths[1]
            );
            line.trim_end().to_string()
        }));
    }
    (!flow.nodes.is_empty()).then_some(flow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entities_attributes_and_relations() {
        let src = "erDiagram\n CUSTOMER ||--o{ ORDER : places\n CUSTOMER {\n  string name\n  \
                   int id PK\n }\n ORDER }|..|| \"LINE-ITEM\" : \"has\"\n";
        let flow = parse(src).unwrap();
        assert_eq!(
            flow.nodes[0].lines,
            ["CUSTOMER", "string name", "int    id   PK"]
        );
        assert_eq!(flow.nodes[0].dividers, [1]);
        assert_eq!(flow.nodes[2].lines, ["LINE-ITEM"]);
        assert_eq!(flow.edges[0].text().unwrap(), ["places (1 to 0..*)"]);
        assert_eq!(flow.edges[0].from_end, Head::One);
        assert_eq!(flow.edges[0].to_end, Head::ZeroMany);
        assert_eq!(flow.edges[1].weight, Weight::Dotted);
        assert_eq!(flow.edges[1].text().unwrap(), ["has (1..* to 1)"]);
    }

    #[test]
    fn rejects_unsupported_syntax() {
        assert!(parse("erDiagram\n A ||--o{ B\n A <-> B : x\n").is_none());
        assert!(parse("erDiagram\n A {\n int x\n").is_none());
        assert!(parse("classDiagram\n A --> B").is_none());
    }

    #[test]
    fn names_and_relation_labels_break_at_br() {
        let flow = parse(
            "erDiagram\n \"A<br/>B\" ||--o{ C : \"has<br/>many\"\n \"A<br/>B\" {\n int id\n }\n",
        )
        .unwrap();
        assert_eq!(flow.nodes[0].lines, ["A", "B", "int id"]);
        assert_eq!(flow.nodes[0].dividers, [2]);
        assert_eq!(flow.edges[0].text().unwrap(), ["has", "many (1 to 0..*)"]);
    }
}
