//! The machine of the slides walks its table of states and events with node, when it is installed.

use std::process::Command;

#[test]
fn the_machine_of_the_slides_holds_its_table() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the machine of the slides is not checked");
        return;
    }
    let out = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/slides_core.js"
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
