//! `dkt narration record`: the plan that brings the clips of a site up to date, and its run.
//!
//! A clip that is missing or stale is recorded.
//! A clip whose input matches the lock entry of another path takes the file of that path, without a
//! request to the engine.
//! An edited clip is left as it is, unless the run is forced.
//! A file of the lock that no page names any more is deleted with its entry, when it is still the
//! file that dkt recorded.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::clips::{Clip, Site, State};
use super::engine::{Job, Speaker};
use super::lock::Entry;
use super::text::{file_hash, sha256_hex};

/// What a run is asked to do.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The patterns of the pages whose clips are recorded, all pages when empty.
    pub only: Vec<String>,
    /// Prints the plan and changes nothing.
    pub dry_run: bool,
    /// Writes the edited clips again.
    pub force: bool,
    /// The file whose first line is the token of the speech server.
    pub token_file: Option<PathBuf>,
}

/// A step of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Asks the engine for the clip.
    Record(Clip),
    /// Gives the clip the file of another path, recorded from the same input.
    Move { from: String, clip: Clip },
    /// Deletes a file that no page names any more, and its entry.
    Delete(String),
    /// Leaves a clip that differs from the file dkt recorded.
    Leave(Clip),
}

/// Whether a page is named by one of the patterns: a path, or a path with a single `*`.
fn covered(only: &[String], page: &str) -> bool {
    only.is_empty() || only.iter().any(|p| crate::site::names(p, page))
}

/// The steps that bring the clips of the site up to date.
pub fn plan(site: &Site, clips: &[Clip], opts: &Options) -> Vec<Step> {
    let named: BTreeSet<&str> = clips
        .iter()
        .filter(|c| c.derived())
        .map(|c| c.path.as_str())
        .collect();
    // The paths that still hold the file recorded for their entry, by input.
    let mut sources: BTreeMap<&str, &str> = BTreeMap::new();
    for entry in &site.lock.clip {
        let full = site.root.join(&entry.path);
        if file_hash(&full).ok().as_deref() == Some(entry.file.as_str()) {
            sources.entry(entry.input.as_str()).or_insert(&entry.path);
        }
    }
    let mut steps = Vec::new();
    let mut seen = BTreeSet::new();
    for clip in clips
        .iter()
        .filter(|c| c.derived() && covered(&opts.only, &c.page))
    {
        if !seen.insert(clip.path.as_str()) {
            continue;
        }
        let wanted = match clip.state {
            State::Missing | State::Stale => true,
            State::Edited => opts.force,
            State::Fresh | State::Supplied => false,
        };
        if !wanted {
            if clip.state == State::Edited {
                steps.push(Step::Leave(clip.clone()));
            }
            continue;
        }
        let from = clip
            .input
            .as_deref()
            .and_then(|input| sources.get(input))
            .filter(|from| **from != clip.path);
        steps.push(match from {
            Some(from) => Step::Move {
                from: from.to_string(),
                clip: clip.clone(),
            },
            None => Step::Record(clip.clone()),
        });
    }
    if opts.only.is_empty() {
        for entry in &site.lock.clip {
            if !named.contains(entry.path.as_str()) {
                steps.push(Step::Delete(entry.path.clone()));
            }
        }
    }
    steps
}

/// What a run did.
#[derive(Debug, Default)]
pub struct Summary {
    pub recorded: usize,
    pub moved: usize,
    pub deleted: usize,
    pub left: usize,
    pub failed: usize,
}

/// Writes `bytes` to `path` through a hidden file beside it, and the clip is never half written.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let part = path.with_file_name(format!(".{name}.part"));
    std::fs::write(&part, bytes).with_context(|| format!("cannot write {}", part.display()))?;
    std::fs::rename(&part, path).with_context(|| format!("cannot write {}", path.display()))
}

/// Stops when a language of the site has no voice.
fn check_voices(site: &Site) -> Result<()> {
    for code in &site.languages {
        if !site.settings.voices.contains_key(code) {
            bail!("the language {code} has no voice in [narration.voices]");
        }
    }
    Ok(())
}

