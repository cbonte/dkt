//! The calls to Confluence that a push needs, on the REST API that Cloud and Data Center share.

use std::collections::BTreeMap;

use anyhow::{Result, bail};
use serde_json::{Value, json};

use super::settings::Settings;
use crate::http::{Body, Client, multipart};

/// The key of the property that marks a page as written by dkt.
pub const PROPERTY: &str = "dkt";
/// The number of pages asked for at once.
const BATCH: usize = 100;

/// What the property of a page says about the last push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// The site the page belongs to.
    pub site: String,
    /// The identity of the page across exports.
    pub id: String,
    /// The hash of the body and the attachments of the page as it was pushed.
    pub hash: String,
    /// The version that the push wrote.
    pub version: u64,
    /// The hash of each attachment pushed.
    pub attachments: BTreeMap<String, String>,
    /// The labels that dkt added to the page and that the site still asks for.
    /// A push removes only these, so a label that a person added stays.
    pub labels: Vec<String>,
    /// The version of the property itself.
    pub property_version: u64,
}

impl Owner {
    fn value(&self) -> Value {
        json!({
            "site": self.site,
            "id": self.id,
            "hash": self.hash,
            "version": self.version,
            "attachments": self.attachments,
            "labels": self.labels,
        })
    }

    fn read(property: &Value) -> Option<Owner> {
        let value = property.get("value")?;
        Some(Owner {
            site: value.get("site")?.as_str()?.to_string(),
            id: value.get("id")?.as_str()?.to_string(),
            hash: value.get("hash")?.as_str()?.to_string(),
            version: value.get("version")?.as_u64()?,
            attachments: value
                .get("attachments")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default(),
            labels: names(value.get("labels")),
            property_version: property
                .pointer("/version/number")
                .and_then(Value::as_u64)
                .unwrap_or(1),
        })
    }
}

/// The strings of a JSON array, an absent array giving none.
fn names(array: Option<&Value>) -> Vec<String> {
    array
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| Some(v.as_str()?.to_string()))
        .collect()
}

/// A page of the space.
#[derive(Debug, Clone)]
pub struct Remote {
    pub id: String,
    pub title: String,
    pub version: u64,
    pub parent: Option<String>,
    /// The account that created the page.
    pub created_by: Option<String>,
    pub owner: Option<Owner>,
    /// The labels of the page, whoever added them.
    pub labels: Vec<String>,
}

impl Remote {
    fn read(page: &Value) -> Option<Remote> {
        Some(Remote {
            id: page.get("id")?.as_str()?.to_string(),
            title: page.get("title")?.as_str()?.to_string(),
            version: page.pointer("/version/number")?.as_u64()?,
            parent: page
                .get("ancestors")
                .and_then(Value::as_array)
                .and_then(|a| a.last())
                .and_then(|a| a.get("id")?.as_str())
                .map(str::to_string),
            created_by: page
                .pointer("/history/createdBy")
                .and_then(|u| {
                    u.get("accountId")
                        .or_else(|| u.get("userKey"))
                        .or_else(|| u.get("username"))
                })
                .and_then(Value::as_str)
                .map(str::to_string),
            owner: page
                .pointer(&format!("/metadata/properties/{PROPERTY}"))
                .and_then(Owner::read),
            labels: page
                .pointer("/metadata/labels/results")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|l| Some(l.get("name")?.as_str()?.to_string()))
                .collect(),
        })
    }
}

/// An attachment of a page.
#[derive(Debug, Clone)]
pub struct RemoteAttachment {
    pub id: String,
    pub title: String,
}

/// Confluence, as one space of it is written to.
pub struct Confluence {
    pub client: Client,
    pub settings: Settings,
}

