//! `classDef`, `class`, `:::name` and `style`: the classes of the nodes, read as emphasis.
//!
//! A class or a style that sets a `fill` or a `stroke` marks its nodes.
//! Its colours are never drawn.
//! Each distinct pair of fill and stroke takes a rank, in the order of the source.
//! The drawings turn a rank into a role colour of the theme.

use super::graph::{Flow, Mark};

/// The stroke width of a node that Mermaid draws without a class, in pixels.
const DEFAULT_STROKE: f64 = 1.0;

/// What a class or a style sets that the drawings read.
#[derive(Clone, Debug, Default, PartialEq)]
struct Paint {
    /// The fill and the stroke, lower case, when one of them is set.
    colours: Option<(String, String)>,
    /// The stroke width, in pixels.
    width: Option<f64>,
}

impl Paint {
    /// Reads `fill:#fff,stroke:#000,stroke-width:2px`: properties split at the commas outside
    /// parentheses.
    fn read(props: &str) -> Paint {
        let (mut fill, mut stroke, mut width) = (None, None, None);
        let mut depth = 0usize;
        let mut start = 0;
        let mut items = Vec::new();
        for (i, c) in props.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' | ';' if depth == 0 => {
                    items.push(&props[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        items.push(&props[start..]);
        for item in items {
            let Some((key, value)) = item.split_once(':') else {
                continue;
            };
            let value = value.trim().to_ascii_lowercase();
            match key.trim() {
                "fill" => fill = Some(value),
                "stroke" => stroke = Some(value),
                "stroke-width" => width = value.trim_end_matches("px").trim().parse().ok(),
                _ => {}
            }
        }
        let colours = (fill.is_some() || stroke.is_some())
            .then(|| (fill.unwrap_or_default(), stroke.unwrap_or_default()));
        Paint { colours, width }
    }
}

/// The classes and the styles of a diagram, as its parser reads them.
#[derive(Debug, Default)]
pub struct Classes {
    /// Each class by name, in the order of the definitions.
    defs: Vec<(String, Paint)>,
    /// Node names and the class each one is in, in the order of the source.
    members: Vec<(String, String)>,
    /// Node names and the style each one is given, in the order of the source.
    styles: Vec<(String, Paint)>,
    /// The distinct colour pairs, in the order they first appear: the rank of a pair is its index.
    ranks: Vec<(String, String)>,
}

impl Classes {
    fn rank(&mut self, paint: &Paint) {
        if let Some(pair) = &paint.colours
            && !self.ranks.contains(pair)
        {
            self.ranks.push(pair.clone());
        }
    }

    /// `classDef a,b fill:#fff,stroke:#000`. The class `default` is left out.
    pub fn define(&mut self, rest: &str) {
        let rest = rest.trim();
        let (names, props) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let paint = Paint::read(props);
        for name in names.split(',').map(str::trim) {
            if name.is_empty() || name == "default" {
                continue;
            }
            self.rank(&paint);
            self.defs.retain(|(n, _)| n != name);
            self.defs.push((name.to_string(), paint.clone()));
        }
    }

    /// `class a,b name`: the nodes before the last word are in the class it names.
    pub fn assign(&mut self, rest: &str) {
        let rest = rest.trim();
        let Some((ids, name)) = rest.rsplit_once(char::is_whitespace) else {
            return;
        };
        for id in ids.split(',').map(str::trim).filter(|i| !i.is_empty()) {
            self.tag(id, name.trim());
        }
    }

    /// `id:::name`: the node `id` is in the class `name`.
    pub fn tag(&mut self, id: &str, name: &str) {
        if !name.is_empty() {
            self.members.push((id.to_string(), name.to_string()));
        }
    }

    /// `style id fill:#fff`: the node `id` takes these properties after its classes.
    pub fn style(&mut self, rest: &str) {
        let rest = rest.trim();
        let (id, props) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let paint = Paint::read(props);
        self.rank(&paint);
        self.styles.push((id.to_string(), paint));
    }

    /// Gives each node of `flow` its mark, `find` giving the index of a node by its name.
    ///
    /// The last class or style of a node that sets colours gives the rank.
    /// Any of them with a stroke wider than the default makes the mark strong.
    pub fn apply(&self, flow: &mut Flow, find: impl Fn(&str) -> Option<usize>) {
        let mut paints: Vec<Vec<&Paint>> = vec![Vec::new(); flow.nodes.len()];
        for (id, name) in &self.members {
            let def = self.defs.iter().find(|(n, _)| n == name);
            if let (Some(node), Some((_, paint))) = (find(id), def) {
                paints[node].push(paint);
            }
        }
        for (id, paint) in &self.styles {
            if let Some(node) = find(id) {
                paints[node].push(paint);
            }
        }
        for (node, list) in flow.nodes.iter_mut().zip(paints) {
            let Some(pair) = list.iter().rev().find_map(|p| p.colours.as_ref()) else {
                continue;
            };
            let rank = self.ranks.iter().position(|r| r == pair).unwrap_or(0);
            let strong = list
                .iter()
                .any(|p| p.width.is_some_and(|w| w > DEFAULT_STROKE));
            node.mark = Some(Mark { rank, strong });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colours_and_width_and_leaves_out_the_text_colour() {
        let p = Paint::read("fill:#D7F0FF,stroke:#1b6aa5,stroke-width:3px,color:#000");
        assert_eq!(p.colours, Some(("#d7f0ff".into(), "#1b6aa5".into())));
        assert_eq!(p.width, Some(3.0));
        assert_eq!(Paint::read("color:#000").colours, None);
        let rgb = Paint::read("fill:rgb(1, 2, 3),stroke-width:1px");
        assert_eq!(rgb.colours, Some(("rgb(1, 2, 3)".into(), String::new())));
        assert_eq!(rgb.width, Some(1.0));
    }

    #[test]
    fn distinct_colours_take_distinct_ranks_in_source_order() {
        let mut c = Classes::default();
        c.define("hot fill:#f00");
        c.define("cold,cool fill:#00f,stroke:#003");
        c.define("same fill:#f00");
        c.define("plain color:#123");
        c.define("default fill:#eee");
        assert_eq!(c.ranks.len(), 2);
        assert_eq!(c.defs.len(), 5);
        assert!(c.defs.iter().all(|(n, _)| n != "default"));
    }
}
