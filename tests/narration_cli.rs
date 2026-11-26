//! End-to-end tests of the narration: the build plays the clips, `dkt narration` lists and records them.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("dkt-narration-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    fn file(&self, name: &str, content: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
        std::fs::write(&path, content).expect("write file");
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap_or_else(|_| panic!("no file {name}"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dkt(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dkt"))
        .args(args)
        .current_dir(dir)
        .env_remove("DKT_NARRATION_TOKEN")
        .output()
        .expect("run dkt")
}

fn build(dir: &TempDir) -> Output {
    let out = dir.path("out");
    dkt(&dir.0, &["site", "-o", out.to_str().expect("a path")])
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><g class="anim" data-anim=""></g><rect id="a" width="10" height="10"/></svg>"#;

/// A command engine that writes the voice and the text of each clip, and logs each call.
const SPEAK: &str = "#!/bin/sh\njob=$(cat)\nout=$(printf '%s' \"$job\" | sed 's/.*\"out\":\"\\([^\"]*\\)\".*/\\1/')\ntext=$(printf '%s' \"$job\" | sed 's/.*\"text\":\"\\([^\"]*\\)\".*/\\1/')\nvoice=$(printf '%s' \"$job\" | sed 's/.*\"voice\":\"\\([^\"]*\\)\".*/\\1/')\nprintf '%s|%s\\n' \"$voice\" \"$text\" >> calls.log\nprintf 'ID3 %s %s' \"$voice\" \"$text\" > \"$out\"\n";

/// A deck whose slide 2 speaks its caption, and whose scene speaks its step.
fn deck(caption: &str) -> String {
    format!(
        "<!-- site: page slides -->\n# Deck\n\n<!-- site: slide narration caption=\"{caption}\" -->\n\n## One\n\n- point\n\n```scenes\nfigure = \"f.svg\"\nscript = '''\nscene flow\n  wait 1s\nend\n'''\n\n[[scene]]\nkey = \"flow\"\nsteps = [\"Step `one`.\"]\nnarration = true\n```\n"
    )
}

/// A site of 1 deck in English and in French, recorded by a command.
fn site(dir: &TempDir, lint: &str) {
    dir.file(
        "dkt.toml",
        &format!(
            "[site]\ntitle = \"T\"\nbase_url = \"https://example.com/d\"\nlanguages = [\"en\", \"fr\"]\n\n[[page]]\nsrc = \"docs/deck.md\"\n\n[narration]\nengine = \"command\"\ncommand = [\"sh\", \"speak.sh\"]\n\n[narration.voices]\nen = \"v-en\"\nfr = \"v-fr\"\n{lint}"
        ),
    );
    dir.file("speak.sh", SPEAK);
    dir.file("docs/f.svg", SVG);
    dir.file("docs/deck.md", &deck("Hello there."));
    dir.file("docs/deck.fr.md", &deck("Bonjour."));
}

fn calls(dir: &TempDir) -> Vec<String> {
    std::fs::read_to_string(dir.path("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn list(dir: &TempDir) -> Vec<serde_json::Value> {
    let out = dkt(&dir.0, &["narration", "list"]);
    assert!(out.status.success(), "{}", stderr(&out));
    serde_json::from_str::<serde_json::Value>(&stdout(&out))
        .expect("json")
        .as_array()
        .expect("a list")
        .clone()
}

#[test]
fn a_clip_that_is_not_recorded_leaves_its_slide_silent_and_is_reported() {
    let dir = TempDir::new("missing");
    site(&dir, "");
    let out = build(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    let err = stderr(&out);
    assert!(
        err.contains(
            "dkt site: narration-missing: docs/deck.md: docs/narration/deck-2-1.mp3 is not recorded"
        ),
        "{err}"
    );
    assert!(
        err.contains("narration-missing: docs/deck.fr.md: docs/narration/deck-2-1.fr.mp3"),
        "{err}"
    );
    let page = dir.read("out/deck/index.html");
    assert!(!page.contains("data-narration"), "{page}");
    assert!(!page.contains("voice:flow-1"), "{page}");
    site(&dir, "\n[lint]\nenable = [\"narration-missing\"]\n");
    let out = build(&dir);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("the narration does not pass the check"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_list_gives_every_clip_with_its_text_its_voice_and_its_state() {
    let dir = TempDir::new("list");
    site(&dir, "");
    dir.file(
        "docs/deck.md",
        &deck("Hello there.").replace(
            "## One",
            "<!-- site: say audio=intro.mp3 focus=point -->\n\n## One",
        ),
    );
    let clips = list(&dir);
    assert_eq!(clips.len(), 5, "{clips:?}");
    assert_eq!(clips[0]["page"], "docs/deck.md");
    assert_eq!(clips[0]["path"], "docs/narration/deck-2-1.mp3");
    assert_eq!(clips[0]["language"], "en");
    assert_eq!(clips[0]["voice"], "v-en");
    assert_eq!(clips[0]["text"], "Hello there.");
    assert_eq!(clips[0]["state"], "missing");
    assert_eq!(clips[1]["path"], "docs/intro.mp3");
    assert_eq!(clips[1]["state"], "supplied");
    assert!(clips[1]["text"].is_null());
    assert_eq!(clips[2]["path"], "docs/narration/deck-flow-1.mp3");
    assert_eq!(clips[2]["text"], "Step one.");
    assert_eq!(clips[3]["path"], "docs/narration/deck-2-1.fr.mp3");
    assert_eq!(clips[3]["voice"], "v-fr");
    assert_eq!(clips[3]["text"], "Bonjour.");
}

#[test]
fn record_writes_the_clips_and_the_build_serves_them_beside_the_page() {
    let dir = TempDir::new("record");
    site(&dir, "");
    let out = dkt(&dir.0, &["narration", "record"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("record docs/narration/deck-2-1.mp3"),
        "{}",
        stdout(&out)
    );
    assert_eq!(calls(&dir).len(), 4, "{:?}", calls(&dir));
    assert_eq!(
        dir.read("docs/narration/deck-2-1.mp3"),
        "ID3 v-en Hello there."
    );
    assert_eq!(
        dir.read("docs/narration/deck-2-1.fr.mp3"),
        "ID3 v-fr Bonjour."
    );
    assert_eq!(
        dir.read("docs/narration/deck-flow-1.mp3"),
        "ID3 v-en Step one."
    );
    let lock = dir.read("narration.lock");
    assert!(lock.starts_with("version = 1\n"), "{lock}");
    assert_eq!(lock.matches("[[clip]]").count(), 4, "{lock}");
    assert!(list(&dir).iter().all(|c| c["state"] == "fresh"));

    let out = dkt(&dir.0, &["narration", "record"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(calls(&dir).len(), 4, "a fresh clip is not recorded again");

    let out = build(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!stderr(&out).contains(": narration-"), "{}", stderr(&out));
    let en = dir.read("out/deck/index.html");
    assert!(
        en.contains("data-narration=\"/d/deck/narration/deck-2-1.mp3?v="),
        "{en}"
    );
    assert!(
        en.contains("\"voice:flow-1\":\"/d/deck/narration/deck-flow-1.mp3?v="),
        "{en}"
    );
    assert!(dir.path("out/deck/narration/deck-2-1.mp3").is_file());
    let fr = dir.read("out/fr/deck/index.html");
    assert!(
        fr.contains("data-narration=\"/d/fr/deck/narration/deck-2-1.fr.mp3?v="),
        "{fr}"
    );
    assert!(dir.path("out/fr/deck/narration/deck-2-1.fr.mp3").is_file());
}

#[test]
fn record_moves_the_clips_that_a_new_slide_shifts_and_records_only_the_new_one() {
    let dir = TempDir::new("move");
    site(&dir, "");
    assert!(dkt(&dir.0, &["narration", "record"]).status.success());
    let before = calls(&dir).len();
    let shifted = deck("Hello there.").replace(
        "<!-- site: slide narration caption=\"Hello there.\" -->",
        "<!-- site: slide narration caption=\"A new start.\" -->\n\n## Zero\n\ntext\n\n<!-- site: slide narration caption=\"Hello there.\" -->",
    );
    dir.file("docs/deck.md", &shifted);
    let dry = dkt(&dir.0, &["narration", "record", "--dry-run"]);
    assert!(dry.status.success(), "{}", stderr(&dry));
    let plan = stdout(&dry);
    assert!(
        plan.contains("record docs/narration/deck-2-1.mp3"),
        "{plan}"
    );
    assert!(
        plan.contains("move docs/narration/deck-2-1.mp3 to docs/narration/deck-3-1.mp3"),
        "{plan}"
    );
    assert_eq!(calls(&dir).len(), before, "a dry run records nothing");
    assert!(!dir.path("docs/narration/deck-3-1.mp3").exists());
    let out = dkt(&dir.0, &["narration", "record"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(calls(&dir)[before..], ["v-en|A new start.".to_string()]);
    assert_eq!(
        dir.read("docs/narration/deck-3-1.mp3"),
        "ID3 v-en Hello there."
    );
    assert_eq!(
        dir.read("docs/narration/deck-2-1.mp3"),
        "ID3 v-en A new start."
    );
    assert!(list(&dir).iter().all(|c| c["state"] == "fresh"));
}

#[test]
fn record_deletes_the_clips_of_a_slide_that_went_and_leaves_an_edited_one() {
    let dir = TempDir::new("orphans");
    site(&dir, "");
    assert!(dkt(&dir.0, &["narration", "record"]).status.success());
    dir.file("docs/narration/deck-flow-1.mp3", "ID3 by hand");
    dir.file(
        "docs/deck.fr.md",
        &deck("Bonjour.").replace(" narration caption", " header=x caption"),
    );
    let out = dkt(&dir.0, &["narration", "record"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(
        text.contains("delete docs/narration/deck-2-1.fr.mp3"),
        "{text}"
    );
    assert!(
        text.contains("leave docs/narration/deck-flow-1.mp3"),
        "{text}"
    );
    assert!(!dir.path("docs/narration/deck-2-1.fr.mp3").exists());
    assert!(!dir.read("narration.lock").contains("deck-2-1.fr.mp3"));
    assert_eq!(dir.read("docs/narration/deck-flow-1.mp3"), "ID3 by hand");
    let edited = list(&dir);
    assert!(edited.iter().any(|c| c["state"] == "edited"), "{edited:?}");
    let out = dkt(&dir.0, &["narration", "record", "--force"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        dir.read("docs/narration/deck-flow-1.mp3"),
        "ID3 v-en Step one."
    );
}

#[test]
fn record_takes_the_pages_that_only_names_and_stops_on_a_language_without_voice() {
    let dir = TempDir::new("only");
    site(&dir, "");
    let out = dkt(
        &dir.0,
        &["narration", "record", "--only", "docs/deck.fr.md"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        calls(&dir),
        ["v-fr|Bonjour.".to_string(), "v-fr|Step one.".to_string()]
    );
    dir.file("docs/deck.md", &deck("Changed."));
    let out = dkt(
        &dir.0,
        &["narration", "record", "--only", "docs/other/*.md"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(calls(&dir).len(), 2);
    let config = dir.read("dkt.toml").replace("fr = \"v-fr\"\n", "");
    dir.file("dkt.toml", &config);
    let out = dkt(&dir.0, &["narration", "record"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("the language fr has no voice"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_failed_clip_is_named_and_the_others_are_recorded() {
    let dir = TempDir::new("failed");
    site(&dir, "");
    dir.file(
        "speak.sh",
        &SPEAK.replace(
            "job=$(cat)\n",
            "job=$(cat)\ncase \"$job\" in *Bonjour*) echo 'no French voice' >&2; exit 1;; esac\n",
        ),
    );
    let out = dkt(&dir.0, &["narration", "record"]);
    assert!(!out.status.success());
    assert!(
        stdout(&out).contains("failed docs/narration/deck-2-1.fr.mp3"),
        "{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("no French voice"), "{}", stdout(&out));
    assert!(
        stderr(&out).contains("1 clips were not recorded"),
        "{}",
        stderr(&out)
    );
    assert!(dir.path("docs/narration/deck-2-1.mp3").is_file());
    assert!(!dir.path("docs/narration/deck-2-1.fr.mp3").exists());
}

#[test]
fn lint_from_a_folder_below_reads_the_properties_above_it() {
    let dir = TempDir::new("lint-below");
    site(&dir, "");
    let out = dkt(&dir.path("docs"), &["lint", "deck.md"]);
    let text = stdout(&out);
    assert!(!out.status.success());
    assert!(
        text.contains(
            "deck.md:1:1: narration-missing: docs/narration/deck-2-1.mp3 is not recorded"
        ),
        "{text}"
    );
}

#[test]
fn lint_reports_the_missing_clips_and_the_signs_of_a_text() {
    let dir = TempDir::new("lint");
    site(&dir, "");
    dir.file(
        "docs/deck.md",
        &deck("Hello there.").replace("Step `one`.", "Read a/b first."),
    );
    let out = dkt(&dir.0, &["lint", "docs/deck.md"]);
    let text = stdout(&out);
    assert!(!out.status.success());
    assert!(
        text.contains(
            "docs/deck.md:1:1: narration-missing: docs/narration/deck-2-1.mp3 is not recorded"
        ),
        "{text}"
    );
    assert!(
        text.contains("narration-signs: the text of docs/narration/deck-flow-1.mp3 holds /"),
        "{text}"
    );
    let out = dkt(
        &dir.0,
        &[
            "lint",
            "--disable",
            "narration-missing",
            "--disable",
            "narration-signs",
            "docs/deck.md",
        ],
    );
    assert!(out.status.success(), "{}", stdout(&out));
}

#[test]
fn a_chain_of_moves_keeps_each_file_with_its_hash() {
    let dir = TempDir::new("chain");
    site(&dir, "");
    let slide = |caption: &str, title: &str| {
        format!("<!-- site: slide narration caption=\"{caption}\" -->\n\n## {title}\n\ntext\n\n")
    };
    let head = "<!-- site: page slides -->\n# Deck\n\n";
    dir.file(
        "docs/deck.md",
        &format!("{head}{}{}", slide("First.", "A"), slide("Second.", "B")),
    );
    assert!(dkt(&dir.0, &["narration", "record"]).status.success());
    let before = calls(&dir).len();
    dir.file(
        "docs/deck.md",
        &format!(
            "{head}{}{}{}",
            slide("New.", "N"),
            slide("First.", "A"),
            slide("Second.", "B")
        ),
    );
    let out = dkt(&dir.0, &["narration", "record"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(calls(&dir)[before..], ["v-en|New.".to_string()]);
    assert_eq!(dir.read("docs/narration/deck-2-1.mp3"), "ID3 v-en New.");
    assert_eq!(dir.read("docs/narration/deck-3-1.mp3"), "ID3 v-en First.");
    assert_eq!(dir.read("docs/narration/deck-4-1.mp3"), "ID3 v-en Second.");
    let states: Vec<serde_json::Value> = list(&dir)
        .into_iter()
        .filter(|c| c["language"] == "en")
        .map(|c| c["state"].clone())
        .collect();
    assert!(states.iter().all(|s| s == "fresh"), "{states:?}");
}
