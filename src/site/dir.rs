//! A section, or a whole site, taken from a folder.
//!
//! The key `dir` of `[site]` names the folder of a site: its `index.md` is the home page,
//! and each subfolder is a section.
//! The key `dir` of a `[[section]]` names a folder of documents.
//! Its documents are the pages of the section.
//! A subfolder with an index document is a page, at any depth, and its documents are the pages below it.
//! A subfolder with documents and no index document stops the build.
//! The address of a page is its path from the folder of the section, below the address of the section.
//! The section has a side menu and a pager unless it says otherwise.
//!
//! The entries of a folder come in the order of the links of its index document.
//! The entries it does not link follow, in the order of their names.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use pulldown_cmark::{Event, Parser, Tag};

use super::lang;

/// The names of the index document of a folder: the index page of a section, or the page of a subfolder.
const INDEX: [&str; 2] = ["index.md", "readme.md"];

fn is_index(name: &str) -> bool {
    INDEX.contains(&name.to_lowercase().as_str())
}

/// Whether the document `src` is the index document of the folder of a section or of a folder
/// below it, given the folders `dirs` of the sections.
/// Only such a document can be a folder.
pub(crate) fn is_folder_index<'a>(mut dirs: impl Iterator<Item = &'a str>, src: &str) -> bool {
    let path = Path::new(src);
    let named = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(is_index);
    let Some(parent) = path.parent().filter(|_| named) else {
        return false;
    };
    dirs.any(|dir| parent.starts_with(Path::new(dir.trim_end_matches('/'))))
}

/// The entry of the folder of an index document that a link of the document names: a document
/// or a subfolder of that folder, by its name.
/// A link to a subfolder may name the folder or its index document.
/// A link with a scheme, an absolute path, an anchor alone or a deeper path names none.
fn linked_name(target: &str) -> Option<String> {
    let path = target.split(['#', '?']).next().unwrap_or(target);
    if path.is_empty() || path.starts_with('/') || path.contains("://") || path.contains(':') {
        return None;
    }
    let path = path.trim_start_matches("./").trim_end_matches('/');
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        [name] if !name.is_empty() && *name != "." && *name != ".." => Some(name.to_string()),
        [name, index] if is_index(index) && *name != ".." => Some(name.to_string()),
        _ => None,
    }
}

/// The names of the entries of the folder of `index` that the links of `index` name, in the order
/// of their first link.
/// Only the entries that exist are named, and the index document itself is not.
pub(crate) fn linked(index: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(index) else {
        return Vec::new();
    };
    let dir = index.parent().unwrap_or(Path::new("."));
    let own = index.file_name().map(|n| n.to_string_lossy().into_owned());
    let mut names: Vec<String> = Vec::new();
    for event in Parser::new_ext(&text, crate::parse::parser_options()) {
        if let Event::Start(Tag::Link { dest_url, .. }) = event
            && let Some(name) = linked_name(&dest_url)
            && Some(&name) != own.as_ref()
            && !names.contains(&name)
            && dir.join(&name).exists()
        {
            names.push(name);
        }
    }
    names
}

