//! Where a link of a document goes once the documents are pages of a site.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::cited::Cited;

/// Normalizes a relative path, `None` when it climbs out of the root.
pub fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// [`normalize`] for a path that may lie outside the folder of the site: a `..` that nothing precedes stays at the
/// start of the path, as for a tree of sources that is declared beside the site.
pub fn normalize_outside(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// The documents the site serves and its asset directories.
pub struct LinkMap {
    root: PathBuf,
    served: HashMap<String, String>,
    assets: Vec<Served>,
    mirrors: Vec<Mirrored>,
    /// The documents whose page is removed at build, by their path from the root.
    removed: HashSet<String>,
    /// The files that the documents cite and that the site serves alone.
    cited: Option<Arc<Cited>>,
}

/// An address that the documents write for a file of the tree: its start, and the directory that
/// holds the files behind it.
pub struct Mirrored {
    pub url: String,
    pub src: String,
    pub exclude: Vec<String>,
}

/// An asset directory: where it is in the tree, where it is served and what it leaves out.
pub struct Served {
    /// The path of the directory, without a slash at either end, as the paths of the documents are written.
    pub src: String,
    pub url: String,
    pub exclude: Vec<String>,
    /// The directory on the disk.
    pub dir: PathBuf,
}

impl Served {
    /// The path inside the directory, when `rel` is a file that the directory serves.
    fn serves<'a>(&self, rel: &'a str) -> Option<&'a str> {
        let inside = self.holds(rel)?;
        (!crate::site::exclude::is_excluded(&self.exclude, inside)).then_some(inside)
    }

    /// The path inside the directory, when `rel` lies in it, left out or not.
    fn holds<'a>(&self, rel: &'a str) -> Option<&'a str> {
        rel.strip_prefix(&format!("{}/", self.src))
    }

    /// The file on the disk that the directory serves at `url`, when there is one.
    fn file_at(&self, url: &str) -> Option<PathBuf> {
        let inside = url
            .strip_prefix(self.url.trim_end_matches('/'))?
            .strip_prefix('/')?;
        let inside = crate::cmd::lint::rules::decode_path(inside);
        let file = self.dir.join(&inside);
        (file.is_file() && !crate::site::exclude::is_excluded(&self.exclude, &inside))
            .then_some(file)
    }
}

impl LinkMap {
    pub fn new(
        root: &Path,
        served: HashMap<String, String>,
        assets: Vec<Served>,
        mirrors: Vec<Mirrored>,
    ) -> LinkMap {
        LinkMap {
            root: root.to_path_buf(),
            served,
            assets,
            mirrors,
            removed: HashSet::new(),
            cited: None,
        }
    }

    /// The same map, which serves the files that the documents cite.
    pub fn with_cited(mut self, cited: Arc<Cited>) -> LinkMap {
        self.cited = Some(cited);
        self
    }

    /// The same map, which knows the documents whose page is removed at build.
    pub fn with_removed(mut self, removed: HashSet<String>) -> LinkMap {
        self.removed = removed;
        self
    }

    /// Whether `target`, written in the document `from`, is a document whose page is removed.
    pub fn removed(&self, from: &str, target: &str) -> bool {
        !self.removed.is_empty()
            && self
                .locate(from, target)
                .is_some_and(|(rel, _)| self.removed.contains(&rel))
    }

    /// The path and the anchor of an address that starts like one of the mirrors.
    fn mirrored(&self, target: &str) -> Option<(String, String)> {
        let (rest, mirror) = self
            .mirrors
            .iter()
            .find_map(|m| target.strip_prefix(&m.url).map(|rest| (rest, m)))?;
        let (path, frag) = match rest.split_once('#') {
            Some((p, f)) => (p, format!("#{f}")),
            None => (rest, String::new()),
        };
        let path = path.split('?').next().unwrap_or(path);
        if crate::site::exclude::is_excluded(&mirror.exclude, path) {
            return None;
        }
        Some((normalize(&format!("{}/{path}", mirror.src))?, frag))
    }

    /// The path of an address of a mirror that the site does not serve, the file existing or not.
    pub fn unserved_mirror(&self, target: &str) -> Option<String> {
        let (rel, _) = self.mirrored(target)?;
        if self.served.contains_key(&rel) || self.assets.iter().any(|a| a.serves(&rel).is_some()) {
            return None;
        }
        Some(rel)
    }

    /// Whether `rel` is a file of the tree.
    pub fn exists(&self, rel: &str) -> bool {
        self.root.join(rel).exists()
    }

