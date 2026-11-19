//! The pages of a site in the storage format, with their attachments and a manifest.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{Context, render_in};
use crate::site;

/// File that marks a directory this module wrote, so that an export only clears its own output.
const MARKER: &str = ".dkt-confluence";

/// A file that a page shows.
#[derive(Debug, Clone, Serialize)]
pub struct Attachment {
    /// The name the page gives it.
    pub name: String,
    /// The file in the tree of the site.
    #[serde(skip)]
    pub path: PathBuf,
    /// The path of the file in the export.
    pub file: String,
    pub hash: String,
}

/// A page to create in Confluence.
#[derive(Debug, Clone, Serialize)]
pub struct Page {
    /// The identity of the page across exports: `page:SRC` or `section:NAME`.
    pub id: String,
    pub title: String,
    /// The page it sits under, none for the pages under the root.
    pub parent: Option<String>,
    /// The place among its siblings, lower first.
    pub weight: i64,
    /// The path of its storage format in the export.
    pub body_file: String,
    #[serde(skip)]
    pub body: String,
    /// Changes when the body or an attachment changes.
    pub hash: String,
    pub attachments: Vec<Attachment>,
}

/// The pages of a site.
#[derive(Debug, Serialize)]
pub struct Tree {
    pub site: String,
    pub pages: Vec<Page>,
    /// What the export could not carry over.
    #[serde(skip)]
    pub warnings: Vec<String>,
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// The pages of the site that the properties file describes, with the conditions that the render
/// `render` admits as panels.
/// A page with conditions starts with a panel for each name of its list, outer first.
pub fn build(config: &Path, render: Option<&str>) -> Result<Tree> {
    let root = config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut layout = site::layout(config, render)?;
    let renamed = super::settings::titles(config)?;
    for source in &mut layout.sources {
        if let Some(title) = renamed.get(&source.src) {
            source.title = title.clone();
        }
    }
    for section in &mut layout.sections {
        if let Some(title) = renamed.get(&format!("section:{}", section.name)) {
            section.title = title.clone();
        }
    }
    let mut warnings = Vec::new();
    let titles: HashMap<String, String> = layout
        .sources
        .iter()
        .map(|s| (s.src.clone(), s.title.clone()))
        .collect();
    let mut pages: Vec<Page> = Vec::new();
    for section in &layout.sections {
        let Some(weight) = layout
            .sources
            .iter()
            .filter(|s| s.section.as_deref() == Some(&section.name))
            .map(|s| s.weight)
            .min()
        else {
            continue;
        };
        let mut body = String::new();
        for name in &section.cond {
            body.push_str(&super::panel_open(
                layout
                    .panels
                    .get(name)
                    .map_or(name.as_str(), String::as_str),
            ));
        }
        body.push_str(&super::PANEL_CLOSE.repeat(section.cond.len()));
        if !section.description.is_empty() {
            body.push_str(&format!(
                "<p>{}</p>\n",
                crate::escape::html(&section.description)
            ));
        }
        body.push_str("<ac:structured-macro ac:name=\"children\" />\n");
        pages.push(Page {
            id: format!("section:{}", section.name),
            title: section.title.clone(),
            parent: None,
            weight,
            body_file: String::new(),
            hash: sha256(body.as_bytes()),
            body,
            attachments: Vec::new(),
        });
    }
    for source in &layout.sources {
        let context = Context {
            from: &source.src,
            titles: &titles,
            panels: render.map(|_| &layout.panels),
        };
        let mut rendered = render_in(&source.markdown, Some(&context));
        if !source.cond.is_empty() {
            let mut top = String::new();
            for name in &source.cond {
                top.push_str(&super::panel_open(
                    layout
                        .panels
                        .get(name)
                        .map_or(name.as_str(), String::as_str),
                ));
            }
            top.push_str(&super::PANEL_CLOSE.repeat(source.cond.len()));
            rendered.body = top + &rendered.body;
        }
        for target in &rendered.unresolved {
            warnings.push(format!(
                "{}: the link to {target} is not a page of the site and is written as text",
                source.src
            ));
        }
        let mut attachments: Vec<Attachment> = Vec::new();
        for image in &rendered.images {
            let path = root.join(image);
            let bytes = fs::read(&path)
                .with_context(|| format!("{}: cannot read the image {image}", source.src))?;
            let name = image.rsplit('/').next().unwrap_or(image).to_string();
            if attachments.iter().any(|a| a.name == name) {
                bail!("{}: 2 images are named {name}", source.src);
            }
            attachments.push(Attachment {
                name,
                path,
                file: String::new(),
                hash: sha256(&bytes),
            });
        }
        pages.push(Page {
            id: format!("page:{}", source.src),
            title: source.title.clone(),
            parent: source.section.as_ref().map(|s| format!("section:{s}")),
            weight: source.weight,
            body_file: String::new(),
            hash: String::new(),
            body: rendered.body,
            attachments,
        });
    }
    let known: Vec<String> = pages.iter().map(|p| p.id.clone()).collect();
    for page in &mut pages {
        if let Some(parent) = &page.parent
            && !known.contains(parent)
        {
            bail!(
                "{} sits in the section {parent}, which the site lacks",
                page.id
            );
        }
    }
    let mut seen: HashMap<&str, &str> = HashMap::new();
    for page in &pages {
        if let Some(other) = seen.insert(&page.title, &page.id) {
            bail!(
                "{} and {} have the same title '{}'",
                other,
                page.id,
                page.title
            );
        }
    }
    for (n, page) in pages.iter_mut().enumerate() {
        let stem = format!("{n:03}-{}", slug(&page.id));
        page.body_file = format!("pages/{stem}.xhtml");
        for attachment in &mut page.attachments {
            attachment.file = format!("attachments/{stem}/{}", attachment.name);
        }
        let mut hash = Sha256::new();
        hash.update(page.body.as_bytes());
        for attachment in &page.attachments {
            hash.update(attachment.name.as_bytes());
            hash.update(attachment.hash.as_bytes());
        }
        page.hash = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    }
    Ok(Tree {
        site: layout.title,
        pages,
        warnings,
    })
}

/// Writes the pages, their attachments and the manifest to `out`.
/// The directory is cleared first, if this module made it.
pub fn write(tree: &Tree, out: &Path) -> Result<()> {
    if out.exists() {
        let empty = fs::read_dir(out)?.next().is_none();
        if !empty && !out.join(MARKER).exists() {
            bail!(
                "{} is not empty and was not made by dkt confluence, so it is not cleared",
                out.display()
            );
        }
        fs::remove_dir_all(out)?;
    }
    fs::create_dir_all(out)?;
    fs::write(out.join(MARKER), "")?;
    for page in &tree.pages {
        let to = out.join(&page.body_file);
        fs::create_dir_all(to.parent().unwrap_or(out))?;
        fs::write(&to, &page.body).with_context(|| format!("cannot write {}", to.display()))?;
        for attachment in &page.attachments {
            let to = out.join(&attachment.file);
            fs::create_dir_all(to.parent().unwrap_or(out))?;
            fs::copy(&attachment.path, &to)
                .with_context(|| format!("cannot copy {}", attachment.path.display()))?;
        }
    }
    let manifest = serde_json::to_string_pretty(tree)?;
    fs::write(out.join("manifest.json"), manifest + "\n")?;
    Ok(())
}
