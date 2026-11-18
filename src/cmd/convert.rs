use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::Args as ClapArgs;

use crate::cmd::fmt::{self, FmtOptions};
use crate::format::Format;

/// Options of `dkt convert`.
#[derive(ClapArgs, Debug)]
pub struct Args {
    /// File to convert; reads stdin when omitted, or for "-".
    file: Option<PathBuf>,

    /// How the document is written: markdown, haproxy, rst, asciidoc or openapi, or a diagram of
    /// mermaid or dot with `--to svg`. It comes from the extension of the file, and it is markdown
    /// for the standard input.
    #[arg(long, value_name = "FORMAT")]
    format: Option<String>,

    /// Write to this file instead of stdout.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Wrap the prose at this width, as `dkt fmt` does; 0 puts each paragraph on one line. Without
    /// it, the text is written as the conversion gives it.
    #[arg(short, long, value_name = "N")]
    width: Option<usize>,

    /// What to write: markdown, man for a manual page in roff, confluence for the storage format, or
    /// svg for the diagrams.
    #[arg(long, value_name = "TARGET", default_value = "markdown")]
    to: String,

    /// Manual section of the page written with `--to man`.
    #[arg(long, value_name = "SECTION", default_value = "1")]
    section: String,
}

fn read_input(path: Option<&Path>) -> Result<String> {
    let mut text = String::new();
    match path {
        Some(p) if p.as_os_str() != "-" => {
            text = crate::fetch::read(&p.to_string_lossy())?;
        }
        _ => {
            io::stdin()
                .read_to_string(&mut text)
                .context("cannot read stdin")?;
        }
    }
    Ok(text)
}

/// The Markdown of a document, wrapped when a width is given.
pub fn convert(args: &Args, text: &str) -> Result<String> {
    let name = args
        .file
        .as_deref()
        .filter(|p| p.as_os_str() != "-")
        .map(|p| p.display().to_string());
    let format = match (&args.format, &name) {
        (None, None) => Format::Markdown,
        (named, Some(name)) => Format::of(named.as_deref(), name)?,
        (Some(named), None) => Format::of(Some(named), "the input")?,
    };
    let dir = args
        .file
        .as_deref()
        .filter(|p| p.as_os_str() != "-")
        .and_then(|p| p.parent());
    let markdown = format.markdown_in(text, dir);
    match args.to.as_str() {
        "markdown" => {}
        "man" if args.width.is_some() => bail!("--width goes with --to markdown"),
        "man" => return Ok(crate::man::render(&markdown, &args.section)),
        "confluence" if args.width.is_some() => bail!("--width goes with --to markdown"),
        "confluence" => return Ok(crate::confluence::render(&markdown)),
        "svg" => bail!("--to svg writes files: run dkt convert"),
        other => bail!("unknown target '{other}', expected markdown, man, confluence or svg"),
    }
    Ok(match args.width {
        Some(width) => fmt::format(&markdown, &FmtOptions::with_width(width)),
        None => markdown,
    })
}

/// A kind of diagram that dkt draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Diagram {
    Mermaid,
    Dot,
}

impl Diagram {
    /// The kind that a name of format gives, as `--format` or the language of a fenced block.
    fn named(name: &str) -> Option<Diagram> {
        match name {
            "mermaid" => Some(Diagram::Mermaid),
            "dot" | "graphviz" | "gv" => Some(Diagram::Dot),
            _ => None,
        }
    }

