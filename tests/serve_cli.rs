//! End-to-end tests of `dkt serve`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir =
            std::env::temp_dir().join(format!("dkt-serve-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    fn file(&self, name: &str, content: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
        std::fs::write(&path, content).expect("write file");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A running server, stopped when it goes out of scope.
struct Server {
    child: Child,
    address: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start(dir: &TempDir) -> Server {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dkt"))
        .arg("serve")
        .arg(dir.0.join("dkt.toml"))
        .args(["--address", "127.0.0.1:0", "--output"])
        .arg(dir.0.join("out"))
        .stderr(Stdio::piped())
        .spawn()
        .expect("run dkt");
    let mut lines = BufReader::new(child.stderr.take().expect("stderr")).lines();
    let address = loop {
        let line = lines.next().expect("a line").expect("read");
        if let Some(url) = line.strip_prefix("dkt serve: http://")
            && url.ends_with('/')
        {
            break url.trim_end_matches('/').to_string();
        }
    };
    // The rest of the output is left to the pipe.
    std::thread::spawn(move || for _ in lines {});
    Server { child, address }
}

fn get(server: &Server, path: &str) -> (String, String) {
    let mut stream = TcpStream::connect(&server.address).expect("connect");
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    (head.to_string(), body.to_string())
}

fn wait_for(server: &Server, path: &str, needle: &str) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if get(server, path).1.contains(needle) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

const CONFIG: &str = "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n";

#[test]
fn a_page_is_served_with_the_script_that_reloads_it() {
    let dir = TempDir::new("page");
    dir.file("dkt.toml", CONFIG);
    dir.file("a.md", "# Alpha\n\nText.\n");
    let server = start(&dir);
    let (head, body) = get(&server, "/a/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("text/html"));
    assert!(body.contains("Alpha"));
    assert!(body.contains("/__dkt/events"));
    let (head, _) = get(&server, "/a");
    assert!(head.starts_with("HTTP/1.1 301"), "{head}");
    assert!(head.contains("Location: /a/"));
    let (head, _) = get(&server, "/nope/");
    assert!(head.starts_with("HTTP/1.1 404"));
    let (head, _) = get(&server, "/../dkt.toml");
    assert!(
        head.starts_with("HTTP/1.1 400") || head.starts_with("HTTP/1.1 404"),
        "{head}"
    );
}

#[test]
fn a_change_of_a_source_builds_the_site_again() {
    let dir = TempDir::new("change");
    dir.file("dkt.toml", CONFIG);
    dir.file("a.md", "# Alpha\n\nText.\n");
    let server = start(&dir);
    assert!(wait_for(&server, "/a/", "Alpha"));
    dir.file("a.md", "# Alpha\n\nNew words here.\n");
    assert!(
        wait_for(&server, "/a/", "New words here."),
        "not built again"
    );
}

#[test]
fn a_page_that_does_not_build_shows_why_and_the_next_fix_builds_it() {
    let dir = TempDir::new("failure");
    dir.file("dkt.toml", CONFIG);
    dir.file("a.md", "# Alpha\n\nSee [nowhere](missing.md).\n");
    let server = start(&dir);
    let (head, body) = get(&server, "/a/");
    assert!(head.starts_with("HTTP/1.1 503"), "{head}");
    assert!(body.contains("The site does not build"));
    assert!(body.contains("missing.md"));
    dir.file("a.md", "# Alpha\n\nFixed.\n");
    assert!(wait_for(&server, "/a/", "Fixed."));
}

#[test]
fn the_stream_of_events_tells_a_page_to_reload() {
    let dir = TempDir::new("events");
    dir.file("dkt.toml", CONFIG);
    dir.file("a.md", "# Alpha\n\nText.\n");
    let server = start(&dir);
    let mut stream = TcpStream::connect(&server.address).unwrap();
    stream
        .write_all(b"GET /__dkt/events HTTP/1.1\r\nHost: x\r\n\r\n")
        .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut reader = BufReader::new(stream);
    let mut head = String::new();
    reader.read_line(&mut head).unwrap();
    assert!(head.starts_with("HTTP/1.1 200"));
    dir.file("a.md", "# Alpha\n\nChanged.\n");
    let start = Instant::now();
    let mut seen = String::new();
    while start.elapsed() < Duration::from_secs(10) && !seen.contains("event: reload") {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        seen.push_str(&line);
    }
    assert!(seen.contains("event: reload"), "{seen}");
}

#[test]
fn the_theme_embed_shows_each_fragment_in_a_bare_page() {
    let dir = TempDir::new("embed");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"embed\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# Alpha\n\nText.\n");
    let server = start(&dir);
    let (head, body) = get(&server, "/a/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("text/html"));
    assert!(
        body.contains("<link rel=\"stylesheet\" href=\"/dkt.css\">"),
        "{body}"
    );
    assert!(body.contains("<script src=\"/widgets.js\" defer></script>"));
    assert!(body.contains("<div class=\"dkt\" lang=\"en\" data-dkt-page=\"/a/\">"));
    assert!(body.contains("Alpha"));
    assert!(body.contains("/__dkt/events"));
    let (head, body) = get(&server, "/a/fragment.html");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.starts_with("<div class=\"dkt\""));
    let (head, _) = get(&server, "/manifest.json");
    assert!(head.contains("application/json"), "{head}");
}

#[test]
fn a_file_that_a_page_cites_is_served_without_an_asset_entry() {
    let dir = TempDir::new("cited");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\ndir = \"docs\"\n",
    );
    dir.file("docs/index.md", "# Home\n\nThe home.\n");
    dir.file("docs/guide/a.md", "# A\n\n![shot](img/shot.png)\n");
    dir.file("docs/guide/img/shot.png", "shot");
    dir.file("docs/guide/img/unused.png", "unused");
    let server = start(&dir);
    let (head, body) = get(&server, "/guide/a/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("src=\"/guide/img/shot.png\""), "{body}");
    let (head, body) = get(&server, "/guide/img/shot.png");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(body, "shot");
    let (head, _) = get(&server, "/guide/img/unused.png");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");
}
