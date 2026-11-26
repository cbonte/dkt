//! The clips that the pages of a site name, and the state of each one.
//!
//! | Clip                         | File                       |
//! | ---------------------------- | -------------------------- |
//! | the narration of slide N     | `narration/STEM-N-1.EXT`   |
//! | the K-th `say` of slide N    | `narration/STEM-N-(K+1).EXT` |
//! | step N of scene KEY          | `narration/STEM-KEY-N.EXT` |
//!
//! STEM is the name of the page without its extension and its language code.
//! A twin in the language CODE names `narration/STEM-N-1.CODE.EXT`.

use std::path::{Path, PathBuf};

use anyhow::Result;
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use serde::Serialize;

use super::Speech;
use super::config::Settings;
use super::lock::{self, Lock};
use super::text::{file_hash, signs};
use crate::cmd::lint::finding::Rule;
use crate::site::links::normalize_outside;

/// Where a clip stands against the lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// A file that the author supplies, named by `audio`.
    Supplied,
    /// Recorded from the same input, and the file is the one recorded.
    Fresh,
    /// A clip that dkt records and that has no file.
    Missing,
    /// The input differs from the one the clip was recorded from.
    Stale,
    /// The file differs from the one dkt recorded, or dkt did not record it.
    Edited,
}

/// A clip that a page names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Clip {
    /// The path of the page from the folder of the properties file.
    pub page: String,
    /// The path of the file from the folder of the properties file, or the address of a supplied file.
    pub path: String,
    pub language: String,
    /// The voice that speaks a clip that dkt records.
    pub voice: Option<String>,
    /// The text that a clip that dkt records speaks.
    pub text: Option<String>,
    pub state: State,
    /// The hash of what makes a clip that dkt records.
    #[serde(skip)]
    pub input: Option<String>,
}

impl Clip {
    /// Whether dkt records the clip.
    pub fn derived(&self) -> bool {
        self.state != State::Supplied
    }
}

/// A document of a site in one of its languages.
#[derive(Clone, Debug)]
pub struct Document {
    /// The path of the file that the page is read from, from the folder of the properties file.
    pub src: String,
    /// The path of the document in the default language.
    pub origin: String,
    /// The code of the language of the page.
    pub language: String,
    /// Whether the page is the twin of `origin` in its language.
    pub twin: bool,
    pub markdown: String,
}

/// The path of the clip `id` of the page `origin`, from the folder of the properties file.
/// `twin` is the code of the language of a twin.
pub fn clip_path(origin: &str, id: &str, twin: Option<&str>, ext: &str) -> String {
    let origin = normalize_outside(origin);
    let (dir, name) = origin.rsplit_once('/').unwrap_or(("", origin.as_str()));
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let file = match twin {
        Some(code) => format!("{stem}-{id}.{code}.{ext}"),
        None => format!("{stem}-{id}.{ext}"),
    };
    if dir.is_empty() {
        format!("narration/{file}")
    } else {
        format!("{dir}/narration/{file}")
    }
}

/// What a page speaks, each with the id of its clip: its slides, then the steps of its `scenes`
/// blocks.
/// A block that does not read gives nothing, and the build reports it.
pub fn spoken(markdown: &str) -> Vec<(String, Speech)> {
    let mut out = Vec::new();
    if markdown.contains("site: slide") || markdown.contains("site: say") {
        out.extend(crate::page::render(markdown, None).voices);
    }
    if !markdown.contains("scenes") {
        return out;
    }
    let mut held: Option<String> = None;
    for event in Parser::new_ext(markdown, crate::parse::parser_options()) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info.split_whitespace().next() == Some("scenes") =>
            {
                held = Some(String::new());
            }
            Event::Text(text) => {
                if let Some(body) = &mut held {
                    body.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(body) = held.take()
                    && let Ok(voices) = crate::scenes::figure::voices(&body)
                {
                    out.extend(voices);
                }
            }
            _ => {}
        }
    }
    out
}

/// The state of a clip that dkt records, at `path` from `root`, made from `input`.
pub fn state_of(root: &Path, lock: &Lock, path: &str, input: &str) -> State {
    let full = root.join(path);
    if !full.is_file() {
        return State::Missing;
    }
    let Some(entry) = lock.get(path) else {
        return State::Edited;
    };
    if file_hash(&full).ok().as_deref() != Some(entry.file.as_str()) {
        State::Edited
    } else if entry.input != input {
        State::Stale
    } else {
        State::Fresh
    }
}

