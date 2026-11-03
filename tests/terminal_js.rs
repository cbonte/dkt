//! The terminal screen of the script: its logic is checked with node when it is installed, and it
//! must give the rows that the screen of the build gives.

use std::io::Write;
use std::process::{Command, Stdio};

use dkt::screen::Screen;
use serde_json::{Value, json};

/// A case: the size of the screen and its events, as a code and a text.
type Case = (usize, usize, Vec<(char, String)>);

fn has_node() -> bool {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the terminal screen is not checked");
        return false;
    }
    true
}

#[test]
fn the_logic_of_the_screen_holds() {
    if !has_node() {
        return;
    }
    let out = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/terminal_core.js"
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

/// The pieces of output that the cases are made of.
const PIECES: &[&str] = &[
    "a",
    "bc",
    "\u{e9}",
    "\u{4e2d}",
    "e\u{301}",
    "\r\n",
    "\r",
    "\n",
    "\t",
    "\u{8}",
    "\x1b[1;5H",
    "\x1b[3;2H",
    "\x1b[2J",
    "\x1b[1J",
    "\x1b[J",
    "\x1b[K",
    "\x1b[1K",
    "\x1b[2K",
    "\x1b[3A",
    "\x1b[2B",
    "\x1b[4C",
    "\x1b[2D",
    "\x1b[2E",
    "\x1b[F",
    "\x1b[3G",
    "\x1b[2d",
    "\x1b[2;4r",
    "\x1b[r",
    "\x1b[L",
    "\x1b[2M",
    "\x1b[2@",
    "\x1b[2P",
    "\x1b[3X",
    "\x1b[S",
    "\x1b[2T",
    "\x1b7",
    "\x1b8",
    "\x1b[s",
    "\x1b[u",
    "\x1bM",
    "\x1bD",
    "\x1bE",
    "\x1b(0qxlk\x1b(B",
    "\x0e",
    "\x0f",
    "\x1b[?1049h",
    "\x1b[?1049l",
    "\x1b[?47h",
    "\x1b[?7l",
    "\x1b[?7h",
    "\x1b[?6h",
    "\x1b[?6l",
    "\x1b[?25l",
    "\x1b[?25h",
    "\x1b[4h",
    "\x1b[4l",
    "\x1b[3b",
    "\x1b[31m",
    "\x1b[44m",
    "\x1b[0m",
    "\x1b[1;7m",
    "\x1b[38;5;200m",
    "\x1b[38;2;1;2;3m",
    "\x1b]0;t\x07",
    "\x1b[99z",
    "\x1b[!p",
    "\x1bc",
    "\x1b[2I",
    "\x1b[Z",
    "xyz",
    "long text that wraps around the edge of the screen",
];

/// The rows of the screen of the build, as the script gives them.
fn rows_of(screen: &Screen) -> Vec<String> {
    screen
        .lines()
        .iter()
        .map(|line| {
            line.iter()
                .filter(|c| !c.is_continuation())
                .map(|c| format!("{}{}", c.ch, c.extra.as_deref().unwrap_or("")))
                .collect::<String>()
                .trim_end_matches(' ')
                .to_string()
        })
        .collect()
}

#[test]
fn the_script_and_the_build_give_the_same_screen() {
    if !has_node() {
        return;
    }
    let mut cases: Vec<Case> = Vec::new();
    // The recording of the examples.
    let cast = include_str!("fixtures/widgets/monitor.cast");
    let mut lines = cast.lines();
    let header: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
    let events = lines
        .map(|l| {
            let (_, code, data): (f64, String, String) = serde_json::from_str(l).unwrap();
            (code.chars().next().unwrap(), data)
        })
        .collect();
    cases.push((
        header["width"].as_u64().unwrap() as usize,
        header["height"].as_u64().unwrap() as usize,
        events,
    ));
    // Output made of pieces, on screens of several sizes.
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for n in 0..300 {
        let (cols, rows) = [(8, 4), (12, 5), (3, 3), (20, 6), (1, 1), (2, 5)][n % 6];
        let mut text = String::new();
        for _ in 0..(next() % 40 + 5) {
            text.push_str(PIECES[(next() % PIECES.len() as u64) as usize]);
        }
        let mut events = vec![('o', text)];
        if n % 7 == 0 {
            events.push(('r', "6x3".to_string()));
            events.push(('o', "ab\r\ncd\x1b[1;1Hz".to_string()));
        }
        cases.push((cols, rows, events));
    }
    let input: Vec<Value> = cases
        .iter()
        .map(|(cols, rows, events)| {
            json!({
                "cols": cols,
                "rows": rows,
                "events": events
                    .iter()
                    .map(|(code, data)| json!([code.to_string(), data]))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut child = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/terminal_parity.js"
        ))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run node");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(Value::Array(input).to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let script: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(script.len(), cases.len());
    for (k, ((cols, rows, events), got)) in cases.iter().zip(&script).enumerate() {
        let mut screen = Screen::new(*cols, *rows);
        for (code, data) in events {
            if *code == 'r' {
                let (c, r) = data.split_once('x').unwrap();
                screen.resize(c.parse().unwrap(), r.parse().unwrap());
            } else {
                screen.feed(data);
            }
        }
        let want = rows_of(&screen);
        let have: Vec<String> = got["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(have, want, "case {k}: {events:?}");
        let cursor = screen.cursor();
        let have_cursor = got["cursor"].as_array().map(|c| {
            (
                c[0].as_u64().unwrap() as usize,
                c[1].as_u64().unwrap() as usize,
            )
        });
        assert_eq!(have_cursor, cursor, "cursor of case {k}: {events:?}");
        assert_eq!(
            got["addressed"].as_bool().unwrap(),
            screen.addressed(),
            "case {k}"
        );
    }
}
