//! A server for the pages of a site that rebuilds them when a source changes, and reloads the
//! pages that are open.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};

use crate::site::{self, Options};

/// How often the sources are looked at.
const POLL: Duration = Duration::from_millis(400);
/// How long the sources stay still before the site is built again.
const SETTLE: Duration = Duration::from_millis(150);

/// The path that a page opens its stream of events on.
pub const EVENTS: &str = "/__dkt/events";

/// The script that a page served by this module gets.
const SCRIPT: &str = "<script>(function(){var s=new EventSource(\"/__dkt/events\");\
var bar=null;\
s.addEventListener(\"reload\",function(){location.reload()});\
s.addEventListener(\"failure\",function(e){\
if(!bar){bar=document.createElement(\"pre\");\
bar.style.cssText=\"position:fixed;left:0;right:0;top:0;z-index:99999;margin:0;padding:10px 14px;\
background:#7f1d1d;color:#fff;font:13px/1.4 monospace;white-space:pre-wrap;max-height:50vh;overflow:auto\";\
document.body.appendChild(bar);}\
bar.textContent=JSON.parse(e.data);});\
s.addEventListener(\"ok\",function(){if(bar){bar.remove();bar=null;}});})();</script>";

/// What the threads of the server share.
struct Shared {
    root: PathBuf,
    clients: Mutex<Vec<TcpStream>>,
    /// Why the last build failed.
    failure: Mutex<Option<String>>,
}

impl Shared {
    fn send(&self, event: &str, data: &str) {
        let message = format!("event: {event}\ndata: {data}\n\n");
        let mut clients = self.clients.lock().unwrap_or_else(|e| e.into_inner());
        clients.retain_mut(|c| c.write_all(message.as_bytes()).is_ok() && c.flush().is_ok());
    }
}

/// What `serve` is asked to do.
pub struct Serve {
    pub config: PathBuf,
    /// The directory the pages are written to, a directory of the system when omitted.
    pub output: Option<PathBuf>,
    pub address: String,
    /// `NAME=PATH`: where a tree of the properties file lies.
    pub sources: Vec<String>,
    /// The render of `[render.NAME]` that sets which conditions the build keeps.
    pub render: Option<String>,
}

/// The media type of a file, from its extension.
pub(crate) fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" | "md" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The file that a request path names under `root`, none when it leaves the directory.
fn file_for(root: &Path, request: &str) -> Option<PathBuf> {
    let path = unescape(request.split(['?', '#']).next().unwrap_or(request));
    let mut file = root.to_path_buf();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if part == ".." || part == "." || part.contains('\\') || part.contains('\0') {
            return None;
        }
        file.push(part);
    }
    Some(file)
}

fn reply(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8], head_only: bool) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    if !head_only {
        let _ = stream.write_all(body);
    }
}

/// The page with the script that reloads it.
fn with_script(html: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(html);
    match text.rfind("</body>") {
        Some(at) => format!("{}{SCRIPT}{}", &text[..at], &text[at..]).into_bytes(),
        None => format!("{text}{SCRIPT}").into_bytes(),
    }
}

/// The page that shows the fragment of an embed build in the folder `dir`, as a host would:
/// the style and the script of the build, and the fragment as the body.
/// A folder with an `index.html`, or with no fragment, gets none.
fn bare_page(root: &Path, dir: &Path) -> Option<String> {
    if dir.join("index.html").exists() {
        return None;
    }
    let fragment = fs::read_to_string(dir.join(crate::site::embed::FRAGMENT)).ok()?;
    // The style and the scripts lie beside the manifest of the language of the page.
    let home = dir
        .ancestors()
        .take_while(|d| d.starts_with(root))
        .find(|d| d.join(crate::site::embed::MANIFEST).is_file())?;
    let rel = home.strip_prefix(root).ok()?;
    let mut base = String::new();
    for part in rel.components() {
        base.push('/');
        base.push_str(&part.as_os_str().to_string_lossy());
    }
    Some(format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>dkt serve</title>\n<link rel=\"stylesheet\" href=\"{base}/dkt.css\">\n<style>:root {{ color-scheme: light dark; }} body {{ max-width: 860px; margin: 24px auto; padding: 0 16px; }}</style>\n<script src=\"{base}/widgets.js\" defer></script>\n</head>\n<body>\n{fragment}</body>\n</html>\n"
    ))
}

