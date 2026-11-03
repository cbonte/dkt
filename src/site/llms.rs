//! The files that tell an agent what a site holds: an index, the whole text, and the Markdown of
//! each page.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::annotation;

/// A page of the site, as the files list it.
pub struct Page<'a> {
    pub title: &'a str,
    pub description: &'a str,
    /// The address of the page, with the path of the site.
    pub url: &'a str,
    /// The title of the section the page is in.
    pub section: Option<&'a str>,
    pub markdown: &'a str,
}

/// The name of the index.
pub const INDEX: &str = "llms.txt";
/// The name of the file that holds every page.
pub const FULL: &str = "llms-full.txt";
/// The name of the Markdown of a page, in the directory of its address.
pub const PAGE: &str = "index.md";

/// The scheme and the host of an address, or nothing when it has none.
fn origin(base_url: &str) -> &str {
    let Some((scheme, rest)) = base_url.split_once("://") else {
        return "";
    };
    let end = rest.find('/').unwrap_or(rest.len());
    &base_url[..scheme.len() + 3 + end]
}

/// The Markdown without the annotations of the site, which tell a page how to look.
fn plain(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut fence: Option<char> = None;
    for line in markdown.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let marker = trimmed.chars().next().filter(|c| *c == '`' || *c == '~');
        if let Some(c) = marker
            && trimmed.starts_with(&c.to_string().repeat(3))
        {
            fence = match fence {
                Some(open) if open == c => None,
                None => Some(c),
                other => other,
            };
        }
        if fence.is_none() && annotation::comment(line.trim_end()).is_some() {
            continue;
        }
        out.push_str(line);
    }
    out
}

fn link(origin: &str, url: &str) -> String {
    format!("{origin}{url}{PAGE}")
}

/// Writes the index, the file of every page and the Markdown of each page under `out`.
/// `sections` lists the titles of the sections in the order of the site.
pub fn write(
    out: &Path,
    base: &str,
    base_url: &str,
    title: &str,
    description: &str,
    sections: &[String],
    pages: &[Page<'_>],
) -> Result<()> {
    let origin = origin(base_url);
    let mut index = format!("# {title}\n\n");
    if !description.is_empty() {
        index.push_str(&format!("> {description}\n\n"));
    }
    let entry = |page: &Page| {
        let mut line = format!("- [{}]({})", page.title, link(origin, page.url));
        if !page.description.is_empty() {
            line.push_str(&format!(": {}", page.description));
        }
        line.push('\n');
        line
    };
    let loose: Vec<&Page> = pages.iter().filter(|p| p.section.is_none()).collect();
    if !loose.is_empty() {
        index.push_str("## Pages\n\n");
        loose.iter().for_each(|p| index.push_str(&entry(p)));
        index.push('\n');
    }
    for section in sections {
        let own: Vec<&Page> = pages
            .iter()
            .filter(|p| p.section == Some(section.as_str()))
            .collect();
        if own.is_empty() {
            continue;
        }
        index.push_str(&format!("## {section}\n\n"));
        own.iter().for_each(|p| index.push_str(&entry(p)));
        index.push('\n');
    }
    let mut full = String::new();
    for page in pages {
        let text = plain(page.markdown);
        full.push_str(&format!(
            "Source: {origin}{}\n\n{}\n\n---\n\n",
            page.url,
            text.trim_end()
        ));
        let rel = page
            .url
            .strip_prefix(base)
            .unwrap_or(page.url)
            .trim_matches('/');
        let dir = if rel.is_empty() {
            out.to_path_buf()
        } else {
            out.join(rel)
        };
        fs::create_dir_all(&dir)?;
        let to = dir.join(PAGE);
        fs::write(&to, text).with_context(|| format!("cannot write {}", to.display()))?;
    }
    for (name, text) in [(INDEX, index.trim_end().to_string() + "\n"), (FULL, full)] {
        let to = out.join(name);
        fs::write(&to, text).with_context(|| format!("cannot write {}", to.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_origin_is_the_scheme_and_the_host() {
        assert_eq!(origin("https://example.org/docs"), "https://example.org");
        assert_eq!(origin("http://127.0.0.1:8000"), "http://127.0.0.1:8000");
        assert_eq!(origin("/docs"), "");
        assert_eq!(origin(""), "");
    }

    #[test]
    fn the_annotations_go_and_the_examples_of_them_stay() {
        let md = "# T\n\n<!-- site: widget tabs -->\ntext\n<!-- site: end -->\n\n```\n<!-- site: widget tabs -->\n```\n";
        assert_eq!(
            plain(md),
            "# T\n\ntext\n\n```\n<!-- site: widget tabs -->\n```\n"
        );
    }
}
