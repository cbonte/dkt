//! The engines that record a clip: a speech server or a command.
//!
//! The `http` engine sends `POST URL/audio/speech` with the body of the OpenAI API, and a reply 200
//! is the audio.
//! The `command` engine runs a program once for each clip, gives it 1 JSON object on its standard
//! input, and the program writes the audio to `out`.
//! Both write the audio beside the clip first, check that it starts as the format does, and only
//! then move it to the clip.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail};

use super::config::{Engine, Format, Settings};
use crate::confluence::credentials::{Sources, netrc_entry, token_from_file};
use crate::http::{Auth, Body, Client};

/// The variable that holds the token of the speech server.
pub const TOKEN_VARIABLE: &str = "DKT_NARRATION_TOKEN";

/// The number of bytes of a failed reply that a message shows.
const REPLY_SHOWN: usize = 200;

/// What an engine is asked to record.
pub struct Job<'a> {
    pub text: &'a str,
    pub language: &'a str,
    pub voice: &'a str,
    /// The path of the page, from the folder of the properties file.
    pub page: &'a str,
    /// The path of the clip, from the folder of the properties file.
    pub clip: &'a str,
}

/// An engine, ready to record clips.
pub enum Speaker {
    Http {
        client: Client,
        model: String,
        format: Format,
    },
    Command {
        argv: Vec<String>,
        format: Format,
    },
}

/// The host of an address, without its port.
fn host(url: &str) -> &str {
    url.split_once("://")
        .map_or(url, |(_, rest)| rest)
        .split(['/', ':'])
        .next()
        .unwrap_or_default()
}

/// The token of the speech server, from the first source that has one: the token file, the
/// variable `DKT_NARRATION_TOKEN`, then the `netrc` entry of the host.
/// `None` when no source has one.
pub fn token(sources: &Sources) -> Result<Option<String>> {
    if let Some(path) = &sources.token_file {
        return token_from_file(path).map(Some);
    }
    if let Some(token) = (sources.env)(TOKEN_VARIABLE) {
        return Ok(Some(token));
    }
    Ok(sources
        .netrc
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| netrc_entry(&text, &sources.host))
        .map(|(_, password)| password))
}

impl Speaker {
    /// The engine that `settings` name.
    /// The token of the `http` engine comes from `token_file`, the environment or the `netrc`.
    pub fn new(settings: &Settings, token_file: Option<PathBuf>) -> Result<Speaker> {
        match settings.check_engine()? {
            Engine::Http => {
                let url = settings.url.clone().unwrap_or_default();
                let sources = Sources::of_process(token_file, host(&url));
                Speaker::http(&url, settings, token(&sources)?)
            }
            Engine::Command => Ok(Speaker::Command {
                argv: settings.command.clone().unwrap_or_default(),
                format: settings.format,
            }),
        }
    }

    /// The `http` engine of the server at `url`, with its token when it has one.
    pub fn http(url: &str, settings: &Settings, token: Option<String>) -> Result<Speaker> {
        let client = match token {
            Some(token) => Client::new(url, Some(Auth::Bearer(token)))?,
            None => Client::new_open(url)?,
        };
        Ok(Speaker::Http {
            client,
            model: settings.model.clone().unwrap_or_default(),
            format: settings.format,
        })
    }

    /// Records the clip of `job` into `root`, the folder of the properties file.
    /// The clip is written only once the audio holds, and stays as it was otherwise.
    pub fn record(&self, root: &Path, job: &Job<'_>) -> Result<()> {
        let clip = root.join(job.clip);
        let dir = clip.parent().unwrap_or(root);
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
        let out = part_of(job.clip);
        let format = match self {
            Speaker::Http { format, .. } | Speaker::Command { format, .. } => *format,
        };
        let done = match self {
            Speaker::Http { client, model, .. } => {
                let bytes = speak(client, model, format, job)?;
                std::fs::write(root.join(&out), bytes)
                    .with_context(|| format!("cannot write {out}"))
            }
            Speaker::Command { argv, .. } => run(argv, root, format, job, &out),
        }
        .and_then(|()| check(&root.join(&out), format));
        match done {
            Ok(()) => std::fs::rename(root.join(&out), &clip)
                .with_context(|| format!("cannot move {out} to {}", job.clip)),
            Err(e) => {
                let _ = std::fs::remove_file(root.join(&out));
                Err(e)
            }
        }
    }
}

/// The path that an engine writes a clip to before it holds: a hidden file beside the clip.
fn part_of(clip: &str) -> String {
    match clip.rsplit_once('/') {
        Some((dir, name)) => format!("{dir}/.{name}.part"),
        None => format!(".{clip}.part"),
    }
}