fn failure_page(why: &str) -> Vec<u8> {
    format!(
        "<!doctype html><meta charset=\"utf-8\"><title>dkt serve</title><body><h1>The site does not build</h1><pre>{}</pre></body>",
        crate::escape::html(why)
    )
    .into_bytes()
}

fn handle(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(clone) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(clone);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    loop {
        let mut header = String::new();
        match reader.read_line(&mut header) {
            Ok(0) | Err(_) => break,
            Ok(_) if header.trim().is_empty() => break,
            Ok(_) => {}
        }
    }
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return;
    };
    let head_only = method == "HEAD";
    if method != "GET" && !head_only {
        return reply(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain",
            b"",
            false,
        );
    }
    if target.split('?').next() == Some(EVENTS) {
        let _ = stream.set_read_timeout(None);
        let open = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\n";
        if stream.write_all(open.as_bytes()).is_err() {
            return;
        }
        let failure = shared
            .failure
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(why) = failure {
            let data = serde_json::to_string(&why).unwrap_or_default();
            let _ = stream.write_all(format!("event: failure\ndata: {data}\n\n").as_bytes());
        }
        let _ = stream.flush();
        shared
            .clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(stream);
        return;
    }
    let Some(mut file) = file_for(&shared.root, target) else {
        return reply(
            &mut stream,
            "400 Bad Request",
            "text/plain",
            b"bad path",
            head_only,
        );
    };
    if file.is_dir() {
        let path = target.split(['?', '#']).next().unwrap_or(target);
        if !path.ends_with('/') {
            let head = format!(
                "HTTP/1.1 301 Moved Permanently\r\nLocation: {path}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            return;
        }
        if let Some(page) = bare_page(&shared.root, &file) {
            return reply(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                &with_script(page.as_bytes()),
                head_only,
            );
        }
        file.push("index.html");
    }
    match fs::read(&file) {
        Ok(bytes) if content_type(&file).starts_with("text/html") => {
            reply(
                &mut stream,
                "200 OK",
                content_type(&file),
                &with_script(&bytes),
                head_only,
            );
        }
        Ok(bytes) => reply(
            &mut stream,
            "200 OK",
            content_type(&file),
            &bytes,
            head_only,
        ),
        Err(_) => {
            let failure = shared
                .failure
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            match failure {
                Some(why) => reply(
                    &mut stream,
                    "503 Service Unavailable",
                    "text/html; charset=utf-8",
                    &with_script(&failure_page(&why)),
                    head_only,
                ),
                None => reply(
                    &mut stream,
                    "404 Not Found",
                    "text/plain",
                    b"not found",
                    head_only,
                ),
            }
        }
    }
}

/// A number that changes when a file under `dir` is added, removed or written.
/// The output directory and the directories of a repository are left out.
fn stamp(dir: &Path, skip: &Path) -> u64 {
    fn walk(dir: &Path, skip: &Path, hasher: &mut DefaultHasher) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path == skip || name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                walk(&path, skip, hasher);
            } else {
                path.hash(hasher);
                meta.len().hash(hasher);
                meta.modified()
                    .ok()
                    .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .hash(hasher);
            }
        }
    }
    let mut hasher = DefaultHasher::new();
    walk(dir, skip, &mut hasher);
    hasher.finish()
}

fn build(options: &Serve, out: &Path, base_url: &str) -> Result<usize> {
    let report = site::build(&Options {
        config: options.config.clone(),
        out: out.to_path_buf(),
        base_url: Some(base_url.to_string()),
        lint: true,
        only: Vec::new(),
        docs_version: None,
        sources: options.sources.clone(),
        render: options.render.clone(),
    })?;
    Ok(report.pages)
}