    /// The kind that the extension of a file gives.
    fn of_file(name: &str) -> Option<Diagram> {
        let ext = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "mmd" | "mermaid" => Some(Diagram::Mermaid),
            "dot" | "gv" => Some(Diagram::Dot),
            _ => None,
        }
    }

    /// The diagram as an SVG element, `None` when dkt does not draw it.
    fn draw(self, code: &str) -> Option<String> {
        match self {
            Diagram::Mermaid => crate::mermaid::svg(code),
            Diagram::Dot => crate::mermaid::svg_dot(code),
        }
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

/// The diagrams of a Markdown document, in their order, with their kind and their code.
fn diagrams_of(markdown: &str) -> Vec<(Diagram, String)> {
    use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
    let mut out = Vec::new();
    let mut open: Option<(Diagram, String)> = None;
    for event in Parser::new_ext(markdown, crate::parse::parser_options()) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                open = info
                    .split_whitespace()
                    .next()
                    .and_then(Diagram::named)
                    .map(|kind| (kind, String::new()));
            }
            Event::Text(text) => {
                if let Some((_, code)) = open.as_mut() {
                    code.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => out.extend(open.take()),
            _ => {}
        }
    }
    out
}

/// `--to svg`: 1 diagram to the output, or every diagram of a document to a folder.
fn run_svg(args: &Args, text: &str) -> Result<ExitCode> {
    if args.width.is_some() {
        bail!("--width goes with --to markdown");
    }
    let name = args
        .file
        .as_deref()
        .filter(|p| p.as_os_str() != "-")
        .map(|p| p.display().to_string());
    let alone = match (&args.format, &name) {
        (Some(format), _) => Diagram::named(format),
        (None, Some(name)) => Diagram::of_file(name),
        (None, None) => None,
    };
    if let Some(kind) = alone {
        let svg = kind.draw(text).context(
            "the diagram is not drawn: dkt draws its type or its syntax as a code block",
        )?;
        let svg = standalone(&svg)?;
        match &args.output {
            Some(path) => std::fs::write(path, svg)
                .with_context(|| format!("cannot write {}", path.display()))?,
            None => io::stdout().write_all(svg.as_bytes())?,
        }
        return Ok(ExitCode::SUCCESS);
    }
    let Some(dir) = &args.output else {
        bail!("--to svg writes 1 file for each diagram of a document: name their folder with -o");
    };
    let format = match (&args.format, &name) {
        (None, None) => Format::Markdown,
        (named, Some(name)) => Format::of(named.as_deref(), name)?,
        (Some(named), None) => Format::of(Some(named), "the input")?,
    };
    let source = args.file.as_deref().filter(|p| p.as_os_str() != "-");
    let markdown = format.markdown_in(text, source.and_then(|p| p.parent()));
    let diagrams = diagrams_of(&markdown);
    if diagrams.is_empty() {
        bail!("the document holds no mermaid or dot block");
    }
    let mut files = Vec::with_capacity(diagrams.len());
    for (n, (kind, code)) in diagrams.iter().enumerate() {
        let svg = kind.draw(code).with_context(|| {
            format!("diagram {} of the document is not drawn: dkt draws its type or its syntax as a code block", n + 1)
        })?;
        files.push(standalone(&svg)?);
    }
    let stem = source.and_then(|p| p.file_stem()).map_or_else(
        || "diagram".to_string(),
        |s| s.to_string_lossy().into_owned(),
    );
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    for (n, svg) in files.iter().enumerate() {
        let path = dir.join(format!("{stem}-{}.svg", n + 1));
        std::fs::write(&path, svg).with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(ExitCode::SUCCESS)
}

pub fn run(args: &Args) -> Result<ExitCode> {
    let text = read_input(args.file.as_deref())?;
    if args.to == "svg" {
        return run_svg(args, &text);
    }
    let markdown = convert(args, &text)?;
    match &args.output {
        Some(path) => std::fs::write(path, markdown)
            .with_context(|| format!("cannot write {}", path.display()))?,
        None => io::stdout().write_all(markdown.as_bytes())?,
    }
    Ok(ExitCode::SUCCESS)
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

    #[test]
    fn the_diagrams_of_a_document_come_in_their_order() {
        let md = "# T\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\n```rust\nfn x() {}\n```\n\n```dot\ndigraph { a -> b }\n```\n";
        let found = diagrams_of(md);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0, Diagram::Mermaid);
        assert!(found[0].1.contains("A --> B"));
        assert_eq!(found[1], (Diagram::Dot, "digraph { a -> b }\n".to_string()));
    }
}