/// Stops on a file that is empty or that does not start as the format does.
fn check(path: &Path, format: Format) -> Result<()> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    if bytes.is_empty() {
        bail!("the engine wrote an empty file");
    }
    if !format.holds(&bytes) {
        bail!("the engine wrote a file that is not {}", format.name());
    }
    Ok(())
}

/// Asks the speech server for the audio of `job`.
fn speak(client: &Client, model: &str, format: Format, job: &Job<'_>) -> Result<Vec<u8>> {
    let body = serde_json::json!({
        "model": model,
        "input": job.text,
        "voice": job.voice,
        "response_format": format.name(),
    });
    let reply = client.send("POST", "/audio/speech", &[], &Body::Json(body))?;
    if reply.status != 200 {
        let shown = &reply.bytes[..reply.bytes.len().min(REPLY_SHOWN)];
        let text = client.redact(&String::from_utf8_lossy(shown));
        bail!("the server answered {}: {text}", reply.status);
    }
    Ok(reply.bytes)
}

/// Runs the command of the engine for `job`, from `root`, with its JSON on the standard input.
fn run(argv: &[String], root: &Path, format: Format, job: &Job<'_>, out: &str) -> Result<()> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| anyhow!("the command engine needs a command"))?;
    let input = serde_json::json!({
        "text": job.text,
        "language": job.language,
        "voice": job.voice,
        "format": format.name(),
        "out": out,
        "page": job.page,
        "clip": job.clip,
    });
    let mut child = Command::new(program)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot run {program}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A command that does not read its input closes the pipe, which is not a failure.
        let _ = stdin.write_all(input.to_string().as_bytes());
    }
    let output = child
        .wait_with_output()
        .with_context(|| format!("cannot run {program}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        bail!("{program} ended with {}: {}", output.status, err.trim_end());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dkt-narration-engine-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn settings(text: &str) -> Settings {
        toml::from_str(text).unwrap()
    }

    fn job<'a>(clip: &'a str) -> Job<'a> {
        Job {
            text: "The oven heats up.",
            language: "en",
            voice: "v-en",
            page: "deck.md",
            clip,
        }
    }

    /// A server that answers 1 request with `status` and `body`, and keeps the request it read.
    fn serve(status: &'static str, body: &'static [u8]) -> (String, Arc<Mutex<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(String::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap_or(0);
                }
                head.push_str(&line);
            }
            let mut sent = vec![0u8; length];
            reader.read_exact(&mut sent).unwrap();
            head.push_str(&String::from_utf8_lossy(&sent));
            *log.lock().unwrap() = head;
            let mut stream = reader.into_inner();
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        });
        (url, seen)
    }

    #[test]
    fn the_server_gets_the_body_of_the_openai_api_and_its_audio_becomes_the_clip() {
        let root = scratch("http");
        let (url, seen) = serve("200 OK", b"ID3audio");
        let s = settings("engine = \"http\"\nmodel = \"tts-1\"\nformat = \"mp3\"\n");
        let speaker = Speaker::http(&url, &s, Some("t0ken".into())).unwrap();
        speaker
            .record(&root, &job("narration/deck-1-1.mp3"))
            .unwrap();
        assert_eq!(
            std::fs::read(root.join("narration/deck-1-1.mp3")).unwrap(),
            b"ID3audio"
        );
        assert!(!root.join("narration/.deck-1-1.mp3.part").exists());
        let request = seen.lock().unwrap().clone();
        assert!(
            request.starts_with("POST /v1/audio/speech HTTP/1.1"),
            "{request}"
        );
        assert!(
            request
                .to_lowercase()
                .contains("authorization: bearer t0ken"),
            "{request}"
        );
        let body = request.split("\r\n").last().unwrap();
        let json: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(json["model"], "tts-1");
        assert_eq!(json["input"], "The oven heats up.");
        assert_eq!(json["voice"], "v-en");
        assert_eq!(json["response_format"], "mp3");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_failed_reply_names_its_status_and_leaves_the_clip() {
        let root = scratch("http-fail");
        std::fs::create_dir_all(root.join("narration")).unwrap();
        std::fs::write(root.join("narration/deck-1-1.mp3"), b"ID3old").unwrap();
        let (url, _) = serve("500 Internal Server Error", b"the model is not loaded");
        let s = settings("engine = \"http\"\nmodel = \"m\"\n");
        let speaker = Speaker::http(&url, &s, None).unwrap();
        let err = speaker
            .record(&root, &job("narration/deck-1-1.mp3"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("500") && err.contains("not loaded"), "{err}");
        assert_eq!(
            std::fs::read(root.join("narration/deck-1-1.mp3")).unwrap(),
            b"ID3old"
        );
        let (url, _) = serve("200 OK", b"{\"error\":\"no\"}");
        let speaker = Speaker::http(&url, &s, None).unwrap();
        let err = speaker
            .record(&root, &job("narration/deck-1-1.mp3"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("not mp3"), "{err}");
        assert!(!root.join("narration/.deck-1-1.mp3.part").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_server_without_token_may_be_in_clear_on_the_network() {
        let s = settings("engine = \"http\"\nmodel = \"m\"\n");
        assert!(Speaker::http("http://speech.example.org/v1", &s, None).is_ok());
        assert!(Speaker::http("http://speech.example.org/v1", &s, Some("t".into())).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_command_reads_its_job_and_writes_the_clip() {
        let root = scratch("command");
        std::fs::write(
            root.join("speak.sh"),
            "#!/bin/sh\ncat > job.json\nout=$(sed 's/.*\"out\":\"\\([^\"]*\\)\".*/\\1/' job.json)\nprintf 'fLaCdata' > \"$out\"\n",
        )
        .unwrap();
        let s =
            settings("engine = \"command\"\ncommand = [\"sh\", \"speak.sh\"]\nformat = \"flac\"\n");
        let speaker = Speaker::new(&s, None).unwrap();
        speaker
            .record(&root, &job("narration/deck-1-1.flac"))
            .unwrap();
        assert_eq!(
            std::fs::read(root.join("narration/deck-1-1.flac")).unwrap(),
            b"fLaCdata"
        );
        let sent: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("job.json")).unwrap()).unwrap();
        assert_eq!(sent["text"], "The oven heats up.");
        assert_eq!(sent["language"], "en");
        assert_eq!(sent["voice"], "v-en");
        assert_eq!(sent["format"], "flac");
        assert_eq!(sent["out"], "narration/.deck-1-1.flac.part");
        assert_eq!(sent["page"], "deck.md");
        assert_eq!(sent["clip"], "narration/deck-1-1.flac");
        std::fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_command_that_fails_or_writes_another_format_leaves_the_clip() {
        let root = scratch("command-fail");
        std::fs::write(
            root.join("fail.sh"),
            "#!/bin/sh\necho 'no voice here' >&2\nexit 3\n",
        )
        .unwrap();
        let s = settings("engine = \"command\"\ncommand = [\"sh\", \"fail.sh\"]\n");
        let err = Speaker::new(&s, None)
            .unwrap()
            .record(&root, &job("narration/deck-1-1.mp3"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("no voice here"), "{err}");
        assert!(!root.join("narration/deck-1-1.mp3").exists());
        std::fs::write(
            root.join("wav.sh"),
            "#!/bin/sh\nprintf 'RIFF0000WAVE' > narration/.deck-1-1.mp3.part\n",
        )
        .unwrap();
        let s = settings("engine = \"command\"\ncommand = [\"sh\", \"wav.sh\"]\n");
        let err = Speaker::new(&s, None)
            .unwrap()
            .record(&root, &job("narration/deck-1-1.mp3"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("not mp3"), "{err}");
        assert!(!root.join("narration/deck-1-1.mp3").exists());
        assert!(!root.join("narration/.deck-1-1.mp3.part").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_token_comes_from_the_file_the_variable_then_the_netrc() {
        let root = scratch("token");
        std::fs::write(root.join("token"), "from-file\n").unwrap();
        std::fs::write(
            root.join("netrc"),
            "machine speech.example.org login me password from-netrc\n",
        )
        .unwrap();
        let sources = |file: Option<PathBuf>, env: Option<&'static str>| Sources {
            token_file: file,
            host: "speech.example.org".into(),
            env: Box::new(move |name| {
                (name == TOKEN_VARIABLE)
                    .then(|| env.map(str::to_string))
                    .flatten()
            }),
            netrc: Some(root.join("netrc")),
            interactive: false,
        };
        let file = token(&sources(Some(root.join("token")), Some("from-env"))).unwrap();
        assert_eq!(file.as_deref(), Some("from-file"));
        let env = token(&sources(None, Some("from-env"))).unwrap();
        assert_eq!(env.as_deref(), Some("from-env"));
        let netrc = token(&sources(None, None)).unwrap();
        assert_eq!(netrc.as_deref(), Some("from-netrc"));
        let mut none = sources(None, None);
        none.host = "other.example.org".into();
        assert_eq!(token(&none).unwrap(), None);
        std::fs::remove_dir_all(&root).ok();
    }
}
