//! The formats a document can be written in. Each one is read as Markdown, so that everything that
//! renders Markdown renders them.

use std::path::Path;

use anyhow::{Result, bail};

/// How a document is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Haproxy,
    Rst,
    Asciidoc,
    Openapi,
}

/// The names of the formats, as a properties file and the command line give them.
pub const NAMES: &str = "markdown, haproxy, rst, asciidoc or openapi";

impl Format {
    /// The format that is named, or the one the extension of the file gives when the extension is
    /// the one of a format and of nothing else.
    pub fn of(named: Option<&str>, src: &str) -> Result<Format> {
        match named {
            Some("markdown") => Ok(Format::Markdown),
            Some("haproxy") => Ok(Format::Haproxy),
            Some("rst") => Ok(Format::Rst),
            Some("asciidoc") => Ok(Format::Asciidoc),
            Some("openapi") => Ok(Format::Openapi),
            Some(other) => bail!("unknown format '{other}' for {src}, expected {NAMES}"),
            None if is_openapi_name(src) => Ok(Format::Openapi),
            None => match src
                .rsplit_once('.')
                .map(|(_, e)| e.to_lowercase())
                .as_deref()
            {
                Some("md" | "markdown") => Ok(Format::Markdown),
                Some("rst") => Ok(Format::Rst),
                Some("adoc" | "asciidoc" | "asc") => Ok(Format::Asciidoc),
                _ => bail!(
                    "cannot tell the format of {src} from its extension, give it as one of {NAMES}"
                ),
            },
        }
    }

    /// The Markdown of a text written in this format.
    pub fn markdown(self, text: &str) -> String {
        self.markdown_in(text, None)
    }

    /// The Markdown of a text read from a file in `dir`, which the files it includes are found in.
    pub fn markdown_in(self, text: &str, dir: Option<&Path>) -> String {
        match self {
            Format::Markdown => text.to_string(),
            Format::Haproxy => crate::haproxy::convert(text).markdown,
            Format::Rst => crate::rst::convert_in(text, dir).markdown,
            Format::Asciidoc => crate::asciidoc::convert_in(text, dir).markdown,
            Format::Openapi => crate::openapi::convert(text).markdown,
        }
    }
}

/// Whether a file is named as an OpenAPI description is: `openapi.yaml`, `swagger.json` or
/// `pets.openapi.yml`. A YAML or a JSON file is not a format of its own, so any other name has to
/// be given the format.
fn is_openapi_name(src: &str) -> bool {
    // The name of an address is the last part of its path, without its query and its fragment.
    let path = src.split(['?', '#']).next().unwrap_or(src);
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_lowercase();
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(extension, "yaml" | "yml" | "json")
        && (matches!(stem, "openapi" | "swagger") || stem.ends_with(".openapi"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_gives_the_format_unless_it_is_named() {
        assert_eq!(Format::of(None, "a/b.md").ok(), Some(Format::Markdown));
        assert_eq!(Format::of(None, "a/b.RST").ok(), Some(Format::Rst));
        // A text file is not a format of its own: it has to be named.
        assert!(Format::of(None, "a.txt").is_err());
        assert_eq!(
            Format::of(Some("haproxy"), "a.txt").ok(),
            Some(Format::Haproxy)
        );
        assert_eq!(Format::of(Some("rst"), "a.txt").ok(), Some(Format::Rst));
        for name in [
            "openapi.yaml",
            "api/openapi.JSON",
            "pets.openapi.yml",
            "swagger.json",
            "https://example.org/api/openapi.yaml?version=2#top",
        ] {
            assert_eq!(Format::of(None, name).ok(), Some(Format::Openapi), "{name}");
        }
        assert!(Format::of(None, "data.yaml").is_err());
        assert_eq!(
            Format::of(Some("openapi"), "api.yaml").ok(),
            Some(Format::Openapi)
        );
        assert_eq!(Format::of(None, "a/b.adoc").ok(), Some(Format::Asciidoc));
        assert_eq!(Format::of(None, "b.ASC").ok(), Some(Format::Asciidoc));
        assert_eq!(
            Format::of(Some("asciidoc"), "a.txt").ok(),
            Some(Format::Asciidoc)
        );
        assert!(Format::of(None, "a.html").is_err());
        assert!(Format::of(Some("html"), "a.md").is_err());
    }
}
