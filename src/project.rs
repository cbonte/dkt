//! The style of a repository, which the commands on documents read in its properties file.
//!
//! The properties file of a document is the `dkt.toml` of its folder, or of the nearest folder above it.
//! The standard input starts the search from the current folder.
//!
//! A command takes a value from its command line first, then from the properties file, then its own default.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

/// The tables of a properties file that the commands on documents read.
/// The other tables are left aside.
#[derive(Debug, Default, Deserialize)]
pub struct Project {
    #[serde(default)]
    pub fmt: Fmt,
    #[serde(default)]
    pub toc: Toc,
    #[serde(default)]
    pub lint: crate::site::config::LintConfig,
}

/// The table `[fmt]`: the defaults of `dkt fmt`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fmt {
    pub width: Option<usize>,
    pub bullet: Option<char>,
}

/// The table `[toc]`: the defaults of `dkt toc`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Toc {
    pub min_depth: Option<u8>,
    pub max_depth: Option<u8>,
    pub bullet: Option<char>,
    pub marker: Option<String>,
}

/// The folder that the search of the properties file of `file` starts from.
/// It is the folder of the file, or the current folder for none or for `-`.
fn start_of(file: Option<&Path>) -> Result<PathBuf> {
    let start = match file.filter(|p| p.as_os_str() != "-").and_then(Path::parent) {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    std::fs::canonicalize(&start)
        .with_context(|| format!("cannot read the folder {}", start.display()))
}

/// The properties file of `file`, none when no folder from its own up holds one.
/// A directory is its own start.
pub fn properties_of(file: Option<&Path>) -> Result<Option<PathBuf>> {
    let start = match file.filter(|p| p.is_dir()) {
        Some(dir) => std::fs::canonicalize(dir)
            .with_context(|| format!("cannot read the folder {}", dir.display()))?,
        None => start_of(file)?,
    };
    Ok(start
        .ancestors()
        .map(|d| d.join(crate::site::DEFAULT_CONFIG))
        .find(|p| p.is_file()))
}

/// The folder whose properties file a search for `file` reads, for the messages.
pub fn search_start(file: Option<&Path>) -> Result<PathBuf> {
    start_of(file)
}

/// The tables of the properties file `config`.
pub fn read(config: &Path) -> Result<Project> {
    let text = std::fs::read_to_string(config)
        .with_context(|| format!("cannot read {}", config.display()))?;
    let text = crate::site::include::expand(text, config)?;
    toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))
}

/// The style of the repository of `file`, the defaults when no properties file is found.
pub fn of(file: Option<&Path>) -> Result<Project> {
    match properties_of(file)? {
        Some(config) => read(&config),
        None => Ok(Project::default()),
    }
}
