//! The pages of a site in the storage format, with their attachments and a manifest.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::settings::{Kind, Width};
use super::{Context, render_in};
use crate::site;

/// File that marks a directory this module wrote, so that an export only clears its own output.
const MARKER: &str = ".dkt-confluence";

/// A file that a page shows: an image of the tree of the site, or a diagram that dkt draws.
#[derive(Debug, Clone, Serialize)]
pub struct Attachment {
    /// The name the page gives it.
    pub name: String,
    /// The file in the tree of the site, empty for a diagram.
    #[serde(skip)]
    pub path: PathBuf,
    /// The SVG file of a diagram.
    #[serde(skip)]
    pub drawn: Option<String>,
    /// The path of the file in the export.
    pub file: String,
    pub hash: String,
}

/// A page to create in Confluence.
#[derive(Debug, Clone, Serialize)]
pub struct Page {
    /// The name of the page in the export and in the plan: `page:SRC` or `section:NAME`.
    /// A push finds the page of the space by the title.
    pub id: String,
    pub title: String,
    /// The page it sits under, none for the pages under the root.
    pub parent: Option<String>,
    /// The place among its siblings, lower first.
    pub weight: i64,
    /// Whether it is a folder: a title and the pages below it, with no body, attachment, width or label.
    /// On Confluence Data Center, which has no folders, it is a page with no body.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub folder: bool,
    /// The path of its storage format in the export, empty for a folder.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub body_file: String,
    #[serde(skip)]
    pub body: String,
    /// Changes when the body, an attachment or a label changes, empty for a folder.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hash: String,
    /// Changes when the body or an attachment changes, and not with the labels.
    #[serde(skip)]
    pub content: String,
    /// The labels of the page, sorted, each once.
    pub labels: Vec<String>,
    /// The width of the page on Confluence Cloud: the one of its `page` annotation, else the one of the settings.
    /// None leaves the width of the page as the space has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<Width>,
    pub attachments: Vec<Attachment>,
}

impl Attachment {
    /// The bytes of the file.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        match &self.drawn {
            Some(svg) => Ok(svg.as_bytes().to_vec()),
            None => {
                fs::read(&self.path).with_context(|| format!("cannot read {}", self.path.display()))
            }
        }
    }
}

/// The pages of a site.
#[derive(Debug, Serialize)]
pub struct Tree {
    pub site: String,
    pub pages: Vec<Page>,
    /// What the export could not carry over.
    #[serde(skip)]
    pub warnings: Vec<String>,
    /// The path of the index document of each section, with the identity of its section.
    /// The index document makes no page of its own, so its path names its section.
    #[serde(skip)]
    pub indexes: Vec<(String, String)>,
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The characters that Confluence refuses in a label.
const NOT_IN_LABEL: &[char] = &[
    ':', ';', ',', '.', '?', '&', '[', ']', '(', ')', '#', '^', '*', '@', '!', '<', '>',
];

/// The labels of a page: those of every page then its own, in lower case, sorted, each once.
fn labels_of(every: &[String], own: &[String], id: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for label in every.iter().chain(own) {
        let label = label.trim().to_lowercase();
        if label.is_empty() || label.contains(char::is_whitespace) {
            bail!("{id}: a label is one word, and '{label}' is not");
        }
        if let Some(c) = label.chars().find(|c| NOT_IN_LABEL.contains(c)) {
            bail!("{id}: Confluence refuses the character '{c}' of the label '{label}'");
        }
        out.push(label);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// The width of a page: the one that its annotation names, else `every`.
fn width_of(every: Option<Width>, own: Option<&str>, id: &str) -> Result<Option<Width>> {
    match own {
        None => Ok(every),
        Some(text) => match Width::parse(text) {
            Some(width) => Ok(Some(width)),
            None => bail!("{id}: width is \"full\" or \"fixed\", not \"{text}\""),
        },
    }
}

/// The address that `template` gives for the file `path`, each part of the path encoded.
fn source_url(template: &str, path: &str) -> String {
    let mut encoded = String::new();
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                encoded.push(b as char)
            }
            _ => encoded.push_str(&format!("%{b:02X}")),
        }
    }
    template.replace(super::settings::PATH, &encoded)
}

