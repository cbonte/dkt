//! The conditions of the pages of a site at build: what a render admits, and what each page,
//! block and file needs.
//!
//! The list of a page is the `if` of its `page` annotation, then the `if` of the `index.md` of
//! each folder above it, outer first.
//! A page whose list the render does not admit is removed, and so is a block.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Result, bail};

use crate::conditions::{self, Admit, Declared, Scan};

/// The names of the document of a folder whose conditions hold for the pages below it.
const INDEX: [&str; 2] = ["index.md", "readme.md"];

/// What the properties declare and what the render admits, with the conditions of the folders.
pub struct Gate {
    pub declared: Declared,
    pub admit: Admit,
    root: std::path::PathBuf,
    /// The names of each folder, read from its index document.
    folders: Mutex<HashMap<String, Vec<String>>>,
}

impl Gate {
    /// Checks the tables of the properties, and the render that `--render` names.
    pub fn new(cfg: &super::config::Config, root: &Path, render: Option<&str>) -> Result<Gate> {
        let declared = Declared::from_config(cfg)?;
        let admit = declared.admit(render)?;
        Ok(Gate {
            declared,
            admit,
            root: root.to_path_buf(),
            folders: Mutex::new(HashMap::new()),
        })
    }

    /// Whether the build keeps conditions in its output.
    pub fn any(&self) -> bool {
        self.admit != Admit::Nothing && !self.declared.conditions.is_empty()
    }

    /// Reads the conditions of a document, and stops on a mistake or on a name that
    /// `[conditions]` does not declare.
    pub fn scan(&self, src: &str, md: &str) -> Result<Scan> {
        let found = conditions::scan(md).map_err(|p| {
            anyhow::anyhow!("{src}:{}: {}", conditions::line_of(md, p.offset), p.message)
        })?;
        let names = found.names();
        if let Some(name) = self.declared.unknown(&names) {
            let at = found
                .blocks
                .iter()
                .find(|b| b.names.iter().any(|n| n == name))
                .map_or(1, |b| conditions::line_of(md, b.range.start));
            bail!("{src}:{at}: the condition '{name}' is not declared in [conditions]");
        }
        Ok(found)
    }

    /// The names that the index documents of the folders above `src` give, outer first.
    pub fn sections(&self, src: &str) -> Result<Vec<String>> {
        let mut dirs = Vec::new();
        let mut dir = Path::new(src).parent();
        while let Some(d) = dir {
            if d.as_os_str() == ".." || d.ends_with("..") {
                break;
            }
            dirs.push(d.to_string_lossy().into_owned());
            dir = d.parent();
        }
        let mut lists = Vec::new();
        for d in dirs.iter().rev() {
            lists.push(self.folder(d)?);
        }
        Ok(conditions::joined(lists.iter().map(Vec::as_slice)))
    }

    /// The names of the index document of a folder, none when it has none.
    fn folder(&self, dir: &str) -> Result<Vec<String>> {
        if let Some(found) = self
            .folders
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(dir)
        {
            return Ok(found.clone());
        }
        let here = self.root.join(dir);
        let index = std::fs::read_dir(&here).ok().and_then(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|name| INDEX.contains(&name.to_lowercase().as_str()))
                .min()
        });
        let names = match index {
            Some(name) => {
                let path = super::lang::file(here.join(&name));
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let rel = if dir.is_empty() {
                    name
                } else {
                    format!("{dir}/{name}")
                };
                self.scan(&rel, &text)?.page
            }
            None => Vec::new(),
        };
        self.folders
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(dir.to_string(), names.clone());
        Ok(names)
    }

    /// The full list of a page: its own names, then those of the folders above it.
    pub fn page(&self, origin: &str, scan: &Scan) -> Result<Vec<String>> {
        let sections = self.sections(origin)?;
        Ok(conditions::joined([
            scan.page.as_slice(),
            sections.as_slice(),
        ]))
    }

    /// The table `conditions` of a manifest, when the build keeps conditions.
    pub fn manifest(&self, files: BTreeMap<String, Vec<String>>) -> Option<super::embed::Gated> {
        self.any().then(|| super::embed::Gated {
            reader: self.declared.reader_json(),
            conditions: self.declared.conditions_json(&self.admit),
            files,
        })
    }
}

/// The path of an address below the root of the output, when it is one.
pub fn output_path<'a>(url: &'a str, root_base: &str) -> Option<&'a str> {
    let rest = url.strip_prefix(root_base)?.strip_prefix('/')?;
    (!rest.is_empty()).then_some(rest)
}

/// The list a reader needs to get a file cited under `lists`: none when a citation has no
/// condition, a list that every other citation holds, else every name of every list.
pub fn file_list(lists: &[Vec<String>]) -> Vec<String> {
    if lists.iter().any(Vec::is_empty) {
        return Vec::new();
    }
    if let Some(least) = lists.iter().find(|l| {
        lists
            .iter()
            .all(|other| l.iter().all(|n| other.contains(n)))
    }) {
        return least.clone();
    }
    conditions::joined(lists.iter().map(Vec::as_slice))
}

