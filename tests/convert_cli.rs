//! End-to-end tests of `dkt convert`.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dkt"))
        .arg("convert")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn dkt convert");
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(stdin.as_bytes())
        .expect("write stdin");
    child.wait_with_output().expect("wait")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).expect("utf-8 output")
}

#[test]
fn a_rst_input_comes_out_as_markdown_and_can_be_wrapped() {
    let rst = "Doc\n===\n\nA *word* and ``code``, and a long enough sentence to be wrapped at a narrow width.\n\nPart\n----\n\n* one\n* two\n";
    let out = run(&["--format", "rst"], rst);
    assert!(out.status.success());
    let md = stdout(&out);
    assert!(md.starts_with("# Doc\n"), "{md}");
    assert!(
        md.contains(
            "A *word* and `code`, and a long enough sentence to be wrapped at a narrow width.\n"
        ),
        "{md}"
    );
    assert!(md.contains("## Part"), "{md}");

    let wrapped = stdout(&run(&["--format", "rst", "--width", "30"], rst));
    assert!(
        wrapped.lines().all(|l| l.chars().count() <= 30),
        "{wrapped}"
    );
    assert!(wrapped.contains("- one\n- two"), "{wrapped}");
}

#[test]
fn the_extension_gives_the_format_and_an_unknown_one_is_an_error() {
    let dir = std::env::temp_dir().join(format!("dkt-convert-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let rst = dir.join("a.rst");
    std::fs::write(&rst, "Title\n=====\n\nbody\n").expect("write");
    let out = run(&[rst.to_str().expect("a path")], "");
    assert!(stdout(&out).contains("# Title"), "{}", stdout(&out));
    let txt = dir.join("a.txt");
    std::fs::write(&txt, "x\n").expect("write");
    let out = run(&[txt.to_str().expect("a path")], "");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("from its extension"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_asciidoc_file_comes_out_as_markdown() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("asciidoc-convert");
    std::fs::create_dir_all(&dir).expect("create dir");
    std::fs::write(
        dir.join("main.adoc"),
        "= Doc\n:name: dkt\n\n{name} reads *AsciiDoc*.\n\n== Part\n\ninclude::part.adoc[]\n",
    )
    .expect("write main");
    std::fs::write(dir.join("part.adoc"), "* one\n* two\n").expect("write part");
    let out = run(&[dir.join("main.adoc").to_str().expect("a path")], "");
    let text = stdout(&out);
    assert!(text.contains("# Doc"), "{text}");
    assert!(text.contains("dkt reads **AsciiDoc**."), "{text}");
    assert!(text.contains("## Part\n\n- one\n- two"), "{text}");
}

#[test]
fn a_literalinclude_and_the_file_of_a_csv_table_take_the_text_of_their_files() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rst-files");
    std::fs::create_dir_all(&dir).expect("create dir");
    std::fs::write(dir.join("code.py"), "def f():\n    return 1\n\nx = 2\n").expect("write code");
    std::fs::write(dir.join("data.csv"), "a,b\n1,2\n").expect("write csv");
    std::fs::write(
        dir.join("main.rst"),
        "Doc\n===\n\n.. literalinclude:: code.py\n   :lines: 1-2\n\n.. csv-table::\n   :file: data.csv\n   :header-rows: 1\n",
    )
    .expect("write main");
    let out = run(&[dir.join("main.rst").to_str().expect("a path")], "");
    let text = stdout(&out);
    assert!(
        text.contains("```python\ndef f():\n    return 1\n```"),
        "{text}"
    );
    assert!(
        text.contains("| a | b |\n| --- | --- |\n| 1 | 2 |"),
        "{text}"
    );
}

#[test]
fn an_included_file_takes_the_place_of_its_directive() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rst-include");
    std::fs::create_dir_all(dir.join("part")).expect("create dir");
    std::fs::write(
        dir.join("main.rst"),
        "Doc\n===\n\nBefore.\n\n.. include:: part/inner.txt\n\nAfter.\n\n* item\n\n  .. include:: part/inner.txt\n     :start-after: START\n\n.. include:: missing.txt\n",
    )
    .expect("write main");
    std::fs::write(
        dir.join("part/inner.txt"),
        "Included text with ``code``.\n\n.. include:: deeper.txt\n\nSTART\nOnly this.\n",
    )
    .expect("write inner");
    std::fs::write(dir.join("part/deeper.txt"), "From deeper.\n").expect("write deeper");
    let out = Command::new(env!("CARGO_BIN_EXE_dkt"))
        .arg("convert")
        .arg(dir.join("main.rst"))
        .output()
        .expect("run dkt convert");
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        text.contains(
            "Before.\n\nIncluded text with `code`.\n\nFrom deeper.\n\nSTART Only this.\n\nAfter."
        ),
        "{text}"
    );
    assert!(text.contains("- item\n\n  Only this."), "{text}");
    assert!(text.contains(".. include:: missing.txt"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder of the build for the files of a test, emptied first.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/convert-cli")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_diagram_file_becomes_a_standalone_svg() {
    let dir = scratch("one");
    let src = dir.join("flow.mmd");
    std::fs::write(&src, "flowchart LR\n  A[Client] --> B[Server]\n").unwrap();
    let out = run(&[src.to_str().unwrap(), "--to", "svg"], "");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = stdout(&out);
    assert!(svg.starts_with("<svg"), "{svg}");
    assert!(
        svg.contains("svg:root{color-scheme:light dark;color:CanvasText}"),
        "{svg}"
    );
    assert!(svg.contains("Client"), "{svg}");

    let dot = run(&["--format", "dot", "--to", "svg"], "digraph { a -> b }\n");
    assert!(
        dot.status.success(),
        "{}",
        String::from_utf8_lossy(&dot.stderr)
    );
    assert!(stdout(&dot).starts_with("<svg"));

    let file = dir.join("flow.svg");
    let written = run(
        &[
            src.to_str().unwrap(),
            "--to",
            "svg",
            "-o",
            file.to_str().unwrap(),
        ],
        "",
    );
    assert!(written.status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), svg);
}

#[test]
fn every_diagram_of_a_document_becomes_a_file_of_the_folder() {
    let dir = scratch("doc");
    let src = dir.join("guide.md");
    std::fs::write(
        &src,
        "# Guide\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\ntext\n\n```dot\ndigraph { c -> d }\n```\n",
    )
    .unwrap();
    let out_dir = dir.join("svg");
    let out = run(
        &[
            src.to_str().unwrap(),
            "--to",
            "svg",
            "-o",
            out_dir.to_str().unwrap(),
        ],
        "",
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut names: Vec<String> = std::fs::read_dir(&out_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["guide-1.svg", "guide-2.svg"]);
    let second = std::fs::read_to_string(out_dir.join("guide-2.svg")).unwrap();
    assert!(
        second.contains('c') && second.starts_with("<svg"),
        "{second}"
    );
}

#[test]
fn svg_refuses_what_it_cannot_write() {
    let doc = run(
        &["--to", "svg"],
        "```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    assert!(!doc.status.success());
    assert!(String::from_utf8_lossy(&doc.stderr).contains("-o"));

    let none = run(&["--to", "svg", "-o", "unused"], "# No diagram\n");
    assert!(!none.status.success());
    assert!(String::from_utf8_lossy(&none.stderr).contains("no mermaid or dot block"));

    let unknown = run(
        &["--format", "mermaid", "--to", "svg"],
        "gitGraph\n  commit\n",
    );
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("not drawn"));

    let wrapped = run(
        &["--format", "mermaid", "--to", "svg", "--width", "80"],
        "flowchart LR\n  A --> B\n",
    );
    assert!(!wrapped.status.success());
}
