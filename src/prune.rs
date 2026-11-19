//! The reference pruning of an embed build for a reader: what a host sends that reader.
//!
//! An element of a fragment whose `data-dkt-if` is not shown, or whose `data-dkt-unless` is not
//! shown, goes with all its content, and the others lose the attribute.
//! A page, a menu entry, a heading, a search entry or a widget whose `if` is not shown goes with
//! what it holds, and the others lose the key.
//! A refused page leaves its fragment and its style sheet behind, and a file of `files` that is
//! not shown is left behind too.
//! The tables `reader`, `conditions` and `files` go.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::conditions::{self, Expr, Reader};
use crate::site::embed;

/// The elements that hold no content and have no end tag.
const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// The conditions of a manifest and the reader they are read for.
pub struct Pruning {
    conditions: BTreeMap<String, Expr>,
    reader: Reader,
}

impl Pruning {
    /// Whether a list of names is shown to the reader.
    pub fn shown(&self, list: &[String]) -> bool {
        conditions::shown(list, &self.conditions, &self.reader)
    }
}

/// The names of a key `if`, when the value is a list of strings.
fn names(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// The JSON without what is not shown and without the keys `if`. None when the value itself is
/// not shown.
pub fn prune_json(value: Value, pruning: &Pruning) -> Option<Value> {
    match value {
        Value::Object(mut object) => {
            if let Some(list) = object.remove("if")
                && !pruning.shown(&names(&list).unwrap_or_default())
            {
                return None;
            }
            let mut out = serde_json::Map::new();
            for (key, child) in object {
                if let Some(child) = prune_json(child, pruning) {
                    out.insert(key, child);
                }
            }
            Some(Value::Object(out))
        }
        Value::Array(list) => Some(Value::Array(
            list.into_iter()
                .filter_map(|v| prune_json(v, pruning))
                .collect(),
        )),
        other => Some(other),
    }
}

/// The position of the `>` that ends the tag at the start of `text`, a quoted value skipped.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text.char_indices().skip(1) {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// The lower case name of the tag at the start of `tag`, and whether it is an end tag.
fn tag_name(tag: &str) -> (String, bool) {
    let rest = &tag[1..];
    let (rest, end) = match rest.strip_prefix('/') {
        Some(r) => (r, true),
        None => (rest, false),
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect::<String>()
        .to_ascii_lowercase();
    (name, end)
}

/// The value of the attribute `name` of a start tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!(" {name}=\"");
    let at = tag.find(&marker)? + marker.len();
    let len = tag[at..].find('"')?;
    Some(&tag[at..at + len])
}

/// The start tag without the attribute `name`.
fn without(tag: &str, name: &str) -> String {
    let marker = format!(" {name}=\"");
    let Some(at) = tag.find(&marker) else {
        return tag.to_string();
    };
    let start = at + marker.len();
    let len = tag[start..].find('"').unwrap_or(0);
    format!("{}{}", &tag[..at], &tag[start + len + 1..])
}

/// The length of the raw text of a `script` or a `style` from its start tag, end tag included.
fn raw_len(text: &str, name: &str, start_end: usize) -> usize {
    let close = format!("</{name}");
    let lower = text.to_ascii_lowercase();
    match lower[start_end + 1..].find(&close) {
        Some(at) => {
            let from = start_end + 1 + at;
            from + tag_end(&text[from..]).map_or(text.len() - from, |e| e + 1)
        }
        None => text.len(),
    }
}

/// The length of the element that starts at the start of `text`, end tag included.
fn element_len(text: &str, name: &str) -> usize {
    let Some(first) = tag_end(text) else {
        return text.len();
    };
    if VOID.contains(&name) || text[..first].ends_with('/') {
        return first + 1;
    }
    let mut depth = 1;
    let mut at = first + 1;
    while let Some(next) = text[at..].find('<') {
        let from = at + next;
        if text[from..].starts_with("<!--") {
            at = text[from..]
                .find("-->")
                .map_or(text.len(), |e| from + e + 3);
            continue;
        }
        let Some(end) = tag_end(&text[from..]) else {
            return text.len();
        };
        let (tag, closing) = tag_name(&text[from..from + end + 1]);
        if matches!(tag.as_str(), "script" | "style") && !closing {
            at = from + raw_len(&text[from..], &tag, end);
            continue;
        }
        if tag == name {
            if closing {
                depth -= 1;
                if depth == 0 {
                    return from + end + 1;
                }
            } else if !text[from..from + end].ends_with('/') {
                depth += 1;
            }
        }
        at = from + end + 1;
    }
    text.len()
}

/// The HTML of a fragment without the elements that are not shown, and without the attributes
/// `data-dkt-if` and `data-dkt-unless`.
pub fn prune_html(html: &str, pruning: &Pruning) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(rest.len(), |e| e + 3);
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let Some(end) = tag_end(rest) else {
            break;
        };
        let tag = &rest[..=end];
        let (name, closing) = tag_name(tag);
        if !closing && matches!(name.as_str(), "script" | "style") {
            let len = raw_len(rest, &name, end);
            out.push_str(&rest[..len]);
            rest = &rest[len..];
            continue;
        }
        let gate = attribute(tag, "data-dkt-if")
            .map(|l| (l, true))
            .or_else(|| attribute(tag, "data-dkt-unless").map(|l| (l, false)));
        match gate.filter(|_| !closing) {
            Some((list, positive)) => {
                let list: Vec<String> = list.split_whitespace().map(str::to_string).collect();
                if pruning.shown(&list) == positive {
                    out.push_str(&without(&without(tag, "data-dkt-if"), "data-dkt-unless"));
                    rest = &rest[end + 1..];
                } else {
                    rest = &rest[element_len(rest, &name)..];
                }
            }
            None => {
                out.push_str(tag);
                rest = &rest[end + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// What a manifest refuses: the files of its refused pages, and the files of `files` not shown.
struct Refused {
    /// Paths below the folder of the default language.
    files: HashSet<String>,
}

/// Reads the manifest at `dir`, adds what it refuses, and gives it pruned.
fn read_manifest(
    output: &Path,
    dir: &str,
    pruning: &Pruning,
    refused: &mut Refused,
) -> Result<Value> {
    let path = output.join(dir).join(embed::MANIFEST);
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut manifest: Value = serde_json::from_str(&text)
        .with_context(|| format!("{} is not a manifest", path.display()))?;
    let prefix = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    if let Some(pages) = manifest.get("pages").and_then(Value::as_object) {
        for page in pages.values() {
            let list = page.get("if").and_then(names).unwrap_or_default();
            if pruning.shown(&list) {
                continue;
            }
            if let Some(fragment) = page.get("fragment").and_then(Value::as_str) {
                refused.files.insert(format!("{prefix}{fragment}"));
            }
            for sheet in page
                .pointer("/assets/css")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|s| s.ends_with(embed::FRAGMENT_CSS))
            {
                refused.files.insert(format!("{prefix}{sheet}"));
            }
        }
    }
    if let Some(files) = manifest.get("files").and_then(Value::as_object) {
        for (file, list) in files {
            if !pruning.shown(&names(list).unwrap_or_default()) {
                refused.files.insert(file.clone());
            }
        }
    }
    if let Some(object) = manifest.as_object_mut() {
        for key in ["reader", "conditions", "files"] {
            object.remove(key);
        }
    }
    Ok(prune_json(manifest, pruning).unwrap_or(Value::Null))
}

/// The conditions of the manifest of an embed build, as expressions.
fn conditions_of(manifest: &Value) -> Result<BTreeMap<String, Expr>> {
    let mut out = BTreeMap::new();
    if let Some(table) = manifest.get("conditions").and_then(Value::as_object) {
        for (name, tree) in table {
            out.insert(name.clone(), Expr::from_json(tree)?);
        }
    }
    Ok(out)
}

/// Writes to `dest` what a host sends the reader of `reader_file` from the embed build `output`.
pub fn run(output: &Path, reader_file: &Path, dest: &Path) -> Result<usize> {
    if !embed::is_output(output) {
        bail!("{} is not the output of an embed build", output.display());
    }
    let reader_text = fs::read_to_string(reader_file)
        .with_context(|| format!("cannot read {}", reader_file.display()))?;
    let reader = conditions::reader_from_json(
        &serde_json::from_str(&reader_text)
            .with_context(|| format!("{} is not JSON", reader_file.display()))?,
    )?;
    let root: Value = serde_json::from_str(&fs::read_to_string(output.join(embed::MANIFEST))?)?;
    let pruning = Pruning {
        conditions: conditions_of(&root)?,
        reader,
    };
    // The manifests: the default language at the root, each other language in its folder.
    let default = root
        .pointer("/site/lang")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut dirs = vec![String::new()];
    for code in root
        .pointer("/site/languages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|c| *c != default)
    {
        if output.join(code).join(embed::MANIFEST).is_file() {
            dirs.push(code.to_string());
        }
    }
    let mut refused = Refused {
        files: HashSet::new(),
    };
    let mut manifests = BTreeMap::new();
    for dir in &dirs {
        let manifest = read_manifest(output, dir, &pruning, &mut refused)?;
        manifests.insert(dir.clone(), manifest);
    }
    if dest.exists() {
        let empty = fs::read_dir(dest)?.next().is_none();
        if !empty && !embed::is_output(dest) {
            bail!(
                "{} is not empty and holds no embed build, so it is not cleared",
                dest.display()
            );
        }
        fs::remove_dir_all(dest)?;
    }
    fs::create_dir_all(dest)?;
    let mut written = 0;
    let mut files = Vec::new();
    walk(output, "", &mut files)?;
    for rel in files {
        if refused.files.contains(&rel) {
            continue;
        }
        let from = output.join(&rel);
        let to = dest.join(&rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        let (dir, name) = match rel.rsplit_once('/') {
            Some((d, n)) => (d, n),
            None => ("", rel.as_str()),
        };
        let is_root = dirs.iter().any(|d| d == dir);
        if name == embed::MANIFEST && is_root {
            let mut json = serde_json::to_string_pretty(&manifests[dir])?;
            json.push('\n');
            fs::write(&to, json)?;
        } else if is_root && (name == crate::search::FILE || name == "widgets.json") {
            let value: Value = serde_json::from_str(&fs::read_to_string(&from)?)
                .with_context(|| format!("{} is not JSON", from.display()))?;
            let pruned = prune_json(value, &pruning).unwrap_or(Value::Array(Vec::new()));
            fs::write(&to, serde_json::to_string(&pruned)?)?;
        } else if name == embed::FRAGMENT {
            fs::write(&to, prune_html(&fs::read_to_string(&from)?, &pruning))?;
        } else {
            fs::copy(&from, &to).with_context(|| format!("cannot copy {}", from.display()))?;
        }
        written += 1;
    }
    Ok(written)
}

/// The paths of the files below `dir`, from it, in order.
fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<(String, PathBuf)> = fs::read_dir(dir.join(rel))
        .with_context(|| format!("cannot read {}", dir.join(rel).display()))?
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    entries.sort();
    for (name, path) in entries {
        let path_rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if path.is_dir() {
            walk(dir, &path_rel, out)?;
        } else {
            out.push(path_rel);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pruning() -> Pruning {
        let conditions = [("t", "a = t"), ("f", "b = t"), ("u", "c = t")]
            .iter()
            .map(|(n, e)| (n.to_string(), conditions::parse(e).unwrap()))
            .collect();
        let reader = [
            ("a".to_string(), ["t".to_string()].into()),
            ("b".to_string(), ["f".to_string()].into()),
        ]
        .into();
        Pruning { conditions, reader }
    }

    #[test]
    fn an_element_not_shown_goes_with_its_content_and_the_others_lose_the_attribute() {
        let html = "<p>a</p><div data-dkt-if=\"t\"><p>b</p><div data-dkt-if=\"t u\"><div>c</div></div></div><div data-dkt-if=\"f\"><img src=\"x.png\"><div>d</div></div><p>e</p>";
        assert_eq!(
            prune_html(html, &pruning()),
            "<p>a</p><div><p>b</p></div><p>e</p>"
        );
    }

    #[test]
    fn a_link_to_a_page_with_conditions_keeps_its_link_or_its_text() {
        let html = "<p><a href=\"/x/\" data-dkt-if=\"t\">X</a><span data-dkt-unless=\"t\">X</span> and <a href=\"/y/\" data-dkt-if=\"u\">Y</a><span data-dkt-unless=\"u\">Y</span></p>";
        assert_eq!(
            prune_html(html, &pruning()),
            "<p><a href=\"/x/\">X</a> and <span>Y</span></p>"
        );
    }

    #[test]
    fn a_script_and_a_comment_are_left_as_they_are() {
        let html = "<script type=\"application/json\">{\"a\":\"<div data-dkt-if=\\\"f\\\">\"}</script><!-- <div data-dkt-if=\"f\"> --><li data-dkt-if=\"f\"><script>x()</script></li>";
        assert_eq!(
            prune_html(html, &pruning()),
            "<script type=\"application/json\">{\"a\":\"<div data-dkt-if=\\\"f\\\">\"}</script><!-- <div data-dkt-if=\"f\"> -->"
        );
    }

    #[test]
    fn the_json_loses_what_is_not_shown_and_every_key_if() {
        let value: Value = serde_json::from_str(
            r#"{"pages":{"/a/":{"if":["t"],"toc":[{"id":"x","if":["t","f"]},{"id":"y"}]},"/b/":{"if":["u"]}},"nav":[{"t":"A","if":["f"],"children":[]}]}"#,
        )
        .unwrap();
        let pruned = prune_json(value, &pruning()).unwrap();
        assert_eq!(
            pruned.to_string(),
            r#"{"nav":[],"pages":{"/a/":{"toc":[{"id":"y"}]}}}"#
        );
    }
}
