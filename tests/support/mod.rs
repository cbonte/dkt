//! A Confluence that lives in memory, for the tests of what talks to one.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub parent: Option<String>,
    pub version: u64,
    pub body: String,
    pub created_by: String,
    pub status: String,
    pub props: HashMap<String, (Value, u64)>,
    /// Each attachment as its identifier, its name and its data.
    pub attachments: Vec<(String, String, Vec<u8>)>,
    /// The comment of each attachment, by its identifier.
    pub comments: HashMap<String, String>,
    pub labels: Vec<String>,
}

/// A content of the space that is not a page: a folder, or another type.
#[derive(Clone, Debug)]
pub struct Content {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub parent: Option<String>,
    /// The content properties, each as its value, its version and its identifier, by its key.
    pub props: HashMap<String, (Value, u64, String)>,
}

/// The identifier of the space in the REST API v2.
pub const SPACE_ID: &str = "77";

#[derive(Default)]
pub struct State {
    pub pages: Vec<Page>,
    /// The contents that are not pages.
    pub others: Vec<Content>,
    pub order: Vec<String>,
    pub next: u64,
    /// The requests received, as `METHOD path`.
    pub log: Vec<String>,
    /// A request whose log line contains one of these is applied, then left without an answer.
    pub lose: Vec<String>,
    pub can_create: bool,
    pub archive: bool,
    pub token: String,
}

#[derive(Clone)]
pub struct Fake {
    pub state: Arc<Mutex<State>>,
    pub url: String,
}

