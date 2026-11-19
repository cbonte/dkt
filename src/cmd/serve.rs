use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::Args as ClapArgs;

use crate::serve::{self, Serve};

/// Options of `dkt serve`.
#[derive(ClapArgs, Debug)]
pub struct Args {
    /// Properties file of the site.
    #[arg(default_value = "dkt.toml", value_name = "FILE")]
    config: PathBuf,

    /// Directory the pages are written to. A directory of the system when omitted.
    #[arg(short, long, value_name = "DIR")]
    output: Option<PathBuf>,

    /// Address to listen on. Use 0.0.0.0 to serve the other machines of the network.
    #[arg(short, long, default_value = "127.0.0.1:8000", value_name = "ADDRESS")]
    address: String,

    /// Where a tree that the properties file declares lies, instead of its path there: `NAME=PATH`. It can be given
    /// several times.
    #[arg(long = "source", value_name = "NAME=PATH")]
    sources: Vec<String>,

    /// Keep the conditions that the table [render.NAME] of the properties admits. Without it, only
    /// what has no condition is served.
    #[arg(long, value_name = "NAME")]
    render: Option<String>,
}

pub fn run(args: &Args) -> Result<ExitCode> {
    serve::run(
        &Serve {
            config: args.config.clone(),
            output: args.output.clone(),
            address: args.address.clone(),
            sources: args.sources.clone(),
            render: args.render.clone(),
        },
        |url| eprintln!("dkt serve: {url}"),
    )?;
    Ok(ExitCode::SUCCESS)
}