/// The names of the entries of the folder `dir` that its index document links, in the order of
/// the links, none without an index document.
pub(crate) fn linked_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut indexes: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .filter(|e| is_index(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    indexes.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    indexes
        .first()
        .map(|index| linked(index))
        .unwrap_or_default()
}

/// The entries of a folder, as (name, path): the ones that its index document links, in the order
/// of the links, then the others by name.
fn list(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .filter_map(|e| e.ok())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    out.sort_by_key(|(name, _)| name.to_lowercase());
    let links = linked_in(dir);
    out.sort_by_key(|(name, _)| links.iter().position(|l| l == name).unwrap_or(usize::MAX));
    Ok(out)
}

/// The documents of a folder, in order, without its index document and the twins of the documents in the languages `codes`.
fn documents(dir: &Path, codes: &[String]) -> Result<Vec<String>> {
    Ok(list(dir)?
        .into_iter()
        .filter(|(name, path)| {
            path.is_file()
                && name.ends_with(".md")
                && !is_index(name)
                && !lang::is_twin(name, codes)
        })
        .map(|(name, _)| name)
        .collect())
}

/// Whether a folder holds a document, in itself or in a folder below it.
fn holds_documents(dir: &Path) -> Result<bool> {
    for (name, path) in list(dir)? {
        if path.is_dir() {
            if holds_documents(&path)? {
                return Ok(true);
            }
        } else if name.ends_with(".md") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The index document of a folder, when it has one.
fn index_of(dir: &Path) -> Result<Option<String>> {
    Ok(list(dir)?
        .into_iter()
        .find(|(name, path)| path.is_file() && is_index(name))
        .map(|(name, _)| name))
}

/// The text of the first heading of level 1 of a document, outside its code blocks.
/// The build of a language reads the twin of the document.
fn heading(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(lang::file(path.to_path_buf())).ok()?;
    let mut fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fence = !fence;
        } else if !fence && let Some(title) = line.strip_prefix("# ") {
            let title = title.trim();
            return (!title.is_empty()).then(|| title.to_string());
        }
    }
    None
}

/// The first paragraph after the first heading of level 1 of a document, on one line.
fn lede(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(lang::file(path.to_path_buf())).ok()?;
    let mut lines = text.lines().skip_while(|l| !l.starts_with("# ")).skip(1);
    let first = lines.find(|l| !l.trim().is_empty())?;
    if first.starts_with(['#', '`', '|', '-', '*', '>', '<', '!']) {
        return None;
    }
    let mut words = vec![first.trim()];
    words.extend(lines.take_while(|l| !l.trim().is_empty()).map(str::trim));
    let text = words.join(" ");
    (!crate::toc::is_tag(&text)).then_some(text)
}

/// The name of a document without its extension, as it is written.
fn stem(file: &str) -> String {
    file.strip_suffix(".md").unwrap_or(file).to_string()
}

/// The table of a page of a section, at the path `at` below the address of the section.
fn page(src: String, section: &str, at: &str) -> toml::Value {
    let mut table = toml::Table::new();
    table.insert("src".into(), src.into());
    table.insert("section".into(), section.into());
    table.insert("url".into(), format!("/{section}/{at}").into());
    table.into()
}

/// Whether a folder holds a `.md` file in itself.
fn holds_md(dir: &Path) -> Result<bool> {
    Ok(list(dir)?
        .iter()
        .any(|(name, path)| path.is_file() && name.to_lowercase().ends_with(".md")))
}

/// The pages of the folder `here`, written `src` in the properties, at the path `at` below the
/// address of the section, in the order of the folder.
/// A subfolder with an index document is a page, and the pages below it follow it.
/// A subfolder with documents and no index document stops the build.
fn pages_of(
    here: &Path,
    src: &str,
    at: &str,
    section: &str,
    codes: &[String],
    pages: &mut Vec<toml::Value>,
) -> Result<()> {
    let files = documents(here, codes)?;
    for (name, path) in list(here)? {
        if files.contains(&name) {
            let url = format!("{at}{}/", stem(&name));
            pages.push(page(format!("{src}/{name}"), section, &url));
            continue;
        }
        if !path.is_dir() {
            continue;
        }
        let src = format!("{src}/{name}");
        let at = format!("{at}{name}/");
        match index_of(&path)? {
            Some(index) => pages.push(page(format!("{src}/{index}"), section, &at)),
            None if holds_md(&path)? => bail!(
                "the folder {src} holds documents and no index.md: write its index.md, which is the page of the folder"
            ),
            None => {}
        }
        pages_of(&path, &src, &at, section, codes, pages)?;
    }
    Ok(())
}

/// The tables that a section with a `dir` stands for: its index and its pages, at any depth.
fn tables(
    section: &mut toml::Table,
    root: &Path,
    codes: &[String],
    pages: &mut Vec<toml::Value>,
) -> Result<()> {
    let name = section
        .get("name")
        .and_then(toml::Value::as_str)
        .unwrap_or("")
        .to_string();
    let Some(dir) = section.get("dir").and_then(toml::Value::as_str) else {
        return Ok(());
    };
    let dir = dir.trim_end_matches('/').to_string();
    let here = root.join(&dir);
    if !here.is_dir() {
        bail!("the section {name}: {dir} is not a folder");
    }
    section.entry("sidebar").or_insert(true.into());
    section.entry("pager").or_insert(true.into());
    if !section.contains_key("index")
        && let Some(file) = index_of(&here)?
    {
        section.insert("index".into(), format!("{dir}/{file}").into());
        if !section.contains_key("title")
            && let Some(title) = heading(&here.join(&file))
        {
            section.insert("title".into(), title.into());
        }
        if !section.contains_key("description")
            && let Some(text) = lede(&here.join(&file))
        {
            section.insert("description".into(), text.into());
        }
    }
    pages_of(&here, &dir, "", &name, codes, pages)
}

/// The table `key` of the properties, made when it is missing.
fn table_mut<'a>(doc: &'a mut toml::Table, key: &str) -> Result<&'a mut toml::Table> {
    doc.entry(key)
        .or_insert_with(|| toml::Table::new().into())
        .as_table_mut()
        .with_context(|| format!("{key} in the properties is not a table"))
}