impl Fake {
    pub fn start(token: &str) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!("http://{}", listener.local_addr().expect("address"));
        let state = Arc::new(Mutex::new(State {
            next: 100,
            can_create: true,
            archive: true,
            token: token.to_string(),
            ..State::default()
        }));
        let shared = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = shared.clone();
                std::thread::spawn(move || serve(stream, state));
            }
        });
        Fake { state, url }
    }

    /// Adds a page that nobody marked.
    pub fn add(&self, title: &str, parent: Option<&str>, by: &str) -> String {
        let mut s = self.state.lock().unwrap();
        s.next += 1;
        let id = s.next.to_string();
        s.pages.push(Page {
            id: id.clone(),
            title: title.into(),
            parent: parent.map(str::to_string),
            version: 1,
            body: String::new(),
            created_by: by.into(),
            status: "current".into(),
            props: HashMap::new(),
            attachments: Vec::new(),
            comments: HashMap::new(),
            labels: Vec::new(),
        });
        s.order.push(id.clone());
        id
    }

    /// Adds a content that is not a page, such as a folder.
    pub fn add_other(&self, kind: &str, title: &str) -> String {
        self.add_other_under(kind, title, None)
    }

    /// Adds a content that is not a page under a page or a folder.
    pub fn add_other_under(&self, kind: &str, title: &str, parent: Option<&str>) -> String {
        let mut s = self.state.lock().unwrap();
        s.next += 1;
        let id = s.next.to_string();
        s.others.push(Content {
            id: id.clone(),
            kind: kind.into(),
            title: title.into(),
            parent: parent.map(str::to_string),
            props: HashMap::new(),
        });
        s.order.push(id.clone());
        id
    }

    /// The folders of a title, in the order they were made.
    pub fn folders(&self, title: &str) -> Vec<Content> {
        let s = self.state.lock().unwrap();
        s.others
            .iter()
            .filter(|c| c.kind == "folder" && c.title == title)
            .cloned()
            .collect()
    }

    /// Edits a page as a person would.
    pub fn edit(&self, title: &str, body: &str) {
        let mut s = self.state.lock().unwrap();
        let page = s.pages.iter_mut().find(|p| p.title == title).expect("page");
        page.body = body.into();
        page.version += 1;
    }

    /// Adds a label to a page as a person would.
    pub fn label(&self, title: &str, label: &str) {
        let mut s = self.state.lock().unwrap();
        let page = s.pages.iter_mut().find(|p| p.title == title).expect("page");
        page.labels.push(label.into());
    }

    /// Gives a page an attachment as a person would, or replaces the data and the comment of the one with this name.
    pub fn set_attachment(&self, title: &str, name: &str, data: &[u8], comment: &str) {
        let mut s = self.state.lock().unwrap();
        s.next += 1;
        let new_id = format!("att{}", s.next);
        let page = s.pages.iter_mut().find(|p| p.title == title).expect("page");
        let id = match page.attachments.iter_mut().find(|(_, n, _)| n == name) {
            Some(a) => {
                a.2 = data.to_vec();
                a.0.clone()
            }
            None => {
                page.attachments
                    .push((new_id.clone(), name.into(), data.to_vec()));
                new_id
            }
        };
        page.comments.insert(id, comment.into());
    }

    /// Makes the property `dkt` of a page claim 1 more version than the page has.
    /// The page then looks like a push wrote the property and stopped before the page.
    pub fn mark_ahead(&self, title: &str) {
        let mut s = self.state.lock().unwrap();
        let page = s.pages.iter_mut().find(|p| p.title == title).expect("page");
        let (value, _) = page.props.get_mut("dkt").expect("a property dkt");
        let version = value["version"].as_u64().expect("a version");
        value["version"] = json!(version + 1);
    }

    /// The comment of the attachment of a page that has this name.
    pub fn comment(&self, title: &str, name: &str) -> Option<String> {
        let page = self.page(title)?;
        let (id, _, _) = page.attachments.iter().find(|(_, n, _)| n == name)?;
        page.comments.get(id).cloned()
    }

    pub fn page(&self, title: &str) -> Option<Page> {
        let s = self.state.lock().unwrap();
        s.pages
            .iter()
            .find(|p| p.title == title && p.status == "current")
            .cloned()
    }

    pub fn titles(&self) -> Vec<String> {
        let s = self.state.lock().unwrap();
        s.pages
            .iter()
            .filter(|p| p.status == "current")
            .map(|p| p.title.clone())
            .collect()
    }

    /// The titles of the pages and of the other contents under a page or a folder, in order.
    pub fn children(&self, parent: Option<&str>) -> Vec<String> {
        let s = self.state.lock().unwrap();
        let id = parent.and_then(|t| {
            s.pages
                .iter()
                .find(|p| p.title == t && p.status == "current")
                .map(|p| p.id.clone())
                .or_else(|| s.others.iter().find(|c| c.title == t).map(|c| c.id.clone()))
        });
        s.order
            .iter()
            .filter_map(|i| match s.pages.iter().find(|p| &p.id == i) {
                Some(p) => (p.status == "current" && p.parent == id).then(|| p.title.clone()),
                None => s
                    .others
                    .iter()
                    .find(|c| &c.id == i && c.parent == id)
                    .map(|c| c.title.clone()),
            })
            .collect()
    }

    pub fn log(&self) -> Vec<String> {
        self.state.lock().unwrap().log.clone()
    }

    pub fn clear_log(&self) {
        self.state.lock().unwrap().log.clear();
    }

    pub fn lose(&self, pattern: &str) {
        self.state.lock().unwrap().lose.push(pattern.into());
    }
}

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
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
            continue;
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).ok()?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let (k, v) = h.split_once(':')?;
        headers.insert(k.to_lowercase(), v.trim().to_string());
    }
    let length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let query = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (unescape(k), unescape(v)))
        .collect();
    Some(Request {
        method,
        path: unescape(path),
        query,
        headers,
        body,
    })
}

fn reply(stream: &mut TcpStream, status: u16, body: &Value) {
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
}

fn serve(mut stream: TcpStream, state: Arc<Mutex<State>>) {
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    let answer = {
        let mut s = state.lock().unwrap();
        let line = format!("{} {}", request.method, request.path);
        s.log.push(line.clone());
        let bearer = format!("Bearer {}", s.token);
        let basic_ok = request
            .headers
            .get("authorization")
            .is_some_and(|h| h.starts_with("Basic "));
        if request.headers.get("authorization") != Some(&bearer) && !basic_ok {
            Some((401, json!({"message": "unauthorized"})))
        } else {
            let lose = s.lose.iter().any(|p| line.contains(p.as_str()));
            let answer = route(&mut s, &request);
            if lose {
                s.lose.retain(|p| !line.contains(p.as_str()));
                None
            } else {
                Some(answer)
            }
        }
    };
    if let Some((status, body)) = answer {
        reply(&mut stream, status, &body);
    }
    // Let the client read the answer before the connection closes.
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(200)));
    let mut sink = [0u8; 1024];
    while stream.read(&mut sink).unwrap_or(0) > 0 {}
}