/// The clips of a document, with their states.
pub fn of_document(root: &Path, settings: &Settings, lock: &Lock, doc: &Document) -> Vec<Clip> {
    let dir = normalize_outside(&doc.origin)
        .rsplit_once('/')
        .map_or_else(String::new, |(d, _)| d.to_string());
    let twin = doc.twin.then_some(doc.language.as_str());
    spoken(&doc.markdown)
        .into_iter()
        .map(|(id, speech)| match speech {
            Speech::File(file) => {
                let path = if file.contains("://") || file.starts_with('/') {
                    file
                } else if dir.is_empty() {
                    normalize_outside(&file)
                } else {
                    normalize_outside(&format!("{dir}/{file}"))
                };
                Clip {
                    page: normalize_outside(&doc.src),
                    path,
                    language: doc.language.clone(),
                    voice: None,
                    text: None,
                    state: State::Supplied,
                    input: None,
                }
            }
            Speech::Text(text) => {
                let path = clip_path(&doc.origin, &id, twin, settings.format.name());
                let input = lock::input(settings, &text, &doc.language);
                Clip {
                    page: normalize_outside(&doc.src),
                    state: state_of(root, lock, &path, &input),
                    path,
                    language: doc.language.clone(),
                    voice: settings.voices.get(&doc.language).cloned(),
                    text: Some(text),
                    input: Some(input),
                }
            }
        })
        .collect()
}

/// What the narration rules report of the clips of a page.
/// `states` tells whether the states are known, which needs the properties of the site.
pub fn findings(clips: &[Clip], states: bool) -> Vec<(Rule, String)> {
    let mut out = Vec::new();
    for clip in clips.iter().filter(|c| c.derived()) {
        match clip.state {
            State::Missing if states => out.push((
                Rule::NarrationMissing,
                format!(
                    "{} is not recorded, and its slide or step has no voice",
                    clip.path
                ),
            )),
            State::Stale if states => out.push((
                Rule::NarrationStale,
                format!(
                    "{} was recorded from another text, voice or engine",
                    clip.path
                ),
            )),
            State::Edited if states => out.push((
                Rule::NarrationEdited,
                format!("{} is not the file that dkt recorded", clip.path),
            )),
            _ => {}
        }
        let found = signs(clip.text.as_deref().unwrap_or_default());
        if !found.is_empty() {
            let list: Vec<String> = found.iter().map(char::to_string).collect();
            out.push((
                Rule::NarrationSigns,
                format!(
                    "the text of {} holds {}, which a voice reads aloud",
                    clip.path,
                    list.join(" ")
                ),
            ));
        }
    }
    out
}

/// The narration of a site: its settings, its lock and its documents in every language.
pub struct Site {
    /// The folder of the properties file.
    pub root: PathBuf,
    pub settings: Settings,
    /// The codes of the languages of the site, the default one first.
    pub languages: Vec<String>,
    pub lock: Lock,
    pub documents: Vec<Document>,
}

impl Site {
    /// The narration of the site that `config` describes, with the server of `dkt.local.toml`.
    pub fn read(config: &Path) -> Result<Site> {
        let (cfg, root, documents) = crate::site::documents(config)?;
        let languages = if cfg.site.languages.is_empty() {
            vec![crate::site::lang::DEFAULT.to_string()]
        } else {
            cfg.site.languages.clone()
        };
        let settings = cfg.narration.clone().with_local(config)?;
        let lock = Lock::read(&root)?;
        Ok(Site {
            root,
            settings,
            languages,
            lock,
            documents,
        })
    }

    /// Every clip of the site, page by page.
    pub fn clips(&self) -> Vec<Clip> {
        self.documents
            .iter()
            .flat_map(|doc| of_document(&self.root, &self.settings, &self.lock, doc))
            .collect()
    }
}

