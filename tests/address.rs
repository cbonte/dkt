//! A document at an address is read as a file is.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;

const PAGE: &str = "# Remote\n\nSome **bold** text.\n";

/// Serves `body` to each request on a free port, and returns the address of `name`.
fn serve(name: &str, body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = format!("http://{}/{name}", listener.local_addr().expect("address"));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request);
            let answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    address
}

fn dkt(args: &[&str], dir: Option<&Path>) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dkt"));
    command.args(args);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command.output().expect("run dkt")
}

#[test]
fn convert_reads_an_address_and_takes_its_format_from_the_name() {
    let url = serve("remote.md", PAGE);
    let out = dkt(&["convert", &url], None);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.starts_with("# Remote\n"), "{text}");
}

#[test]
fn an_address_that_does_not_answer_is_an_error() {
    let out = dkt(&["convert", "http://127.0.0.1:1/remote.md"], None);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("cannot fetch http://127.0.0.1:1/remote.md"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_site_page_can_be_an_address() {
    let url = serve("remote.md", PAGE);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("address-site");
    std::fs::create_dir_all(dir.join("templates")).expect("create dir");
    std::fs::write(
        dir.join("dkt.toml"),
        format!(
            "[site]\ntitle = \"t\"\nbase_url = \"http://x\"\n[home]\ntemplate = \"index.html\"\n[[page]]\nsrc = \"{url}\"\ntitle = \"Remote page\"\n"
        ),
    )
    .expect("write config");
    std::fs::write(
        dir.join("templates/index.html"),
        "{% extends \"base.html\" %}{% block main %}x{% endblock %}",
    )
    .expect("write template");
    let out = dkt(&["site", "dkt.toml", "-o", "out"], Some(&dir));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let page = std::fs::read_to_string(dir.join("out/remote/index.html")).expect("the page");
    assert!(
        page.contains("Remote page") && page.contains("<strong>bold</strong>"),
        "{page}"
    );
}

#[test]
fn an_openapi_description_takes_its_format_from_the_name() {
    let url = serve(
        "openapi.yaml",
        "openapi: 3.0.3\ninfo:\n  title: Shop\n  version: 1.0.0\npaths: {}\n",
    );
    let out = dkt(&["convert", &url], None);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.starts_with("# Shop\n\nVersion 1.0.0, OpenAPI 3.0.3."),
        "{text}"
    );
}