/// The keys of the content properties that `expand` names as `metadata.properties.KEY`.
fn expanded(expand: Option<&String>) -> Vec<&str> {
    expand
        .map(|e| {
            e.split(',')
                .filter_map(|item| item.strip_prefix("metadata.properties."))
                .collect()
        })
        .unwrap_or_default()
}

/// A page as the REST API v1 answers it, with the content properties of `keys` that it has.
fn view(s: &State, p: &Page, keys: &[&str]) -> Value {
    let mut ancestors = Vec::new();
    let mut at = p.parent.clone();
    while let Some(id) = at {
        let kind = s
            .others
            .iter()
            .find(|c| c.id == id)
            .map_or("page", |c| c.kind.as_str());
        ancestors.insert(0, json!({"id": id, "type": kind}));
        at = s
            .pages
            .iter()
            .find(|q| q.id == id)
            .map(|q| q.parent.clone())
            .or_else(|| {
                s.others
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.parent.clone())
            })
            .flatten();
    }
    let props: serde_json::Map<String, Value> = p
        .props
        .iter()
        .filter(|(k, _)| keys.contains(&k.as_str()))
        .map(|(k, (v, n))| {
            (
                k.clone(),
                json!({"key": k, "value": v, "version": {"number": n}}),
            )
        })
        .collect();
    json!({
        "id": p.id,
        "type": "page",
        "title": p.title,
        "version": {"number": p.version},
        "ancestors": ancestors,
        "history": {"createdBy": {"accountId": p.created_by}},
        "metadata": {
            "properties": props,
            "labels": {"results": p.labels.iter().map(|l| json!({"prefix": "global", "name": l})).collect::<Vec<_>>()},
        },
        "body": {"storage": {"value": p.body}},
    })
}

fn is_folder(s: &State, id: Option<&str>) -> bool {
    s.others
        .iter()
        .any(|c| Some(c.id.as_str()) == id && c.kind == "folder")
}

/// Whether a page or a folder of the space has this identifier.
fn is_parent(s: &State, id: &str) -> bool {
    is_folder(s, Some(id)) || s.pages.iter().any(|p| p.id == id && p.status == "current")
}

/// A page as the REST API v2 answers it.
fn view_v2(p: &Page) -> Value {
    json!({
        "id": p.id,
        "status": p.status,
        "title": p.title,
        "spaceId": SPACE_ID,
        "parentId": p.parent,
        "version": {"number": p.version},
    })
}

