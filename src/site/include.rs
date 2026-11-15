//! The properties of a site, split in files.
//!
//! The key `include` of the properties file lists names, such as `components/bread`.
//! The file `NAME.toml` beside the properties file adds its tables to the site's.

use std::path::Path;

use anyhow::{Context, Result, bail};

/// The key of the properties file that lists the names.
const KEY: &str = "include";

/// The names that a properties table includes, in the order they are written.
pub fn names(doc: &toml::Table) -> Vec<String> {
    doc.get(KEY)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

fn tables(list: &[toml::Value]) -> bool {
    !list.is_empty() && list.iter().all(toml::Value::is_table)
}

/// `from` added to `into`: tables join key by key, lists of tables are extended, and a key that
/// both give otherwise is a mistake that names `path`.
fn join(into: &mut toml::Table, from: toml::Table, path: &str, file: &str) -> Result<()> {
    for (key, value) in from {
        let here = format!("{path}{key}");
        match (into.get_mut(&key), value) {
            (None, value) => {
                into.insert(key, value);
            }
            (Some(toml::Value::Table(a)), toml::Value::Table(b)) => {
                join(a, b, &format!("{here}."), file)?;
            }
            (Some(toml::Value::Array(a)), toml::Value::Array(b)) if tables(a) && tables(&b) => {
                a.extend(b);
            }
            (Some(_), _) => bail!("{file} gives {here}, which the site has already"),
        }
    }
    Ok(())
}

/// The properties with the tables of each included file added.
fn merge(mut doc: toml::Table, files: Vec<(String, toml::Table)>) -> Result<toml::Table> {
    for (file, table) in files {
        if table.contains_key(KEY) {
            bail!("{file} includes files, and an included file cannot");
        }
        join(&mut doc, table, "", &file)?;
        let mut names = Vec::new();
        for section in doc
            .get("section")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            let name = section
                .get("name")
                .and_then(toml::Value::as_str)
                .unwrap_or("");
            if names.contains(&name) {
                bail!("{file} declares the section {name}, which the site has already");
            }
            names.push(name);
        }
    }
    Ok(doc)
}

/// The properties text with the included files added.
pub fn expand(text: String, config: &Path) -> Result<String> {
    let Ok(doc) = text.parse::<toml::Table>() else {
        return Ok(text);
    };
    let listed = names(&doc);
    if listed.is_empty() {
        return Ok(text);
    }
    let mut files = Vec::new();
    for name in listed {
        let toml = config.with_file_name(format!("{name}.toml"));
        if !toml.is_file() {
            bail!("include {name}: {name}.toml does not exist");
        }
        let toml = super::lang::file(toml);
        let body = std::fs::read_to_string(&toml)
            .with_context(|| format!("cannot read {}", toml.display()))?;
        let table: toml::Table = toml::from_str(&body)
            .with_context(|| format!("cannot read the properties in {}", toml.display()))?;
        files.push((format!("{name}.toml"), table));
    }
    let merged = merge(doc, files)?;
    toml::to_string(&merged).context("cannot write the properties with the included files")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> toml::Table {
        text.parse().expect("toml")
    }

    fn files(list: &[(&str, &str)]) -> Vec<(String, toml::Table)> {
        list.iter()
            .map(|(n, t)| (n.to_string(), table(t)))
            .collect()
    }

    #[test]
    fn the_tables_of_the_files_join_the_site() {
        let doc =
            table("include = [\"a\", \"b\"]\n\n[site]\ntitle = \"T\"\n\n[[asset]]\nsrc = \"x\"\n");
        let merged = merge(
            doc,
            files(&[
                (
                    "a.toml",
                    "[[asset]]\nsrc = \"y\"\n\n[data.sites.a]\nt = 1\n\n[[data.cards]]\nn = 1\n",
                ),
                ("b.toml", "[data.sites.b]\nt = 2\n\n[[data.cards]]\nn = 2\n"),
            ]),
        )
        .unwrap();
        assert_eq!(merged["asset"].as_array().unwrap().len(), 2);
        assert_eq!(merged["data"]["sites"]["b"]["t"].as_integer(), Some(2));
        let cards = merged["data"]["cards"].as_array().unwrap();
        assert_eq!(cards[1]["n"].as_integer(), Some(2));
    }

    #[test]
    fn a_key_given_twice_names_the_file() {
        let doc = table("[site]\ntitle = \"T\"\n");
        let e = merge(doc, files(&[("a.toml", "[site]\ntitle = \"U\"\n")]))
            .unwrap_err()
            .to_string();
        assert!(e.contains("a.toml gives site.title"), "{e}");
    }

    #[test]
    fn a_section_in_2_files_names_the_second() {
        let doc = table("[[section]]\nname = \"s\"\n");
        let e = merge(doc, files(&[("a.toml", "[[section]]\nname = \"s\"\n")]))
            .unwrap_err()
            .to_string();
        assert!(e.contains("a.toml declares the section s"), "{e}");
    }

    #[test]
    fn an_included_file_cannot_include() {
        let e = merge(
            toml::Table::new(),
            files(&[("a.toml", "include = [\"b\"]\n")]),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("a.toml includes files"), "{e}");
    }

    #[test]
    fn a_name_without_a_file_is_a_mistake() {
        let text = "include = [\"nowhere\"]\n".to_string();
        let e = expand(text, Path::new("/nonexistent/dkt.toml"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("nowhere.toml does not exist"), "{e}");
    }

    #[test]
    fn a_site_without_the_key_is_read_as_it_was() {
        let text = "[site]\ntitle = \"T\"\n".to_string();
        let out = expand(text.clone(), Path::new("/nonexistent/dkt.toml")).unwrap();
        assert_eq!(out, text);
    }
}
