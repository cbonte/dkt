//! State diagrams: parsed into the graph drawn by the flowchart layout.

use super::canvas::Weight;
use super::classes::Classes;
use super::graph::{Builder, Direction, Edge, Flow, Head, Shape, label_lines, label_text};

/// The pseudo-state name used for the initial and the final state.
const PSEUDO: &str = "[*]";

struct Parser {
    b: Builder,
    start: Option<usize>,
    end: Option<usize>,
    classes: Classes,
}

impl Parser {
    /// The node of the state `id`, or of `id:::class` which puts it in a class.
    fn state(&mut self, id: &str) -> Option<usize> {
        let id = match id.split_once(":::") {
            Some((id, class)) => {
                self.classes.tag(id.trim(), class.trim());
                id.trim()
            }
            None => id,
        };
        if id.is_empty() || id.contains(char::is_whitespace) {
            return None;
        }
        let index = self.b.node(id);
        self.b.flow.nodes[index].shape = Shape::Round;
        Some(index)
    }

    /// Source of a transition: `[*]` is the initial state.
    fn source(&mut self, id: &str) -> Option<usize> {
        if id != PSEUDO {
            return self.state(id);
        }
        Some(
            *self
                .start
                .get_or_insert_with(|| self.b.anonymous(Shape::Start)),
        )
    }

    /// Target of a transition: `[*]` is the final state.
    fn target(&mut self, id: &str) -> Option<usize> {
        if id != PSEUDO {
            return self.state(id);
        }
        Some(*self.end.get_or_insert_with(|| self.b.anonymous(Shape::End)))
    }

    fn transition(&mut self, from: &str, rest: &str) -> Option<()> {
        let (to, label) = match colon(rest) {
            Some(at) => (rest[..at].trim(), label_text(&rest[at + 1..])),
            None => (rest.trim(), None),
        };
        let (from, to) = (self.source(from.trim())?, self.target(to)?);
        self.b.flow.edges.push(Edge {
            from,
            to,
            from_end: Head::None,
            to_end: Head::Arrow,
            weight: Weight::Normal,
            label,
        });
        Some(())
    }

    /// `id : text` adds description lines under the state name, a `<br>` starting a new one.
    fn describe(&mut self, id: &str, text: &str) -> Option<()> {
        let index = self.state(id.trim())?;
        let node = &mut self.b.flow.nodes[index];
        if node.dividers.is_empty() {
            node.dividers.push(node.lines.len());
        }
        node.lines.extend(label_lines(text));
        Some(())
    }

    /// `state "Long name" as id` replaces the lines of the name shown.
    fn rename(&mut self, rest: &str) -> Option<()> {
        let quoted = rest.strip_prefix('"')?;
        let (name, after) = quoted.split_once('"')?;
        let index = self.state(after.trim().strip_prefix("as ")?.trim())?;
        let mut lines = label_lines(name);
        if lines.is_empty() {
            lines.push(String::new());
        }
        let node = &mut self.b.flow.nodes[index];
        let old = node.dividers.first().copied().unwrap_or(node.lines.len());
        let new = lines.len();
        node.lines.splice(..old, lines);
        for d in &mut node.dividers {
            *d = *d + new - old;
        }
        Some(())
    }
}

/// Parses a `stateDiagram` block. `None` for another diagram type and for syntax that is not
/// drawn: composite states, forks, choices, notes and concurrency.
pub fn parse(src: &str) -> Option<Flow> {
    let mut lines = src
        .lines()
        .map(|l| l.trim().trim_end_matches(';').trim_end())
        .filter(|l| !l.is_empty() && !l.starts_with("%%"));
    if !matches!(lines.next()?, "stateDiagram" | "stateDiagram-v2") {
        return None;
    }
    let mut parser = Parser {
        b: Builder::new(Direction::TopDown),
        start: None,
        end: None,
        classes: Classes::default(),
    };
    for line in lines {
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        if let Some((from, to)) = line.split_once("-->") {
            parser.transition(from, to)?;
        } else if word == "direction" {
            parser.b.flow.direction = Direction::parse(rest.trim())?;
        } else if word == "state" {
            parser.rename(rest.trim())?;
        } else if word == "classDef" {
            parser.classes.define(rest);
        } else if word == "class" {
            parser.classes.assign(rest);
        } else if matches!(word, "style" | "accTitle" | "accDescr") {
            continue;
        } else {
            let at = colon(line)?;
            parser.describe(&line[..at], &line[at + 1..])?;
        }
    }
    let ids = parser.b.ids();
    let mut flow = parser.b.flow;
    parser.classes.apply(&mut flow, |id| ids.get(id).copied());
    (!flow.nodes.is_empty()).then_some(flow)
}

/// The colon that starts the text of a line, past the `:::` of a class.
fn colon(line: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(at) = line[from..].find(':').map(|a| a + from) {
        if line[at..].starts_with(":::") {
            from = at + 3;
            continue;
        }
        return Some(at);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mermaid::graph::Mark;

    #[test]
    fn parses_transitions_and_pseudo_states() {
        let flow =
            parse("stateDiagram-v2\n [*] --> Idle\n Idle --> Busy : go\n Busy --> [*]\n").unwrap();
        assert_eq!(flow.nodes.len(), 4);
        assert_eq!(flow.nodes[0].shape, Shape::Start);
        assert_eq!(flow.nodes[3].shape, Shape::End);
        assert_eq!(flow.edges.len(), 3);
        assert_eq!(flow.edges[1].label.as_deref(), Some("go"));
    }

    #[test]
    fn descriptions_and_names() {
        let flow =
            parse("stateDiagram\n state \"Waiting room\" as W\n W : for the doctor\n").unwrap();
        assert_eq!(flow.nodes[0].lines, ["Waiting room", "for the doctor"]);
        assert_eq!(flow.nodes[0].dividers, [1]);
    }

    #[test]
    fn rejects_unsupported_syntax() {
        assert!(parse("stateDiagram-v2\n state X {\n A --> B\n }\n").is_none());
        assert!(parse("stateDiagram-v2\n state f <<fork>>\n").is_none());
        assert!(parse("stateDiagram-v2\n note right of A: x\n").is_none());
        assert!(parse("graph TD\n A --> B").is_none());
    }

    #[test]
    fn classes_mark_their_states() {
        let flow = parse(
            "stateDiagram-v2\n A --> B:::hot\n B --> C : go\n classDef hot fill:#f00,stroke-width:2px\n \
             classDef cold fill:#00f\n class C cold\n",
        )
        .unwrap();
        let marks: Vec<_> = flow.nodes.iter().map(|n| n.mark).collect();
        assert_eq!(marks[0], None);
        assert_eq!(
            marks[1],
            Some(Mark {
                rank: 0,
                strong: true
            })
        );
        assert_eq!(
            marks[2],
            Some(Mark {
                rank: 1,
                strong: false
            })
        );
        assert_eq!(flow.edges[1].label.as_deref(), Some("go"));
    }
}