fn route(s: &mut State, r: &Request) -> (u16, Value) {
    let parts: Vec<&str> = r.path.trim_matches('/').split('/').collect();
    let json_body = || -> Value { serde_json::from_slice(&r.body).unwrap_or(Value::Null) };
    match (r.method.as_str(), parts.as_slice()) {
        ("GET", ["rest", "api", "user", "current"]) => {
            (200, json!({"accountId": "acc-1", "displayName": "Me"}))
        }
        ("GET", ["rest", "api", "space", key]) => {
            let mut ops = vec![json!({"operation": "read", "targetType": "space"})];
            if s.can_create {
                ops.push(json!({"operation": "create", "targetType": "page"}));
            }
            (
                200,
                json!({"id": SPACE_ID.parse::<u64>().unwrap_or_default(), "key": key, "name": "Docs", "operations": ops}),
            )
        }
        ("GET", ["rest", "api", "content"]) => {
            let limit: usize = r
                .query
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(25);
            let start: usize = r
                .query
                .get("start")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let keys = expanded(r.query.get("expand"));
            let all: Vec<Value> = s
                .pages
                .iter()
                .filter(|p| p.status == "current")
                .map(|p| view(s, p, &keys))
                .collect();
            let page: Vec<Value> = all.into_iter().skip(start).take(limit).collect();
            (200, json!({"results": page}))
        }
        ("POST", ["rest", "api", "content", "archive"]) => {
            if !s.archive {
                return (404, json!({"message": "no archive"}));
            }
            let b = json_body();
            for p in b["pages"].as_array().cloned().unwrap_or_default() {
                let id = p["id"].as_str().unwrap_or_default().to_string();
                if let Some(page) = s.pages.iter_mut().find(|q| q.id == id) {
                    page.status = "archived".into();
                }
            }
            (202, json!({"id": "task"}))
        }
        ("POST", ["rest", "api", "content"]) => {
            let b = json_body();
            if is_folder(s, b["ancestors"][0]["id"].as_str()) {
                return (
                    400,
                    json!({"message": "v1 does not take a folder as ancestor"}),
                );
            }
            let title = b["title"].as_str().unwrap_or_default().to_string();
            if s.pages
                .iter()
                .any(|p| p.title == title && p.status == "current")
            {
                return (
                    400,
                    json!({"message": "A page with this title already exists"}),
                );
            }
            s.next += 1;
            let id = s.next.to_string();
            let page = Page {
                id: id.clone(),
                title,
                parent: b["ancestors"][0]["id"].as_str().map(str::to_string),
                version: 1,
                body: b["body"]["storage"]["value"]
                    .as_str()
                    .unwrap_or_default()
                    .into(),
                created_by: "acc-1".into(),
                status: "current".into(),
                props: HashMap::new(),
                attachments: Vec::new(),
                comments: HashMap::new(),
                labels: Vec::new(),
            };
            let out = view(s, &page, &expanded(r.query.get("expand")));
            s.pages.push(page);
            s.order.push(id);
            (200, out)
        }
        ("GET", ["rest", "api", "content", id]) => match s
            .pages
            .iter()
            .find(|p| p.id == *id && p.status == "current")
        {
            Some(p) => (200, view(s, p, &expanded(r.query.get("expand")))),
            None => match s.others.iter().find(|c| c.id == *id) {
                Some(c) => (
                    200,
                    json!({
                        "id": c.id,
                        "type": c.kind,
                        "title": c.title,
                        "version": {"number": 1},
                        "ancestors": [],
                        "history": {"createdBy": {"accountId": "someone"}},
                        "metadata": {"properties": {}, "labels": {"results": []}},
                    }),
                ),
                None => (404, json!({"message": "not found"})),
            },
        },
        ("PUT", ["rest", "api", "content", id]) => {
            let b = json_body();
            if is_folder(s, b["ancestors"][0]["id"].as_str()) {
                return (
                    400,
                    json!({"message": "v1 does not take a folder as ancestor"}),
                );
            }
            let Some(i) = s
                .pages
                .iter()
                .position(|p| p.id == *id && p.status == "current")
            else {
                return (404, json!({"message": "not found"}));
            };
            let number = b["version"]["number"].as_u64().unwrap_or(0);
            if number != s.pages[i].version + 1 {
                return (409, json!({"message": "version conflict"}));
            }
            let parent = b["ancestors"][0]["id"].as_str().map(str::to_string);
            let p = &mut s.pages[i];
            p.version = number;
            p.title = b["title"].as_str().unwrap_or_default().into();
            p.body = b["body"]["storage"]["value"]
                .as_str()
                .unwrap_or_default()
                .into();
            if parent != p.parent {
                p.parent = parent;
            }
            (200, json!({"id": id}))
        }
        ("DELETE", ["rest", "api", "content", id]) => {
            if let Some(p) = s.pages.iter_mut().find(|p| p.id == *id) {
                p.status = "trashed".into();
                return (204, Value::Null);
            }
            for p in s.pages.iter_mut() {
                if let Some(at) = p.attachments.iter().position(|a| a.0 == *id) {
                    p.attachments.remove(at);
                    return (204, Value::Null);
                }
            }
            (404, json!({}))
        }
        ("POST", ["rest", "api", "content", id, "property"]) => {
            let b = json_body();
            let key = b["key"].as_str().unwrap_or_default().to_string();
            let Some(p) = s.pages.iter_mut().find(|p| p.id == *id) else {
                return (404, json!({}));
            };
            if p.props.contains_key(&key) {
                return (409, json!({"message": "exists"}));
            }
            p.props.insert(key, (b["value"].clone(), 1));
            (200, json!({}))
        }
        ("PUT", ["rest", "api", "content", id, "property", key]) => {
            let b = json_body();
            let Some(p) = s.pages.iter_mut().find(|p| p.id == *id) else {
                return (404, json!({}));
            };
            let current = p.props.get(*key).map_or(0, |(_, n)| *n);
            if b["version"]["number"].as_u64() != Some(current + 1) {
                return (409, json!({"message": "version"}));
            }
            p.props
                .insert(key.to_string(), (b["value"].clone(), current + 1));
            (200, json!({}))
        }
        ("PUT", ["rest", "api", "content", id, "move", position, target]) => {
            let known =
                |i: &str| s.pages.iter().any(|p| p.id == i) || s.others.iter().any(|c| c.id == i);
            if !known(id) || !known(target) {
                return (404, json!({"message": "not found"}));
            }
            let order = &mut s.order;
            order.retain(|i| i != id);
            let at = order.iter().position(|i| i == target);
            match (*position, at) {
                ("after", Some(at)) => order.insert(at + 1, id.to_string()),
                ("before", Some(at)) => order.insert(at, id.to_string()),
                ("append", _) => order.push(id.to_string()),
                _ => return (400, json!({"message": "position"})),
            }
            let parent = if *position == "append" {
                Some(target.to_string())
            } else {
                s.pages
                    .iter()
                    .find(|p| p.id == *target)
                    .map(|p| p.parent.clone())
                    .or_else(|| {
                        s.others
                            .iter()
                            .find(|c| c.id == *target)
                            .map(|c| c.parent.clone())
                    })
                    .flatten()
            };
            if let Some(p) = s.pages.iter_mut().find(|p| p.id == *id) {
                p.parent = parent;
            } else if let Some(c) = s.others.iter_mut().find(|c| c.id == *id) {
                c.parent = parent;
            }
            (200, json!({}))
        }
        ("GET", ["rest", "api", "content", id, "child", "page"]) => {
            let kids: Vec<Value> = s
                .order
                .iter()
                .filter_map(|i| s.pages.iter().find(|p| &p.id == i))
                .filter(|p| p.status == "current" && p.parent.as_deref() == Some(*id))
                .map(|p| json!({"id": p.id, "title": p.title}))
                .collect();
            (200, json!({"results": kids}))
        }
        ("GET", ["rest", "api", "content", id, "child", "attachment"]) => {
            let limit: usize = r
                .query
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(25);
            let start: usize = r
                .query
                .get("start")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let name = r.query.get("filename");
            let found: Vec<Value> = s
                .pages
                .iter()
                .find(|p| p.id == *id)
                .map(|p| {
                    p.attachments
                        .iter()
                        .filter(|(_, n, _)| name.is_none_or(|name| n == name))
                        .map(|(a, n, _)| attachment_view(p, a, n))
                        .skip(start)
                        .take(limit)
                        .collect()
                })
                .unwrap_or_default();
            (200, json!({"results": found}))
        }
        ("POST", ["rest", "api", "content", id, "label"]) => {
            let b = json_body();
            let Some(p) = s.pages.iter_mut().find(|p| p.id == *id) else {
                return (404, json!({}));
            };
            for label in b.as_array().cloned().unwrap_or_default() {
                let name = label["name"].as_str().unwrap_or_default().to_string();
                if !p.labels.contains(&name) {
                    p.labels.push(name);
                }
            }
            (200, json!({"results": []}))
        }
        ("DELETE", ["rest", "api", "content", id, "label"]) => {
            let name = r.query.get("name").cloned().unwrap_or_default();
            let Some(p) = s.pages.iter_mut().find(|p| p.id == *id) else {
                return (404, json!({}));
            };
            if !p.labels.contains(&name) {
                return (404, json!({"message": "no label"}));
            }
            p.labels.retain(|l| *l != name);
            (204, Value::Null)
        }
        ("GET", ["api", "v2", "folders", id]) => {
            match s.others.iter().find(|c| c.id == *id && c.kind == "folder") {
                Some(c) => (
                    200,
                    json!({
                        "id": c.id,
                        "type": "folder",
                        "title": c.title,
                        "spaceId": SPACE_ID,
                        "parentId": c.parent,
                        "parentType": null,
                        "position": 0,
                        "version": {"number": 1},
                    }),
                ),
                None => (404, json!({"message": "not found"})),
            }
        }
        (
            "GET",
            [
                "api",
                "v2",
                kind @ ("pages" | "folders"),
                id,
                "direct-children",
            ],
        ) => {
            let found = match *kind {
                "pages" => s.pages.iter().any(|p| p.id == *id && p.status == "current"),
                _ => is_folder(s, Some(id)),
            };
            if !found {
                return (404, json!({"message": "not found"}));
            }
            let kids: Vec<Value> = s
                .order
                .iter()
                .filter_map(|i| match s.pages.iter().find(|p| &p.id == i) {
                    Some(p) => (p.status == "current" && p.parent.as_deref() == Some(*id))
                        .then(|| json!({"id": p.id, "title": p.title, "type": "page"})),
                    None => s
                        .others
                        .iter()
                        .find(|c| &c.id == i && c.parent.as_deref() == Some(*id))
                        .map(|c| json!({"id": c.id, "title": c.title, "type": c.kind})),
                })
                .enumerate()
                .map(|(n, mut kid)| {
                    kid["childPosition"] = json!(n);
                    kid["status"] = json!("current");
                    kid["spaceId"] = json!(SPACE_ID);
                    kid
                })
                .collect();
            (200, json!({"results": kids, "_links": {}}))
        }
        ("POST", ["api", "v2", "folders"]) => {
            let b = json_body();
            let parent = b["parentId"].as_str().unwrap_or_default().to_string();
            let title = b["title"].as_str().unwrap_or_default().to_string();
            if b["spaceId"].as_str() != Some(SPACE_ID) || title.is_empty() || !is_parent(s, &parent)
            {
                return (400, json!({"message": "invalid folder"}));
            }
            s.next += 1;
            let id = s.next.to_string();
            s.others.push(Content {
                id: id.clone(),
                kind: "folder".into(),
                title: title.clone(),
                parent: Some(parent.clone()),
                props: HashMap::new(),
            });
            s.order.push(id.clone());
            (
                200,
                json!({"id": id, "type": "folder", "title": title, "parentId": parent, "spaceId": SPACE_ID}),
            )
        }
        ("GET", ["api", "v2", "folders", id, "properties"]) => {
            let Some(c) = s.others.iter().find(|c| c.id == *id && c.kind == "folder") else {
                return (404, json!({"message": "not found"}));
            };
            let key = r.query.get("key");
            let found: Vec<Value> = c
                .props
                .iter()
                .filter(|(k, _)| key.is_none_or(|key| key == *k))
                .map(|(k, (v, n, pid))| json!({"id": pid, "key": k, "value": v, "version": {"number": n}}))
                .collect();
            (200, json!({"results": found}))
        }
        ("POST", ["api", "v2", "folders", id, "properties"]) => {
            let b = json_body();
            let key = b["key"].as_str().unwrap_or_default().to_string();
            s.next += 1;
            let pid = format!("prop{}", s.next);
            let Some(c) = s
                .others
                .iter_mut()
                .find(|c| c.id == *id && c.kind == "folder")
            else {
                return (404, json!({}));
            };
            if c.props.contains_key(&key) {
                return (409, json!({"message": "exists"}));
            }
            c.props.insert(key, (b["value"].clone(), 1, pid.clone()));
            (200, json!({"id": pid}))
        }
        ("PUT", ["api", "v2", "folders", id, "properties", pid]) => {
            let b = json_body();
            let Some(c) = s
                .others
                .iter_mut()
                .find(|c| c.id == *id && c.kind == "folder")
            else {
                return (404, json!({}));
            };
            let key = b["key"].as_str().unwrap_or_default().to_string();
            let Some((value, version, held)) = c.props.get_mut(&key) else {
                return (404, json!({"message": "no property"}));
            };
            if held != pid || b["version"]["number"].as_u64() != Some(*version + 1) {
                return (409, json!({"message": "version"}));
            }
            *value = b["value"].clone();
            *version += 1;
            (200, json!({"id": pid}))
        }
        ("POST", ["api", "v2", "pages"]) => {
            let b = json_body();
            let title = b["title"].as_str().unwrap_or_default().to_string();
            let parent = b["parentId"].as_str().unwrap_or_default().to_string();
            if b["spaceId"].as_str() != Some(SPACE_ID)
                || b["status"] != "current"
                || b["body"]["representation"] != "storage"
                || !is_parent(s, &parent)
            {
                return (400, json!({"message": "invalid page"}));
            }
            if s.pages
                .iter()
                .any(|p| p.title == title && p.status == "current")
            {
                return (
                    400,
                    json!({"message": "A page with this title already exists"}),
                );
            }
            s.next += 1;
            let id = s.next.to_string();
            let page = Page {
                id: id.clone(),
                title,
                parent: Some(parent),
                version: 1,
                body: b["body"]["value"].as_str().unwrap_or_default().into(),
                created_by: "acc-1".into(),
                status: "current".into(),
                props: HashMap::new(),
                attachments: Vec::new(),
                comments: HashMap::new(),
                labels: Vec::new(),
            };
            let out = view_v2(&page);
            s.pages.push(page);
            s.order.push(id);
            (200, out)
        }
        ("PUT", ["api", "v2", "pages", id]) => {
            let b = json_body();
            let parent = b["parentId"].as_str().unwrap_or_default().to_string();
            if b["id"].as_str() != Some(*id)
                || b["status"] != "current"
                || b["body"]["representation"] != "storage"
                || !is_parent(s, &parent)
            {
                return (400, json!({"message": "invalid page"}));
            }
            let Some(i) = s
                .pages
                .iter()
                .position(|p| p.id == *id && p.status == "current")
            else {
                return (404, json!({"message": "not found"}));
            };
            let number = b["version"]["number"].as_u64().unwrap_or(0);
            if number != s.pages[i].version + 1 {
                return (409, json!({"message": "version conflict"}));
            }
            let p = &mut s.pages[i];
            p.version = number;
            p.title = b["title"].as_str().unwrap_or_default().into();
            p.body = b["body"]["value"].as_str().unwrap_or_default().into();
            p.parent = Some(parent);
            let out = view_v2(p);
            (200, out)
        }
        ("POST", ["rest", "api", "content", id, "child", "attachment"]) => attach(s, r, id, None),
        ("PUT", ["rest", "api", "content", id, "child", "attachment"]) if cloud(r) => {
            let name = self::parts(r)
                .into_iter()
                .find(|(n, _, _)| n == "file")
                .and_then(|(_, f, _)| f)
                .unwrap_or_default();
            let found = s
                .pages
                .iter()
                .find(|p| p.id == *id)
                .and_then(|p| p.attachments.iter().find(|(_, n, _)| *n == name))
                .map(|(a, _, _)| a.clone());
            let (status, answer) = attach(s, r, id, found.as_deref());
            match answer.get("results") {
                Some(_) => (status, answer),
                None if status == 200 => (status, json!({"results": [answer]})),
                None => (status, answer),
            }
        }
        (
            "POST",
            [
                "rest",
                "api",
                "content",
                id,
                "child",
                "attachment",
                aid,
                "data",
            ],
        ) => {
            // Confluence Cloud answered 400 with an empty body to this request.
            if cloud(r) {
                return (400, Value::Null);
            }
            attach(s, r, id, Some(aid))
        }
        _ => (
            404,
            json!({"message": format!("no route {} {}", r.method, r.path)}),
        ),
    }
}

