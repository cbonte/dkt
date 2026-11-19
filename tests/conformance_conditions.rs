//! The conformance cases of the reader conditions, in `tests/conformance/conditions`.
//!
//! Each case is built with the current dkt and compared with its `output`.
//! Each reader of the case prunes the build with `dkt prune`, compared with its `expected`.
//! No expected output holds a trace of a condition.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The folder of the cases.
fn cases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance/conditions")
}

/// A scratch folder of this test, below the folder cargo gives the integration tests.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("conditions-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch folder");
    dir
}

/// Whether a file of a build is compared: every file but the style sheets and the scripts of
/// the theme at the root.
fn compared(rel: &str) -> bool {
    rel.contains('/') || rel == "fragment.css" || !(rel.ends_with(".js") || rel.ends_with(".css"))
}

/// The files of a folder that are compared, by their path from it.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, rel: &str, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir.join(rel))
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.join(rel).display()))
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            if entry.path().is_dir() {
                walk(dir, &path, out);
            } else if compared(&path) {
                out.insert(path, std::fs::read(entry.path()).expect("read a file"));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, "", &mut out);
    out
}

/// Fails with the first file that differs between two folders.
fn same(got: &Path, want: &Path, what: &str) {
    let (got, want) = (tree(got), tree(want));
    let names = |t: &BTreeMap<String, Vec<u8>>| t.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&got), names(&want), "{what}: the files differ");
    for (name, bytes) in &want {
        assert!(
            got[name] == *bytes,
            "{what}: {name} differs\n--- got\n{}\n--- want\n{}",
            String::from_utf8_lossy(&got[name]),
            String::from_utf8_lossy(bytes)
        );
    }
}

fn dkt(args: &[&str], dir: &Path) {
    let out = Command::new(env!("CARGO_BIN_EXE_dkt"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run dkt");
    assert!(
        out.status.success(),
        "dkt {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The names, the attributes and the values that the properties of a case declare.
fn words_of(dkt_toml: &str) -> Vec<String> {
    let table: toml::Table = dkt_toml.parse().expect("the properties of a case");
    let mut out = Vec::new();
    if let Some(conditions) = table.get("conditions").and_then(|c| c.as_table()) {
        out.extend(conditions.keys().cloned());
    }
    if let Some(reader) = table.get("reader").and_then(|r| r.as_table()) {
        for (name, values) in reader {
            out.push(name.clone());
            for v in values.as_array().into_iter().flatten() {
                out.extend(v.as_str().map(str::to_string));
            }
        }
    }
    out
}

#[test]
fn every_case_builds_as_written_and_prunes_as_expected_for_each_reader() {
    let mut found = 0;
    let mut entries: Vec<PathBuf> = std::fs::read_dir(cases())
        .expect("the cases")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    for case in entries {
        let name = case.file_name().unwrap().to_string_lossy().into_owned();
        let built = scratch(&format!("{name}-built"));
        let out = built.join("out");
        dkt(
            &[
                "site",
                "site/dkt.toml",
                "-o",
                out.to_str().unwrap(),
                "--render",
                "host",
            ],
            &case,
        );
        same(&out, &case.join("output"), &format!("{name}: the build"));
        let words = words_of(&std::fs::read_to_string(case.join("site/dkt.toml")).unwrap());
        let mut readers: Vec<PathBuf> = std::fs::read_dir(case.join("readers"))
            .expect("the readers of a case")
            .flatten()
            .map(|e| e.path())
            .collect();
        readers.sort();
        assert!(!readers.is_empty(), "{name} has no reader");
        for reader in readers {
            let who = reader.file_stem().unwrap().to_string_lossy().into_owned();
            let pruned = built.join(format!("pruned-{who}"));
            dkt(
                &[
                    "prune",
                    out.to_str().unwrap(),
                    "--reader",
                    reader.to_str().unwrap(),
                    "-o",
                    pruned.to_str().unwrap(),
                ],
                &case,
            );
            let expected = case.join("expected").join(&who);
            same(&pruned, &expected, &format!("{name}: the reader {who}"));
            for (file, bytes) in tree(&expected) {
                let text = String::from_utf8_lossy(&bytes);
                for trace in [
                    "dkt-if",
                    "dkt-unless",
                    "\"conditions\"",
                    "\"reader\"",
                    "\"files\"",
                ]
                .iter()
                .map(|t| t.to_string())
                .chain(words.iter().cloned())
                {
                    assert!(
                        !text.contains(&trace),
                        "{name}: the reader {who}: {file} holds {trace}"
                    );
                }
            }
            found += 1;
        }
    }
    assert!(found >= 3, "the cases hold {found} readers");
    let _ = std::fs::remove_dir_all(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("conditions-{}", std::process::id())),
    );
}