/// An entry of the root of the folder of a site, in the order of the folder.
enum Top {
    /// A document beside the home page: its source, its address and its title.
    Page(String, String, String),
    /// A subfolder, by the name of its section.
    Section(String),
}

/// The home page, the title, the description and the sections that the folder of a site stands for.
/// It gives the documents and the subfolders of the root, in their order.
fn site(doc: &mut toml::Table, dir: &str, root: &Path, codes: &[String]) -> Result<Vec<Top>> {
    let dir = dir.trim_end_matches('/');
    let here = root.join(dir);
    if !here.is_dir() {
        bail!("dir {dir} is not a folder");
    }
    if let Some(file) = index_of(&here)? {
        let path = here.join(&file);
        table_mut(doc, "home")?
            .entry("src")
            .or_insert(format!("{dir}/{file}").into());
        let site = table_mut(doc, "site")?;
        if let Some(title) = heading(&path) {
            site.entry("title").or_insert(title.into());
        }
        if let Some(text) = lede(&path) {
            site.entry("description").or_insert(text.into());
        }
    }
    let mut added: Vec<toml::Value> = Vec::new();
    let mut top: Vec<Top> = Vec::new();
    let documents = documents(&here, codes)?;
    for (folder, path) in list(&here)? {
        if documents.contains(&folder) {
            let src = format!("{dir}/{folder}");
            let title = heading(&path).unwrap_or_else(|| stem(&folder));
            top.push(Top::Page(src, format!("/{}/", stem(&folder)), title));
            continue;
        }
        if !path.is_dir() {
            continue;
        }
        let rel = format!("{dir}/{folder}");
        // A section of the properties stands for the folder by its dir, or else by its name.
        let own = doc
            .get_mut("section")
            .and_then(toml::Value::as_array_mut)
            .and_then(|l| {
                let text = |t: &toml::Table, key: &str| {
                    t.get(key)
                        .and_then(toml::Value::as_str)
                        .map(|v| v.trim_end_matches('/').to_string())
                };
                let at = l.iter().position(|t| {
                    t.as_table()
                        .is_some_and(|t| text(t, "dir").as_deref() == Some(rel.as_str()))
                });
                let at = at.or_else(|| {
                    l.iter().position(|t| {
                        t.as_table().is_some_and(|t| {
                            text(t, "dir").is_none()
                                && text(t, "name").as_deref() == Some(folder.as_str())
                        })
                    })
                })?;
                l[at].as_table_mut()
            });
        // A folder without a document is a section only when the properties declare it.
        if own.is_none() && !holds_documents(&path)? {
            continue;
        }
        let name = own
            .as_ref()
            .and_then(|t| t.get("name"))
            .and_then(toml::Value::as_str)
            .unwrap_or(&folder)
            .to_string();
        top.push(Top::Section(name.clone()));
        match own {
            Some(own) => {
                own.entry("dir").or_insert(rel.into());
            }
            None => {
                let mut table = toml::Table::new();
                table.insert("name".into(), name.into());
                table.insert("dir".into(), rel.into());
                added.push(table.into());
            }
        }
    }
    match doc.get_mut("section") {
        Some(toml::Value::Array(list)) => list.extend(added),
        Some(_) => bail!("section in the properties is not a list of tables"),
        None if added.is_empty() => {}
        None => {
            doc.insert("section".into(), added.into());
        }
    }
    // The sections of the subfolders come in the order of the folder, the others after them.
    if let Some(toml::Value::Array(list)) = doc.get_mut("section") {
        let place = |s: &toml::Value| {
            let name = s.get("name").and_then(toml::Value::as_str);
            top.iter()
                .position(|t| matches!(t, Top::Section(n) if Some(n.as_str()) == name))
                .unwrap_or(usize::MAX)
        };
        list.sort_by_key(place);
    }
    Ok(top)
}

