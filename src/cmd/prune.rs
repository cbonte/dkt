use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::Args as ClapArgs;

/// Options of `dkt prune`.
#[derive(ClapArgs, Debug)]
pub struct Args {
    /// Folder of an embed build, written by `dkt site` with the theme embed.
    #[arg(value_name = "OUTPUT")]
    output: PathBuf,

    /// JSON file of the reader: each attribute with its list of values, such as {"role": ["staff"]}.
    #[arg(long, value_name = "READER.json")]
    reader: PathBuf,

    /// Folder the pruned build is written to. It is cleared first, if it holds an embed build.
    #[arg(short = 'o', long = "output", value_name = "DEST")]
    dest: PathBuf,
}

pub fn run(args: &Args) -> Result<ExitCode> {
    let written = crate::prune::run(&args.output, &args.reader, &args.dest)?;
    eprintln!(
        "dkt prune: {written} files written to {}",
        args.dest.display()
    );
    Ok(ExitCode::SUCCESS)
}
