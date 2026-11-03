//! The `[confluence]` table of the properties file.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// Which Confluence the pages go to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Confluence Cloud, reached with an account and an API token.
    #[default]
    Cloud,
    /// Confluence Data Center, reached with a personal access token.
    Datacenter,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    /// The address of Confluence, with its context path: `https://example.atlassian.net/wiki`.
    pub url: String,
    /// The key of the space the pages go to.
    pub space: String,
    /// The identifier of the page the pages go under. The root of the space when omitted.
    pub parent: Option<String>,
    #[serde(default)]
    pub kind: Kind,
}

#[derive(Deserialize)]
struct File {
    confluence: Option<Settings>,
}

#[derive(Deserialize)]
struct Loose {
    confluence: Option<Titles>,
}

#[derive(Deserialize)]
struct Titles {
    #[serde(default)]
    titles: std::collections::BTreeMap<String, String>,
}

/// The titles that the properties file gives to pages, by the path of the document or `section:NAME`.
/// A site with no [confluence] table gives none.
pub fn titles(config: &Path) -> Result<std::collections::BTreeMap<String, String>> {
    let text = std::fs::read_to_string(config)
        .with_context(|| format!("cannot read {}", config.display()))?;
    let file: Loose = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))?;
    Ok(file.confluence.map(|c| c.titles).unwrap_or_default())
}

/// The settings of the properties file.
pub fn read(config: &Path) -> Result<Settings> {
    let text = std::fs::read_to_string(config)
        .with_context(|| format!("cannot read {}", config.display()))?;
    let file: File = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))?;
    let Some(settings) = file.confluence else {
        bail!("{} has no [confluence] table", config.display());
    };
    if settings.url.trim().is_empty() || settings.space.trim().is_empty() {
        bail!("[confluence] needs a url and a space");
    }
    Ok(settings)
}

impl Settings {
    /// The host of the address, which names the credentials of `~/.netrc`.
    pub fn host(&self) -> &str {
        self.url
            .split_once("://")
            .map_or(self.url.as_str(), |(_, rest)| rest)
            .split(['/', ':'])
            .next()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Settings {
        toml::from_str::<File>(text).unwrap().confluence.unwrap()
    }

    #[test]
    fn the_table_gives_the_address_and_the_space() {
        let s = parse("[confluence]\nurl = \"https://x.atlassian.net/wiki\"\nspace = \"DOC\"\n");
        assert_eq!(s.kind, Kind::Cloud);
        assert_eq!(s.host(), "x.atlassian.net");
        assert!(s.parent.is_none());
    }

    #[test]
    fn a_data_center_has_its_own_kind() {
        let s = parse(
            "[confluence]\nurl = \"https://wiki.example.org:8443\"\nspace = \"D\"\nkind = \"datacenter\"\nparent = \"42\"\n",
        );
        assert_eq!(s.kind, Kind::Datacenter);
        assert_eq!(s.host(), "wiki.example.org");
        assert_eq!(s.parent.as_deref(), Some("42"));
    }
}
