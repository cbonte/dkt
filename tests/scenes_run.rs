//! The runner of the scenes language plays the cases of `tests/js/scenes_cases.json`.
//! The trees come from the reader in Rust, so both halves of the language are tested together.

use std::io::Write;
use std::process::{Command, Stdio};

use dkt::scenes::parse;
use serde_json::Value;

#[test]
fn the_runner_plays_the_cases() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the runner of the scenes is not checked");
        return;
    }
    let root = env!("CARGO_MANIFEST_DIR");
    let text = std::fs::read_to_string(format!("{root}/tests/js/scenes_cases.json")).unwrap();
    let mut cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    for case in &mut cases {
        let src = case["src"].as_str().unwrap().to_string();
        let ast = parse(&src)
            .unwrap_or_else(|e| panic!("{}: {e}", case["name"]))
            .to_json();
        case["ast"] = ast;
    }
    let mut child = Command::new("node")
        .arg(format!("{root}/tests/js/scenes_run.js"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run node");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(serde_json::to_string(&cases).unwrap().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_names_checked_at_build_are_the_names_the_figure_offers() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the names of the scenes are not checked");
        return;
    }
    let root = env!("CARGO_MANIFEST_DIR");
    let mut child = Command::new("node")
        .arg(format!("{root}/tests/js/scenes_names.js"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run node");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            serde_json::to_string(dkt::scenes::names::FIGURE_NAMES)
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_sound_is_silent_until_turned_on_and_while_a_step_is_sought() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the sound is not checked");
        return;
    }
    let root = env!("CARGO_MANIFEST_DIR");
    let mut child = Command::new("node")
        .arg(format!("{root}/tests/js/sound.js"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run node");
    let lists = serde_json::json!({
        "cues": dkt::scenes::figure::CUES,
        "themes": dkt::scenes::figure::THEMES,
    });
    child
        .stdin
        .take()
        .unwrap()
        .write_all(lists.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_kit_of_the_scenes_holds() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the kit of the scenes is not checked");
        return;
    }
    let out = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/scenes_kit.js"
        ))
        .output()
        .expect("run node");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_camera_frames_in_the_shape_of_the_figure() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the camera of the scenes is not checked");
        return;
    }
    let out = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/scenes_camera.js"
        ))
        .output()
        .expect("run node");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn each_run_starts_from_the_drawing_as_drawn() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the drawing of the scenes is not checked");
        return;
    }
    let out = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/scenes_drawing.js"
        ))
        .output()
        .expect("run node");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_seek_writes_no_word_of_the_steps_it_passes() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the words of the scenes are not checked");
        return;
    }
    let out = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/scenes_flash.js"
        ))
        .output()
        .expect("run node");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
