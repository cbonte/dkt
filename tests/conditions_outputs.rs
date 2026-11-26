//! The same conditions on every output of dkt.
//!
//! With `--render NAME`, an output keeps the blocks that `[render.NAME]` admits and removes the others.
//! Without it, a site and Confluence remove every conditional block.
//! Without it, the commands on a document, `convert`, `html` and `cat`, keep every block.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROPERTIES: &str = "[site]\ntitle = \"T\"\n\n[reader]\nrole = [\"client\", \"staff\"]\nfeature = \"*\"\n\n[conditions]\nstaff = { if = \"role = staff\" }\nbeta = { if = \"feature = beta\" }\n\n[render.some]\nconditions = [\"staff\"]\n\n[[page]]\nsrc = \"docs/a.md\"\n\n[confluence]\nurl = \"https://wiki.example.org\"\nspace = \"DOC\"\n";

const DOC: &str = "# A\n\nPublic text.\n\n<!-- site: if staff -->\n\nStaff text.\n\n<!-- site: end if -->\n\n<!-- site: if beta -->\n\nBeta text.\n\n<!-- site: end if -->\n";

struct Dir(PathBuf);

impl Dir {
    /// A folder with the properties file and the document, or with the document alone.
    fn new(name: &str, properties: bool) -> Dir {
        let dir =
            std::env::temp_dir().join(format!("dkt-conditions-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        if properties {
            std::fs::write(dir.join("dkt.toml"), PROPERTIES).unwrap();
        }
        std::fs::write(dir.join("docs/a.md"), DOC).unwrap();
        Dir(dir)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dkt"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .expect("run dkt")
    }

    /// The standard output of a run that succeeds.
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "dkt {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// The text of every file below `folder`.
    fn text_of(&self, folder: &str) -> String {
        fn walk(path: &Path, out: &mut String) {
            if path.is_dir() {
                for entry in std::fs::read_dir(path).unwrap() {
                    walk(&entry.unwrap().path(), out);
                }
            } else if let Ok(text) = std::fs::read_to_string(path) {
                out.push_str(&text);
            }
        }
        let mut out = String::new();
        walk(&self.0.join(folder), &mut out);
        out
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Whether `text` holds the public text, the block of `staff` and the block of `beta`.
fn blocks(text: &str) -> (bool, bool, bool) {
    (
        text.contains("Public text."),
        text.contains("Staff text."),
        text.contains("Beta text."),
    )
}

#[test]
fn every_output_with_a_render_keeps_what_it_admits_and_removes_the_rest() {
    let dir = Dir::new("render", true);
    dir.ok(&["site", "dkt.toml", "-o", "site", "--render", "some"]);
    assert_eq!(blocks(&dir.text_of("site/a")), (true, true, false), "site");
    dir.ok(&[
        "confluence",
        "export",
        "dkt.toml",
        "-o",
        "conf",
        "--render",
        "some",
    ]);
    assert_eq!(
        blocks(&dir.text_of("conf/pages")),
        (true, true, false),
        "confluence"
    );
    for to in ["markdown", "confluence", "man"] {
        let out = dir.ok(&["convert", "docs/a.md", "--to", to, "--render", "some"]);
        assert_eq!(blocks(&out), (true, true, false), "convert --to {to}");
    }
    for command in ["html", "cat"] {
        let out = dir.ok(&[command, "docs/a.md", "--render", "some"]);
        assert_eq!(blocks(&out), (true, true, false), "{command}");
    }
}

#[test]
fn a_site_and_confluence_without_a_render_remove_every_conditional_block() {
    let dir = Dir::new("public", true);
    dir.ok(&["site", "dkt.toml", "-o", "site"]);
    assert_eq!(blocks(&dir.text_of("site/a")), (true, false, false), "site");
    dir.ok(&["confluence", "export", "dkt.toml", "-o", "conf"]);
    assert_eq!(
        blocks(&dir.text_of("conf/pages")),
        (true, false, false),
        "confluence"
    );
}

#[test]
fn the_commands_on_a_document_keep_every_block_without_a_render() {
    let dir = Dir::new("document", false);
    for to in ["markdown", "confluence", "man"] {
        let out = dir.ok(&["convert", "docs/a.md", "--to", to]);
        assert_eq!(blocks(&out), (true, true, true), "convert --to {to}");
    }
    assert_eq!(
        blocks(&dir.ok(&["html", "docs/a.md"])),
        (true, true, true),
        "html"
    );
    assert_eq!(
        blocks(&dir.ok(&["cat", "docs/a.md"])),
        (true, true, true),
        "cat"
    );
}

#[test]
fn convert_with_a_render_reads_the_properties_of_a_folder_above_the_document() {
    let dir = Dir::new("above", true);
    let out = Command::new(env!("CARGO_BIN_EXE_dkt"))
        .current_dir(dir.0.join("docs"))
        .args(["convert", "a.md", "--render", "some"])
        .output()
        .expect("run dkt");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        blocks(&String::from_utf8_lossy(&out.stdout)),
        (true, true, false)
    );
}

#[test]
fn convert_with_a_render_stops_without_a_properties_file_or_its_render() {
    let dir = Dir::new("alone", false);
    let out = dir.run(&["convert", "docs/a.md", "--render", "some"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("no dkt.toml"), "{err}");
    let dir = Dir::new("unknown", true);
    let out = dir.run(&["convert", "docs/a.md", "--render", "other"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("[render.other]"), "{err}");
}
