use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Args as ClapArgs, Subcommand};

use crate::narration::record::{self, Options};

/// Options of `dkt narration`.
#[derive(ClapArgs, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Print every clip of the slides and the scenes as JSON: page, path, language, voice, text and state.
    List(ListArgs),
    /// Record the clips that are missing or stale, through the engine of the properties file.
    Record(RecordArgs),
}

#[derive(ClapArgs, Debug)]
struct ListArgs {
    /// Properties file of the site.
    #[arg(default_value = "dkt.toml", value_name = "FILE")]
    config: PathBuf,
}

#[derive(ClapArgs, Debug)]
struct RecordArgs {
    /// Properties file of the site.
    #[arg(default_value = "dkt.toml", value_name = "FILE")]
    config: PathBuf,

    /// Record only the clips of the pages that match: a path, or a path with one `*`. It can be given
    /// several times.
    #[arg(long, value_name = "PATTERN")]
    only: Vec<String>,

    /// Print what would be recorded, moved and deleted, and change nothing.
    #[arg(long)]
    dry_run: bool,

    /// Record again the clips whose file differs from the one dkt recorded.
    #[arg(long)]
    force: bool,

    /// File whose first line is the token of the speech server. Without it the token comes from
    /// DKT_NARRATION_TOKEN or the netrc file.
    #[arg(long, value_name = "FILE")]
    token_file: Option<PathBuf>,
}

pub fn run(args: &Args) -> Result<ExitCode> {
    match &args.command {
        Command::List(list) => {
            println!("{}", record::list(&list.config)?);
        }
        Command::Record(rec) => {
            let summary = record::run(
                &rec.config,
                &Options {
                    only: rec.only.clone(),
                    dry_run: rec.dry_run,
                    force: rec.force,
                    token_file: rec.token_file.clone(),
                },
                &mut |line| println!("{line}"),
            )?;
            if !rec.dry_run {
                eprintln!(
                    "dkt narration: {} recorded, {} moved, {} deleted, {} left",
                    summary.recorded, summary.moved, summary.deleted, summary.left
                );
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
