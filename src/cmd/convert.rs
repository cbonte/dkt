use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::Args as ClapArgs;

use crate::cmd::fmt::{self, FmtOptions};
use crate::drawing::{Diagram, standalone};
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

    /// Keep the conditional blocks that the table [render.NAME] admits, and remove the others.
    /// The table is read in the dkt.toml of the folder of the document, or of the nearest folder
    /// above it. Without it, every conditional block is kept.
    #[arg(long, value_name = "NAME")]
    render: Option<String>,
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

/// The Markdown with the conditional blocks that `--render` admits, all of them without it.
/// The properties file is searched from the folder of the document, or from the current folder
/// for the standard input.
fn with_render(args: &Args, markdown: String) -> Result<String> {
    let Some(name) = &args.render else {
        return Ok(markdown);
    };
    let source = args.file.as_deref().filter(|p| p.as_os_str() != "-");
    let start = match source.and_then(|p| p.parent()) {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let start = std::fs::canonicalize(&start)
        .with_context(|| format!("cannot read the folder {}", start.display()))?;
    let Some(config) = crate::conditions::find_properties(&start) else {
        bail!(
            "--render {name}: no dkt.toml in {} or in a folder above it",
            start.display()
        );
    };
    let src = source.map_or_else(|| "the input".to_string(), |p| p.display().to_string());
    crate::conditions::apply_render(&markdown, &src, &config, name)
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
    let markdown = with_render(args, format.markdown_in(text, dir))?;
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
    let markdown = with_render(
        args,
        format.markdown_in(text, source.and_then(|p| p.parent())),
    )?;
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