/// The pages of a folder that the properties declare too are completed in place, the others come first.
fn add_pages(doc: &mut toml::Table, added: Vec<toml::Value>) -> Result<()> {
    let mut fresh = Vec::new();
    for page in added {
        let src = page.get("src").and_then(toml::Value::as_str).unwrap_or("");
        let own = doc
            .get_mut("page")
            .and_then(toml::Value::as_array_mut)
            .and_then(|l| {
                l.iter_mut()
                    .filter_map(toml::Value::as_table_mut)
                    .find(|t| t.get("src").and_then(toml::Value::as_str) == Some(src))
            });
        match (own, page) {
            (Some(own), toml::Value::Table(from)) => {
                for (key, value) in from {
                    own.entry(key).or_insert(value);
                }
            }
            (_, page) => fresh.push(page),
        }
    }
    match doc.get_mut("page") {
        Some(toml::Value::Array(list)) => {
            list.splice(0..0, fresh);
        }
        Some(_) => bail!("page in the properties is not a list of tables"),
        None if fresh.is_empty() => {}
        None => {
            doc.insert("page".into(), fresh.into());
        }
    }
    Ok(())
}

/// The entries of the menu of the site that its sections with a `dir` add, before the ones it has.
/// The documents of the root of the folder of the site take their place among them, in the order of the folder.
fn navs(doc: &mut toml::Table, top: &[Top]) -> Result<()> {
    let own: Vec<String> = doc
        .get("nav")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|n| n.get("section").and_then(toml::Value::as_str))
        .map(str::to_string)
        .collect();
    let mut added: Vec<toml::Value> = Vec::new();
    for section in doc
        .get("section")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
        .filter(|s| s.contains_key("dir"))
    {
        let name = section
            .get("name")
            .and_then(toml::Value::as_str)
            .unwrap_or("");
        if own.iter().any(|s| s == name) {
            continue;
        }
        let title = section
            .get("title")
            .and_then(toml::Value::as_str)
            .unwrap_or(name);
        let url = section
            .get("url")
            .and_then(toml::Value::as_str)
            .map_or_else(|| format!("/{name}/"), str::to_string);
        let mut nav = toml::Table::new();
        nav.insert("name".into(), title.into());
        nav.insert("url".into(), url.into());
        nav.insert("section".into(), name.into());
        added.push(nav.into());
    }
    if top.iter().any(|t| matches!(t, Top::Page(..))) {
        let mut ordered: Vec<toml::Value> = Vec::new();
        for entry in top {
            match entry {
                Top::Page(_, url, title) => {
                    let mut nav = toml::Table::new();
                    nav.insert("name".into(), title.clone().into());
                    nav.insert("url".into(), url.clone().into());
                    ordered.push(nav.into());
                }
                Top::Section(name) => {
                    let at = added.iter().position(|n| {
                        n.get("section").and_then(toml::Value::as_str) == Some(name.as_str())
                    });
                    if let Some(at) = at {
                        ordered.push(added.remove(at));
                    }
                }
            }
        }
        ordered.extend(added);
        added = ordered;
    }
    match doc.get_mut("nav") {
        Some(toml::Value::Array(list)) => {
            list.splice(0..0, added);
        }
        Some(_) => bail!("nav in the properties is not a list of tables"),
        None if added.is_empty() => {}
        None => {
            doc.insert("nav".into(), added.into());
        }
    }
    Ok(())
}