fn query(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

const EXPAND: &str = "version,ancestors,history,metadata.properties.dkt,metadata.labels";

impl Confluence {
    pub fn new(client: Client, settings: Settings) -> Confluence {
        Confluence { client, settings }
    }

    fn ok(&self, reply: crate::http::Reply, what: &str) -> Result<Value> {
        if !reply.is_success() {
            return Err(self.client.failure(&reply, what));
        }
        if reply.body.trim().is_empty() {
            return Ok(Value::Null);
        }
        reply.json()
    }

    fn send(&self, method: &str, path: &str, body: Value, what: &str) -> Result<Value> {
        let reply = self.client.send(method, path, &[], &Body::Json(body))?;
        self.ok(reply, what)
    }

    /// The account the credentials belong to.
    pub fn current_user(&self) -> Result<Value> {
        let reply = self.client.get("/rest/api/user/current")?;
        self.ok(reply, "reading the account")
    }

    /// The space, with what the account may do in it.
    pub fn space(&self) -> Result<Value> {
        let path = format!(
            "/rest/api/space/{}?expand=operations",
            query(&self.settings.space)
        );
        self.ok(self.client.get(&path)?, "reading the space")
    }

    /// A page by its identifier, none when there is no such page.
    pub fn page(&self, id: &str) -> Result<Option<Remote>> {
        let reply = self
            .client
            .get(&format!("/rest/api/content/{}?expand={EXPAND}", query(id)))?;
        if reply.status == 404 {
            return Ok(None);
        }
        Ok(Remote::read(&self.ok(reply, "reading a page")?))
    }

    /// The pages of the space, each with the property that marks it.
    pub fn pages(&self) -> Result<Vec<Remote>> {
        let mut out = Vec::new();
        let mut start = 0;
        loop {
            let path = format!(
                "/rest/api/content?type=page&spaceKey={}&expand={EXPAND}&limit={BATCH}&start={start}",
                query(&self.settings.space)
            );
            let answer = self.ok(self.client.get(&path)?, "listing the pages")?;
            let results = answer
                .get("results")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            out.extend(results.iter().filter_map(Remote::read));
            if results.len() < BATCH {
                return Ok(out);
            }
            start += results.len();
        }
    }

    fn body(&self, title: &str, body: &str, parent: Option<&str>) -> Value {
        let mut page = json!({
            "type": "page",
            "title": title,
            "space": {"key": self.settings.space},
            "body": {"storage": {"value": body, "representation": "storage"}},
        });
        if let Some(parent) = parent {
            page["ancestors"] = json!([{"id": parent}]);
        }
        page
    }

    /// Creates a page and returns it.
    pub fn create(&self, title: &str, body: &str, parent: Option<&str>) -> Result<Remote> {
        let answer = self.send(
            "POST",
            "/rest/api/content",
            self.body(title, body, parent),
            &format!("creating '{title}'"),
        )?;
        match Remote::read(&answer) {
            Some(remote) => Ok(remote),
            None => bail!("creating '{title}': the answer holds no page"),
        }
    }

    /// Writes a page at `version`.
    pub fn update(
        &self,
        id: &str,
        version: u64,
        title: &str,
        body: &str,
        parent: Option<&str>,
    ) -> Result<()> {
        let mut page = self.body(title, body, parent);
        page["id"] = json!(id);
        page["version"] = json!({"number": version});
        self.send(
            "PUT",
            &format!("/rest/api/content/{}", query(id)),
            page,
            &format!("updating '{title}'"),
        )?;
        Ok(())
    }

    /// Writes the property that marks a page, or replaces the one it has.
    pub fn mark(&self, id: &str, owner: &Owner, existing: bool) -> Result<()> {
        if existing {
            self.send(
                "PUT",
                &format!("/rest/api/content/{}/property/{PROPERTY}", query(id)),
                json!({
                    "key": PROPERTY,
                    "value": owner.value(),
                    "version": {"number": owner.property_version + 1},
                }),
                "marking a page",
            )?;
        } else {
            self.send(
                "POST",
                &format!("/rest/api/content/{}/property", query(id)),
                json!({"key": PROPERTY, "value": owner.value()}),
                "marking a page",
            )?;
        }
        Ok(())
    }

    /// Adds global labels to a page.
    pub fn add_labels(&self, id: &str, labels: &[String]) -> Result<()> {
        if labels.is_empty() {
            return Ok(());
        }
        let body: Vec<Value> = labels
            .iter()
            .map(|name| json!({"prefix": "global", "name": name}))
            .collect();
        self.send(
            "POST",
            &format!("/rest/api/content/{}/label", query(id)),
            Value::Array(body),
            "labelling a page",
        )?;
        Ok(())
    }

    /// Removes a label from a page.
    /// A label that the page no longer has is already removed.
    pub fn remove_label(&self, id: &str, label: &str) -> Result<()> {
        let reply = self.client.send(
            "DELETE",
            &format!(
                "/rest/api/content/{}/label?name={}",
                query(id),
                query(label)
            ),
            &[],
            &Body::None,
        )?;
        if reply.status == 404 {
            return Ok(());
        }
        self.ok(reply, &format!("removing the label {label}"))?;
        Ok(())
    }

    /// Puts a page after, before or under another one.
    pub fn place(&self, id: &str, position: &str, target: &str) -> Result<()> {
        let reply = self.client.send(
            "PUT",
            &format!(
                "/rest/api/content/{}/move/{position}/{}",
                query(id),
                query(target)
            ),
            &[],
            &Body::None,
        )?;
        self.ok(reply, "moving a page")?;
        Ok(())
    }

    /// The pages under a page, in the order of the space.
    pub fn children(&self, id: &str) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut start = 0;
        loop {
            let path = format!(
                "/rest/api/content/{}/child/page?limit={BATCH}&start={start}",
                query(id)
            );
            let answer = self.ok(self.client.get(&path)?, "listing the children")?;
            let results = answer
                .get("results")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            out.extend(
                results
                    .iter()
                    .filter_map(|p| Some(p.get("id")?.as_str()?.to_string())),
            );
            if results.len() < BATCH {
                return Ok(out);
            }
            start += results.len();
        }
    }

    /// The attachment of a page that has this name.
    pub fn attachment(&self, id: &str, name: &str) -> Result<Option<RemoteAttachment>> {
        let path = format!(
            "/rest/api/content/{}/child/attachment?filename={}",
            query(id),
            query(name)
        );
        let answer = self.ok(self.client.get(&path)?, "listing the attachments")?;
        Ok(answer
            .get("results")
            .and_then(Value::as_array)
            .and_then(|r| r.first())
            .and_then(|a| {
                Some(RemoteAttachment {
                    id: a.get("id")?.as_str()?.to_string(),
                    title: a.get("title")?.as_str()?.to_string(),
                })
            }))
    }

    /// Adds an attachment to a page, or replaces the data of the one with this name.
    pub fn attach(&self, id: &str, name: &str, bytes: &[u8]) -> Result<()> {
        let existing = self.attachment(id, name)?;
        let path = match &existing {
            Some(a) => format!(
                "/rest/api/content/{}/child/attachment/{}/data",
                query(id),
                query(&a.id)
            ),
            None => format!("/rest/api/content/{}/child/attachment", query(id)),
        };
        let body = multipart(
            &[("minorEdit", "true")],
            ("file", name, bytes),
            crate::serve::content_type(std::path::Path::new(name)),
        );
        let reply = self
            .client
            .send("POST", &path, &[("X-Atlassian-Token", "nocheck")], &body)?;
        self.ok(reply, &format!("attaching {name}"))?;
        Ok(())
    }

    /// Moves a page to the trash.
    pub fn trash(&self, id: &str) -> Result<()> {
        let reply = self.client.send(
            "DELETE",
            &format!("/rest/api/content/{}", query(id)),
            &[],
            &Body::None,
        )?;
        self.ok(reply, "deleting a page")?;
        Ok(())
    }

    /// Archives a page. Confluence Cloud only.
    pub fn archive(&self, id: &str) -> Result<()> {
        self.send(
            "POST",
            "/rest/api/content/archive",
            json!({"pages": [{"id": id}]}),
            "archiving a page",
        )?;
        Ok(())
    }
}
