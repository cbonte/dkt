//! What an account may do in a space, found before the first push.

use anyhow::{Result, bail};
use serde_json::Value;

use super::api::{Confluence, Parent};

/// The identifier of the account in Confluence, which a page keeps as its creator.
pub fn account_id(user: &Value) -> Option<String> {
    ["accountId", "userKey", "username"]
        .iter()
        .find_map(|k| user.get(*k)?.as_str())
        .map(str::to_string)
}

/// Whether the space lets the account create pages: none when the answer does not say.
fn can_create(space: &Value) -> Option<bool> {
    let operations = space.get("operations")?.as_array()?;
    Some(operations.iter().any(|o| {
        o.get("operation").and_then(Value::as_str) == Some("create")
            && o.get("targetType").and_then(Value::as_str) == Some("page")
    }))
}

/// Lines that say who pushes, to which space and under which page or folder.
/// `parent` is the parent of the settings, as `Confluence::read_parent` found it.
/// An error says what stops the push.
pub fn run(api: &Confluence, parent: Option<&Parent>) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    let user = api.current_user()?;
    let name = user
        .get("displayName")
        .or_else(|| user.get("username"))
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    lines.push(format!(
        "account  {name} ({})",
        account_id(&user).unwrap_or_default()
    ));
    let space = api.space()?;
    lines.push(format!(
        "space    {} {}",
        api.settings.space,
        space
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
    ));
    let create = match can_create(&space) {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    lines.push(format!("create   {create}"));
    if let Some(parent) = parent {
        let folder = if parent.folder.is_some() {
            " (folder)"
        } else {
            ""
        };
        lines.push(format!(
            "parent   {} \"{}\"{folder}",
            parent.id, parent.title
        ));
    }
    if create == "no" {
        bail!(
            "the account may not create pages in the space:\n{}",
            lines.join("\n")
        );
    }
    Ok(lines)
}
