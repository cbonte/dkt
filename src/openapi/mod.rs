//! Converts an OpenAPI description, in YAML or in JSON, into a Markdown reference page.
//!
//! The page holds the title and the description of the API, its servers, its operations grouped by
//! tag, each with its parameters, its request body and its responses, then its schemas and its
//! security schemes. A text that is not an OpenAPI description stays as a code block, so the
//! conversion does not lose a line.

use std::collections::HashMap;

use crate::site::fromfile::{Value, parse};
use crate::slug::github_anchor;

/// The result of a conversion.
pub struct Converted {
    pub markdown: String,
    /// The title of the API.
    pub title: Option<String>,
}

/// The methods of a path, in the order a page lists them.
const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace",
];

/// How deep the properties of an object are listed in the table of a schema.
const DEPTH: usize = 3;

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Value::Single(text) => Some(text),
            _ => None,
        }
    }

    fn items(&self) -> &[Value] {
        match self {
            Value::List(items) => items,
            _ => &[],
        }
    }

    fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Object(entries) => entries,
            _ => &[],
        }
    }

    fn is_true(&self) -> bool {
        self.text() == Some("true")
    }
}

/// The text of a key of an object.
fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::text)
        .filter(|t| !t.is_empty())
}

/// Converts an OpenAPI description to Markdown.
pub fn convert(source: &str) -> Converted {
    match parse(source) {
        Ok(root) if root.get("openapi").is_some() || root.get("swagger").is_some() => {
            let title = root
                .get("info")
                .and_then(|i| text(i, "title"))
                .map(str::to_string);
            let markdown = crate::autowidget::wrap_tables(&Page { root: &root }.render());
            Converted { markdown, title }
        }
        _ => Converted {
            markdown: format!("```yaml\n{}\n```\n", source.trim_end()),
            title: None,
        },
    }
}

struct Page<'a> {
    root: &'a Value,
}

/// The operations of a tag, with the text of the tag.
struct Group<'a> {
    tag: String,
    description: String,
    operations: Vec<Listed<'a>>,
}

/// An operation of a path, with the path item that holds it.
struct Listed<'a> {
    method: &'static str,
    path: &'a str,
    operation: &'a Value,
    item: &'a Value,
}

