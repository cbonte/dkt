//! The style of a repository in dkt.toml: the defaults of `dkt fmt`, `dkt toc` and `dkt lint`.
//!
//! A command reads the dkt.toml of the folder of a file, or of the nearest folder above it.
//! Its command line wins over the file, and the file wins over its defaults.

use std::path::PathBuf;
use std::process::{Command, Output};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("dkt-project-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        Dir(dir)
    }

    fn file(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dkt"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .expect("run dkt")
    }

    fn out(&self, args: &[&str]) -> String {
        String::from_utf8_lossy(&self.run(args).stdout).into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PARAGRAPH: &str = "One two three four five six seven eight nine ten.\n\n- item\n";

#[test]
fn fmt_takes_its_width_and_bullet_from_the_properties_above_the_file() {
    let dir = Dir::new("fmt");
    dir.file("dkt.toml", "[fmt]\nwidth = 20\nbullet = \"*\"\n");
    dir.file("docs/a.md", PARAGRAPH);
    let out = dir.out(&["fmt", "docs/a.md"]);
    assert!(out.lines().all(|l| l.chars().count() <= 20), "{out}");
    assert!(out.contains("* item"), "{out}");
    let out = dir.out(&["fmt", "docs/a.md", "--width", "0", "--bullet", "-"]);
    assert!(
        out.contains("One two three four five six seven eight nine ten."),
        "the command line wins: {out}"
    );
    assert!(out.contains("- item"), "{out}");
}

#[test]
fn fmt_keeps_its_defaults_without_a_table() {
    let dir = Dir::new("fmt-none");
    dir.file("dkt.toml", "[site]\ntitle = \"T\"\n");
    dir.file("docs/a.md", PARAGRAPH);
    let out = dir.out(&["fmt", "docs/a.md"]);
    assert!(out.contains("- item"), "{out}");
    assert!(
        out.contains("One two three four five six seven eight nine ten."),
        "{out}"
    );
}

#[test]
fn toc_takes_its_depths_bullet_and_marker_from_the_properties() {
    let dir = Dir::new("toc");
    dir.file(
        "dkt.toml",
        "[toc]\nmax_depth = 2\nbullet = \"*\"\nmarker = \"contents\"\n",
    );
    dir.file(
        "docs/a.md",
        "# T\n\n<!-- contents -->\n<!-- /contents -->\n\n## A\n\n### B\n",
    );
    let out = dir.out(&["toc", "docs/a.md"]);
    assert!(out.contains("* [A](#a)"), "{out}");
    assert!(!out.contains("[B]"), "{out}");
    let out = dir.out(&["toc", "docs/a.md", "--max-depth", "3"]);
    assert!(out.contains("[B](#b)"), "the command line wins: {out}");
}

#[test]
fn lint_takes_its_rules_from_the_properties_and_the_command_line_wins() {
    let dir = Dir::new("lint");
    dir.file("dkt.toml", "[lint]\nenable = [\"line-length\"]\n");
    let long = format!("# T\n\n{}\n", "word ".repeat(40));
    dir.file("docs/a.md", &long);
    let out = dir.out(&["lint", "docs/a.md"]);
    assert!(out.contains("line-length"), "{out}");
    let out = dir.out(&["lint", "docs/a.md", "--disable", "line-length"]);
    assert!(!out.contains("line-length"), "the command line wins: {out}");
}

#[test]
fn lint_reports_a_stale_page_after_the_days_of_the_properties() {
    let dir = Dir::new("stale");
    dir.file("dkt.toml", "[lint]\nstale_after = 30\n");
    dir.file(
        "docs/a.md",
        "<!-- site: page reviewed=2020-01-01 -->\n\n# T\n\nText.\n",
    );
    let out = dir.out(&["lint", "docs/a.md"]);
    assert!(out.contains("page-stale"), "{out}");
    let out = dir.out(&["lint", "docs/a.md", "--disable", "page-stale"]);
    assert!(!out.contains("page-stale"), "{out}");
}

#[test]
fn an_unknown_key_of_these_tables_stops_the_command() {
    let dir = Dir::new("unknown");
    dir.file("docs/a.md", PARAGRAPH);
    for (table, command) in [("fmt", "fmt"), ("toc", "toc"), ("lint", "lint")] {
        dir.file("dkt.toml", &format!("[{table}]\nwidht = 3\n"));
        let out = dir.run(&[command, "docs/a.md"]);
        assert!(!out.status.success(), "{table}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("widht"), "{table}: {err}");
    }
}
