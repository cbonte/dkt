//! The `[narration]` table of the properties of a site.
//!
//! ```toml
//! [narration]
//! engine = "http"
//! url = "http://localhost:11434/v1"
//! model = "tts-base"
//! format = "mp3"
//!
//! [narration.voices]
//! en = "voice-id-en"
//! ```
//!
//! `dkt.local.toml` beside the properties file may give `url` in its own `[narration]` table, for
//! the server of one machine.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// What records the clips.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    /// A speech server that takes the requests of the OpenAI API.
    Http,
    /// A program that dkt runs once for each clip.
    Command,
}

impl Engine {
    pub fn name(self) -> &'static str {
        match self {
            Engine::Http => "http",
            Engine::Command => "command",
        }
    }
}

/// The format of the audio files that dkt records.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Mp3,
    Opus,
    Flac,
    Wav,
}

impl Format {
    /// The name of the format, which is also the extension of its files.
    pub fn name(self) -> &'static str {
        match self {
            Format::Mp3 => "mp3",
            Format::Opus => "opus",
            Format::Flac => "flac",
            Format::Wav => "wav",
        }
    }

    /// Whether `bytes` start as a file of the format does.
    /// An `mp3` starts with a tag `ID3` or with the sync of a frame.
    /// An `opus` file lies in an Ogg container.
    pub fn holds(self, bytes: &[u8]) -> bool {
        match self {
            Format::Mp3 => {
                bytes.starts_with(b"ID3")
                    || (bytes.len() >= 2 && bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0)
            }
            Format::Opus => bytes.starts_with(b"OggS"),
            Format::Flac => bytes.starts_with(b"fLaC"),
            Format::Wav => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"),
        }
    }
}

/// The `[narration]` table.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub engine: Option<Engine>,
    /// The base address of the speech server, ending in `/v1`.
    pub url: Option<String>,
    /// The model that each request to the speech server names.
    pub model: Option<String>,
    /// The program of the `command` engine and its arguments.
    pub command: Option<Vec<String>>,
    #[serde(default)]
    pub format: Format,
    /// The voice of each language of the site, by its code.
    #[serde(default)]
    pub voices: BTreeMap<String, String>,
}

/// The `[narration]` table of `dkt.local.toml`, which only moves the server.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Local {
    url: Option<String>,
}

#[derive(Deserialize)]
struct LocalFile {
    narration: Option<Local>,
}

impl Settings {
    /// The engine and what it runs, as the hash of a clip reads them: the model of the server or
    /// the command.
    pub fn maker(&self) -> (String, String) {
        let engine = self.engine.map_or("", Engine::name).to_string();
        let what = match self.engine {
            Some(Engine::Http) => self.model.clone().unwrap_or_default(),
            Some(Engine::Command) => {
                serde_json::to_string(&self.command.clone().unwrap_or_default()).unwrap_or_default()
            }
            None => String::new(),
        };
        (engine, what)
    }

    /// The settings with the `url` that `dkt.local.toml` beside `config` gives, when it gives one.
    pub fn with_local(mut self, config: &Path) -> Result<Settings> {
        let local = config.with_extension("local.toml");
        if !local.is_file() {
            return Ok(self);
        }
        let text = std::fs::read_to_string(&local)
            .with_context(|| format!("cannot read {}", local.display()))?;
        let file: LocalFile = toml::from_str(&text)
            .with_context(|| format!("{}: [narration] may only give url there", local.display()))?;
        if let Some(url) = file.narration.and_then(|n| n.url) {
            self.url = Some(url);
        }
        Ok(self)
    }

    /// Stops when the engine misses what it needs to record a clip.
    pub fn check_engine(&self) -> Result<Engine> {
        match self.engine {
            None => bail!("[narration] needs an engine, http or command"),
            Some(Engine::Http) => {
                if self.url.as_deref().is_none_or(str::is_empty) {
                    bail!("the http engine needs the url of the server in [narration]");
                }
                if self.model.as_deref().is_none_or(str::is_empty) {
                    bail!("the http engine needs a model in [narration]");
                }
                Ok(Engine::Http)
            }
            Some(Engine::Command) => {
                if self.command.as_ref().is_none_or(|c| c.is_empty()) {
                    bail!("the command engine needs a command in [narration], as a list");
                }
                Ok(Engine::Command)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Settings, toml::de::Error> {
        toml::from_str(text)
    }

    #[test]
    fn the_table_reads_and_mp3_is_the_default_format() {
        let s = read("engine = \"http\"\nurl = \"http://localhost:1/v1\"\nmodel = \"m\"\n[voices]\nen = \"a\"\n").unwrap();
        assert_eq!(s.engine, Some(Engine::Http));
        assert_eq!(s.format, Format::Mp3);
        assert_eq!(s.voices["en"], "a");
        assert_eq!(s.check_engine().unwrap(), Engine::Http);
        assert!(read("format = \"aac\"\n").is_err());
        assert!(read("engine = \"cloud\"\n").is_err());
        assert!(read("speed = 2\n").is_err());
    }

    #[test]
    fn an_engine_without_what_it_needs_is_refused() {
        assert!(read("").unwrap().check_engine().is_err());
        let http = read("engine = \"http\"\nmodel = \"m\"\n").unwrap();
        assert!(http.check_engine().unwrap_err().to_string().contains("url"));
        let command = read("engine = \"command\"\ncommand = []\n").unwrap();
        assert!(command.check_engine().is_err());
        let command = read("engine = \"command\"\ncommand = [\"say\", \"-v\"]\n").unwrap();
        assert_eq!(
            command.maker(),
            ("command".into(), "[\"say\",\"-v\"]".into())
        );
    }

    #[test]
    fn the_signature_of_each_format_is_checked() {
        assert!(Format::Mp3.holds(b"ID3\x04"));
        assert!(Format::Mp3.holds(&[0xff, 0xfb, 0x90]));
        assert!(!Format::Mp3.holds(b"{\"error\":1}"));
        assert!(Format::Opus.holds(b"OggS\0"));
        assert!(Format::Flac.holds(b"fLaC"));
        assert!(Format::Wav.holds(b"RIFF\0\0\0\0WAVEfmt "));
        assert!(!Format::Wav.holds(b"RIFF\0\0\0\0AVI "));
        assert!(!Format::Flac.holds(b""));
    }

    #[test]
    fn the_local_file_moves_the_server_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("dkt-narration-local-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("dkt.toml");
        let base =
            read("engine = \"http\"\nurl = \"http://localhost:1/v1\"\nmodel = \"m\"\n").unwrap();
        let kept = base.clone().with_local(&config).unwrap();
        assert_eq!(kept.url.as_deref(), Some("http://localhost:1/v1"));
        std::fs::write(
            dir.join("dkt.local.toml"),
            "[[source]]\nname = \"a\"\npath = \"b\"\n\n[narration]\nurl = \"http://localhost:2/v1\"\n",
        )
        .unwrap();
        let moved = base.clone().with_local(&config).unwrap();
        assert_eq!(moved.url.as_deref(), Some("http://localhost:2/v1"));
        std::fs::write(dir.join("dkt.local.toml"), "[narration]\nmodel = \"x\"\n").unwrap();
        assert!(base.with_local(&config).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