/// What the marks of a banner stand for on a page.
struct Marks<'a> {
    /// The address of the source, none without `source`.
    url: Option<&'a str>,
    path: &'a str,
    title: &'a str,
    site: &'a str,
    data: &'a toml::Table,
}

/// The text of `template` with each mark replaced for the page `id`.
/// A mark is a name in braces: `url`, `path`, `title`, `site` or `data.NAME`.
/// Braces around anything else stay as they are.
/// An unknown mark, a `data` key the page lacks or `{url}` without `source` stops the export.
fn fill(template: &str, marks: &Marks, id: &str) -> Result<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let name = after.find('}').map(|close| &after[..close]).filter(|n| {
            !n.is_empty()
                && n.chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
        });
        let Some(name) = name else {
            out.push('{');
            rest = after;
            continue;
        };
        let value = match name {
            "url" => marks
                .url
                .with_context(|| {
                    format!("{id}: the banner names {{url}} and [confluence] has no source")
                })?
                .to_string(),
            "path" => marks.path.to_string(),
            "title" => marks.title.to_string(),
            "site" => marks.site.to_string(),
            _ => match name.strip_prefix("data.") {
                Some(key) => data_value(marks.data, key).with_context(|| {
                    format!("{id}: the banner names {{{name}}}, which the data of the page lacks")
                })?,
                None => bail!(
                    "{id}: the banner names {{{name}}}: a mark is url, path, title, site or data.NAME"
                ),
            },
        };
        out.push_str(&value);
        rest = &after[name.len() + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The value of the key `key` of `data`, a dot going down into a table.
/// A table or a list has no value.
fn data_value(data: &toml::Table, key: &str) -> Option<String> {
    let mut parts = key.split('.');
    let mut value = data.get(parts.next()?)?;
    for part in parts {
        value = value.as_table()?.get(part)?;
    }
    match value {
        toml::Value::String(s) => Some(s.clone()),
        toml::Value::Integer(n) => Some(n.to_string()),
        toml::Value::Float(n) => Some(n.to_string()),
        toml::Value::Boolean(b) => Some(b.to_string()),
        toml::Value::Datetime(d) => Some(d.to_string()),
        _ => None,
    }
}

/// The sentence of the banner in the language `code`, with `{path}` where the path goes.
fn banner_sentence(code: &str) -> String {
    const SENTENCE: &str = "Page generated from {path}. Edit the source, not this page.";
    crate::site::lang::strings(code)
        .remove(SENTENCE)
        .unwrap_or_else(|| SENTENCE.to_string())
}

/// The page of each section with an index document takes the body, the attachments and the
/// labels of that document, followed by the list of its children.
/// The page of a section whose index document is a folder is a folder, and takes nothing.
///
/// The document then makes no page of its own, so the section and its index never share a title.
fn merge_indexes(pages: &mut Vec<Page>, sections: &[site::SectionInfo]) {
    for section in sections {
        let Some(index) = &section.index else {
            continue;
        };
        let doc_id = format!("page:{index}");
        let section_id = format!("section:{}", section.name);
        if !pages.iter().any(|p| p.id == section_id) {
            continue;
        }
        // The document is read once as the index and once more when a [[page]] also lists it.
        let Some(at) = pages.iter().position(|p| p.id == doc_id) else {
            continue;
        };
        let doc = pages.remove(at);
        pages.retain(|p| p.id != doc_id);
        let Some(page) = pages.iter_mut().find(|p| p.id == section_id) else {
            continue;
        };
        if doc.folder {
            *page = Page {
                id: page.id.clone(),
                title: page.title.clone(),
                parent: page.parent.clone(),
                weight: page.weight,
                ..doc
            };
            continue;
        }
        page.body = format!("{}<ac:structured-macro ac:name=\"children\" />\n", doc.body);
        page.attachments = doc.attachments;
        page.width = doc.width;
        let mut labels = std::mem::take(&mut page.labels);
        labels.extend(doc.labels);
        labels.sort();
        labels.dedup();
        page.labels = labels;
    }
}

/// A folder: a title under its parent at its place, with no body, attachment or width.
/// It takes `labels`, which only a folder of Confluence Data Center has.
fn folder(
    id: String,
    title: String,
    parent: Option<String>,
    weight: i64,
    labels: Vec<String>,
) -> Page {
    Page {
        id,
        title,
        parent,
        weight,
        folder: true,
        body_file: String::new(),
        body: String::new(),
        hash: String::new(),
        content: String::new(),
        labels,
        width: None,
        attachments: Vec::new(),
    }
}

/// The pages with each one after its parent, in the order given otherwise.
/// A page whose parent comes later moves to the place right after it.
fn parents_first(pages: Vec<Page>) -> Vec<Page> {
    fn emit(
        page: Page,
        out: &mut Vec<Page>,
        placed: &mut HashSet<String>,
        waiting: &mut HashMap<String, Vec<Page>>,
    ) {
        let id = page.id.clone();
        out.push(page);
        placed.insert(id.clone());
        for child in waiting.remove(&id).unwrap_or_default() {
            emit(child, out, placed, waiting);
        }
    }
    let ids: HashSet<String> = pages.iter().map(|p| p.id.clone()).collect();
    let mut out = Vec::with_capacity(pages.len());
    let mut placed: HashSet<String> = HashSet::new();
    let mut waiting: HashMap<String, Vec<Page>> = HashMap::new();
    for page in pages {
        match page.parent.clone() {
            Some(parent) if ids.contains(&parent) && !placed.contains(&parent) => {
                waiting.entry(parent).or_default().push(page);
            }
            _ => emit(page, &mut out, &mut placed, &mut waiting),
        }
    }
    out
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
/// `render` admits written as the content they hold.
///
/// The top of a page holds, in this order and each when it applies:
/// - the banner that leads to the source of the page,
/// - the table of contents.
pub fn build(config: &Path, render: Option<&str>) -> Result<Tree> {
    let root = config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut layout = site::layout(config, render)?;
    let settings = super::settings::pages(config)?;
    let renamed = &settings.titles;
    let toc = crate::toc::TocOptions::of(&crate::project::read(config)?.toc);
    let sentence = banner_sentence(&layout.language);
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
    // A link to the index document of a section leads to the page of its section.
    // A link to a folder leads to no page, and is written as text.
    let mut titles: HashMap<String, String> = layout
        .sources
        .iter()
        .filter(|s| !s.folder)
        .map(|s| (s.src.clone(), s.title.clone()))
        .collect();
    for section in &layout.sections {
        if let Some(index) = &section.index
            && let Some(title) = titles.get_mut(index)
        {
            *title = section.title.clone();
        }
    }
    // The text of each heading of each page, which a link to a section of another page points at.
    let headings: HashMap<String, HashMap<String, String>> = layout
        .sources
        .iter()
        .map(|s| (s.src.clone(), super::heading_texts(&s.markdown)))
        .collect();
    let mut pages: Vec<Page> = Vec::new();
    // The sections come before the top pages, in the order of the site.
    let first = -(layout.sections.len() as i64);
    for (place, section) in layout.sections.iter().enumerate() {
        if !layout
            .sources
            .iter()
            .any(|s| s.section.as_deref() == Some(&section.name))
        {
            continue;
        }
        let weight = first + place as i64;
        let mut body = String::new();
        if !section.description.is_empty() {
            body.push_str(&format!(
                "<p>{}</p>\n",
                crate::escape::html(&section.description)
            ));
        }
        body.push_str("<ac:structured-macro ac:name=\"children\" />\n");
        let id = format!("section:{}", section.name);
        pages.push(Page {
            labels: labels_of(&settings.labels, &[], &id)?,
            width: settings.width,
            id,
            title: section.title.clone(),
            parent: None,
            weight,
            folder: false,
            body_file: String::new(),
            hash: String::new(),
            content: String::new(),
            body,
            attachments: Vec::new(),
        });
    }
    for source in &layout.sources {
        let id = format!("page:{}", source.src);
        let parent = match (&source.parent, &source.section) {
            (Some(parent), _) => Some(format!("page:{parent}")),
            (None, Some(section)) => Some(format!("section:{section}")),
            (None, None) => None,
        };
        if source.folder {
            // A folder of Confluence Data Center is a page, which takes the labels of every page.
            // A folder of Confluence Cloud takes no label.
            let labels = match settings.kind {
                Kind::Datacenter => labels_of(&settings.labels, &[], &id)?,
                Kind::Cloud => Vec::new(),
            };
            pages.push(folder(
                id,
                source.title.clone(),
                parent,
                source.weight,
                labels,
            ));
            continue;
        }
        let width = width_of(settings.width, source.width.as_deref(), &id)?;
        // The tables of a page take widths on Confluence Cloud only.
        // A page without a width sets them as a fixed page does.
        let context = Context {
            from: &source.src,
            titles: &titles,
            conditions: render.is_some(),
            headings: Some(&headings),
            tables: (settings.kind == Kind::Cloud).then_some(width.unwrap_or(Width::Fixed)),
            toc: Some(&toc),
        };
        let mut rendered = render_in(&source.markdown, Some(&context));
        let mut top = String::new();
        if !crate::fetch::is_url(&source.src) {
            let url = settings
                .source
                .as_deref()
                .map(|template| source_url(template, &source.src));
            let marks = Marks {
                url: url.as_deref(),
                path: &source.src,
                title: &source.title,
                site: &layout.title,
                data: &source.data,
            };
            let title = match &settings.banner_title {
                Some(text) => Some(fill(text, &marks, &id)?),
                None => None,
            };
            let body = match (&settings.banner, &url) {
                (Some(text), _) => Some(super::render(&fill(text, &marks, &id)?)),
                (None, Some(url)) => Some(super::banner(&sentence, &source.src, url)),
                (None, None) => None,
            };
            if let Some(body) = body {
                top.push_str(&super::note(title.as_deref(), &body));
            }
        }
        rendered.body = top + &rendered.body;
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
                drawn: None,
                file: String::new(),
                hash: sha256(&bytes),
            });
        }
        for (name, svg) in rendered.diagrams {
            if attachments.iter().any(|a| a.name == name) {
                bail!(
                    "{}: an image has the name {name} of the attachment of a diagram",
                    source.src
                );
            }
            attachments.push(Attachment {
                name,
                path: PathBuf::new(),
                hash: sha256(svg.as_bytes()),
                drawn: Some(svg),
                file: String::new(),
            });
        }
        pages.push(Page {
            labels: labels_of(&settings.labels, &source.labels, &id)?,
            width,
            id,
            title: source.title.clone(),
            parent,
            weight: source.weight,
            folder: false,
            body_file: String::new(),
            hash: String::new(),
            content: String::new(),
            body: rendered.body,
            attachments,
        });
    }
    merge_indexes(&mut pages, &layout.sections);
    let known: Vec<String> = pages.iter().map(|p| p.id.clone()).collect();
    for page in &mut pages {
        if let Some(parent) = &page.parent
            && !known.contains(parent)
        {
            bail!("{} sits under {parent}, which the site lacks", page.id);
        }
    }
    let mut pages = parents_first(pages);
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
        if page.folder {
            continue;
        }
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
        page.content = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        page.hash = with_labels(&page.content, &page.labels);
    }
    let indexes = layout
        .sections
        .iter()
        .filter_map(|s| Some((s.index.clone()?, format!("section:{}", s.name))))
        .filter(|(_, id)| pages.iter().any(|p| p.id == *id))
        .collect();
    Ok(Tree {
        site: layout.title,
        pages,
        warnings,
        indexes,
    })
}

