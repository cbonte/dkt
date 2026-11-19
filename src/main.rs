use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;

use dkt::cli_extras::{self, is_broken_pipe};
use dkt::cmd::{cat, confluence, convert, fmt, html, lint, narration, prune, serve, site, toc};

/// Document tools for the terminal.
#[derive(Parser, Debug)]
#[command(name = "dkt", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Print a completion script for the given shell and exit.
    #[arg(long, value_enum, value_name = "SHELL", hide_short_help = true)]
    completions: Option<Shell>,

    /// Print the manual, one roff page per command, and exit.
    #[arg(long, hide_short_help = true)]
    man: bool,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Render a document as styled text in the terminal.
    Cat(cat::Args),
    /// Check, plan, push and export the pages of a site to Confluence.
    Confluence(confluence::Args),
    /// Convert a document to Markdown, a manual page or Confluence.
    Convert(convert::Args),
    /// Reformat Markdown, rewrapping prose without touching markup.
    Fmt(fmt::Args),
    /// Render a document as HTML, with the anchors GitHub gives.
    Html(html::Args),
    /// Check Markdown links, anchors and heading structure.
    Lint(lint::Args),
    /// List and record the voice of slides and scenes.
    Narration(narration::Args),
    /// Write what a host sends a reader from an embed build that keeps conditions.
    Prune(prune::Args),
    /// Serve a site and build it again when a source changes.
    Serve(serve::Args),
    /// Build a static site from Markdown documents and a properties file.
    Site(site::Args),
    /// Insert or refresh a table of contents in a Markdown file.
    Toc(toc::Args),
}

fn dispatch(command: Command) -> (&'static str, anyhow::Result<ExitCode>) {
    match command {
        Command::Cat(args) => ("cat", cat::run(&args)),
        Command::Confluence(args) => ("confluence", confluence::run(&args)),
        Command::Convert(args) => ("convert", convert::run(&args)),
        Command::Fmt(args) => ("fmt", fmt::run(&args)),
        Command::Html(args) => ("html", html::run(&args)),
        Command::Lint(args) => ("lint", lint::run(&args)),
        Command::Narration(args) => ("narration", narration::run(&args)),
        Command::Prune(args) => ("prune", prune::run(&args)),
        Command::Serve(args) => ("serve", serve::run(&args)),
        Command::Site(args) => ("site", site::run(&args)),
        Command::Toc(args) => ("toc", toc::run(&args)),
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli_extras::handle(&mut Cli::command(), cli.completions, cli.man) {
        Ok(true) => return ExitCode::SUCCESS,
        Ok(false) => {}
        Err(e) => {
            eprintln!("dkt: {e}");
            return ExitCode::FAILURE;
        }
    }
    let Some(command) = cli.command else {
        return ExitCode::SUCCESS;
    };
    let (name, result) = dispatch(command);
    match result {
        Ok(code) => code,
        // A reader that closed the pipe, as head does, is not a failure.
        Err(e) if is_broken_pipe(&e) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dkt {name}: {e:#}");
            ExitCode::FAILURE
        }
    }
}
