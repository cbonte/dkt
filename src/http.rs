//! A client for an API over HTTPS, with the credentials kept out of every message.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;

/// How long a request may take, from the first byte sent to the last byte read.
const TIMEOUT: Duration = Duration::from_secs(60);
/// The shortest time between the start of 2 requests.
const GAP: Duration = Duration::from_millis(100);
/// How many times a request that the server asks to wait for is sent again.
const RETRIES: u32 = 4;
/// The longest wait that a server can ask for.
const MAX_WAIT: Duration = Duration::from_secs(60);
/// The wait before a request is sent again, when the server names none.
const WAIT: Duration = Duration::from_secs(1);

/// How the client proves who it is.
#[derive(Clone)]
pub enum Auth {
    /// An account and its token.
    Basic { user: String, token: String },
    /// A personal access token.
    Bearer(String),
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Auth::Basic { user, .. } => write!(f, "Basic({user}, ***)"),
            Auth::Bearer(_) => write!(f, "Bearer(***)"),
        }
    }
}

impl Auth {
    fn header(&self) -> String {
        match self {
            Auth::Basic { user, token } => {
                let pair = format!("{user}:{token}");
                format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(pair)
                )
            }
            Auth::Bearer(token) => format!("Bearer {token}"),
        }
    }

    /// Every form of the secret that a message could carry.
    fn secrets(&self) -> Vec<String> {
        let mut out = vec![self.header()];
        match self {
            Auth::Basic { token, .. } => {
                out.push(token.clone());
                out.push(out[0].trim_start_matches("Basic ").to_string());
            }
            Auth::Bearer(token) => out.push(token.clone()),
        }
        out.retain(|s| !s.is_empty());
        out
    }
}

/// What a request sends.
pub enum Body {
    None,
    Json(serde_json::Value),
    Raw {
        content_type: String,
        bytes: Vec<u8>,
    },
}

/// What the server answered.
#[derive(Debug)]
pub struct Reply {
    /// The method and the path of the request, as `GET /rest/api/space/DOC`.
    pub request: String,
    pub status: u16,
    pub body: String,
    /// The body as the server sent it, which an audio file needs.
    pub bytes: Vec<u8>,
}

impl Reply {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn json(&self) -> Result<serde_json::Value> {
        serde_json::from_str(&self.body).context("the answer is not JSON")
    }
}

/// A client of the API at an address.
pub struct Client {
    agent: ureq::Agent,
    origin: String,
    auth: Option<Auth>,
    secrets: Vec<String>,
    gap: Duration,
    last: Mutex<Option<Instant>>,
}

/// Whether an address is on the machine itself, where a clear connection is safe.
fn is_local(origin: &str) -> bool {
    let host = origin
        .split_once("://")
        .map_or(origin, |(_, rest)| rest)
        .split(['/', ':'])
        .next()
        .unwrap_or_default();
    host == "localhost" || host == "127.0.0.1" || host == "[::1]"
}

impl Client {
    /// A client of the API at `origin`, such as `https://example.atlassian.net/wiki`.
    /// A connection in clear is refused unless it stays on the machine.
    pub fn new(origin: &str, auth: Option<Auth>) -> Result<Client> {
        let trimmed = origin.trim_end_matches('/');
        if !trimmed.starts_with("https://")
            && !(trimmed.starts_with("http://") && is_local(trimmed))
        {
            bail!("{trimmed} is not an address in https");
        }
        Client::build(origin, auth)
    }

