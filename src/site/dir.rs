//! A section, or a whole site, taken from a folder.
//!
//! The key `dir` of `[site]` names the folder of a site: its `index.md` is the home page,
//! and each subfolder is a section.
//! The key `dir` of a `[[section]]` names a folder of documents.
//! Its subfolders are the groups of the section, and its documents are the pages, in the order of their names.
//! A number and a hyphen in front of a name set the order and are left out of the address.
//! The section has a side menu and a pager unless it says otherwise.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::lang;

/// The names of the document of a folder that gives its title, and the index page of a section.
const INDEX: [&str; 2] = ["index.md", "readme.md"];

/// A name without the number and the hyphen that order it.
fn clean(name: &str) -> &str {
    let digits = name.chars().take_while(char::is_ascii_digit).count();
    match name[digits..].strip_prefix('-') {
        Some(rest) if digits > 0 && !rest.is_empty() => rest,
        _ => name,
    }
}

/// The order of a name: the numbered ones first, by number, then the others by name.
fn order(name: &str) -> (u64, String) {
    let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
    let numbered = clean(name).len() != name.len();
    let number = if numbered {
        digits.parse().unwrap_or(u64::MAX)
    } else {
        u64::MAX
    };
    (number, name.to_lowercase())
}

fn is_index(name: &str) -> bool {
    INDEX.contains(&name.to_lowercase().as_str())
}

/// The entries of a folder, as (name, path), in order.
fn list(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .filter_map(|e| e.ok())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    out.sort_by_key(|(name, _)| order(name));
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
    Some(words.join(" "))
}

/// A folder name written as a title: without its number, with spaces and a capital.
fn humanize(name: &str) -> String {
    let words = clean(name).replace(['-', '_'], " ");
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn stem(file: &str) -> String {
    clean(file.strip_suffix(".md").unwrap_or(file)).to_lowercase()
}

fn page(src: String, section: &str, file: &str) -> toml::Value {
    let mut table = toml::Table::new();
    table.insert("src".into(), src.into());
    table.insert("section".into(), section.into());
    table.insert("url".into(), format!("/{section}/{}/", stem(file)).into());
    table.into()
}

/// The tables that a section with a `dir` stands for: its pages, its groups and its index.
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
    for file in documents(&here, codes)? {
        pages.push(page(format!("{dir}/{file}"), &name, &file));
    }
    let mut groups: Vec<toml::Value> = Vec::new();
    for (folder, path) in list(&here)? {
        if !path.is_dir() {
            continue;
        }
        let files = documents(&path, codes)?;
        if files.is_empty() {
            continue;
        }
        let title = index_of(&path)?
            .and_then(|file| heading(&path.join(file)))
            .unwrap_or_else(|| humanize(&folder));
        let mut srcs: Vec<toml::Value> = Vec::new();
        for file in files {
            let src = format!("{dir}/{folder}/{file}");
            srcs.push(src.clone().into());
            pages.push(page(src, &name, &file));
        }
        let mut group = toml::Table::new();
        group.insert("title".into(), title.into());
        group.insert("pages".into(), srcs.into());
        groups.push(group.into());
    }
    if !groups.is_empty() {
        section.insert("group".into(), groups.into());
    }
    Ok(())
}

/// The table `key` of the properties, made when it is missing.
fn table_mut<'a>(doc: &'a mut toml::Table, key: &str) -> Result<&'a mut toml::Table> {
    doc.entry(key)
        .or_insert_with(|| toml::Table::new().into())
        .as_table_mut()
        .with_context(|| format!("{key} in the properties is not a table"))
}

/// The home page, the title, the description and the sections that the folder of a site stands for.
fn site(doc: &mut toml::Table, dir: &str, root: &Path) -> Result<()> {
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
    for (folder, path) in list(&here)? {
        if !path.is_dir() {
            continue;
        }
        let name = clean(&folder).to_lowercase();
        let own = doc
            .get_mut("section")
            .and_then(toml::Value::as_array_mut)
            .and_then(|l| {
                l.iter_mut()
                    .filter_map(toml::Value::as_table_mut)
                    .find(|t| t.get("name").and_then(toml::Value::as_str) == Some(name.as_str()))
            });
        let path = format!("{dir}/{folder}");
        match own {
            Some(own) => {
                own.entry("dir").or_insert(path.into());
            }
            None => {
                let mut table = toml::Table::new();
                table.insert("name".into(), name.into());
                table.insert("dir".into(), path.into());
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
    Ok(())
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
fn navs(doc: &mut toml::Table) -> Result<()> {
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

/// The properties text with the pages, the groups and the menu entries of the sections that have a `dir`.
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
    if let Some(dir) = &top {
        site(&mut doc, dir, &root)?;
    }
    let has = doc
        .get("section")
        .and_then(toml::Value::as_array)
        .is_some_and(|l| l.iter().any(|s| s.get("dir").is_some()));
    if !has && top.is_none() {
        return Ok(text);
    }
    let mut pages = Vec::new();
    let codes = lang::declared(&doc);
    if let Some(toml::Value::Array(list)) = doc.get_mut("section") {
        for section in list.iter_mut().filter_map(toml::Value::as_table_mut) {
            tables(section, &root, &codes, &mut pages)?;
        }
    }
    add_pages(&mut doc, pages)?;
    navs(&mut doc)?;
    toml::to_string(&doc).context("cannot write the properties with the folders")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_and_a_hyphen_order_a_name_and_leave_the_address() {
        assert_eq!(clean("01-start"), "start");
        assert_eq!(clean("10-a-b"), "a-b");
        assert_eq!(clean("2024"), "2024");
        assert_eq!(clean("-x"), "-x");
        assert_eq!(clean("01-"), "01-");
        let mut names = vec!["b", "10-z", "2-y", "a"];
        names.sort_by_key(|n| order(n));
        assert_eq!(names, ["2-y", "10-z", "a", "b"]);
    }

    #[test]
    fn a_folder_name_is_written_as_a_title() {
        assert_eq!(humanize("02-get-started"), "Get started");
        assert_eq!(humanize("under_the_crust"), "Under the crust");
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
    fn a_site_without_a_folder_is_read_as_it_was() {
        let text = "[[section]]\nname = \"a\"\n".to_string();
        let out = expand(text.clone(), Path::new("/nonexistent/dkt.toml")).unwrap();
        assert_eq!(out, text);
    }
}