impl Page<'_> {
    /// The value that a reference such as `#/components/schemas/Pet` names.
    fn resolve<'v>(&'v self, value: &'v Value) -> &'v Value {
        let mut value = value;
        // A chain of references stops after a few steps, so that a cycle ends.
        for _ in 0..8 {
            let Some(reference) = text(value, "$ref") else {
                break;
            };
            let Some(path) = reference.strip_prefix("#/") else {
                break;
            };
            let mut node = self.root;
            for part in path.split('/') {
                let key = part.replace("~1", "/").replace("~0", "~");
                match node.get(&key) {
                    Some(next) => node = next,
                    None => return value,
                }
            }
            value = node;
        }
        value
    }

    /// A link to the heading of a schema.
    fn link(name: &str) -> String {
        let anchor = github_anchor(name, &mut HashMap::new());
        format!("[{name}](#{anchor})")
    }

    /// The type of a schema, as a short text with links to the schemas it names.
    fn type_of(&self, schema: &Value) -> String {
        if let Some(reference) = text(schema, "$ref") {
            return match reference
                .strip_prefix("#/components/schemas/")
                .or_else(|| reference.strip_prefix("#/definitions/"))
            {
                Some(name) => Self::link(name),
                None => format!("`{reference}`"),
            };
        }
        for (key, joiner) in [
            ("allOf", "all of"),
            ("oneOf", "one of"),
            ("anyOf", "any of"),
        ] {
            if let Some(list) = schema.get(key) {
                let parts: Vec<String> = list.items().iter().map(|s| self.type_of(s)).collect();
                return format!("{joiner} {}", parts.join(", "));
            }
        }
        let kind = match schema.get("type") {
            Some(Value::List(items)) => {
                let names: Vec<&str> = items.iter().filter_map(Value::text).collect();
                names.join(" or ")
            }
            Some(Value::Single(name)) => name.clone(),
            _ if schema.get("properties").is_some() => "object".to_string(),
            _ => "any".to_string(),
        };
        let mut shown = match (kind.as_str(), schema.get("items")) {
            ("array", Some(items)) => format!("array of {}", self.type_of(items)),
            _ => format!("`{kind}`"),
        };
        if let Some(format) = text(schema, "format") {
            shown.push_str(&format!(" ({format})"));
        }
        if schema.get("nullable").is_some_and(Value::is_true) {
            shown.push_str(" or null");
        }
        shown
    }

    fn render(&self) -> String {
        let mut out = String::new();
        let info = self.root.get("info");
        let title = info.and_then(|i| text(i, "title")).unwrap_or("API");
        out.push_str(&format!("# {title}\n\n"));
        let mut line = Vec::new();
        if let Some(version) = info.and_then(|i| text(i, "version")) {
            line.push(format!("Version {version}"));
        }
        if let Some(spec) = text(self.root, "openapi") {
            line.push(format!("OpenAPI {spec}"));
        } else if let Some(spec) = text(self.root, "swagger") {
            line.push(format!("Swagger {spec}"));
        }
        if !line.is_empty() {
            out.push_str(&format!("{}.\n\n", line.join(", ")));
        }
        if let Some(description) = info.and_then(|i| text(i, "description")) {
            out.push_str(&format!("{}\n\n", description.trim()));
        }
        if let Some(license) = info.and_then(|i| i.get("license")) {
            match (text(license, "name"), text(license, "url")) {
                (Some(name), Some(url)) => out.push_str(&format!("License: [{name}]({url}).\n\n")),
                (Some(name), None) => out.push_str(&format!("License: {name}.\n\n")),
                _ => {}
            }
        }
        self.servers(&mut out);
        self.operations(&mut out);
        self.schemas(&mut out);
        self.security(&mut out);
        out.truncate(out.trim_end().len());
        out.push('\n');
        out
    }

    fn servers(&self, out: &mut String) {
        let servers = self.root.get("servers").map(Value::items).unwrap_or(&[]);
        if servers.is_empty() {
            // Swagger 2 gives a host, a base path and schemes.
            if let Some(host) = text(self.root, "host") {
                let base = text(self.root, "basePath").unwrap_or("");
                out.push_str("## Servers\n\n");
                let schemes = self.root.get("schemes").map(Value::items).unwrap_or(&[]);
                if schemes.is_empty() {
                    out.push_str(&format!("- `{host}{base}`\n"));
                }
                for scheme in schemes.iter().filter_map(Value::text) {
                    out.push_str(&format!("- `{scheme}://{host}{base}`\n"));
                }
                out.push('\n');
            }
            return;
        }
        out.push_str("## Servers\n\n");
        for server in servers {
            let Some(url) = text(server, "url") else {
                continue;
            };
            match text(server, "description") {
                Some(description) => {
                    out.push_str(&format!("- `{url}`: {}\n", one_line(description)))
                }
                None => out.push_str(&format!("- `{url}`\n")),
            }
        }
        out.push('\n');
    }

    /// The operations of the paths, grouped by the first tag of each.
    fn operations(&self, out: &mut String) {
        let Some(paths) = self.root.get("paths") else {
            return;
        };
        // The tags in the order the description declares them, then those that only an operation names.
        let mut groups: Vec<Group> = self
            .root
            .get("tags")
            .map(Value::items)
            .unwrap_or(&[])
            .iter()
            .filter_map(|t| {
                text(t, "name").map(|n| Group {
                    tag: n.to_string(),
                    description: text(t, "description").unwrap_or("").to_string(),
                    operations: Vec::new(),
                })
            })
            .collect();
        for (path, item) in paths.entries() {
            let item = self.resolve(item);
            for method in METHODS {
                let Some(operation) = item.get(method) else {
                    continue;
                };
                let tag = operation
                    .get("tags")
                    .and_then(|t| t.items().first())
                    .and_then(Value::text)
                    .unwrap_or("Operations")
                    .to_string();
                let at = match groups.iter().position(|g| g.tag == tag) {
                    Some(at) => at,
                    None => {
                        groups.push(Group {
                            tag,
                            description: String::new(),
                            operations: Vec::new(),
                        });
                        groups.len() - 1
                    }
                };
                groups[at].operations.push(Listed {
                    method,
                    path,
                    operation,
                    item,
                });
            }
        }
        for group in groups {
            if group.operations.is_empty() {
                continue;
            }
            out.push_str(&format!("## {}\n\n", group.tag));
            if !group.description.is_empty() {
                out.push_str(&format!("{}\n\n", group.description.trim()));
            }
            for listed in group.operations {
                self.operation(
                    listed.method,
                    listed.path,
                    listed.operation,
                    listed.item,
                    out,
                );
            }
        }
    }

    fn operation(
        &self,
        method: &str,
        path: &str,
        operation: &Value,
        item: &Value,
        out: &mut String,
    ) {
        out.push_str(&format!("### `{} {path}`\n\n", method.to_uppercase()));
        if let Some(summary) = text(operation, "summary") {
            out.push_str(&format!("**{}**\n\n", one_line(summary)));
        }
        if operation.get("deprecated").is_some_and(Value::is_true) {
            out.push_str("> [!WARNING]\n> deprecated\n\n");
        }
        if let Some(description) = text(operation, "description") {
            out.push_str(&format!("{}\n\n", description.trim()));
        }
        let mut parameters: Vec<&Value> = item
            .get("parameters")
            .map(Value::items)
            .unwrap_or(&[])
            .iter()
            .collect();
        for parameter in operation.get("parameters").map(Value::items).unwrap_or(&[]) {
            let name = |p: &Value| text(self.resolve(p), "name").map(str::to_string);
            // An operation overrides the parameter of its path that has the same name.
            parameters.retain(|p| name(p) != name(parameter));
            parameters.push(parameter);
        }
        if !parameters.is_empty() {
            out.push_str("**Parameters**\n\n| Name | In | Type | Required | Description |\n| --- | --- | --- | --- | --- |\n");
            for parameter in parameters {
                let p = self.resolve(parameter);
                // Swagger 2 writes the type of a parameter in the parameter itself.
                let typed = p.get("schema").or_else(|| p.get("type").map(|_| p));
                let schema = typed.map(|s| self.type_of(s)).unwrap_or_default();
                let notes = {
                    let own = text(p, "description").map(one_line).unwrap_or_default();
                    let extra = typed
                        .map(|s| self.notes_without_description(s))
                        .unwrap_or_default();
                    [own, extra]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                out.push_str(&format!(
                    "| `{}` | {} | {} | {} | {} |\n",
                    text(p, "name").unwrap_or(""),
                    text(p, "in").unwrap_or(""),
                    cell(&schema),
                    if p.get("required").is_some_and(Value::is_true) {
                        "yes"
                    } else {
                        "no"
                    },
                    cell(&notes)
                ));
            }
            out.push('\n');
        }
        if let Some(body) = operation.get("requestBody") {
            let body = self.resolve(body);
            let required = if body.get("required").is_some_and(Value::is_true) {
                " (required)"
            } else {
                ""
            };
            out.push_str(&format!("**Request body**{required}\n\n"));
            if let Some(description) = text(body, "description") {
                out.push_str(&format!("{}\n\n", description.trim()));
            }
            self.content(body, out);
            let items = self.example_items(body, |media| media.to_string());
            Self::write_examples("Request", "Request", items, out);
        }
        if let Some(responses) = operation.get("responses") {
            out.push_str(
                "**Responses**\n\n| Code | Description | Content |\n| --- | --- | --- |\n",
            );
            for (code, response) in responses.entries() {
                let response = self.resolve(response);
                out.push_str(&format!(
                    "| `{code}` | {} | {} |\n",
                    cell(
                        &text(response, "description")
                            .map(one_line)
                            .unwrap_or_default()
                    ),
                    cell(&self.media_line(response))
                ));
            }
            out.push('\n');
            let mut items = Vec::new();
            for (code, response) in responses.entries() {
                let response = self.resolve(response);
                let several = response.get("content").map_or(0, |c| c.entries().len()) > 1;
                items.extend(self.example_items(response, |media| {
                    if several {
                        format!("{code} {media}")
                    } else {
                        code.clone()
                    }
                }));
            }
            Self::write_examples("Response", "Responses", items, out);
        }
    }

    /// The description of a schema reached through a reference, without the text of the schema itself.
    fn notes_without_description(&self, schema: &Value) -> String {
        let schema = self.resolve(schema);
        let mut parts = Vec::new();
        if let Some(values) = schema.get("enum") {
            let list: Vec<String> = values
                .items()
                .iter()
                .filter_map(Value::text)
                .map(|v| format!("`{v}`"))
                .collect();
            if !list.is_empty() {
                parts.push(format!("One of {}.", list.join(", ")));
            }
        }
        if let Some(default) = text(schema, "default") {
            parts.push(format!("Default `{default}`."));
        }
        for (key, label) in [
            ("minimum", "Minimum"),
            ("maximum", "Maximum"),
            ("pattern", "Pattern"),
        ] {
            if let Some(value) = text(schema, key) {
                parts.push(format!("{label} `{value}`."));
            }
        }
        parts.join(" ")
    }

    /// The content types of a body or a response, each with its schema.
    fn media_line(&self, holder: &Value) -> String {
        let Some(content) = holder.get("content") else {
            return holder
                .get("schema")
                .map(|s| self.type_of(s))
                .unwrap_or_default();
        };
        content
            .entries()
            .iter()
            .map(|(media, entry)| match entry.get("schema") {
                Some(schema) => format!("`{media}`: {}", self.type_of(schema)),
                None => format!("`{media}`"),
            })
            .collect::<Vec<_>>()
            .join("<br>")
    }

    /// The table of the properties of the schema of each content type of a body.
    fn content(&self, body: &Value, out: &mut String) {
        let Some(content) = body.get("content") else {
            return;
        };
        for (media, entry) in content.entries() {
            let Some(schema) = entry.get("schema") else {
                out.push_str(&format!("`{media}`\n\n"));
                continue;
            };
            out.push_str(&format!("`{media}`: {}\n\n", self.type_of(schema)));
        }
    }

    /// The examples of the content types of a body or a response.
    /// The examples of the content types of a body or a response: for each one, its title, the
    /// content type and the example as text.
    fn example_items(
        &self,
        holder: &Value,
        title: impl Fn(&str) -> String,
    ) -> Vec<(String, String, String)> {
        let Some(content) = holder.get("content") else {
            return Vec::new();
        };
        let mut items = Vec::new();
        for (media, entry) in content.entries() {
            let example = entry
                .get("example")
                .or_else(|| {
                    entry
                        .get("examples")
                        .and_then(|e| e.entries().first())
                        .and_then(|(_, v)| self.resolve(v).get("value"))
                })
                .or_else(|| {
                    entry
                        .get("schema")
                        .and_then(|s| self.resolve(s).get("example"))
                });
            if let Some(example) = example {
                let text = match example {
                    Value::Single(text) if !media.contains("json") => text.clone(),
                    _ => json(example, 0),
                };
                items.push((title(media), media.clone(), text));
            }
        }
        items
    }

    /// The examples of a body or of the responses: a code block for 1, tabs for several.
    fn write_examples(
        one: &str,
        many: &str,
        items: Vec<(String, String, String)>,
        out: &mut String,
    ) {
        let block = |media: &str, text: &str| {
            let lang = if media.contains("json") {
                "json"
            } else {
                "text"
            };
            format!("```{lang}\n{text}\n```")
        };
        match items.as_slice() {
            [] => {}
            [(title, media, text)] => {
                // A response is named by its code, a request by itself.
                let label = if one == "Request" {
                    one.to_string()
                } else {
                    format!("{one} `{title}`")
                };
                out.push_str(&format!(
                    "{label}, example (`{media}`):\n\n{}\n\n",
                    block(media, text)
                ));
            }
            _ => {
                out.push_str(&format!(
                    "{many}, examples:\n\n<!-- site: widget tabs -->\n\n"
                ));
                for (title, media, text) in &items {
                    out.push_str(&format!("#### {title}\n\n{}\n\n", block(media, text)));
                }
                out.push_str("<!-- site: end -->\n\n");
            }
        }
    }

    fn schemas(&self, out: &mut String) {
        let Some(schemas) = self
            .root
            .get("components")
            .and_then(|c| c.get("schemas"))
            .or_else(|| self.root.get("definitions"))
        else {
            return;
        };
        if schemas.entries().is_empty() {
            return;
        }
        out.push_str("## Schemas\n\n");
        for (name, schema) in schemas.entries() {
            out.push_str(&format!("### {name}\n\n"));
            let schema = self.resolve(schema);
            if let Some(description) = text(schema, "description") {
                out.push_str(&format!("{}\n\n", description.trim()));
            }
            let mut rows = Vec::new();
            self.properties(schema, "", 0, &mut rows);
            if rows.is_empty() {
                out.push_str(&format!("Type: {}.", self.type_of(schema)));
                let notes = self.notes_without_description(schema);
                if !notes.is_empty() {
                    out.push_str(&format!(" {notes}"));
                }
                out.push_str("\n\n");
            } else {
                out.push_str(
                    "| Property | Type | Required | Description |\n| --- | --- | --- | --- |\n",
                );
                for row in rows {
                    out.push_str(&row);
                }
                out.push('\n');
            }
        }
    }

    /// The rows of the properties of a schema, those of an object inside it under a dotted name.
    fn properties(&self, schema: &Value, prefix: &str, depth: usize, rows: &mut Vec<String>) {
        let required: Vec<&str> = schema
            .get("required")
            .map(Value::items)
            .unwrap_or(&[])
            .iter()
            .filter_map(Value::text)
            .collect();
        // What `allOf` adds is part of the object.
        for part in schema.get("allOf").map(Value::items).unwrap_or(&[]) {
            let resolved = self.resolve(part);
            if resolved.get("properties").is_some() && depth < DEPTH {
                self.properties(resolved, prefix, depth, rows);
            }
        }
        for (name, property) in schema.get("properties").map(Value::entries).unwrap_or(&[]) {
            let shown = self.resolve(property);
            let own_notes = {
                let description = text(shown, "description").map(one_line).unwrap_or_default();
                let extra = self.notes_without_description(property);
                [description, extra]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let full = format!("{prefix}{name}");
            rows.push(format!(
                "| `{full}` | {} | {} | {} |\n",
                cell(&self.type_of(property)),
                if required.contains(&name.as_str()) {
                    "yes"
                } else {
                    "no"
                },
                cell(&own_notes)
            ));
            let inline = text(property, "$ref").is_none();
            if inline && shown.get("properties").is_some() && depth + 1 < DEPTH {
                self.properties(shown, &format!("{full}."), depth + 1, rows);
            }
        }
    }

    fn security(&self, out: &mut String) {
        let Some(schemes) = self
            .root
            .get("components")
            .and_then(|c| c.get("securitySchemes"))
        else {
            return;
        };
        if schemes.entries().is_empty() {
            return;
        }
        out.push_str("## Security\n\n| Name | Type | Details |\n| --- | --- | --- |\n");
        for (name, scheme) in schemes.entries() {
            let scheme = self.resolve(scheme);
            let mut details = Vec::new();
            for key in ["scheme", "bearerFormat", "in", "name", "openIdConnectUrl"] {
                if let Some(value) = text(scheme, key) {
                    details.push(format!("{key} `{value}`"));
                }
            }
            if let Some(description) = text(scheme, "description") {
                details.push(one_line(description));
            }
            out.push_str(&format!(
                "| `{name}` | {} | {} |\n",
                text(scheme, "type").unwrap_or(""),
                cell(&details.join(", "))
            ));
        }
        out.push('\n');
    }
}

/// A text on one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A text that fits a cell of a table.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// A value as JSON text. A scalar that reads as a number, a boolean or null is written as one, and
/// any other is written as a string.
fn json(value: &Value, depth: usize) -> String {
    let pad = "  ".repeat(depth + 1);
    let end = "  ".repeat(depth);
    match value {
        Value::Single(text) => {
            let plain = text == "true" || text == "false" || text.parse::<f64>().is_ok();
            if plain {
                text.clone()
            } else {
                format!(
                    "\"{}\"",
                    text.replace('\\', "\\\\")
                        .replace('"', "\\\"")
                        .replace('\n', "\\n")
                )
            }
        }
        Value::List(items) if items.is_empty() => "[]".to_string(),
        Value::List(items) => {
            let rows: Vec<String> = items
                .iter()
                .map(|i| format!("{pad}{}", json(i, depth + 1)))
                .collect();
            format!("[\n{}\n{end}]", rows.join(",\n"))
        }
        Value::Object(entries) if entries.is_empty() => "{}".to_string(),
        Value::Object(entries) => {
            let rows: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{pad}\"{k}\": {}", json(v, depth + 1)))
                .collect();
            format!("{{\n{}\n{end}}}", rows.join(",\n"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PETS: &str = "openapi: 3.0.3
info:
  title: Pets
  version: 1.0.0
  description: The pets of a shop.
servers:
  - url: https://api.example.com/v1
    description: Production
tags:
  - name: pets
    description: Everything about pets.
paths:
  /pets/{petId}:
    parameters:
      - name: petId
        in: path
        required: true
        schema:
          type: integer
    get:
      tags: [pets]
      summary: Find a pet
      parameters:
        - name: expand
          in: query
          schema:
            type: string
            enum: [owner, vet]
      responses:
        '200':
          description: The pet.
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Pet'
              example:
                id: 7
                name: Rex
        '404':
          description: No such pet.
components:
  schemas:
    Pet:
      type: object
      description: A pet.
      required: [id]
      properties:
        id:
          type: integer
          format: int64
        name:
          type: string
        tags:
          type: array
          items:
            type: string
";

    fn md() -> String {
        convert(PETS).markdown
    }

    #[test]
    fn the_head_of_the_page_holds_the_title_the_version_and_the_servers() {
        let out = md();
        assert!(
            out.starts_with("# Pets\n\nVersion 1.0.0, OpenAPI 3.0.3.\n\nThe pets of a shop."),
            "{out}"
        );
        assert!(
            out.contains("## Servers\n\n- `https://api.example.com/v1`: Production"),
            "{out}"
        );
        assert_eq!(convert(PETS).title.as_deref(), Some("Pets"));
    }

    #[test]
    fn an_operation_is_a_heading_with_its_parameters_and_its_responses() {
        let out = md();
        assert!(out.contains("## pets\n\nEverything about pets."), "{out}");
        assert!(
            out.contains("### `GET /pets/{petId}`\n\n**Find a pet**"),
            "{out}"
        );
        assert!(
            out.contains("| `petId` | path | `integer` | yes |  |"),
            "{out}"
        );
        assert!(
            out.contains("| `expand` | query | `string` | no | One of `owner`, `vet`. |"),
            "{out}"
        );
        assert!(
            out.contains("| `200` | The pet. | `application/json`: [Pet](#pet) |"),
            "{out}"
        );
        assert!(out.contains("| `404` | No such pet. |  |"), "{out}");
    }

    #[test]
    fn an_example_is_written_as_json() {
        let out = md();
        assert!(
            out.contains("```json\n{\n  \"id\": 7,\n  \"name\": \"Rex\"\n}\n```"),
            "{out}"
        );
    }

    #[test]
    fn a_schema_is_a_table_of_its_properties() {
        let out = md();
        assert!(
            out.contains("### Pet\n\nA pet.\n\n| Property | Type | Required | Description |"),
            "{out}"
        );
        assert!(
            out.contains("| `id` | `integer` (int64) | yes |  |"),
            "{out}"
        );
        assert!(
            out.contains("| `tags` | array of `string` | no |  |"),
            "{out}"
        );
    }

    #[test]
    fn a_json_description_reads_like_a_yaml_one() {
        let json = r#"{"openapi":"3.1.0","info":{"title":"T","version":"1"},"paths":{"/a":{"get":{"responses":{"200":{"description":"ok"}}}}}}"#;
        let out = convert(json).markdown;
        assert!(
            out.contains("### `GET /a`") && out.contains("| `200` | ok |"),
            "{out}"
        );
        assert!(out.contains("## Operations"), "{out}");
    }

    #[test]
    fn a_text_that_is_not_openapi_stays_a_code_block() {
        let out = convert("name: x\nitems: [1]\n").markdown;
        assert_eq!(out, "```yaml\nname: x\nitems: [1]\n```\n");
        assert!(convert("{ not json").title.is_none());
    }

    #[test]
    fn a_reference_that_loops_ends() {
        let text = "openapi: 3.0.0
info: {title: T, version: '1'}
paths:
  /a:
    get:
      parameters:
        - $ref: '#/components/parameters/A'
      responses: {}
components:
  parameters:
    A:
      $ref: '#/components/parameters/A'
";
        let _ = convert(text);
    }

    #[test]
    fn a_swagger_2_description_gets_its_server_its_types_and_its_definitions() {
        let text = "swagger: '2.0'
info: {title: Old, version: '1'}
host: api.example.com
basePath: /v1
schemes: [https]
paths:
  /pets:
    get:
      parameters:
        - {name: limit, in: query, type: integer}
      responses:
        '200':
          description: ok
          schema:
            $ref: '#/definitions/Pet'
definitions:
  Pet:
    type: object
    properties:
      name: {type: string}
";
        let out = convert(text).markdown;
        assert!(out.contains("Version 1, Swagger 2.0."), "{out}");
        assert!(out.contains("- `https://api.example.com/v1`"), "{out}");
        assert!(
            out.contains("| `limit` | query | `integer` | no |  |"),
            "{out}"
        );
        assert!(out.contains("| `200` | ok | [Pet](#pet) |"), "{out}");
        assert!(out.contains("### Pet\n\n| Property"), "{out}");
    }

    #[test]
    fn several_examples_are_tabs_and_one_is_a_code_block() {
        let text = "openapi: 3.0.0
info: {title: T, version: '1'}
paths:
  /a:
    post:
      requestBody:
        content:
          application/json: {schema: {type: object}, example: {a: 1}}
          application/xml: {schema: {type: object}, example: '<a/>'}
      responses:
        '200':
          description: ok
          content:
            application/json: {schema: {type: object}, example: {b: 2}}
";
        let out = convert(text).markdown;
        assert!(
            out.contains(
                "Request, examples:\n\n<!-- site: widget tabs -->\n\n#### application/json"
            ),
            "{out}"
        );
        assert!(
            out.contains("#### application/xml\n\n```text\n<a/>\n```"),
            "{out}"
        );
        assert!(
            out.contains("Response `200`, example (`application/json`):"),
            "{out}"
        );
    }
}
