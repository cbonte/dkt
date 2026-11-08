//! The trees that a site takes its documents from.
//!
//! A properties file declares a tree once, with `[[source]]`, and its other tables name a path of it as
//! `NAME:path`. Where the tree lies is then set in one place: the declaration, a file `dkt.local.toml` next
//! to the properties file that a person keeps out of version control, or `--source NAME=PATH`.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};

/// The keys whose text is a path of a tree: the document of a table, its pattern, the list of
/// documents of a group, and the folder and the index document of a section.
const PATH_KEYS: [&str; 5] = ["src", "glob", "pages", "index", "dir"];

/// A name of a tree is 2 characters or more of lower case letters, digits, `-` and `_`, and begins with a letter.
/// A single letter would be read as the drive of a path.
fn valid(name: &str) -> bool {
    name.len() >= 2
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// The declarations of a properties table: the name of each tree and where it lies.
fn declared(table: &toml::Table, who: &str) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for entry in table
        .get("source")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = entry.get("name").and_then(toml::Value::as_str);
        let path = entry.get("path").and_then(toml::Value::as_str);
        let (Some(name), Some(path)) = (name, path) else {
            bail!("a [[source]] of {who} needs a name and a path");
        };
        if !valid(name) {
            bail!(
                "the source {name} of {who} is not a name: 2 characters or more of a-z, 0-9, - and _, from a letter"
            );
        }
        if out.insert(name.to_string(), path.to_string()).is_some() {
            bail!("the source {name} is declared twice in {who}");
        }
    }
    Ok(out)
}

/// `NAME:rest` written as the path of the tree `NAME`, or the text itself when `NAME` is no tree.
fn replaced(text: &str, paths: &BTreeMap<String, String>) -> String {
    let Some((name, rest)) = text.split_once(':') else {
        return text.to_string();
    };
    match paths.get(name) {
        Some(path) if rest.is_empty() => path.clone(),
        Some(path) => format!("{}/{rest}", path.trim_end_matches('/')),
        None => text.to_string(),
    }
}

fn walk(value: &mut toml::Value, paths: &BTreeMap<String, String>) {
    match value {
        toml::Value::Table(table) => {
            for (key, inner) in table.iter_mut() {
                match inner {
                    toml::Value::String(text) if PATH_KEYS.contains(&key.as_str()) => {
                        *text = replaced(text, paths);
                    }
                    toml::Value::Array(list) if PATH_KEYS.contains(&key.as_str()) => {
                        for item in list.iter_mut() {
                            if let toml::Value::String(text) = item {
                                *text = replaced(text, paths);
                            }
                        }
                    }
                    other => walk(other, paths),
                }
            }
        }
        toml::Value::Array(list) => list.iter_mut().for_each(|item| walk(item, paths)),
        _ => {}
    }
}

/// What a properties text declares: its table and where each tree lies, after the local file and `overrides`.
/// `None` when the text declares no tree, or does not read as properties, which the caller reports.
fn plan(
    text: &str,
    config: &Path,
    overrides: &[String],
) -> Result<Option<(toml::Table, BTreeMap<String, String>)>> {
    let Ok(doc) = toml::from_str::<toml::Table>(text) else {
        return Ok(None);
    };
    let mut paths = declared(&doc, "the properties file")?;
    if paths.is_empty() {
        if let Some(over) = overrides.first() {
            bail!("--source {over}: the properties file declares no source");
        }
        return Ok(None);
    }
    let local = config.with_extension("local.toml");
    if local.is_file() {
        let body = std::fs::read_to_string(&local)
            .with_context(|| format!("cannot read {}", local.display()))?;
        let table: toml::Table = toml::from_str(&body)
            .with_context(|| format!("cannot read the properties in {}", local.display()))?;
        for (name, path) in declared(&table, &local.display().to_string())? {
            if !paths.contains_key(&name) {
                bail!(
                    "{} sets the source {name}, which the properties file does not declare",
                    local.display()
                );
            }
            paths.insert(name, path);
        }
    }
    for over in overrides {
        let Some((name, path)) = over.split_once('=') else {
            bail!("--source takes NAME=PATH, not {over}");
        };
        if path.is_empty() || !paths.contains_key(name) {
            bail!("--source {over}: {name} is not a source of the properties file");
        }
        paths.insert(name.to_string(), path.to_string());
    }
    Ok(Some((doc, paths)))
}