/// The files of the output that the kept content cites under conditions only, with their list.
pub fn gated_files(
    cited: &[(String, Vec<String>)],
    root_base: &str,
    out: &Path,
) -> BTreeMap<String, Vec<String>> {
    let mut by_file: BTreeMap<&str, Vec<Vec<String>>> = BTreeMap::new();
    for (url, list) in cited {
        if let Some(rel) = output_path(url, root_base) {
            by_file.entry(rel).or_default().push(list.clone());
        }
    }
    by_file
        .into_iter()
        .filter(|(rel, _)| out.join(rel).is_file())
        .map(|(rel, lists)| (rel.to_string(), file_list(&lists)))
        .filter(|(_, list)| !list.is_empty())
        .collect()
}

/// The paths below the output that only removed content cites, which the build does not copy.
pub fn left_behind(
    removed: &[String],
    cited: &[(String, Vec<String>)],
    root_base: &str,
) -> HashSet<String> {
    let kept: HashSet<&str> = cited
        .iter()
        .filter_map(|(url, _)| output_path(url, root_base))
        .collect();
    removed
        .iter()
        .filter_map(|url| output_path(url, root_base))
        .filter(|rel| !kept.contains(rel))
        .map(str::to_string)
        .collect()
}

/// The names of a list, space separated, as `data-dkt-if` writes them.
pub fn attr(list: &[String]) -> String {
    list.join(" ")
}

/// The HTML of a page with `data-dkt-if` on each link to a page with conditions that has none,
/// and on its `html` element when the page has conditions.
pub fn mark_html(html: &str, own: &[String], pages: &HashMap<String, Vec<String>>) -> String {
    let mut out = String::with_capacity(html.len() + 64);
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find('>').map_or(rest.len(), |e| e + 1);
        let tag = &rest[..end];
        let lower = tag.to_ascii_lowercase();
        let name: String = lower[1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let marked = if name == "html" && !own.is_empty() && !tag.contains("data-dkt-if") {
            Some(attr(own))
        } else if name == "a" && !tag.contains("data-dkt-if") {
            href(tag)
                .map(|h| h.split('#').next().unwrap_or_default().to_string())
                .and_then(|h| pages.get(&h))
                .filter(|l| !l.is_empty())
                .map(|l| attr(l))
        } else {
            None
        };
        match marked {
            Some(list) => {
                let at = 1 + name.len();
                out.push_str(&tag[..at]);
                out.push_str(&format!(" data-dkt-if=\"{}\"", crate::escape::html(&list)));
                out.push_str(&tag[at..]);
            }
            None => out.push_str(tag),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The value of the `href` of a start tag.
fn href(tag: &str) -> Option<&str> {
    let at = tag.find(" href=\"")? + " href=\"".len();
    let len = tag[at..].find('"')?;
    Some(&tag[at..at + len])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_file_needs_the_list_that_lets_a_reader_see_one_of_its_citations() {
        assert_eq!(file_list(&[list(&["a"]), list(&[])]), list(&[]));
        assert_eq!(file_list(&[list(&["a", "b"]), list(&["a"])]), list(&["a"]));
        assert_eq!(file_list(&[list(&["a"]), list(&["b"])]), list(&["a", "b"]));
    }

    #[test]
    fn a_file_cited_by_removed_content_alone_is_left_behind() {
        let cited = vec![("/h/img/a.png".to_string(), list(&["x"]))];
        let removed = vec!["/h/img/a.png".to_string(), "/h/img/b.png".to_string()];
        let left = left_behind(&removed, &cited, "/h");
        assert!(left.contains("img/b.png") && !left.contains("img/a.png"));
        assert_eq!(output_path("/img/a.png", ""), Some("img/a.png"));
        assert_eq!(output_path("/other/a.png", "/h"), None);
    }

    #[test]
    fn the_links_to_pages_with_conditions_are_marked() {
        let pages: HashMap<String, Vec<String>> = [("/s/a/".to_string(), list(&["x"]))].into();
        let html = "<html lang=\"en\"><a href=\"/s/a/#t\">A</a><a href=\"/s/b/\">B</a><a href=\"/s/a/\" data-dkt-if=\"y\">C</a>";
        let marked = mark_html(html, &list(&["p"]), &pages);
        assert_eq!(
            marked,
            "<html data-dkt-if=\"p\" lang=\"en\"><a data-dkt-if=\"x\" href=\"/s/a/#t\">A</a><a href=\"/s/b/\">B</a><a href=\"/s/a/\" data-dkt-if=\"y\">C</a>"
        );
    }
}