/// The properties text with the pages and the menu entries of the sections that have a `dir`.
pub fn expand(text: String, config: &Path) -> Result<String> {
    let Ok(mut doc) = text.parse::<toml::Table>() else {
        return Ok(text);
    };
    let root = config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let top = doc
        .get("site")
        .and_then(|t| t.get("dir"))
        .and_then(toml::Value::as_str)
        .map(str::to_string);
    let codes = lang::declared(&doc);
    let roots = match &top {
        Some(dir) => site(&mut doc, dir, &root, &codes)?,
        None => Vec::new(),
    };
    let has = doc
        .get("section")
        .and_then(toml::Value::as_array)
        .is_some_and(|l| l.iter().any(|s| s.get("dir").is_some()));
    if !has && top.is_none() {
        return Ok(text);
    }
    let mut pages = Vec::new();
    for entry in &roots {
        if let Top::Page(src, url, _) = entry {
            let mut table = toml::Table::new();
            table.insert("src".into(), src.clone().into());
            table.insert("url".into(), url.clone().into());
            pages.push(table.into());
        }
    }
    if let Some(toml::Value::Array(list)) = doc.get_mut("section") {
        for section in list.iter_mut().filter_map(toml::Value::as_table_mut) {
            tables(section, &root, &codes, &mut pages)?;
        }
    }
    add_pages(&mut doc, pages)?;
    navs(&mut doc, &roots)?;
    toml::to_string(&doc).context("cannot write the properties with the folders")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_an_entry_of_the_folder_of_the_index() {
        assert_eq!(linked_name("install.md").as_deref(), Some("install.md"));
        assert_eq!(
            linked_name("./install.md#run").as_deref(),
            Some("install.md")
        );
        assert_eq!(linked_name("apis/").as_deref(), Some("apis"));
        assert_eq!(linked_name("apis/README.md").as_deref(), Some("apis"));
        for none in [
            "#run",
            "/apis/",
            "https://e.org/a.md",
            "mailto:a@e.org",
            "apis/x.md",
            "../a.md",
            "",
        ] {
            assert_eq!(linked_name(none), None, "{none}");
        }
    }

    #[test]
    fn the_links_of_the_index_order_the_folder_and_the_rest_follows_by_name() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dir-order-links");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("apis")).unwrap();
        std::fs::write(
            root.join("index.md"),
            "# Guide\n\n- [Start](start.md)\n- [APIs](apis/)\n- [Start again](./start.md#x)\n- [Out](https://e.org/)\n- [Gone](gone.md)\n\n```\n[b](b.md)\n```\n",
        )
        .unwrap();
        for name in ["start.md", "b.md", "a.md", "10-z.md", "2-y.md"] {
            std::fs::write(root.join(name), "# X\n").unwrap();
        }
        let names: Vec<String> = list(&root).unwrap().into_iter().map(|(n, _)| n).collect();
        assert_eq!(
            names,
            [
                "start.md", "apis", "10-z.md", "2-y.md", "a.md", "b.md", "index.md"
            ]
        );
    }

    #[test]
    fn a_name_is_kept_as_written() {
        assert_eq!(stem("02-Get-Started.md"), "02-Get-Started");
        assert_eq!(stem("under_the_crust"), "under_the_crust");
    }

    #[test]
    fn a_table_of_contents_tag_is_no_description() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dir-lede-toc");
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("index.md");
        std::fs::write(&file, "# Home\n\n[[_TOC_]]\n\n## One\n").unwrap();
        assert_eq!(lede(&file), None);
        std::fs::write(&file, "# Home\n\nThe guide.\n").unwrap();
        assert_eq!(lede(&file).as_deref(), Some("The guide."));
    }

    #[test]
    fn a_document_beside_the_home_page_is_a_page_in_the_order_of_the_folder() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dir-root-pages");
        let _ = std::fs::remove_dir_all(&root);
        let site = root.join("site");
        std::fs::create_dir_all(site.join("02-guide")).unwrap();
        std::fs::write(site.join("index.md"), "# Home\n").unwrap();
        std::fs::write(site.join("01-start.md"), "# Get started\n").unwrap();
        std::fs::write(site.join("01-start.fr.md"), "# Démarrer\n").unwrap();
        std::fs::write(site.join("03-faq.md"), "# FAQ\n").unwrap();
        std::fs::write(site.join("02-guide/index.md"), "# Guide\n").unwrap();
        std::fs::write(site.join("02-guide/a.md"), "# A\n").unwrap();
        let text = "[site]\ndir = \"site\"\nlanguages = [\"en\", \"fr\"]\n".to_string();
        let out: toml::Table = expand(text, &root.join("dkt.toml"))
            .unwrap()
            .parse()
            .unwrap();
        let pages: Vec<(&str, &str)> = out["page"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p["src"].as_str().unwrap(), p["url"].as_str().unwrap()))
            .collect();
        assert_eq!(
            pages,
            [
                ("site/01-start.md", "/01-start/"),
                ("site/03-faq.md", "/03-faq/"),
                ("site/02-guide/a.md", "/02-guide/a/")
            ]
        );
        assert!(out["page"][0].get("section").is_none());
        let navs: Vec<&str> = out["nav"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["name"].as_str().unwrap())
            .collect();
        assert_eq!(navs, ["Get started", "Guide", "FAQ"]);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_folder_without_a_document_is_no_section() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dir-no-document");
        let _ = std::fs::remove_dir_all(&root);
        let site = root.join("site");
        for dir in ["img/raw", "guide/deep", "media"] {
            std::fs::create_dir_all(site.join(dir)).unwrap();
        }
        std::fs::write(site.join("index.md"), "# Home\n").unwrap();
        std::fs::write(site.join("img/a.png"), "a").unwrap();
        std::fs::write(site.join("img/raw/b.png"), "b").unwrap();
        std::fs::write(site.join("guide/deep/a.md"), "# A\n").unwrap();
        std::fs::write(site.join("guide/deep/index.md"), "# Deep\n").unwrap();
        std::fs::write(site.join("media/c.mp3"), "c").unwrap();
        let text = "[site]\ndir = \"site\"\n\n[[section]]\nname = \"media\"\n".to_string();
        let out: toml::Table = expand(text, &root.join("dkt.toml"))
            .unwrap()
            .parse()
            .unwrap();
        let names: Vec<&str> = out["section"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["guide", "media"],
            "a declared section stays, in the order of the folder"
        );
        let navs: Vec<&str> = out["nav"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["url"].as_str().unwrap())
            .collect();
        assert!(!navs.contains(&"/img/"), "{navs:?}");
        std::fs::remove_dir_all(&root).ok();
    }

    /// The pages that the section `docs` of the folder `site` below `root` stands for, as (src, url).
    fn section_pages(root: &Path) -> Result<Vec<(String, String)>> {
        let text = "[[section]]\nname = \"docs\"\ndir = \"site\"\n".to_string();
        let out: toml::Table = expand(text, &root.join("dkt.toml"))?.parse().unwrap();
        Ok(out["page"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p["src"].as_str().unwrap().to_string(),
                    p["url"].as_str().unwrap().to_string(),
                )
            })
            .collect())
    }

    #[test]
    fn a_subfolder_with_an_index_is_a_page_at_its_full_path() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dir-tree");
        let _ = std::fs::remove_dir_all(&root);
        let site = root.join("site");
        std::fs::create_dir_all(site.join("02-apis/01-deep/img")).unwrap();
        std::fs::create_dir_all(site.join("03-other/disponibilite")).unwrap();
        std::fs::write(site.join("index.md"), "# Docs\n").unwrap();
        std::fs::write(site.join("01-start.md"), "# Start\n").unwrap();
        std::fs::write(site.join("02-apis/index.md"), "# APIs\n").unwrap();
        std::fs::write(site.join("02-apis/03-disponibilite.md"), "# D\n").unwrap();
        std::fs::write(site.join("02-apis/01-deep/README.md"), "# Deep\n").unwrap();
        std::fs::write(site.join("02-apis/01-deep/x.md"), "# X\n").unwrap();
        std::fs::write(site.join("02-apis/01-deep/img/a.png"), "a").unwrap();
        std::fs::write(site.join("03-other/index.md"), "# Other\n").unwrap();
        std::fs::write(site.join("03-other/disponibilite/index.md"), "# D\n").unwrap();
        let pages = section_pages(&root).unwrap();
        let pages: Vec<(&str, &str)> = pages
            .iter()
            .map(|(s, u)| (s.as_str(), u.as_str()))
            .collect();
        assert_eq!(
            pages,
            [
                ("site/01-start.md", "/docs/01-start/"),
                ("site/02-apis/index.md", "/docs/02-apis/"),
                ("site/02-apis/01-deep/README.md", "/docs/02-apis/01-deep/"),
                ("site/02-apis/01-deep/x.md", "/docs/02-apis/01-deep/x/"),
                (
                    "site/02-apis/03-disponibilite.md",
                    "/docs/02-apis/03-disponibilite/"
                ),
                ("site/03-other/index.md", "/docs/03-other/"),
                (
                    "site/03-other/disponibilite/index.md",
                    "/docs/03-other/disponibilite/"
                ),
            ]
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_subfolder_with_documents_and_no_index_stops_the_build() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dir-no-index");
        let _ = std::fs::remove_dir_all(&root);
        let site = root.join("site");
        std::fs::create_dir_all(site.join("02-apis")).unwrap();
        std::fs::create_dir_all(site.join("media")).unwrap();
        std::fs::write(site.join("a.md"), "# A\n").unwrap();
        std::fs::write(site.join("media/a.mp3"), "a").unwrap();
        assert!(
            section_pages(&root).is_ok(),
            "a folder of assets is left out"
        );
        std::fs::write(site.join("02-apis/b.md"), "# B\n").unwrap();
        let error = section_pages(&root).unwrap_err().to_string();
        assert!(error.contains("site/02-apis"), "{error}");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_pages_of_a_folder_come_before_the_pages_the_properties_declare() {
        let mut doc: toml::Table = "[[page]]\nsrc = \"own.md\"\n".parse().unwrap();
        let from = |src: &str| {
            let mut t = toml::Table::new();
            t.insert("src".into(), src.into());
            toml::Value::from(t)
        };
        add_pages(&mut doc, vec![from("a.md"), from("b.md")]).unwrap();
        let srcs: Vec<&str> = doc["page"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["src"].as_str())
            .collect();
        assert_eq!(srcs, ["a.md", "b.md", "own.md"]);
    }

    #[test]
    fn only_the_index_of_a_section_folder_or_of_a_folder_below_it_can_be_a_folder() {
        let dirs = ["site/poc-design", "docs/"];
        let can = |src: &str| is_folder_index(dirs.iter().copied(), src);
        assert!(can("site/poc-design/index.md"));
        assert!(can("site/poc-design/2026/index.md"));
        assert!(can("docs/a/README.md"));
        assert!(!can("site/index.md"), "the home page");
        assert!(!can("site/poc-design/2026/credentials-api.md"));
        assert!(!can("site/poc-design-old/index.md"));
        assert!(!can("other/index.md"));
    }

    #[test]
    fn a_site_without_a_folder_is_read_as_it_was() {
        let text = "[[section]]\nname = \"a\"\n".to_string();
        let out = expand(text.clone(), Path::new("/nonexistent/dkt.toml")).unwrap();
        assert_eq!(out, text);
    }
}
