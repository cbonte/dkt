//! The calls to Confluence that a push needs, on the REST API that Cloud and Data Center share.
//!
//! A page is written with the REST API v1.
//! A page under a folder is created and updated with the REST API v2 of Confluence Cloud.
//! A folder is created, found, marked and listed with the REST API v2 of Confluence Cloud.
//! A page or a folder is moved among its siblings with the REST API v1.

use anyhow::{Result, bail};
use serde_json::{Value, json};

use super::settings::{Kind, Settings, Width};
use crate::http::{Body, Client, multipart};

/// The key of the property that marks a page as written by dkt.
pub const PROPERTY: &str = "dkt";
/// The keys of the 2 content properties that hold the width of a page on Confluence Cloud.
/// The first one is the width of the published page, the second one that of its draft.
pub const APPEARANCE: [&str; 2] = ["content-appearance-published", "content-appearance-draft"];

/// The value that the properties of `APPEARANCE` hold for `width`.
pub fn appearance(width: Width) -> &'static str {
    match width {
        Width::Full => "full-width",
        Width::Fixed => "fixed-width",
    }
}

/// The number of pages asked for at once.
const BATCH: usize = 100;
/// The start of the comment that dkt gives an attachment, followed by the SHA-256 of its file.
pub const COMMENT: &str = "dkt sha256:";

/// The comment that dkt gives an attachment whose file has the SHA-256 `hash`.
pub fn comment(hash: &str) -> String {
    format!("{COMMENT}{hash}")
}

/// What the property of a page says about the last push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// The site the page belongs to.
    pub site: String,
    /// The page of the site that the push wrote, by its source.
    /// dkt finds the page of the site by its title.
    pub id: String,
    /// The hash of the body and the attachments of the page as it was pushed.
    pub hash: String,
    /// The version that the push wrote.
    pub version: u64,
    /// The labels that dkt added to the page and that the site still asks for.
    /// A push removes only these, so a label that a person added stays.
    pub labels: Vec<String>,
    /// The version of the property itself.
    pub property_version: u64,
    /// The identifier of the property, which the REST API v2 names it by.
    /// Read for a folder only.
    pub property_id: Option<String>,
}

impl Owner {
    fn value(&self) -> Value {
        json!({
            "site": self.site,
            "id": self.id,
            "hash": self.hash,
            "version": self.version,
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
            labels: names(value.get("labels")),
            property_version: property
                .pointer("/version/number")
                .and_then(Value::as_u64)
                .unwrap_or(1),
            property_id: property
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string),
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

/// A content property of a page that holds a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// The value, empty when it is not a string.
    pub value: String,
    /// The version of the property, which a replacement increases by 1.
    pub version: u64,
}

impl Property {
    fn read(property: &Value) -> Property {
        Property {
            value: property
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            version: property
                .pointer("/version/number")
                .and_then(Value::as_u64)
                .unwrap_or(1),
        }
    }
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
    /// The attachments of the page.
    /// Read only for a page that a page of the site with attachments may write.
    pub attachments: Vec<RemoteAttachment>,
    /// The properties of `APPEARANCE`, in its order, none for a property the page lacks.
    /// Read on Confluence Cloud only.
    pub appearance: [Option<Property>; 2],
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
            attachments: Vec::new(),
            appearance: APPEARANCE.map(|key| {
                page.pointer(&format!("/metadata/properties/{key}"))
                    .map(Property::read)
            }),
        })
    }
}

/// An attachment of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteAttachment {
    pub id: String,
    /// The name of the file.
    pub title: String,
    /// The comment of its last version, empty when it has none.
    pub comment: String,
}

impl RemoteAttachment {
    /// Reads an attachment of a listing.
    /// The comment is `metadata.comment`, or `version.message` when the first is absent or empty.
    fn read(attachment: &Value) -> Option<RemoteAttachment> {
        let text = |pointer: &str| {
            attachment
                .pointer(pointer)
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty())
                .map(str::to_string)
        };
        Some(RemoteAttachment {
            id: attachment.get("id")?.as_str()?.to_string(),
            title: attachment.get("title")?.as_str()?.to_string(),
            comment: text("/metadata/comment")
                .or_else(|| text("/version/message"))
                .unwrap_or_default(),
        })
    }

    /// The SHA-256 that dkt wrote in the comment, none for a comment that dkt did not write.
    pub fn hash(&self) -> Option<&str> {
        self.comment.trim().strip_prefix(COMMENT)
    }
}