/// Whether the request comes with the account of Confluence Cloud.
fn cloud(r: &Request) -> bool {
    r.headers
        .get("authorization")
        .is_some_and(|h| h.starts_with("Basic "))
}

/// An attachment as the listing of a page answers it.
fn attachment_view(p: &Page, id: &str, name: &str) -> Value {
    let comment = p.comments.get(id).cloned().unwrap_or_default();
    json!({
        "id": id,
        "type": "attachment",
        "title": name,
        "metadata": {"comment": comment},
        "version": {"number": 1, "message": comment},
    })
}

/// The parts of a multipart body, as their name, their file name and their data.
fn parts(r: &Request) -> Vec<(String, Option<String>, Vec<u8>)> {
    let Some(boundary) = r
        .headers
        .get("content-type")
        .and_then(|t| t.split("boundary=").nth(1))
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&r.body).into_owned();
    let delimiter = format!("--{boundary}");
    let attribute = |head: &str, key: &str| {
        head.split(&format!("{key}=\""))
            .nth(1)
            .and_then(|t| t.split('"').next())
            .map(str::to_string)
    };
    text.split(delimiter.as_str())
        .filter_map(|part| {
            let part = part.strip_prefix("\r\n")?;
            let (head, data) = part.split_once("\r\n\r\n")?;
            let data = data.strip_suffix("\r\n").unwrap_or(data);
            Some((
                attribute(head, " name")?,
                attribute(head, "filename"),
                data.as_bytes().to_vec(),
            ))
        })
        .collect()
}

