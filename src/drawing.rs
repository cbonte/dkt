//! The diagrams that dkt draws as SVG files of their own: a Mermaid diagram or a Graphviz DOT graph.

use std::path::Path;

use anyhow::{Result, bail};

/// A kind of diagram that dkt draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagram {
    Mermaid,
    Dot,
}

impl Diagram {
    /// The kind that a name of format gives, as `--format` or the language of a fenced block.
    pub fn named(name: &str) -> Option<Diagram> {
        match name {
            "mermaid" => Some(Diagram::Mermaid),
            "dot" | "graphviz" | "gv" => Some(Diagram::Dot),
            _ => None,
        }
    }

    /// The kind that the extension of a file gives.
    pub fn of_file(name: &str) -> Option<Diagram> {
        let ext = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "mmd" | "mermaid" => Some(Diagram::Mermaid),
            "dot" | "gv" => Some(Diagram::Dot),
            _ => None,
        }
    }

    /// The diagram as an SVG element, `None` when dkt does not draw it.
    pub fn draw(self, code: &str) -> Option<String> {
        match self {
            Diagram::Mermaid => crate::mermaid::svg(code),
            Diagram::Dot => crate::mermaid::svg_dot(code),
        }
    }

    /// The diagram as an SVG file of its own, `None` when dkt does not draw it.
    pub fn file(self, code: &str) -> Option<String> {
        standalone(&self.draw(code)?).ok()
    }
}

/// The SVG of a diagram as a file of its own, for an `<img>` of a page.
/// The strokes and the text keep `currentColor`.
/// `svg:root` gives them the colour of text of the viewer, light or dark, only when the SVG is the
/// document, so that an SVG written inside a page still takes the colour of the page.
pub fn standalone(svg: &str) -> Result<String> {
    const ROOT: &str = "<style>svg:root{color-scheme:light dark;color:CanvasText}</style>";
    if !svg.starts_with("<svg") {
        bail!("the drawing is not an SVG element");
    }
    let mut quote = None;
    for (at, c) in svg.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => {
                let (open, rest) = svg.split_at(at + 1);
                return Ok(format!("{open}{ROOT}{rest}\n"));
            }
            _ => {}
        }
    }
    bail!("the SVG element is not closed")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOW: &str = "flowchart LR\n  A[Client] --> B[Server]\n";

    #[test]
    fn a_standalone_svg_takes_the_colour_of_the_viewer_only_as_a_document() {
        let svg = Diagram::Mermaid.draw(FLOW).unwrap();
        let file = standalone(&svg).unwrap();
        let open = &file[..file.find('>').unwrap() + 1];
        assert!(open.starts_with("<svg") && svg.starts_with(open), "{open}");
        assert!(
            file[open.len()..]
                .starts_with("<style>svg:root{color-scheme:light dark;color:CanvasText}</style>"),
            "{file}"
        );
        assert!(file.contains("currentColor"), "{file}");
        assert!(file.ends_with("</svg>\n"), "{file}");
        assert_eq!(Diagram::Mermaid.file(FLOW), Some(file));
    }

    #[test]
    fn the_end_of_the_opening_tag_is_found_past_a_quoted_sign() {
        let file = standalone("<svg aria-label=\"a > b\" x='>'><g/></svg>").unwrap();
        assert!(
            file.starts_with("<svg aria-label=\"a > b\" x='>'><style>"),
            "{file}"
        );
        assert!(standalone("<p>no</p>").is_err());
        assert!(standalone("<svg x=\"open").is_err());
    }

    #[test]
    fn the_kind_comes_from_the_extension_or_the_name() {
        assert_eq!(Diagram::of_file("a/flow.mmd"), Some(Diagram::Mermaid));
        assert_eq!(Diagram::of_file("flow.MERMAID"), Some(Diagram::Mermaid));
        assert_eq!(Diagram::of_file("g.gv"), Some(Diagram::Dot));
        assert_eq!(Diagram::of_file("g.dot"), Some(Diagram::Dot));
        assert_eq!(Diagram::of_file("page.md"), None);
        assert_eq!(Diagram::named("graphviz"), Some(Diagram::Dot));
        assert_eq!(Diagram::named("rst"), None);
    }
}
