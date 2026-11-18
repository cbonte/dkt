//! `narration.lock`, beside the properties file: what made each clip that dkt recorded.
//!
//! ```toml
//! version = 1
//!
//! [[clip]]
//! path = "docs/site/02-bread/narration/dough-3-2.mp3"
//! input = "sha256:4f1c..."
//! file = "sha256:9ab0..."
//! ```
//!
//! `input` is the hash of the spoken text, the language, the voice, the format, the engine and its
//! model or its command.
//! `file` is the hash of the bytes of the clip.
//! The address of the server is not part of `input`.
//! 2 machines with 2 servers share the lock.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::config::Settings;
use super::text::sha256_hex;

/// The name of the lock file.
pub const FILE: &str = "narration.lock";

/// The version of the lock that this build reads and writes.
const VERSION: u32 = 1;

/// A clip that dkt recorded.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The path of the clip from the folder of the properties file.
    pub path: String,
    pub input: String,
    pub file: String,
}

/// The lock of a site.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub version: u32,
    #[serde(default)]
    pub clip: Vec<Entry>,
}

impl Lock {
    /// The path of the lock of the site whose properties lie in `root`.
    pub fn path(root: &Path) -> PathBuf {
        root.join(FILE)
    }

    /// The lock of the site whose properties lie in `root`, empty when there is none.
    pub fn read(root: &Path) -> Result<Lock> {
        let path = Lock::path(root);
        if !path.is_file() {
            return Ok(Lock {
                version: VERSION,
                clip: Vec::new(),
            });
        }
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        let lock: Lock =
            toml::from_str(&text).with_context(|| format!("cannot read {}", path.display()))?;
        if lock.version != VERSION {
            bail!(
                "{} has the version {}, and this dkt reads the version {VERSION}",
                path.display(),
                lock.version
            );
        }
        Ok(lock)
    }

    /// Writes the lock, its clips sorted by path.
    pub fn write(&mut self, root: &Path) -> Result<()> {
        self.version = VERSION;
        self.clip.sort_by(|a, b| a.path.cmp(&b.path));
        let text = toml::to_string(self).context("cannot write the lock")?;
        let path = Lock::path(root);
        std::fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))
    }

    /// The entry of the clip at `path`.
    pub fn get(&self, path: &str) -> Option<&Entry> {
        self.clip.iter().find(|e| e.path == path)
    }

    /// Writes the entry of a clip, in place of the one at its path.
    pub fn set(&mut self, entry: Entry) {
        self.remove(&entry.path);
        self.clip.push(entry);
    }

    pub fn remove(&mut self, path: &str) {
        self.clip.retain(|e| e.path != path);
    }
}

/// The hash of what makes a clip: its text, its language, its voice, the format and the engine.
pub fn input(settings: &Settings, text: &str, language: &str) -> String {
    let voice = settings.voices.get(language).map_or("", String::as_str);
    let (engine, maker) = settings.maker();
    let fields = serde_json::json!([text, language, voice, settings.format.name(), engine, maker]);
    format!("sha256:{}", sha256_hex(fields.to_string().as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(voice: &str) -> Settings {
        toml::from_str(&format!(
            "engine = \"http\"\nurl = \"http://a/v1\"\nmodel = \"m\"\n[voices]\nen = \"{voice}\"\n"
        ))
        .unwrap()
    }

    #[test]
    fn the_input_changes_with_the_text_the_voice_and_the_model_and_not_with_the_url() {
        let a = settings("v1");
        let base = input(&a, "Hello.", "en");
        assert!(base.starts_with("sha256:"));
        assert_ne!(base, input(&a, "Hello!", "en"));
        assert_ne!(base, input(&settings("v2"), "Hello.", "en"));
        assert_ne!(base, input(&a, "Hello.", "fr"));
        let mut b = settings("v1");
        b.url = Some("http://other/v1".into());
        assert_eq!(base, input(&b, "Hello.", "en"));
        b.model = Some("n".into());
        assert_ne!(base, input(&b, "Hello.", "en"));
    }

    #[test]
    fn the_lock_is_written_sorted_and_read_back() {
        let dir = std::env::temp_dir().join(format!("dkt-narration-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut lock = Lock::read(&dir).unwrap();
        assert!(lock.clip.is_empty());
        for path in ["b.mp3", "a.mp3"] {
            lock.set(Entry {
                path: path.into(),
                input: "sha256:1".into(),
                file: "sha256:2".into(),
            });
        }
        lock.write(&dir).unwrap();
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.starts_with("version = 1\n"), "{text}");
        assert!(text.find("a.mp3").unwrap() < text.find("b.mp3").unwrap());
        let back = Lock::read(&dir).unwrap();
        assert_eq!(back.clip.len(), 2);
        assert_eq!(back.get("a.mp3").unwrap().file, "sha256:2");
        std::fs::write(dir.join(FILE), "version = 2\n").unwrap();
        assert!(Lock::read(&dir).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