/// The properties file with each `NAME:path` written as a path of the tree `NAME`.
/// A tree lies where the file declares it, unless `dkt.local.toml` next to it, or `overrides` as
/// `NAME=PATH`, say another place.
/// A file with no `[[source]]` is returned as it is.
pub fn resolve(text: &str, config: &Path, overrides: &[String]) -> Result<String> {
    let Some((doc, paths)) = plan(text, config, overrides)? else {
        return Ok(text.to_string());
    };
    let mut value = toml::Value::Table(doc);
    walk(&mut value, &paths);
    toml::to_string(&value).context("cannot write the properties with their sources resolved")
}

/// The folders of the trees of a properties file, read from the folder of the file, so that a server
/// can watch them.
pub fn trees(config: &Path, overrides: &[String]) -> Vec<std::path::PathBuf> {
    let Ok(text) = std::fs::read_to_string(config) else {
        return Vec::new();
    };
    let text = super::include::expand(text.clone(), config).unwrap_or(text);
    let root = config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    match plan(&text, config, overrides) {
        Ok(Some((_, paths))) => paths.values().map(|p| root.join(p)).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "[[source]]\nname = \"soups\"\npath = \".src/soups\"\n\n[[page]]\nsrc = \"soups:docs/a.md\"\ntitle = \"soups: a\"\n\n[[section]]\nname = \"s\"\npages = [\"soups:docs/b.md\", \"other.md\"]\n";

    #[test]
    fn the_pattern_of_a_page_may_name_a_tree() {
        let text =
            "[[source]]\nname = \"doc\"\npath = \"v1\"\n\n[[page]]\nglob = \"doc:guide/*.md\"\n";
        let out = resolve(text, Path::new("dkt.toml"), &[]).unwrap();
        assert!(out.contains("glob = \"v1/guide/*.md\""), "{out}");
    }

    #[test]
    fn a_name_of_a_tree_stands_for_its_path() {
        let out = resolve(SITE, Path::new("dkt.toml"), &[]).unwrap();
        assert!(out.contains("src = \".src/soups/docs/a.md\""), "{out}");
        assert!(out.contains("\".src/soups/docs/b.md\""), "{out}");
        assert!(out.contains("\"other.md\""), "{out}");
        assert!(
            out.contains("title = \"soups: a\""),
            "a title is no path: {out}"
        );
    }

    #[test]
    fn a_person_moves_a_tree_with_the_command_line() {
        let out = resolve(SITE, Path::new("dkt.toml"), &["soups=../soups".to_string()]).unwrap();
        assert!(out.contains("src = \"../soups/docs/a.md\""), "{out}");
        assert!(resolve(SITE, Path::new("dkt.toml"), &["nowhere=x".to_string()]).is_err());
        assert!(resolve(SITE, Path::new("dkt.toml"), &["soups".to_string()]).is_err());
    }

    #[test]
    fn a_local_file_moves_a_tree_and_cannot_invent_one() {
        let dir = std::env::temp_dir().join(format!("dkt-sources-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("dkt.toml");
        std::fs::write(
            dir.join("dkt.local.toml"),
            "[[source]]\nname = \"soups\"\npath = \"../mine\"\n",
        )
        .unwrap();
        let out = resolve(SITE, &config, &[]).unwrap();
        assert!(out.contains("src = \"../mine/docs/a.md\""), "{out}");
        std::fs::write(
            dir.join("dkt.local.toml"),
            "[[source]]\nname = \"elsewhere\"\npath = \"x\"\n",
        )
        .unwrap();
        assert!(resolve(SITE, &config, &[]).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_name_is_2_characters_or_more_so_that_a_drive_is_not_one() {
        let bad = "[[source]]\nname = \"c\"\npath = \"x\"\n";
        assert!(resolve(bad, Path::new("dkt.toml"), &[]).is_err());
        assert_eq!(
            resolve("[site]\ntitle = \"t\"\n", Path::new("dkt.toml"), &[]).unwrap(),
            "[site]\ntitle = \"t\"\n"
        );
    }
}
