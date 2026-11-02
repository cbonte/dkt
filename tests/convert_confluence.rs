//! `dkt convert --to confluence` writes the storage format.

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
fn a_document_becomes_storage_format() {
    let out = convert(&["--to", "confluence"], "text\n");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "<p>text</p>\n");
}

#[test]
fn a_document_of_another_format_is_converted_first() {
    let out = convert(
        &["--to", "confluence", "--format", "rst"],
        "Tool\n====\n\nSome text.\n",
    );
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("<h1>Tool</h1>"));
}

#[test]
fn a_width_is_refused() {
    let out = convert(&["--to", "confluence", "--width", "80"], "text\n");
    assert!(!out.status.success());
}