/// The directory of the system that a site is served from when no output is given.
fn default_output(config: &Path) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    fs::canonicalize(config)
        .unwrap_or_else(|_| config.to_path_buf())
        .hash(&mut hasher);
    std::env::temp_dir().join(format!("dkt-serve-{:016x}", hasher.finish()))
}

/// Serves the site and builds it again when a source changes. It does not return.
pub fn run(options: &Serve, ready: impl FnOnce(&str)) -> Result<()> {
    let address = options
        .address
        .to_socket_addrs()
        .with_context(|| format!("{} is not an address", options.address))?
        .next()
        .with_context(|| format!("{} is not an address", options.address))?;
    let listener =
        TcpListener::bind(address).with_context(|| format!("cannot listen on {address}"))?;
    let bound = listener.local_addr()?;
    let out = options
        .output
        .clone()
        .unwrap_or_else(|| default_output(&options.config));
    let base_url = format!("http://{bound}");
    let shared = Arc::new(Shared {
        root: out.clone(),
        clients: Mutex::new(Vec::new()),
        failure: Mutex::new(None),
    });
    let watched = options
        .config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    match build(options, &out, &base_url) {
        Ok(pages) => eprintln!("dkt serve: {pages} pages built"),
        Err(e) => {
            let why = format!("{e:#}");
            eprintln!("dkt serve: {why}");
            *shared.failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
        }
    }
    ready(&format!("http://{bound}/"));
    let server = shared.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let shared = server.clone();
            std::thread::spawn(move || handle(stream, &shared));
        }
    });
    let trees = crate::site::sources::trees(&options.config, &options.sources);
    let stamps = |out: &Path| {
        trees.iter().fold(stamp(&watched, out), |all, tree| {
            all.wrapping_add(stamp(tree, out))
        })
    };
    let mut seen = stamps(&out);
    loop {
        std::thread::sleep(POLL);
        let now = stamps(&out);
        if now == seen {
            continue;
        }
        // Wait for the writes of an editor to end.
        let mut settled = now;
        loop {
            std::thread::sleep(SETTLE);
            let again = stamps(&out);
            if again == settled {
                break;
            }
            settled = again;
        }
        match build(options, &out, &base_url) {
            Ok(pages) => {
                eprintln!("dkt serve: {pages} pages built");
                *shared.failure.lock().unwrap_or_else(|e| e.into_inner()) = None;
                shared.send("ok", "{}");
                shared.send("reload", "{}");
            }
            Err(e) => {
                let why = format!("{e:#}");
                eprintln!("dkt serve: {why}");
                let data = serde_json::to_string(&why).unwrap_or_default();
                *shared.failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
                shared.send("failure", &data);
            }
        }
        // The build writes inside the watched directory when the output is.
        seen = stamp(&watched, &out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_a_fragment_shows_it_in_a_bare_page() {
        let root = std::env::temp_dir().join(format!("dkt-serve-bare-{}", std::process::id()));
        let page = root.join("fr/install");
        fs::create_dir_all(&page).unwrap();
        fs::write(root.join("manifest.json"), "{}").unwrap();
        fs::write(root.join("fr/manifest.json"), "{}").unwrap();
        fs::write(page.join("fragment.html"), "<div class=\"dkt\">x</div>\n").unwrap();
        let html = bare_page(&root, &page).expect("a page");
        assert!(html.contains("<link rel=\"stylesheet\" href=\"/fr/dkt.css\">"));
        assert!(html.contains("<script src=\"/fr/widgets.js\" defer></script>"));
        assert!(html.contains("<body>\n<div class=\"dkt\">x</div>\n</body>"));
        let home = bare_page(&root, &root).is_none();
        fs::write(
            root.join("fragment.html"),
            "<div class=\"dkt\">home</div>\n",
        )
        .unwrap();
        let at_root = bare_page(&root, &root).expect("the home page");
        assert!(at_root.contains("href=\"/dkt.css\""));
        fs::write(page.join("index.html"), "<p>page</p>").unwrap();
        let site_page = bare_page(&root, &page);
        let _ = fs::remove_dir_all(&root);
        assert!(home, "a folder without a fragment has no page");
        assert!(site_page.is_none(), "an index.html wins");
    }
}
