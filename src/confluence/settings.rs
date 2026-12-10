//! The `[confluence]` table of the properties file.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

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

/// The width of a page on Confluence Cloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", rename_all = "lowercase")]
pub enum Width {
    /// The page fills the width of the window.
    Full,
    /// The page keeps the narrow column of the editor.
    Fixed,
}

impl Width {
    /// The width that `text` names, none for a word that names no width.
    pub fn parse(text: &str) -> Option<Width> {
        match text {
            "full" => Some(Width::Full),
            "fixed" => Some(Width::Fixed),
            _ => None,
        }
    }
}

impl TryFrom<String> for Width {
    type Error = String;

    fn try_from(text: String) -> Result<Width, String> {
        Width::parse(&text).ok_or_else(|| format!("width is \"full\" or \"fixed\", not \"{text}\""))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    /// The address of Confluence, with its context path: `https://example.atlassian.net/wiki`.
    pub url: String,
    /// The key of the space the pages go to.
    pub space: String,
    /// The identifier of the page the pages go under, or of a folder on Confluence Cloud.
    /// The root of the space when omitted.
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
    confluence: Option<Pages>,
}

/// The keys of `[confluence]`.
const KEYS: [&str; 10] = [
    "url",
    "space",
    "parent",
    "kind",
    "titles",
    "labels",
    "source",
    "banner_title",
    "banner",
    "width",
];

/// Stops on a key that `[confluence]` does not have.
/// A properties file that still gives `toc` is refused with what replaces it.
fn refuse_unknown(text: &str, config: &Path) -> Result<()> {
    let Ok(table) = text.parse::<toml::Table>() else {
        return Ok(());
    };
    let Some(confluence) = table.get("confluence").and_then(toml::Value::as_table) else {
        return Ok(());
    };
    if confluence.contains_key("toc") {
        bail!(
            "{}: `toc` is no longer an option of [confluence]: write [[_TOC_]] where a page shows its table of contents",
            config.display()
        );
    }
    crate::site::refuse_unknown(confluence, "[confluence]", &KEYS, config)
}

/// What the `[confluence]` table says of the pages, which an export reads without an address or a space.
#[derive(Debug, Default, Deserialize)]
pub struct Pages {
    /// The titles that the properties file gives to pages, by the path of the document or `section:NAME`.
    #[serde(default)]
    pub titles: std::collections::BTreeMap<String, String>,
    /// The labels of every page.
    #[serde(default)]
    pub labels: Vec<String>,
    /// The address of the source of a page, where `{path}` stands for the path of its file.
    pub source: Option<String>,
    /// The title of the banner of a page, with its marks.
    pub banner_title: Option<String>,
    /// The Markdown of the banner of a page, with its marks, in place of the sentence of dkt.
    pub banner: Option<String>,
    /// The width of every page on Confluence Cloud.
    /// None leaves the width of a page as the space has it.
    pub width: Option<Width>,
    /// Which Confluence the pages go to.
    #[serde(default)]
    pub kind: Kind,
}

/// What the properties file says of the pages.
/// A site with no `[confluence]` table says nothing.
pub fn pages(config: &Path) -> Result<Pages> {
    let text = std::fs::read_to_string(config)
        .with_context(|| format!("cannot read {}", config.display()))?;
    refuse_unknown(&text, config)?;
    let file: Loose = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))?;
    let pages = file.confluence.unwrap_or_default();
    if let Some(source) = &pages.source
        && !source.contains(PATH)
    {
        bail!("[confluence] source needs {PATH}, the place of the path of the file");
    }
    Ok(pages)
}

/// What `source` writes for the path of the file of a page.
pub const PATH: &str = "{path}";

/// The settings of the properties file.
/// The keys that the pages take are checked too, so that a wrong value stops every command.
pub fn read(config: &Path) -> Result<Settings> {
    let text = std::fs::read_to_string(config)
        .with_context(|| format!("cannot read {}", config.display()))?;
    refuse_unknown(&text, config)?;
    let file: File = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))?;
    let Some(settings) = file.confluence else {
        bail!("{} has no [confluence] table", config.display());
    };
    if settings.url.trim().is_empty() || settings.space.trim().is_empty() {
        bail!("[confluence] needs a url and a space");
    }
    pages(config)?;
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

    #[test]
    fn a_key_that_the_table_does_not_have_is_refused() {
        let config = Path::new("dkt.toml");
        assert!(refuse_unknown("[confluence]\nspace = \"X\"\nlabels = [\"a\"]\n", config).is_ok());
        assert!(refuse_unknown("[site]\ntitle = \"T\"\n", config).is_ok());
        let error = refuse_unknown("[confluence]\nspaces = \"X\"\n", config).unwrap_err();
        assert!(
            error.to_string().contains("did you mean `space`?"),
            "{error}"
        );
        let error = refuse_unknown("[confluence]\ntoc = true\n", config).unwrap_err();
        assert!(error.to_string().contains("[[_TOC_]]"), "{error}");
    }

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
    fn the_pages_take_labels_and_a_source() {
        let pages: Pages = toml::from_str::<Loose>(
            "[confluence]\nlabels = [\"a\", \"b\"]\nsource = \"https://e.org/{path}\"\n",
        )
        .unwrap()
        .confluence
        .unwrap();
        assert_eq!(pages.labels, ["a", "b"]);
        assert_eq!(pages.source.as_deref(), Some("https://e.org/{path}"));
        let none: Pages = toml::from_str::<Loose>("[site]\ntitle = \"T\"\n")
            .unwrap()
            .confluence
            .unwrap_or_default();
        assert!(none.labels.is_empty() && none.source.is_none());
        assert!(none.width.is_none());
    }

    #[test]
    fn the_width_is_full_or_fixed() {
        let width = |text: &str| {
            toml::from_str::<Loose>(&format!("[confluence]\nwidth = \"{text}\"\n"))
                .map(|l| l.confluence.unwrap().width)
        };
        assert_eq!(width("full").unwrap(), Some(Width::Full));
        assert_eq!(width("fixed").unwrap(), Some(Width::Fixed));
        let error = width("wide").unwrap_err().to_string();
        assert!(
            error.contains("width is \"full\" or \"fixed\", not \"wide\""),
            "{error}"
        );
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