    /// A client without credentials of the API at `origin`, which may be in clear on any host.
    pub fn new_open(origin: &str) -> Result<Client> {
        let trimmed = origin.trim_end_matches('/');
        if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
            bail!("{trimmed} is not an address in http or https");
        }
        Client::build(origin, None)
    }

    fn build(origin: &str, auth: Option<Auth>) -> Result<Client> {
        let origin = origin.trim_end_matches('/').to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .redirect_auth_headers(ureq::config::RedirectAuthHeaders::SameHost)
            .user_agent(concat!("dkt/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let secrets = auth.as_ref().map(Auth::secrets).unwrap_or_default();
        Ok(Client {
            agent,
            origin,
            auth,
            secrets,
            gap: GAP,
            last: Mutex::new(None),
        })
    }

    /// Waits for `gap` between 2 requests.
    pub fn with_gap(mut self, gap: Duration) -> Client {
        self.gap = gap;
        self
    }

    /// The text without the secrets of the client.
    pub fn redact(&self, text: &str) -> String {
        self.secrets
            .iter()
            .fold(text.to_string(), |text, secret| text.replace(secret, "***"))
    }

    fn wait_turn(&self) {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = *last {
            let since = at.elapsed();
            if since < self.gap {
                std::thread::sleep(self.gap - since);
            }
        }
        *last = Some(Instant::now());
    }

    /// Sends a request to `path` and returns the answer, whatever its status.
    /// A server that asks to wait is waited for, and the request is sent again.
    /// A GET that the connection cuts is sent again after `WAIT`.
    /// A DELETE that the server fails with a status of 500 or more is sent again after `WAIT`.
    /// A request that writes is never sent twice after a cut.
    pub fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &Body,
    ) -> Result<Reply> {
        let mut tries = 0;
        loop {
            self.wait_turn();
            let (reply, wait) = match self.once(method, path, headers, body) {
                Ok(answer) => answer,
                Err(_) if method == "GET" && tries < RETRIES => {
                    tries += 1;
                    std::thread::sleep(WAIT);
                    continue;
                }
                Err(error) => return Err(error),
            };
            match wait {
                Some(wait) if tries < RETRIES => {
                    tries += 1;
                    std::thread::sleep(wait.min(MAX_WAIT));
                }
                _ => return Ok(reply),
            }
        }
    }

    fn once(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &Body,
    ) -> Result<(Reply, Option<Duration>)> {
        let url = format!("{}{path}", self.origin);
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(&url)
            .header("Accept", "application/json");
        if let Some(auth) = &self.auth {
            request = request.header("Authorization", auth.header());
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let (request, bytes) = match body {
            Body::None => (request, Vec::new()),
            Body::Json(value) => (
                request.header("Content-Type", "application/json"),
                serde_json::to_vec(value)?,
            ),
            Body::Raw {
                content_type,
                bytes,
            } => (
                request.header("Content-Type", content_type.as_str()),
                bytes.clone(),
            ),
        };
        let failed = |e: String| anyhow!("{method} {path}: {}", self.redact(&e));
        let mut response = if matches!(body, Body::None) {
            let sent = request.body(()).map_err(|e| failed(e.to_string()))?;
            self.agent.run(sent).map_err(|e| failed(e.to_string()))?
        } else {
            let sent = request.body(bytes).map_err(|e| failed(e.to_string()))?;
            self.agent.run(sent).map_err(|e| failed(e.to_string()))?
        };
        let status = response.status().as_u16();
        // A deletion changes nothing more when it is sent again, so a failure of the server is
        // tried again.
        let wait = if matches!(status, 429 | 503) {
            Some(
                response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .map_or(WAIT, Duration::from_secs),
            )
        } else if method == "DELETE" && status >= 500 {
            Some(WAIT)
        } else {
            None
        };
        let bytes = response
            .body_mut()
            .read_to_vec()
            .map_err(|e| failed(e.to_string()))?;
        let body = String::from_utf8_lossy(&bytes).into_owned();
        Ok((
            Reply {
                request: format!("{method} {path}"),
                status,
                body,
                bytes,
            },
            wait,
        ))
    }

    pub fn get(&self, path: &str) -> Result<Reply> {
        self.send("GET", path, &[], &Body::None)
    }

    /// The text of an error answer, with the request it answers and without the secrets.
    pub fn failure(&self, reply: &Reply, what: &str) -> anyhow::Error {
        let request = self.redact(&reply.request);
        let text: String = self.redact(&reply.body).chars().take(300).collect();
        if text.trim().is_empty() {
            return anyhow!(
                "{what}: {request}: the server answered {} with an empty body",
                reply.status
            );
        }
        anyhow!(
            "{what}: {request}: the server answered {}: {text}",
            reply.status
        )
    }
}

/// A body of `multipart/form-data` with a file of the media type `media`, then some fields.
pub fn multipart(file: (&str, &str, &[u8]), media: &str, fields: &[(&str, &str)]) -> Body {
    let boundary = format!("dkt{:016x}", {
        let mut h = 0xcbf29ce484222325u64;
        for b in file.2.iter().chain(file.0.as_bytes()) {
            h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
        }
        h
    });
    let mut bytes = Vec::new();
    let (field, name, data) = file;
    bytes.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: {media}\r\n\r\n"
        )
        .as_bytes(),
    );
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(b"\r\n");
    for (name, value) in fields {
        bytes.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    bytes.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Body::Raw {
        content_type: format!("multipart/form-data; boundary={boundary}"),
        bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    /// A request that the test server saw.
    #[derive(Debug, Clone)]
    struct Seen {
        line: String,
        head: String,
    }

    /// Serves the answers in order on a free port, and records what it was asked.
    fn serve(answers: Vec<String>) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let origin = format!("http://{}", listener.local_addr().expect("address"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for answer in answers {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = vec![0u8; 8192];
                let n = stream.read(&mut request).unwrap_or(0);
                let head = String::from_utf8_lossy(&request[..n]).to_string();
                let line = head.lines().next().unwrap_or_default().to_string();
                log.lock().unwrap().push(Seen { line, head });
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (origin, seen)
    }

    fn answer(status: &str, headers: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
            body.len()
        )
    }

    fn fast(origin: &str, auth: Option<Auth>) -> Client {
        Client::new(origin, auth)
            .expect("client")
            .with_gap(Duration::ZERO)
    }

    #[test]
    fn a_clear_connection_is_refused_off_the_machine() {
        assert!(Client::new("http://example.org/wiki", None).is_err());
        assert!(Client::new("https://example.org/wiki", None).is_ok());
        assert!(Client::new("http://127.0.0.1:8080", None).is_ok());
        assert!(Client::new("http://localhost.example.org", None).is_err());
        assert!(Client::new_open("http://example.org/v1").is_ok());
        assert!(Client::new_open("ftp://example.org").is_err());
    }

    #[test]
    fn the_account_is_sent_and_the_answer_is_read() {
        let (origin, seen) = serve(vec![answer("200 OK", "", "{\"a\":1}")]);
        let auth = Auth::Basic {
            user: "me@example.org".into(),
            token: "s3cret".into(),
        };
        let reply = fast(&origin, Some(auth))
            .get("/rest/api/user/current")
            .unwrap();
        assert!(reply.is_success());
        assert_eq!(reply.json().unwrap()["a"], 1);
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].line, "GET /rest/api/user/current HTTP/1.1");
        let expected = base64::engine::general_purpose::STANDARD.encode("me@example.org:s3cret");
        assert!(
            seen[0]
                .head
                .to_lowercase()
                .contains(&format!("authorization: basic {}", expected.to_lowercase()))
        );
    }

    #[test]
    fn a_server_that_asks_to_wait_is_asked_again() {
        let (origin, seen) = serve(vec![
            answer("429 Too Many Requests", "Retry-After: 0\r\n", ""),
            answer("200 OK", "", "ok"),
        ]);
        let reply = fast(&origin, None).get("/a").unwrap();
        assert_eq!(reply.body, "ok");
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    /// An answer that announces more bytes than it holds, then closes.
    fn cut() -> String {
        "HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nabc".to_string()
    }

    #[test]
    fn a_read_that_the_connection_cuts_is_sent_again() {
        let (origin, seen) = serve(vec![cut(), answer("200 OK", "", "ok")]);
        let reply = fast(&origin, None).get("/a").unwrap();
        assert_eq!(reply.body, "ok");
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_write_that_the_connection_cuts_is_not_sent_again() {
        let (origin, seen) = serve(vec![cut(), answer("200 OK", "", "ok")]);
        let sent = fast(&origin, None).send("POST", "/a", &[], &Body::None);
        assert!(sent.is_err());
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_deletion_that_the_server_fails_is_sent_again() {
        let (origin, seen) = serve(vec![
            answer("500 Internal Server Error", "", "rolled back"),
            answer("204 No Content", "", ""),
        ]);
        let reply = fast(&origin, None)
            .send("DELETE", "/a", &[], &Body::None)
            .unwrap();
        assert_eq!(reply.status, 204);
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_write_that_the_server_fails_is_not_sent_again() {
        let (origin, seen) = serve(vec![
            answer("500 Internal Server Error", "", "rolled back"),
            answer("200 OK", "", "ok"),
        ]);
        let reply = fast(&origin, None)
            .send("POST", "/a", &[], &Body::None)
            .unwrap();
        assert_eq!(reply.status, 500);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_failure_is_returned_with_its_status() {
        let (origin, _) = serve(vec![answer("404 Not Found", "", "no such page")]);
        let client = fast(&origin, None);
        let reply = client.get("/a").unwrap();
        assert_eq!(reply.status, 404);
        assert!(!reply.is_success());
        assert_eq!(
            client.failure(&reply, "reading").to_string(),
            "reading: GET /a: the server answered 404: no such page"
        );
    }

    #[test]
    fn an_empty_failure_names_its_request() {
        let (origin, _) = serve(vec![answer("400 Bad Request", "", "")]);
        let client = fast(&origin, None);
        let reply = client.send("POST", "/b", &[], &Body::None).unwrap();
        assert_eq!(
            client.failure(&reply, "attaching x.svg").to_string(),
            "attaching x.svg: POST /b: the server answered 400 with an empty body"
        );
    }

    #[test]
    fn the_secrets_are_removed_from_a_message() {
        let auth = Auth::Basic {
            user: "me".into(),
            token: "s3cret".into(),
        };
        let client = fast("http://127.0.0.1:1", Some(auth.clone()));
        let header = auth.header();
        let text = format!(
            "echo s3cret and {header} and {}",
            header.trim_start_matches("Basic ")
        );
        let clean = client.redact(&text);
        assert!(!clean.contains("s3cret"));
        assert!(!clean.contains(&header));
        assert!(!format!("{auth:?}").contains("s3cret"));
    }

    #[test]
    fn a_connection_error_does_not_carry_the_token() {
        let auth = Auth::Bearer("tok3n".into());
        let client = fast("http://127.0.0.1:1", Some(auth));
        let error = client.get("/a").unwrap_err().to_string();
        assert!(!error.contains("tok3n"), "{error}");
    }

    #[test]
    fn the_requests_keep_their_distance() {
        let (origin, _) = serve(vec![answer("200 OK", "", ""), answer("200 OK", "", "")]);
        let client = Client::new(&origin, None)
            .unwrap()
            .with_gap(Duration::from_millis(150));
        let start = Instant::now();
        client.get("/a").unwrap();
        client.get("/b").unwrap();
        assert!(start.elapsed() >= Duration::from_millis(150));
    }

    #[test]
    fn a_multipart_body_holds_the_file_then_the_fields() {
        let Body::Raw {
            content_type,
            bytes,
        } = multipart(
            ("file", "a.png", b"DATA"),
            "image/png",
            &[("comment", "dkt sha256:00"), ("minorEdit", "true")],
        )
        else {
            panic!("raw");
        };
        let text = String::from_utf8_lossy(&bytes);
        let boundary = content_type.split("boundary=").nth(1).unwrap();
        assert!(text.starts_with(&format!("--{boundary}\r\n")));
        assert!(text.starts_with(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\nDATA\r\n--{boundary}\r\n"
        )));
        assert!(text.contains("name=\"comment\"\r\n\r\ndkt sha256:00\r\n"));
        assert!(text.contains("name=\"minorEdit\"\r\n\r\ntrue\r\n"));
        assert!(text.ends_with(&format!("--{boundary}--\r\n")));
    }
}
