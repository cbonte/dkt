//! The languages of a site.
//!
//! `languages` of `[site]` lists the codes of the languages, the default one first.
//! A file `NAME.EXT` has a twin `NAME.CODE.EXT` beside it in the language CODE.
//! Only a declared code makes a twin, so a name with 2 dots stays a name.
//!
//! The build of a language reads the twin of a file when it exists, and the file otherwise.
//! The default language is built at the addresses of a site with 1 language.
//! Another language is built below `/CODE/`, at the same paths.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// The language whose twins the readers of files take, none outside the build of a language.
static CURRENT: RwLock<Option<String>> = RwLock::new(None);

/// The language of a site that declares none.
pub const DEFAULT: &str = "en";

/// The words of the interface, by language: the English text, then the text in the language.
const TABLES: [(&str, &str); 2] = [
    ("en", include_str!("../../themes/common/strings/en.toml")),
    ("fr", include_str!("../../themes/common/strings/fr.toml")),
];

/// The twins the readers take until the value is dropped.
pub struct Current(());

impl Drop for Current {
    fn drop(&mut self) {
        if let Ok(mut lang) = CURRENT.write() {
            *lang = None;
        }
    }
}

/// Makes the readers of files take the twins of `code` until the returned value is dropped.
pub fn enter(code: &str) -> Current {
    if let Ok(mut lang) = CURRENT.write() {
        *lang = Some(code.to_string());
    }
    Current(())
}

/// The language whose twins the readers take.
pub fn current() -> Option<String> {
    CURRENT.read().ok().and_then(|l| l.clone())
}

/// The name of the twin of `name` in `code`: the code goes before the last extension.
pub fn twin_name(name: &str, code: &str) -> String {
    let (dir, file) = match name.rsplit_once('/') {
        Some((d, f)) => (format!("{d}/"), f),
        None => (String::new(), name),
    };
    match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{dir}{stem}.{code}.{ext}"),
        _ => format!("{dir}{file}.{code}"),
    }
}

/// The path of the twin of `path` in `code`.
pub fn twin_path(path: &Path, code: &str) -> PathBuf {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| twin_name(&n.to_string_lossy(), code));
    path.with_file_name(name)
}

/// The file the build of the current language reads for `path`: its twin when it exists.
pub fn file(path: PathBuf) -> PathBuf {
    match current() {
        Some(code) => {
            let twin = twin_path(&path, &code);
            if twin.is_file() { twin } else { path }
        }
        None => path,
    }
}

/// Whether `code` reads as the code of a language: 2 or 3 lower case letters, and a region after a hyphen.
fn is_language_code(code: &str) -> bool {
    let (lang, region) = code.split_once('-').unwrap_or((code, "AA"));
    (2..=3).contains(&lang.len())
        && lang.bytes().all(|b| b.is_ascii_lowercase())
        && (2..=4).contains(&region.len())
        && region.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The code of the language of `path` when it is the twin `NAME.CODE.md` of a document `NAME.md` beside it.
pub fn twin_code(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let (stem, ext) = name.rsplit_once('.')?;
    let (base, code) = stem.rsplit_once('.')?;
    (!base.is_empty()
        && is_language_code(code)
        && path.with_file_name(format!("{base}.{ext}")).is_file())
    .then(|| code.to_string())
}

/// Whether the file name `name` is the twin of another file in one of `codes`.
pub fn is_twin(name: &str, codes: &[String]) -> bool {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    stem.rsplit_once('.')
        .is_some_and(|(before, code)| !before.is_empty() && codes.iter().any(|c| c == code))
}

/// The codes that the properties declare, the default one first. Empty for a site with 1 language.
pub fn declared(doc: &toml::Table) -> Vec<String> {
    doc.get("site")
        .and_then(|s| s.get("languages"))
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The codes of the languages other than the default one.
pub fn others(codes: &[String]) -> &[String] {
    codes.get(1..).unwrap_or_default()
}

/// The words of the interface in `code`, by their English text. Empty for English.
pub fn strings(code: &str) -> BTreeMap<String, String> {
    TABLES
        .iter()
        .find(|(c, _)| *c == code)
        .and_then(|(_, text)| toml::from_str::<BTreeMap<String, String>>(text).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, _)| k != "language")
        .collect()
}

/// The name of the language `code`, written in that language, or the code when dkt has no table for it.
pub fn name(code: &str) -> String {
    TABLES
        .iter()
        .find(|(c, _)| *c == code)
        .and_then(|(_, text)| toml::from_str::<BTreeMap<String, String>>(text).ok())
        .and_then(|t| t.get("language").cloned())
        .unwrap_or_else(|| code.to_string())
}

/// The table of the words in `code` as a JSON object, for the scripts of a page. Empty for English.
pub fn strings_json(code: &str) -> String {
    let table = strings(code);
    if table.is_empty() {
        return String::new();
    }
    let mut json = String::from("{");
    for (i, (key, value)) in table.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        crate::search::quote(key, &mut json);
        json.push(':');
        crate::search::quote(value, &mut json);
    }
    json.push('}');
    // A `</` would close the script that holds the table.
    json.replace("</", "<\\/")
}

/// The page with the table of the words of its language, which the scripts read.
pub fn with_strings(html: &str, json: &str) -> String {
    if json.is_empty() {
        return html.to_string();
    }
    let tag = format!("<script type=\"application/json\" id=\"dkt-strings\">{json}</script>\n");
    let mut out = html.to_string();
    let at = out.find("</head>").unwrap_or(0);
    out.insert_str(at, &tag);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_goes_before_the_last_extension() {
        assert_eq!(twin_name("docs/a.md", "fr"), "docs/a.fr.md");
        assert_eq!(twin_name("fig.svg", "fr"), "fig.fr.svg");
        assert_eq!(twin_name("narration/x-1.mp3", "fr"), "narration/x-1.fr.mp3");
        assert_eq!(twin_name("Makefile", "fr"), "Makefile.fr");
        assert_eq!(
            twin_path(Path::new("d/index.html"), "fr"),
            PathBuf::from("d/index.fr.html")
        );
    }

    #[test]
    fn only_a_declared_code_makes_a_twin() {
        let codes = vec!["en".to_string(), "fr".to_string()];
        assert!(is_twin("a.fr.md", &codes));
        assert!(!is_twin("a.md", &codes));
        assert!(!is_twin("v1.2.md", &codes));
        assert!(!is_twin(".fr.md", &codes));
        assert!(!is_twin("a.de.md", &codes));
    }

    #[test]
    fn french_is_provided_and_english_is_the_text_itself() {
        assert!(strings("en").is_empty());
        assert_eq!(strings_json("en"), "");
        assert_eq!(name("fr"), "Français");
        assert_eq!(name("en"), "English");
        assert_eq!(name("xx"), "xx");
        let fr = strings("fr");
        assert_eq!(fr.get("Next").map(String::as_str), Some("Suivant"));
        assert!(!fr.contains_key("language"));
        assert!(strings_json("fr").starts_with('{'));
    }

    #[test]
    fn the_table_goes_at_the_end_of_the_head() {
        let page = with_strings(
            "<html><head><title>T</title></head></html>",
            "{\"a\":\"b\"}",
        );
        assert_eq!(
            page,
            "<html><head><title>T</title><script type=\"application/json\" id=\"dkt-strings\">{\"a\":\"b\"}</script>\n</head></html>"
        );
        assert_eq!(with_strings("<p>x</p>", ""), "<p>x</p>");
    }
}