    /// The path of `target`, written in the document `from`, from the root of the documents, and
    /// its anchor. `None` for an address and an anchor in the same document.
    fn locate(&self, from: &str, target: &str) -> Option<(String, String)> {
        if let Some(found) = self.mirrored(target) {
            return Some(found);
        }
        if target.starts_with('#') || target.starts_with('/') || target.contains("://") {
            return None;
        }
        if target.starts_with("mailto:") || target.starts_with("tel:") {
            return None;
        }
        let (path, frag) = match target.split_once('#') {
            Some((p, f)) => (p, format!("#{f}")),
            None => (target, String::new()),
        };
        if path.is_empty() {
            return None;
        }
        let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
        let joined = format!("{dir}/{path}");
        // A path that climbs out of the root keeps its `..` at the start.
        // No page and no asset directory serves such a path.
        Some((normalize_outside(&joined), frag))
    }

    /// Where `target`, written in the document `from`, goes on the site. `None` leaves it as
    /// written: an address, an anchor in the same document, a target that the site does not serve.
    /// A citation of a file that the site cannot serve is kept, and stops the build after the pages.
    pub fn resolve(&self, from: &str, target: &str) -> Option<String> {
        match self.address(from, target) {
            Ok(found) => found,
            Err(why) => {
                if let Some(cited) = &self.cited {
                    cited.refuse(from, target, &why);
                }
                None
            }
        }
    }

    /// [`LinkMap::resolve`], with the reason why a cited file cannot be served.
    pub fn address(&self, from: &str, target: &str) -> Result<Option<String>, String> {
        let Some((rel, frag)) = self.locate(from, target) else {
            return Ok(None);
        };
        if let Some(url) = self.served.get(&rel) {
            return Ok(Some(format!("{url}{frag}")));
        }
        // The build of a language serves the twin of a file when it exists.
        let rel = match crate::site::lang::current() {
            Some(code) => {
                let twin = crate::site::lang::twin_name(&rel, &code);
                if self.root.join(&twin).is_file() {
                    twin
                } else {
                    rel
                }
            }
            None => rel,
        };
        for asset in &self.assets {
            if let Some(rest) = asset.serves(&rel) {
                return Ok(Some(format!(
                    "{}/{rest}{frag}",
                    asset.url.trim_end_matches('/')
                )));
            }
        }
        // An address of a mirror and a file that an asset directory leaves out are not cited files.
        let Some(cited) = &self.cited else {
            return Ok(None);
        };
        if self.mirrored(target).is_some() || self.assets.iter().any(|a| a.holds(&rel).is_some()) {
            return Ok(None);
        }
        let Some(url) = cited.address(&rel, from.starts_with('/'), &frag)? else {
            return Ok(None);
        };
        let at = url.split(['?', '#']).next().unwrap_or_default();
        if let Some(other) = self.assets.iter().find_map(|a| a.file_at(at)) {
            return Err(format!(
                "it would be served at {at}, where an [[asset]] entry serves {}",
                other.display()
            ));
        }
        Ok(Some(url))
    }

