use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Args as ClapArgs, Subcommand};

use crate::confluence::api::Confluence;
use crate::confluence::check;
use crate::confluence::credentials::{self, Sources};
use crate::confluence::export;
use crate::confluence::settings;
use crate::http::Client;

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
    /// Check the account, the space and the permissions before a push.
    Check(Connect),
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

#[derive(ClapArgs, Debug)]
struct Connect {
    /// Properties file of the site.
    #[arg(default_value = "dkt.toml", value_name = "FILE")]
    config: PathBuf,

    /// File whose first line is the token. Without it the token comes from the environment, the
    /// netrc file or a prompt.
    #[arg(long, value_name = "FILE")]
    token_file: Option<PathBuf>,
}

struct Session {
    api: Confluence,
}

fn connect(args: &Connect) -> Result<Session> {
    let settings = settings::read(&args.config)?;
    let sources = Sources::of_process(args.token_file.clone(), settings.host());
    let credentials = credentials::resolve(settings.kind, &sources)?;
    let client = Client::new(&settings.url, Some(credentials.auth(settings.kind)))?;
    let api = Confluence::new(client, settings.clone());
    Ok(Session { api })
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
        Command::Check(connect_args) => {
            let session = connect(connect_args)?;
            for line in check::run(&session.api)? {
                println!("{line}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