/// Adds an attachment to the page `id`, or replaces the data of the attachment `existing`.
/// An addition answers a list, a replacement answers the attachment alone.
fn attach(s: &mut State, r: &Request, id: &str, existing: Option<&str>) -> (u16, Value) {
    if r.headers.get("x-atlassian-token").map(String::as_str) != Some("no-check") {
        return (403, json!({"message": "XSRF check failed"}));
    }
    let parts = parts(r);
    let Some((_, Some(name), data)) = parts.iter().find(|(n, _, _)| n == "file").cloned() else {
        return (400, json!({"message": "no file"}));
    };
    let comment = parts
        .iter()
        .find(|(n, _, _)| n == "comment")
        .map(|(_, _, c)| String::from_utf8_lossy(c).into_owned())
        .unwrap_or_default();
    s.next += 1;
    let new_id = format!("att{}", s.next);
    let Some(p) = s.pages.iter_mut().find(|p| p.id == id) else {
        return (404, json!({}));
    };
    let taken = p.attachments.iter().any(|(_, n, _)| *n == name);
    let aid = match existing {
        Some(aid) => match p.attachments.iter_mut().find(|(a, _, _)| a == aid) {
            Some(a) => {
                a.2 = data;
                aid.to_string()
            }
            None => return (404, json!({})),
        },
        None if taken => {
            return (
                400,
                json!({"message": format!("Cannot add a new attachment with same file name as an existing attachment: {name}")}),
            );
        }
        None => {
            p.attachments.push((new_id.clone(), name.clone(), data));
            new_id
        }
    };
    p.comments.insert(aid.clone(), comment);
    let view = attachment_view(p, &aid, &name);
    match existing {
        Some(_) => (200, view),
        None => (200, json!({"results": [view]})),
    }
}