/// Brings the clips of the site that `config` describes up to date, and prints each step.
/// `say` receives each line that a run prints.
pub fn run(config: &Path, opts: &Options, say: &mut dyn FnMut(&str)) -> Result<Summary> {
    let mut site = Site::read(config)?;
    check_voices(&site)?;
    let clips = site.clips();
    let steps = plan(&site, &clips, opts);
    let records = steps.iter().any(|s| matches!(s, Step::Record(_)));
    let speaker = if records && !opts.dry_run {
        Some(Speaker::new(&site.settings, opts.token_file.clone())?)
    } else {
        if records {
            site.settings.check_engine()?;
        }
        None
    };
    let mut summary = Summary::default();
    // The clips that keep their file, which a move copies.
    let kept: BTreeSet<&str> = clips
        .iter()
        .filter(|c| c.state == State::Fresh)
        .map(|c| c.path.as_str())
        .collect();
    for step in &steps {
        match step {
            Step::Record(clip) => say(&format!("record {}", clip.path)),
            Step::Move { from, clip } if kept.contains(from.as_str()) => {
                say(&format!("copy {from} to {}", clip.path))
            }
            Step::Move { from, clip } => say(&format!("move {from} to {}", clip.path)),
            Step::Delete(path) => say(&format!("delete {path}")),
            Step::Leave(clip) => say(&format!(
                "leave {}: it is not the file that dkt recorded, --force records it again",
                clip.path
            )),
        }
    }
    if opts.dry_run {
        return Ok(summary);
    }
    let root = site.root.clone();
    // Each file that a move takes is read before any clip is written.
    // A chain of moves reads each file as it was.
    let mut taken: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for step in &steps {
        if let Step::Move { from, .. } = step {
            let bytes =
                std::fs::read(root.join(from)).with_context(|| format!("cannot read {from}"))?;
            taken.insert(from.clone(), bytes);
        }
    }
    for step in &steps {
        match step {
            Step::Move { from, clip } => {
                let bytes = &taken[from];
                write_whole(&root.join(&clip.path), bytes)?;
                site.lock.set(Entry {
                    path: clip.path.clone(),
                    input: clip.input.clone().unwrap_or_default(),
                    file: format!("sha256:{}", sha256_hex(bytes)),
                });
                site.lock.write(&root)?;
                summary.moved += 1;
            }
            Step::Leave(_) => summary.left += 1,
            Step::Record(_) | Step::Delete(_) => {}
        }
    }
    if let Some(speaker) = &speaker {
        for step in &steps {
            let Step::Record(clip) = step else {
                continue;
            };
            let job = Job {
                text: clip.text.as_deref().unwrap_or_default(),
                language: &clip.language,
                voice: clip.voice.as_deref().unwrap_or_default(),
                page: &clip.page,
                clip: &clip.path,
            };
            match speaker.record(&root, &job) {
                Ok(()) => {
                    site.lock.set(Entry {
                        path: clip.path.clone(),
                        input: clip.input.clone().unwrap_or_default(),
                        file: file_hash(&root.join(&clip.path))?,
                    });
                    site.lock.write(&root)?;
                    summary.recorded += 1;
                }
                Err(e) => {
                    say(&format!("failed {}: {e:#}", clip.path));
                    summary.failed += 1;
                }
            }
        }
    }
    for step in &steps {
        let Step::Delete(path) = step else {
            continue;
        };
        let full = root.join(path);
        let recorded = site.lock.get(path).map(|e| e.file.clone());
        if full.is_file() && file_hash(&full).ok() == recorded {
            std::fs::remove_file(&full).with_context(|| format!("cannot delete {path}"))?;
            summary.deleted += 1;
        } else if full.is_file() {
            say(&format!(
                "keep {path}: it is not the file that dkt recorded, and its entry goes"
            ));
        }
        site.lock.remove(path);
    }
    site.lock.write(&root)?;
    if summary.failed > 0 {
        bail!("{} clips were not recorded", summary.failed);
    }
    Ok(summary)
}

/// Every clip of the site that `config` describes, as JSON.
pub fn list(config: &Path) -> Result<String> {
    let site = Site::read(config)?;
    serde_json::to_string_pretty(&site.clips()).context("cannot write the clips as JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_names_the_pages_to_record() {
        assert!(covered(&[], "docs/a.md"));
        assert!(covered(&["docs/*.md".into()], "docs/a.md"));
        assert!(!covered(&["docs/*.md".into()], "docs/sub/a.md"));
        assert!(covered(&["docs/a.md".into(), "x.md".into()], "x.md"));
    }
}