/// The path of `path` from `root`, as a site names its document, or `path` itself outside `root`.
fn source_of(path: &Path, root: &Path) -> String {
    let inside = std::fs::canonicalize(path)
        .ok()
        .zip(std::fs::canonicalize(root).ok())
        .and_then(|(full, base)| full.strip_prefix(&base).map(Path::to_path_buf).ok());
    inside
        .unwrap_or_else(|| path.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
}

/// What the narration rules report of documents checked by `dkt lint`.
/// The properties file of a document gives the format, the voices, the languages and the lock.
/// It is the `dkt.toml` of the folder of the document, or of the nearest folder above it.
/// Without it only `narration-signs` is checked for that document.
pub fn lint(files: &[PathBuf]) -> Vec<(PathBuf, Rule, String)> {
    // The documents of each properties file, in the order of the files.
    let mut groups: Vec<(Option<PathBuf>, Vec<&PathBuf>)> = Vec::new();
    for path in files.iter().filter(|p| p.as_os_str() != "-") {
        let config = crate::project::properties_of(Some(path)).ok().flatten();
        match groups.iter_mut().find(|(c, _)| *c == config) {
            Some((_, list)) => list.push(path),
            None => groups.push((config, vec![path])),
        }
    }
    let mut out = Vec::new();
    for (config, paths) in groups {
        let site = config
            .as_deref()
            .and_then(|c| crate::site::read_config(c, &[]).ok());
        let (settings, default, lock) = match &site {
            Some((cfg, root)) => (
                cfg.narration.clone(),
                cfg.site
                    .languages
                    .first()
                    .cloned()
                    .unwrap_or_else(|| crate::site::lang::DEFAULT.to_string()),
                Lock::read(root).unwrap_or_default(),
            ),
            None => (
                Settings::default(),
                crate::site::lang::DEFAULT.to_string(),
                Lock::default(),
            ),
        };
        let root = site.as_ref().map_or_else(PathBuf::new, |(_, r)| r.clone());
        for path in paths {
            let Ok(markdown) = std::fs::read_to_string(path) else {
                continue;
            };
            let src = source_of(path, &root);
            let code = crate::site::lang::twin_code(path);
            let origin = match &code {
                Some(code) => src.replacen(&format!(".{code}."), ".", 1),
                None => src.clone(),
            };
            let doc = Document {
                src,
                origin,
                twin: code.is_some(),
                language: code.unwrap_or_else(|| default.clone()),
                markdown,
            };
            let clips = of_document(&root, &settings, &lock, &doc);
            for (rule, message) in findings(&clips, site.is_some()) {
                out.push((path.clone(), rule, message));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_lies_in_a_narration_folder_beside_its_page() {
        assert_eq!(
            clip_path("docs/02-bread/dough.md", "3-2", None, "mp3"),
            "docs/02-bread/narration/dough-3-2.mp3"
        );
        assert_eq!(
            clip_path("./docs/overview.md", "flow-1", Some("fr"), "opus"),
            "docs/narration/overview-flow-1.fr.opus"
        );
        assert_eq!(
            clip_path("deck.md", "1-1", None, "wav"),
            "narration/deck-1-1.wav"
        );
    }

    #[test]
    fn a_page_speaks_its_slides_then_its_scenes() {
        let md = "<!-- site: page slides -->\n\n# Talk\n\n<!-- site: slide narration caption=\"Hello `you`.\" -->\n<!-- site: say narration=\"Then this.\" focus=point -->\n\n- point\n\n## Two\n\n<!-- site: slide audio=two.mp3 -->\n\ntext\n\n```scenes\nfigure = \"f.svg\"\nscript = \"\"\n[[scene]]\nkey = \"flow\"\nsteps = [\"A `b`\", \"C\"]\nnarration = true\n```\n";
        let voices = spoken(md);
        assert_eq!(
            voices,
            vec![
                ("1-1".to_string(), Speech::Text("Hello you.".into())),
                ("1-2".to_string(), Speech::Text("Then this.".into())),
                ("2-1".to_string(), Speech::File("two.mp3".into())),
                ("flow-1".to_string(), Speech::Text("A b".into())),
                ("flow-2".to_string(), Speech::Text("C".into())),
            ]
        );
    }

    #[test]
    fn the_state_of_a_clip_follows_the_lock() {
        let root = std::env::temp_dir().join(format!("dkt-narration-state-{}", std::process::id()));
        std::fs::create_dir_all(root.join("narration")).unwrap();
        let mut lock = Lock::default();
        assert_eq!(
            state_of(&root, &lock, "narration/a.mp3", "sha256:i"),
            State::Missing
        );
        std::fs::write(root.join("narration/a.mp3"), b"ID3a").unwrap();
        assert_eq!(
            state_of(&root, &lock, "narration/a.mp3", "sha256:i"),
            State::Edited
        );
        lock.set(lock::Entry {
            path: "narration/a.mp3".into(),
            input: "sha256:i".into(),
            file: file_hash(&root.join("narration/a.mp3")).unwrap(),
        });
        assert_eq!(
            state_of(&root, &lock, "narration/a.mp3", "sha256:i"),
            State::Fresh
        );
        assert_eq!(
            state_of(&root, &lock, "narration/a.mp3", "sha256:j"),
            State::Stale
        );
        std::fs::write(root.join("narration/a.mp3"), b"ID3b").unwrap();
        assert_eq!(
            state_of(&root, &lock, "narration/a.mp3", "sha256:i"),
            State::Edited
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_rules_report_the_states_and_the_signs() {
        let clip = |state: State, text: &str| Clip {
            page: "a.md".into(),
            path: "narration/a-1-1.mp3".into(),
            language: "en".into(),
            voice: None,
            text: Some(text.into()),
            state,
            input: None,
        };
        let found = findings(
            &[
                clip(State::Missing, "a/b"),
                clip(State::Stale, "ok"),
                clip(State::Edited, "ok"),
                clip(State::Fresh, "ok"),
            ],
            true,
        );
        let rules: Vec<Rule> = found.iter().map(|(r, _)| *r).collect();
        assert_eq!(
            rules,
            vec![
                Rule::NarrationMissing,
                Rule::NarrationSigns,
                Rule::NarrationStale,
                Rule::NarrationEdited
            ]
        );
        assert!(found[1].1.contains("holds /"), "{found:?}");
        assert_eq!(findings(&[clip(State::Missing, "ok")], false), Vec::new());
    }
}
