//! The files that the pages cite: a local file that a link, an image, a figure or a sound points at,
//! which is neither a page nor a file of an asset directory.
//!
//! The site serves each one alone, at its path from the folder of the site, below the root of the
//! output.
//! The folder of the site is the `dir` of `[site]`, or the folder of the properties file.
//! A file is written once, whatever the number of pages that cite it.
//! A file is written only when the content that the build keeps cites it.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result, bail};

/// The files that the documents of a build cite, and what stops the build among their citations.
pub struct Cited {
    /// The folder of the properties file.
    root: PathBuf,
    /// The folder of the site, from the root, without a slash at either end. Empty for the root.
    source: String,
    /// The folder of the site on the disk.
    folder: PathBuf,
    /// The start of the address of every cited file.
    base: String,
    /// The documents of the site, served or not, which are never served as files.
    documents: HashSet<String>,
    /// The cited files, by their address below `base`, with their path below the output and on
    /// the disk.
    files: Mutex<BTreeMap<String, (String, PathBuf)>>,
    /// The citations that stop the build, each as `DOCUMENT: why`.
    problems: Mutex<BTreeSet<String>>,
}

/// Percent-encodes a path for an address, every byte but a letter, a digit, `-`, `.`, `_`, `~` and `/`.
fn encode(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Whether a path names a document, which a site reads as a page and never serves as a file.
fn is_document(path: &str) -> bool {
    crate::format::Format::of(None, path).is_ok()
}

impl Cited {
    /// The cited files of a site whose folder is `source`, served below `base`.
    /// `documents` are the paths of the documents of the site from the root.
    pub fn new(root: &Path, source: &str, base: &str, documents: HashSet<String>) -> Cited {
        Cited {
            root: root.to_path_buf(),
            source: source.trim_matches('/').to_string(),
            folder: root.join(source),
            base: base.trim_end_matches('/').to_string(),
            documents,
            files: Mutex::new(BTreeMap::new()),
            problems: Mutex::new(BTreeSet::new()),
        }
    }

    /// The folder of the site, as a message names it.
    fn folder(&self) -> String {
        if self.source.is_empty() {
            "the folder of the properties file".to_string()
        } else {
            self.source.clone()
        }
    }

    /// The path of `rel` below the folder of the site, `None` when it lies outside it.
    fn inside<'a>(&self, rel: &'a str) -> Option<&'a str> {
        if rel.starts_with("../") || rel == ".." {
            return None;
        }
        if self.source.is_empty() {
            return Some(rel);
        }
        rel.strip_prefix(&self.source)?.strip_prefix('/')
    }

    /// Whether the real path of a file lies inside the real folder of the site.
    fn really_inside(&self, path: &Path) -> bool {
        match (fs::canonicalize(path), fs::canonicalize(&self.folder)) {
            (Ok(file), Ok(folder)) => file.starts_with(folder),
            _ => false,
        }
    }

    /// The file on the disk at `rel`, a path from the root, or from `/` for a document that the
    /// properties name by an absolute path.
    fn disk(&self, rel: &str, absolute: bool) -> PathBuf {
        if absolute {
            Path::new("/").join(rel)
        } else {
            self.root.join(rel)
        }
    }

    /// Whether `rel`, a path from the root, is a file that the site serves as a cited file.
    pub fn serves(&self, rel: &str, absolute: bool) -> bool {
        let rel = crate::cmd::lint::rules::decode_path(rel.split('?').next().unwrap_or(rel));
        let path = self.disk(&rel, absolute);
        self.inside(&rel).is_some()
            && !is_document(&rel)
            && !self.documents.contains(&rel)
            && path.is_file()
            && self.really_inside(&path)
    }

    /// The address of `rel`, a path from the root that a document cites, with its query and
    /// `suffix`, its anchor, as written.
    /// `None` for a document, a folder, and a target without an extension that does not exist.
    /// An error says why the citation stops the build: a file that does not exist, or that lies
    /// outside the folder of the site.
    pub fn address(
        &self,
        rel: &str,
        absolute: bool,
        suffix: &str,
    ) -> Result<Option<String>, String> {
        let (path, query) = match rel.split_once('?') {
            Some((path, query)) => (path, format!("?{query}")),
            None => (rel, String::new()),
        };
        let path = crate::cmd::lint::rules::decode_path(path);
        if is_document(&path) || self.documents.contains(&path) {
            return Ok(None);
        }
        let file = self.disk(&path, absolute);
        let outside = || {
            format!(
                "it lies outside {}, the folder of the site: serve its folder with an [[asset]] entry",
                self.folder()
            )
        };
        if !file.exists() {
            // A target without an extension names a page or a folder more often than a file.
            let name = path.rsplit('/').next().unwrap_or(&path);
            return match name.rsplit_once('.') {
                Some((stem, _)) if !stem.is_empty() => match self.inside(&path) {
                    Some(_) => Err("it does not exist".to_string()),
                    None => Err(outside()),
                },
                _ => Ok(None),
            };
        }
        if !file.is_file() {
            return Ok(None);
        }
        let Some(inside) = self.inside(&path) else {
            return Err(outside());
        };
        if !self.really_inside(&file) {
            return Err(format!(
                "it leads outside {}, the folder of the site, through a symbolic link",
                self.folder()
            ));
        }
        let at = encode(inside);
        self.files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(at.clone(), (inside.to_string(), file));
        Ok(Some(format!("{}/{at}{query}{suffix}", self.base)))
    }

    /// Keeps a citation that stops the build, written in the document `from` as `target`.
    pub fn refuse(&self, from: &str, target: &str, why: &str) {
        self.problems
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(format!("{from}: {target}: {why}"));
    }

    /// Stops the build when a citation was refused, with every one of them.
    pub fn check(&self) -> Result<()> {
        let problems = self.problems.lock().unwrap_or_else(|e| e.into_inner());
        if problems.is_empty() {
            return Ok(());
        }
        bail!(
            "the documents cite files that the site cannot serve:\n{}",
            problems.iter().cloned().collect::<Vec<_>>().join("\n")
        )
    }

    /// Writes below `out` the cited files whose address `wanted` holds, each at its address.
    ///
    /// A file of the output with other bytes at the same path stops the build, unless `overwrite`
    /// says that the output holds an earlier build.
    /// `embed` refuses a name that the theme embed never writes.
    pub fn write(
        &self,
        out: &Path,
        wanted: &HashSet<&str>,
        overwrite: bool,
        embed: bool,
    ) -> Result<()> {
        let files = self.files.lock().unwrap_or_else(|e| e.into_inner());
        for (at, (inside, from)) in files.iter().filter(|(at, _)| wanted.contains(at.as_str())) {
            let rel = from.display();
            if embed && inside.split('/').any(super::embed::left_out) {
                bail!(
                    "{rel} is cited by a page, and the theme embed writes no name that starts with _ or . and no index.html"
                );
            }
            let to = out.join(inside);
            if to.exists() && !overwrite {
                let same = fs::read(&to).ok() == fs::read(from).ok();
                if same {
                    continue;
                }
                bail!(
                    "{rel} is cited by a page at /{at}, where the site already writes another file"
                );
            }
            if let Some(dir) = to.parent() {
                fs::create_dir_all(dir)
                    .with_context(|| format!("cannot create {}", dir.display()))?;
            }
            fs::copy(from, &to).with_context(|| format!("cannot copy {rel}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/cited-tests")
            .join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("site/guide/img")).unwrap();
        fs::write(root.join("site/guide/img/a.png"), "a").unwrap();
        fs::write(root.join("site/guide/notes.txt"), "n").unwrap();
        fs::write(root.join("site/guide/page.md"), "# Page\n").unwrap();
        fs::write(root.join("outside.png"), "o").unwrap();
        root
    }

    fn cited(root: &Path) -> Cited {
        let documents = ["site/guide/notes.txt".to_string()].into();
        Cited::new(root, "site", "/s", documents)
    }

    #[test]
    fn a_file_of_the_folder_of_the_site_is_served_at_its_path_from_it() {
        let root = tree("served");
        let c = cited(&root);
        assert_eq!(
            c.address("site/guide/img/a.png", false, "#top"),
            Ok(Some("/s/guide/img/a.png#top".to_string()))
        );
        assert_eq!(
            c.address("site/guide/img/a.png?raw=1", false, ""),
            Ok(Some("/s/guide/img/a.png?raw=1".to_string()))
        );
        assert!(c.serves("site/guide/img/a.png", false));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_document_and_a_folder_are_not_files() {
        let root = tree("documents");
        let c = cited(&root);
        assert_eq!(c.address("site/guide/page.md", false, ""), Ok(None));
        assert_eq!(
            c.address("site/guide/notes.txt", false, ""),
            Ok(None),
            "a document of the site"
        );
        assert_eq!(c.address("site/guide/img", false, ""), Ok(None));
        assert_eq!(c.address("site/guide/missing", false, ""), Ok(None));
        assert!(!c.serves("site/guide/page.md", false));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_that_does_not_exist_or_lies_outside_is_refused() {
        let root = tree("refused");
        let c = cited(&root);
        assert!(
            c.address("site/guide/img/b.png", false, "")
                .unwrap_err()
                .contains("does not exist")
        );
        assert!(
            c.address("outside.png", false, "")
                .unwrap_err()
                .contains("outside site")
        );
        assert!(
            c.address("../up.png", false, "")
                .unwrap_err()
                .contains("outside")
        );
        assert!(!c.serves("outside.png", false));
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_out_of_the_folder_is_refused() {
        let root = tree("link");
        std::os::unix::fs::symlink(root.join("outside.png"), root.join("site/guide/out.png"))
            .unwrap();
        let c = cited(&root);
        assert!(
            c.address("site/guide/out.png", false, "")
                .unwrap_err()
                .contains("symbolic link")
        );
        assert!(!c.serves("site/guide/out.png", false));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_name_is_encoded_in_its_address() {
        let root = tree("encoded");
        fs::write(root.join("site/guide/img/a b(1).png"), "x").unwrap();
        let c = cited(&root);
        assert_eq!(
            c.address("site/guide/img/a%20b(1).png", false, ""),
            Ok(Some("/s/guide/img/a%20b%281%29.png".to_string()))
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_is_written_once_and_only_when_wanted() {
        let root = tree("written");
        fs::write(root.join("site/guide/img/b.png"), "b").unwrap();
        let c = cited(&root);
        c.address("site/guide/img/a.png", false, "").unwrap();
        c.address("site/guide/img/a.png", false, "").unwrap();
        c.address("site/guide/img/b.png", false, "").unwrap();
        let out = root.join("out");
        let wanted: HashSet<&str> = ["guide/img/a.png"].into();
        c.write(&out, &wanted, false, false).unwrap();
        assert_eq!(
            fs::read_to_string(out.join("guide/img/a.png")).unwrap(),
            "a"
        );
        assert!(!out.join("guide/img/b.png").exists());
        c.write(&out, &wanted, false, false).unwrap();
        fs::write(out.join("guide/img/a.png"), "other").unwrap();
        let clash = c.write(&out, &wanted, false, false).unwrap_err();
        assert!(clash.to_string().contains("another file"), "{clash}");
        c.write(&out, &wanted, true, false).unwrap();
        assert_eq!(
            fs::read_to_string(out.join("guide/img/a.png")).unwrap(),
            "a"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
