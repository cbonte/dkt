use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Args as ClapArgs, Subcommand};

use crate::confluence::export;

/// Options of `dkt confluence`.
#[derive(ClapArgs, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Write the pages of a site, their attachments and a manifest to a directory.
    Export(ExportArgs),
}

#[derive(ClapArgs, Debug)]
struct ExportArgs {
    /// Properties file of the site.
    #[arg(default_value = "dkt.toml", value_name = "FILE")]
    config: PathBuf,

    /// Directory the pages are written to. It is cleared first, if dkt made it.
    #[arg(short, long, default_value = "confluence", value_name = "DIR")]
    output: PathBuf,
}

pub fn run(args: &Args) -> Result<ExitCode> {
    match &args.command {
        Command::Export(export_args) => {
            let tree = export::build(&export_args.config)?;
            export::write(&tree, &export_args.output)?;
            eprintln!(
                "dkt confluence: {} pages written to {}",
                tree.pages.len(),
                export_args.output.display()
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}