// What the tests of the commands share.

pub const TOKEN: &str = "pat-s3cret";

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("dkt-push-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    pub fn file(&self, name: &str, content: &[u8]) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
        std::fs::write(&path, content).expect("write file");
    }

    pub fn config(&self) -> PathBuf {
        self.0.join("dkt.toml")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn site(dir: &TempDir, fake: &Fake) {
    dir.file(
        "dkt.toml",
        format!(
            r#"
[site]
title = "T"

[confluence]
url = "{}"
space = "DOC"
kind = "datacenter"

[[section]]
name = "guide"
title = "Guide"

[[page]]
src = "docs/start.md"
section = "guide"

[[page]]
src = "docs/next.md"
section = "guide"

[[page]]
src = "docs/alone.md"
"#,
            fake.url
        )
        .as_bytes(),
    );
    dir.file(
        "docs/start.md",
        b"# Start\n\nSee [next](next.md) and ![shot](img/shot.png).\n",
    );
    dir.file("docs/next.md", b"# Next\n\nSecond.\n");
    dir.file("docs/alone.md", b"# Alone\n\nText.\n");
    dir.file("docs/img/shot.png", b"png bytes");
}

pub fn dkt(dir: &TempDir, args: &[&str], token: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dkt"))
        .arg("confluence")
        .args(args)
        .arg(dir.config())
        .env("DKT_CONFLUENCE_TOKEN", token)
        .env_remove("DKT_CONFLUENCE_USER")
        .env("NETRC", dir.0.join("no-netrc"))
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run dkt")
}

/// Makes the site go to Confluence Cloud, under the content `parent`.
pub fn on_cloud_under(dir: &TempDir, parent: &str) {
    let config = std::fs::read_to_string(dir.config()).expect("read the properties");
    dir.file(
        "dkt.toml",
        config
            .replace(
                "kind = \"datacenter\"\n",
                &format!("kind = \"cloud\"\nparent = \"{parent}\"\n"),
            )
            .as_bytes(),
    );
}

/// Runs `dkt confluence` with the account and the token of Confluence Cloud.
pub fn dkt_cloud(dir: &TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dkt"))
        .arg("confluence")
        .args(args)
        .arg(dir.config())
        .env("DKT_CONFLUENCE_TOKEN", TOKEN)
        .env("DKT_CONFLUENCE_USER", "me@example.org")
        .env("NETRC", dir.0.join("no-netrc"))
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run dkt")
}

pub fn ok(out: &Output) -> String {
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub fn err(out: &Output) -> String {
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    String::from_utf8_lossy(&out.stderr).into_owned()
}

pub fn writes(fake: &Fake) -> Vec<String> {
    fake.log()
        .into_iter()
        .filter(|l| !l.starts_with("GET"))
        .collect()
}
