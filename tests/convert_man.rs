//! `dkt convert --to man` writes a manual page.

use std::io::Write;
use std::process::{Command, Stdio};

fn convert(args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dkt"))
        .arg("convert")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run dkt");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write");
    child.wait_with_output().expect("wait")
}

#[test]
fn a_document_becomes_a_page_of_the_given_section() {
    let out = convert(
        &["--to", "man", "--section", "7"],
        "# tool\n\n## Name\n\ntext\n",
    );
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        ".TH \"TOOL\" 7\n.SH \"Name\"\n.PP\ntext\n"
    );
}

#[test]
fn a_document_of_another_format_is_converted_first() {
    let out = convert(
        &["--to", "man", "--format", "rst"],
        "Tool\n====\n\nSome text.\n",
    );
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with(".TH \"TOOL\" 1\n"));
}

#[test]
fn a_width_and_an_unknown_target_are_refused() {
    let out = convert(&["--to", "man", "--width", "80"], "# t\n");
    assert!(!out.status.success());
    let out = convert(&["--to", "pdf"], "# t\n");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown target 'pdf'"));
}
