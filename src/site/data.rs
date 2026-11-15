//! The data of a site, kept in files.
//!
//! Each `.toml` file of the folder `data`, beside the properties file, holds keys of the table `[data]`.
//! The templates read them as `data`, wherever they are written.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};

/// The name of the folder, beside the properties file.
pub const DIR: &str = "data";

/// The keys of the files of `dir`, in the order of their names, each with the file it comes from.
/// A twin in one of the languages `codes` is not a file of its own: the build of its language reads it in place of its file.
fn read(dir: &Path, codes: &[String]) -> Result<Vec<(String, toml::Table)>> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "toml"))
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| super::lang::is_twin(&n.to_string_lossy(), codes))
        })
        .collect();
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let file = super::lang::file(file);
        let body = std::fs::read_to_string(&file)
            .with_context(|| format!("cannot read {}", file.display()))?;
        let table: toml::Table = toml::from_str(&body)
            .with_context(|| format!("cannot read the data in {}", file.display()))?;
        out.push((format!("{DIR}/{name}"), table));
    }
    Ok(out)
}

/// The properties with the keys of the data files added to `[data]`.
fn merge(mut doc: toml::Table, files: Vec<(String, toml::Table)>) -> Result<toml::Table> {
    let mut data = match doc.remove("data") {
        Some(toml::Value::Table(t)) => t,
        Some(_) => bail!("data in the properties is not a table"),
        None => toml::Table::new(),
    };
    let mut origin: BTreeMap<String, String> = data
        .keys()
        .map(|k| (k.clone(), "the properties file".to_string()))
        .collect();
    for (file, table) in files {
        for (key, value) in table {
            if let Some(first) = origin.insert(key.clone(), file.clone()) {
                bail!("the data {key} is in {first} and in {file}");
            }
            data.insert(key, value);
        }
    }
    doc.insert("data".into(), data.into());
    Ok(doc)
}

/// The properties text with the data files added, when the folder lies beside `config`.
pub fn expand(text: String, config: &Path) -> Result<String> {
    let dir = config.with_file_name(DIR);
    if !dir.is_dir() {
        return Ok(text);
    }
    let Ok(doc) = text.parse::<toml::Table>() else {
        return Ok(text);
    };
    let codes = super::lang::declared(&doc);
    let merged = merge(doc, read(&dir, &codes)?)?;
    toml::to_string(&merged).context("cannot write the properties with the data")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, &str)]) -> Vec<(String, toml::Table)> {
        list.iter()
            .map(|(n, t)| (n.to_string(), t.parse().expect("toml")))
            .collect()
    }

    #[test]
    fn the_keys_of_the_files_join_the_data_of_the_properties() {
        let doc: toml::Table = "[data]\nrepo = \"r\"\n".parse().unwrap();
        let merged = merge(
            doc,
            files(&[
                ("a.toml", "[sites.x]\ntitle = \"X\"\n"),
                ("b.toml", "[[components]]\nname = \"c\"\n"),
            ]),
        )
        .unwrap();
        assert_eq!(merged["data"]["repo"].as_str(), Some("r"));
        assert_eq!(merged["data"]["sites"]["x"]["title"].as_str(), Some("X"));
        assert_eq!(merged["data"]["components"][0]["name"].as_str(), Some("c"));
    }

    #[test]
    fn a_key_in_2_places_names_both() {
        let doc: toml::Table = "[data]\nsites = 1\n".parse().unwrap();
        let both = merge(doc, files(&[("a.toml", "sites = 2\n")]))
            .unwrap_err()
            .to_string();
        assert!(both.contains("the properties file and in a.toml"), "{both}");
        let twice = merge(
            toml::Table::new(),
            files(&[("a.toml", "k = 1\n"), ("b.toml", "k = 2\n")]),
        )
        .unwrap_err()
        .to_string();
        assert!(twice.contains("a.toml and in b.toml"), "{twice}");
    }

    #[test]
    fn a_site_without_the_folder_is_read_as_it_was() {
        let text = "[site]\ntitle = \"T\"\n".to_string();
        let out = expand(text.clone(), Path::new("/nonexistent/dkt.toml")).unwrap();
        assert_eq!(out, text);
    }
}