/// The content that the pages of the site go under, the `parent` of the settings.
#[derive(Debug, Clone)]
pub struct Parent {
    pub id: String,
    pub title: String,
    /// The folder the parent is, none for a page.
    pub folder: Option<Folder>,
}

/// A folder of Confluence Cloud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: String,
    /// The identifier of its space, which the REST API v2 takes in place of the key.
    pub space_id: String,
}

/// Where a page is written.
#[derive(Debug, Clone, Copy, Default)]
pub struct Place<'a> {
    /// The content it goes under, none for the root of the space.
    pub parent: Option<&'a str>,
    /// Whether that content is a folder of the site.
    pub folder: bool,
}

/// Confluence, as one space of it is written to.
pub struct Confluence {
    pub client: Client,
    pub settings: Settings,
    /// The folder that the parent of the settings is, once `read_parent` found it.
    /// A page whose parent is this folder is written with the REST API v2.
    pub folder: Option<Folder>,
    /// The identifier of the space in the REST API v2, once read.
    space_id: std::cell::OnceCell<String>,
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
        Confluence {
            client,
            settings,
            folder: None,
            space_id: std::cell::OnceCell::new(),
        }
    }

    /// What a read of a page expands: `EXPAND`, and the properties of `APPEARANCE` on Confluence Cloud.
    fn expand(&self) -> String {
        let mut expand = EXPAND.to_string();
        if self.settings.kind == Kind::Cloud {
            for key in APPEARANCE {
                expand.push_str(&format!(",metadata.properties.{key}"));
            }
        }
        expand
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
        let reply = self.client.get(&format!(
            "/rest/api/content/{}?expand={}",
            query(id),
            self.expand()
        ))?;
        if reply.status == 404 {
            return Ok(None);
        }
        Ok(Remote::read(&self.ok(reply, "reading a page")?))
    }

    /// Reads the parent of the settings and keeps the folder it is.
    /// None when the settings name no parent.
    ///
    /// A page is a parent everywhere.
    /// A folder is a parent on Confluence Cloud only.
    /// Any other content stops the run.
    pub fn read_parent(&mut self) -> Result<Option<Parent>> {
        let Some(id) = self.settings.parent.clone() else {
            return Ok(None);
        };
        let reply = self.client.get(&format!(
            "/rest/api/content/{}?expand={}",
            query(&id),
            self.expand()
        ))?;
        if reply.status == 404 {
            bail!("the parent {id} that the pages go under does not exist");
        }
        let content = self.ok(reply, "reading the parent")?;
        // A content without a type is read as a page.
        let kind = content
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("page");
        let title = content
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let folder = match (kind, self.settings.kind) {
            ("page", _) => None,
            (_, Kind::Datacenter) => bail!(
                "the parent {id} is a {kind}: on Confluence Data Center the pages go under a page"
            ),
            ("folder", Kind::Cloud) => Some(self.folder_of(&id)?),
            (_, Kind::Cloud) => {
                bail!("the parent {id} is a {kind}: the pages go under a page or a folder")
            }
        };
        self.folder = folder.clone();
        Ok(Some(Parent { id, title, folder }))
    }

    /// The folder with this identifier, read with the REST API v2.
    fn folder_of(&self, id: &str) -> Result<Folder> {
        let path = format!("/api/v2/folders/{}", query(id));
        let answer = self.ok(self.client.get(&path)?, "reading the folder")?;
        let space_id = match answer.get("spaceId") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => bail!("reading the folder {id}: the answer holds no space"),
        };
        Ok(Folder {
            id: id.to_string(),
            space_id,
        })
    }

    /// The folder that a page goes under: the parent of the settings when it is a folder, or a
    /// folder of the site.
    fn folder_for<'a>(&self, at: Place<'a>) -> Option<&'a str> {
        let parent = at.parent?;
        (at.folder || self.folder.as_ref().is_some_and(|f| f.id == parent)).then_some(parent)
    }

    /// The identifier of the space in the REST API v2.
    /// It is the one of the folder of the settings, else the one that the space gives.
    pub fn space_id(&self) -> Result<String> {
        if let Some(folder) = &self.folder {
            return Ok(folder.space_id.clone());
        }
        if let Some(id) = self.space_id.get() {
            return Ok(id.clone());
        }
        let id = match self.space()?.get("id") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => bail!("reading the space: the answer holds no identifier"),
        };
        Ok(self.space_id.get_or_init(|| id).clone())
    }

    /// The body of a page for the REST API v2, under the folder `folder`.
    fn body_v2(title: &str, body: &str, folder: &str) -> Value {
        json!({
            "status": "current",
            "title": title,
            "parentId": folder,
            "body": {"representation": "storage", "value": body},
        })
    }

    /// The pages of the space, each with the property that marks it.
    pub fn pages(&self) -> Result<Vec<Remote>> {
        let mut out = Vec::new();
        let mut start = 0;
        loop {
            let path = format!(
                "/rest/api/content?type=page&spaceKey={}&expand={}&limit={BATCH}&start={start}",
                query(&self.settings.space),
                self.expand()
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
    /// A page under a folder is created with the REST API v2, then read back with v1.
    pub fn create(&self, title: &str, body: &str, at: Place<'_>) -> Result<Remote> {
        let parent = at.parent;
        if let Some(folder) = self.folder_for(at) {
            let mut page = Self::body_v2(title, body, folder);
            page["spaceId"] = json!(self.space_id()?);
            let answer = self.send(
                "POST",
                "/api/v2/pages",
                page,
                &format!("creating '{title}'"),
            )?;
            let Some(id) = answer.get("id").and_then(Value::as_str) else {
                bail!("creating '{title}': the answer holds no page");
            };
            return match self.page(id)? {
                Some(remote) => Ok(remote),
                None => bail!("creating '{title}': the page {id} cannot be read back"),
            };
        }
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
    /// A page under a folder is written with the REST API v2.
    pub fn update(
        &self,
        id: &str,
        version: u64,
        title: &str,
        body: &str,
        at: Place<'_>,
    ) -> Result<()> {
        let parent = at.parent;
        if let Some(folder) = self.folder_for(at) {
            let mut page = Self::body_v2(title, body, folder);
            page["id"] = json!(id);
            page["version"] = json!({"number": version});
            self.send(
                "PUT",
                &format!("/api/v2/pages/{}", query(id)),
                page,
                &format!("updating '{title}'"),
            )?;
            return Ok(());
        }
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

    /// Writes the content property `key` of a page.
    /// `version` is the version of the property that the page has, none when it has none.
    /// An existing property is replaced at `version` + 1.
    fn property(
        &self,
        id: &str,
        key: &str,
        value: Value,
        version: Option<u64>,
        what: &str,
    ) -> Result<()> {
        match version {
            Some(version) => self.send(
                "PUT",
                &format!("/rest/api/content/{}/property/{}", query(id), query(key)),
                json!({"key": key, "value": value, "version": {"number": version + 1}}),
                what,
            )?,
            None => self.send(
                "POST",
                &format!("/rest/api/content/{}/property", query(id)),
                json!({"key": key, "value": value}),
                what,
            )?,
        };
        Ok(())
    }

    /// Writes the property that marks a page, or replaces the one it has.
    pub fn mark(&self, id: &str, owner: &Owner, existing: bool) -> Result<()> {
        self.property(
            id,
            PROPERTY,
            owner.value(),
            existing.then_some(owner.property_version),
            "marking a page",
        )
    }

    /// Writes `width` to the 2 properties of `APPEARANCE` of a page.
    /// `held` is what the page has of them, in the order of `APPEARANCE`.
    /// The page keeps its version.
    pub fn set_width(&self, id: &str, width: Width, held: &[Option<Property>; 2]) -> Result<()> {
        for (key, property) in APPEARANCE.iter().zip(held) {
            self.property(
                id,
                key,
                json!(appearance(width)),
                property.as_ref().map(|p| p.version),
                "setting the width of a page",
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

    /// Puts a page or a folder after, before or under another one.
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

    /// The contents under a page or a folder, in the order of the space.
    /// `folder` tells that the content `id` is a folder of the site.
    /// On Confluence Cloud they are the pages, the folders and the other contents, read with the
    /// REST API v2.
    /// On Confluence Data Center they are the pages.
    pub fn children(&self, id: &str, folder: bool) -> Result<Vec<String>> {
        if self.settings.kind == Kind::Cloud {
            return Ok(self
                .direct_children(id, folder)?
                .iter()
                .filter_map(|c| Some(c.get("id")?.as_str()?.to_string()))
                .collect());
        }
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

    /// The REST API v2 path of a page or a folder: `folders/ID` for a folder, `pages/ID` otherwise.
    /// The folder of the settings is a folder.
    fn content_path(&self, id: &str, folder: bool) -> String {
        let folder = folder || self.folder.as_ref().is_some_and(|f| f.id == id);
        let kind = if folder { "folders" } else { "pages" };
        format!("/api/v2/{kind}/{}", query(id))
    }

    /// The contents directly under a page or a folder, as the REST API v2 lists them, in the order
    /// of the space.
    /// A listing goes on with the cursor of the link `next` of the answer.
    fn direct_children(&self, id: &str, folder: bool) -> Result<Vec<Value>> {
        let base = format!(
            "{}/direct-children?limit={BATCH}&sort=child-position",
            self.content_path(id, folder)
        );
        let mut out = Vec::new();
        let mut path = base.clone();
        loop {
            let answer = self.ok(self.client.get(&path)?, "listing the children")?;
            out.extend(
                answer
                    .get("results")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            );
            let cursor = answer
                .pointer("/_links/next")
                .and_then(Value::as_str)
                .and_then(|next| next.split_once("cursor="))
                .map(|(_, rest)| rest.split('&').next().unwrap_or_default().to_string());
            match cursor {
                Some(cursor) if !cursor.is_empty() => path = format!("{base}&cursor={cursor}"),
                _ => return Ok(out),
            }
        }
    }

    /// The folder of the title `title` directly under a page or a folder, with the property that
    /// marks it.
    /// `folder` tells that the content `parent` is a folder of the site.
    pub fn folder_named(&self, parent: &str, folder: bool, title: &str) -> Result<Option<Remote>> {
        let found = self.direct_children(parent, folder)?.into_iter().find(|c| {
            c.get("type").and_then(Value::as_str) == Some("folder")
                && c.get("title").and_then(Value::as_str) == Some(title)
        });
        let Some(id) = found.and_then(|c| Some(c.get("id")?.as_str()?.to_string())) else {
            return Ok(None);
        };
        self.folder_remote(id, title, parent).map(Some)
    }

    /// The folders directly under a page or a folder, each with the property that marks it.
    /// `folder` tells that the content `parent` is a folder of the site.
    pub fn folders_under(&self, parent: &str, folder: bool) -> Result<Vec<Remote>> {
        let mut out = Vec::new();
        for child in self.direct_children(parent, folder)? {
            if child.get("type").and_then(Value::as_str) != Some("folder") {
                continue;
            }
            let (Some(id), Some(title)) = (
                child.get("id").and_then(Value::as_str),
                child.get("title").and_then(Value::as_str),
            ) else {
                continue;
            };
            out.push(self.folder_remote(id.to_string(), title, parent)?);
        }
        Ok(out)
    }

    /// The folder `id` of the title `title` under `parent`, with the property that marks it.
    fn folder_remote(&self, id: String, title: &str, parent: &str) -> Result<Remote> {
        let path = format!(
            "/api/v2/folders/{}/properties?key={}",
            query(&id),
            query(PROPERTY)
        );
        let answer = self.ok(self.client.get(&path)?, "reading the property of a folder")?;
        let owner = answer
            .get("results")
            .and_then(Value::as_array)
            .and_then(|r| r.first())
            .and_then(Owner::read);
        Ok(Remote {
            id,
            title: title.to_string(),
            version: 1,
            parent: Some(parent.to_string()),
            created_by: None,
            owner,
            labels: Vec::new(),
            attachments: Vec::new(),
            appearance: [None, None],
        })
    }

    /// Creates a folder under a page or a folder and returns its identifier.
    pub fn create_folder(&self, title: &str, parent: &str) -> Result<String> {
        let answer = self.send(
            "POST",
            "/api/v2/folders",
            json!({"spaceId": self.space_id()?, "title": title, "parentId": parent}),
            &format!("creating the folder '{title}'"),
        )?;
        match answer.get("id") {
            Some(Value::String(id)) => Ok(id.clone()),
            Some(Value::Number(id)) => Ok(id.to_string()),
            _ => bail!("creating the folder '{title}': the answer holds no folder"),
        }
    }

    /// Writes the property that marks a folder, or replaces the one it has.
    /// The REST API v2 replaces a property by its identifier, at its version + 1.
    pub fn mark_folder(&self, id: &str, owner: &Owner) -> Result<()> {
        match &owner.property_id {
            Some(property) => self.send(
                "PUT",
                &format!(
                    "/api/v2/folders/{}/properties/{}",
                    query(id),
                    query(property)
                ),
                json!({
                    "key": PROPERTY,
                    "value": owner.value(),
                    "version": {"number": owner.property_version + 1},
                }),
                "marking a folder",
            )?,
            None => self.send(
                "POST",
                &format!("/api/v2/folders/{}/properties", query(id)),
                json!({"key": PROPERTY, "value": owner.value()}),
                "marking a folder",
            )?,
        };
        Ok(())
    }

    /// The attachments of a page, with the comment of each.
    pub fn attachments(&self, id: &str) -> Result<Vec<RemoteAttachment>> {
        let mut out = Vec::new();
        let mut start = 0;
        loop {
            let path = format!(
                "/rest/api/content/{}/child/attachment?expand=version&limit={BATCH}&start={start}",
                query(id)
            );
            let answer = self.ok(self.client.get(&path)?, "listing the attachments")?;
            let results = answer
                .get("results")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            out.extend(results.iter().filter_map(RemoteAttachment::read));
            if results.len() < BATCH {
                return Ok(out);
            }
            start += results.len();
        }
    }

    /// Adds an attachment to the page `id`, or replaces the data of the attachment `existing`.
    /// The comment of the attachment holds `hash`, the SHA-256 of `bytes`.
    ///
    /// Confluence Cloud takes both in 1 request, which finds the attachment by its name.
    /// Confluence Data Center adds an attachment, or replaces the data of `existing`.
    /// The answer is not read: it is a list or a single attachment.
    pub fn attach(
        &self,
        id: &str,
        existing: Option<&str>,
        name: &str,
        bytes: &[u8],
        hash: &str,
    ) -> Result<()> {
        let comment = comment(hash);
        let body = multipart(
            ("file", name, bytes),
            crate::serve::content_type(std::path::Path::new(name)),
            &[("comment", &comment), ("minorEdit", "true")],
        );
        let headers = [("X-Atlassian-Token", "no-check")];
        if self.settings.kind == Kind::Cloud {
            let path = format!("/rest/api/content/{}/child/attachment", query(id));
            let reply = self.client.send("PUT", &path, &headers, &body)?;
            self.ok(reply, &format!("attaching {name}"))?;
            return Ok(());
        }
        let path = match existing {
            Some(attachment) => format!(
                "/rest/api/content/{}/child/attachment/{}/data",
                query(id),
                query(attachment)
            ),
            None => format!("/rest/api/content/{}/child/attachment", query(id)),
        };
        let reply = self.client.send("POST", &path, &headers, &body)?;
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

    /// Moves the attachment `id`, named `name`, to the trash.
    pub fn trash_attachment(&self, id: &str, name: &str) -> Result<()> {
        let reply = self.client.send(
            "DELETE",
            &format!("/rest/api/content/{}", query(id)),
            &[],
            &Body::None,
        )?;
        self.ok(reply, &format!("deleting the attachment {name}"))?;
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