    /// The path of `target` when it exists but the site serves neither it nor a directory that
    /// holds it, so that a link to it would leave the site.
    pub fn unserved(&self, from: &str, target: &str) -> Option<String> {
        let (rel, _) = self.locate(from, target)?;
        if self.served.contains_key(&rel) || self.assets.iter().any(|a| a.serves(&rel).is_some()) {
            return None;
        }
        // A file that the site serves as a cited file is served.
        let in_asset = self.assets.iter().any(|a| a.holds(&rel).is_some());
        if !in_asset
            && self
                .cited
                .as_ref()
                .is_some_and(|c| c.serves(&rel, from.starts_with('/')))
        {
            return None;
        }
        self.root.join(&rel).exists().then_some(rel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> LinkMap {
        let mut served = HashMap::new();
        served.insert(
            "docs/guides/using.md".to_string(),
            "/s/guides/using/".to_string(),
        );
        served.insert("README.md".to_string(), "/s/tour/".to_string());
        LinkMap::new(
            Path::new("/nonexistent"),
            served,
            vec![Served {
                src: "docs/img".to_string(),
                url: "/s/img".to_string(),
                exclude: Vec::new(),
                dir: PathBuf::from("/nonexistent/docs/img"),
            }],
            vec![Mirrored {
                url: "https://h.io/o/r/blob/main/".to_string(),
                src: "r".to_string(),
                exclude: vec!["docs/kept.md".to_string()],
            }],
        )
    }

    #[test]
    fn a_served_document_becomes_its_page() {
        let m = map();
        assert_eq!(
            m.resolve("docs/guides/models.md", "using.md#start")
                .as_deref(),
            Some("/s/guides/using/#start")
        );
        assert_eq!(
            m.resolve("docs/guides/x.md", "../../README.md").as_deref(),
            Some("/s/tour/")
        );
    }

    #[test]
    fn an_asset_directory_is_served_under_its_address() {
        assert_eq!(
            map().resolve("docs/guides/x.md", "../img/a.png").as_deref(),
            Some("/s/img/a.png")
        );
    }

    #[test]
    fn what_is_left_alone() {
        let m = map();
        for t in [
            "#here",
            "https://a.b/c",
            "/abs",
            "mailto:a@b.c",
            "missing.md",
            "../../../out.md",
        ] {
            assert_eq!(m.resolve("docs/guides/x.md", t), None, "{t}");
        }
    }

    #[test]
    fn an_address_of_a_mirror_becomes_the_page_it_names() {
        let mut m = map();
        m.served
            .insert("r/docs/a.md".to_string(), "/s/r/a/".to_string());
        assert_eq!(
            m.resolve("docs/x.md", "https://h.io/o/r/blob/main/docs/a.md#top")
                .as_deref(),
            Some("/s/r/a/#top")
        );
        assert_eq!(
            m.unserved_mirror("https://h.io/o/r/blob/main/docs/a.md#top"),
            None
        );
        assert_eq!(
            m.unserved_mirror("https://h.io/o/r/blob/main/docs/missing.md")
                .as_deref(),
            Some("r/docs/missing.md")
        );
        assert_eq!(
            m.unserved_mirror("https://h.io/o/r/blob/main/docs/kept.md"),
            None,
            "a file that stays at its address is not checked"
        );
        assert_eq!(
            m.resolve("docs/x.md", "https://h.io/o/r/blob/main/docs/kept.md"),
            None
        );
        assert_eq!(m.unserved_mirror("https://other.io/a.md"), None);
        assert_eq!(m.resolve("docs/x.md", "https://other.io/a.md"), None);
    }

    #[test]
    fn a_file_that_exists_and_is_not_served_is_unserved() {
        let dir = std::env::temp_dir().join(format!("dkt-links-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/main.rs"), "").unwrap();
        std::fs::write(dir.join("README.md"), "").unwrap();
        let mut served = HashMap::new();
        served.insert("README.md".to_string(), "/s/".to_string());
        let m = LinkMap::new(
            &dir,
            served,
            vec![Served {
                src: "img".to_string(),
                url: "/s/img".to_string(),
                exclude: vec!["*.tmp".to_string()],
                dir: dir.join("img"),
            }],
            Vec::new(),
        );
        std::fs::create_dir_all(dir.join("img")).unwrap();
        std::fs::write(dir.join("img/a.tmp"), "").unwrap();
        assert_eq!(
            m.unserved("docs/a.md", "../img/a.tmp").as_deref(),
            Some("img/a.tmp"),
            "a file the directory leaves out is not served"
        );
        assert_eq!(
            m.unserved("docs/a.md", "../src/main.rs#L3").as_deref(),
            Some("src/main.rs")
        );
        assert_eq!(m.unserved("docs/a.md", "../README.md"), None);
        assert_eq!(m.unserved("docs/a.md", "../missing.rs"), None);
        assert_eq!(m.unserved("docs/a.md", "https://a.b/c"), None);
        assert_eq!(m.unserved("docs/a.md", "#here"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_no_page_and_no_asset_serves_is_a_cited_file() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/links-cited");
        let _ = std::fs::remove_dir_all(&dir);
        for file in [
            "docs/img/a.png",
            "docs/img/a.psd",
            "docs/guides/shot.png",
            "out.png",
        ] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), "x").unwrap();
        }
        let cited = Arc::new(Cited::new(&dir, "docs", "/s", HashSet::new()));
        let m = LinkMap::new(
            &dir,
            HashMap::new(),
            vec![Served {
                src: "docs/img".to_string(),
                url: "/s/img".to_string(),
                exclude: vec!["*.psd".to_string()],
                dir: dir.join("docs/img"),
            }],
            vec![Mirrored {
                url: "https://h.io/o/r/blob/main/".to_string(),
                src: "docs".to_string(),
                exclude: Vec::new(),
            }],
        )
        .with_cited(cited.clone());
        assert_eq!(
            m.resolve("docs/guides/x.md", "shot.png").as_deref(),
            Some("/s/guides/shot.png")
        );
        assert_eq!(
            m.resolve("docs/guides/x.md", "../img/a.png").as_deref(),
            Some("/s/img/a.png"),
            "an asset directory serves its own files"
        );
        assert_eq!(
            m.resolve("docs/guides/x.md", "../img/a.psd"),
            None,
            "a file that an asset directory leaves out stays as written"
        );
        assert_eq!(
            m.resolve("docs/x.md", "https://h.io/o/r/blob/main/guides/shot.png"),
            None,
            "an address is not a file"
        );
        assert!(cited.check().is_ok());
        assert_eq!(m.resolve("docs/guides/x.md", "../../out.png"), None);
        assert_eq!(m.resolve("docs/guides/x.md", "../../../up.png"), None);
        let refused = cited.check().unwrap_err().to_string();
        assert!(
            refused.contains("docs/guides/x.md: ../../out.png: it lies outside docs"),
            "{refused}"
        );
        assert!(
            refused.contains("docs/guides/x.md: ../../../up.png: it lies outside docs"),
            "{refused}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
