//! A document that is read from a file, or from an address.

use std::time::Duration;

use anyhow::{Context, Result};

/// How long a request may take, from the first byte sent to the last byte read.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Whether a source is an address, `http://` or `https://`.
pub fn is_url(src: &str) -> bool {
    let lower = src.get(..8).unwrap_or(src).to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// The text at an address.
/// A redirect is followed, and the proxy of the environment is used.
/// An answer other than a success is an error.
pub fn fetch(url: &str) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent(concat!("dkt/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut response = agent
        .get(url)
        .call()
        .with_context(|| format!("cannot fetch {url}"))?;
    response
        .body_mut()
        .read_to_string()
        .with_context(|| format!("cannot read {url}"))
}

/// The text of a file, or of an address.
pub fn read(src: &str) -> Result<String> {
    if is_url(src) {
        fetch(src)
    } else {
        std::fs::read_to_string(src).with_context(|| format!("cannot read {src}"))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Serves `body` once at `/<name>` on a free port, and returns the address.
    pub(crate) fn serve(name: &str, status: &str, body: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = format!("http://{}/{name}", listener.local_addr().expect("address"));
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 2048];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        address
    }

    #[test]
    fn an_address_is_told_from_a_file() {
        assert!(is_url("https://example.org/openapi.yaml"));
        assert!(is_url("HTTP://example.org/a"));
        assert!(!is_url("docs/openapi.yaml"));
        assert!(!is_url("httpd.conf"));
        assert!(!is_url(""));
    }

    #[test]
    fn the_text_at_an_address_is_read() {
        let url = serve("a.txt", "200 OK", "hello");
        assert_eq!(read(&url).unwrap(), "hello");
    }

    #[test]
    fn an_answer_that_is_not_a_success_is_an_error() {
        let url = serve("missing", "404 Not Found", "no");
        let error = read(&url).unwrap_err().to_string();
        assert!(
            error.contains("cannot fetch") && error.contains("/missing"),
            "{error}"
        );
    }

    #[test]
    fn a_file_that_is_not_there_is_an_error() {
        let error = read("no/such/file.yaml").unwrap_err().to_string();
        assert!(error.contains("cannot read no/such/file.yaml"), "{error}");
    }
}