/// The hash of a page from the hash of its content and its labels.
/// A page without labels keeps the hash of its content.
fn with_labels(content: &str, labels: &[String]) -> String {
    if labels.is_empty() {
        return content.to_string();
    }
    let mut hash = Sha256::new();
    hash.update(content.as_bytes());
    for label in labels {
        hash.update(b"\nlabel ");
        hash.update(label.as_bytes());
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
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
    // A folder has no body file.
    for page in tree.pages.iter().filter(|p| !p.folder) {
        let to = out.join(&page.body_file);
        fs::create_dir_all(to.parent().unwrap_or(out))?;
        fs::write(&to, &page.body).with_context(|| format!("cannot write {}", to.display()))?;
        for attachment in &page.attachments {
            let to = out.join(&attachment.file);
            fs::create_dir_all(to.parent().unwrap_or(out))?;
            match &attachment.drawn {
                Some(svg) => {
                    fs::write(&to, svg).with_context(|| format!("cannot write {}", to.display()))?
                }
                None => {
                    fs::copy(&attachment.path, &to)
                        .with_context(|| format!("cannot copy {}", attachment.path.display()))?;
                }
            }
        }
    }
    let manifest = serde_json::to_string_pretty(tree)?;
    fs::write(out.join("manifest.json"), manifest + "\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_labels_are_lower_case_sorted_and_each_once() {
        let every = vec!["Doc".to_string(), "recipes".to_string()];
        let own = vec!["baking".to_string(), "doc".to_string()];
        assert_eq!(
            labels_of(&every, &own, "page:a.md").unwrap(),
            ["baking", "doc", "recipes"]
        );
        let error = labels_of(&[], &["v1.2".to_string()], "page:a.md").unwrap_err();
        assert!(error.to_string().contains("'.'"), "{error}");
        assert!(labels_of(&["a b".to_string()], &[], "page:a.md").is_err());
    }

    #[test]
    fn the_annotation_of_a_page_sets_its_width_before_the_settings() {
        assert_eq!(width_of(None, None, "page:a.md").unwrap(), None);
        assert_eq!(
            width_of(Some(Width::Full), None, "page:a.md").unwrap(),
            Some(Width::Full)
        );
        assert_eq!(
            width_of(Some(Width::Full), Some("fixed"), "page:a.md").unwrap(),
            Some(Width::Fixed)
        );
        let error = width_of(None, Some("wide"), "page:a.md").unwrap_err();
        assert!(error.to_string().contains("not \"wide\""), "{error}");
    }

    #[test]
    fn the_address_of_the_source_holds_the_encoded_path() {
        assert_eq!(
            source_url("https://e.org/-/blob/main/{path}?plain=1", "docs/a b.md"),
            "https://e.org/-/blob/main/docs/a%20b.md?plain=1"
        );
    }

    #[test]
    fn the_marks_of_a_banner_are_replaced() {
        let data: toml::Table =
            toml::from_str("repo = \"docs\"\n[team]\nname = \"Bakers\"\n").unwrap();
        let marks = Marks {
            url: Some("https://e.org/a.md"),
            path: "a.md",
            title: "A",
            site: "S",
            data: &data,
        };
        let text = "{title} of {site}, {data.repo} by {data.team.name}: [{path}]({url}) {x y}";
        assert_eq!(
            fill(text, &marks, "page:a.md").unwrap(),
            "A of S, docs by Bakers: [a.md](https://e.org/a.md) {x y}"
        );
        for wrong in ["{nope}", "{data.missing}", "{data.team}"] {
            assert!(fill(wrong, &marks, "page:a.md").is_err(), "{wrong}");
        }
        let bare = Marks { url: None, ..marks };
        let error = fill("{url}", &bare, "page:a.md").unwrap_err().to_string();
        assert!(error.contains("no source"), "{error}");
    }

    #[test]
    fn the_banner_speaks_the_language_of_the_site() {
        assert_eq!(
            banner_sentence("fr"),
            "Page générée depuis {path}. Modifier la source, pas cette page."
        );
        assert_eq!(
            banner_sentence("en"),
            "Page generated from {path}. Edit the source, not this page."
        );
        assert_eq!(banner_sentence("de"), banner_sentence("en"));
    }

    #[test]
    fn a_page_comes_after_its_parent() {
        let page = |id: &str, parent: Option<&str>| Page {
            id: id.to_string(),
            title: id.to_string(),
            parent: parent.map(str::to_string),
            weight: 0,
            folder: false,
            body_file: String::new(),
            body: String::new(),
            hash: String::new(),
            content: String::new(),
            labels: Vec::new(),
            width: None,
            attachments: Vec::new(),
        };
        let pages = vec![
            page("section:s", None),
            page("page:a/x.md", Some("page:a/index.md")),
            page("page:b.md", Some("section:s")),
            page("page:a/index.md", Some("section:s")),
            page("page:c.md", None),
        ];
        let ids: Vec<String> = parents_first(pages).into_iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [
                "section:s",
                "page:b.md",
                "page:a/index.md",
                "page:a/x.md",
                "page:c.md"
            ]
        );
    }

    #[test]
    fn a_page_without_labels_keeps_the_hash_of_its_content() {
        assert_eq!(with_labels("abc", &[]), "abc");
        assert_ne!(with_labels("abc", &["a".to_string()]), "abc");
        assert_ne!(
            with_labels("abc", &["a".to_string()]),
            with_labels("abc", &["b".to_string()])
        );
    }
}
