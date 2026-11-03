//! The `scenes` block: a figure, the story that animates it, and the words around it.
//!
//! The block is written in TOML:
//!
//! ```text
//! figure = "oven.svg"
//! program = "oven.scenes"
//!
//! [[scene]]
//! key = "one"
//! title = "The oven heats up"
//! steps = ["The first step."]
//! ```
//!
//! `script = '''...'''` holds the story in the block instead of `program`.
//! `style = "figure.css"` (or a list) writes the style of the drawing in the block.
//! `source = true` shows the text of the block, of the story and of the drawing in tabs under the figure.
//! The story is read when the site is built, so that a mistake stops the build at its line.
//! The page keeps the data, the tree of the story and the text of the steps.
//! The script of the site plays them.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::names;
use crate::escape;
use crate::site::scene;

/// 1 stylesheet or several, named relative to the page.
#[derive(Deserialize)]
#[serde(untagged)]
enum Styles {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize)]
struct Spec {
    style: Option<Styles>,
    source: Option<bool>,
    figure: String,
    program: Option<String>,
    script: Option<String>,
    title: Option<String>,
    #[serde(default)]
    scene: Vec<toml::Table>,
    #[serde(flatten)]
    rest: toml::Table,
}

/// The text of a key of a scene that holds a list of texts.
fn texts(scene: &toml::Table, key: &str) -> Vec<String> {
    scene
        .get(key)
        .and_then(toml::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// A text as HTML, with each `code` span between backticks written as a `code` element.
/// A text with an odd number of backticks keeps them as written.
fn inline(text: &str) -> String {
    let escaped = escape::html(text);
    if escaped.matches('`').count() % 2 == 1 {
        return escaped;
    }
    let mut out = String::with_capacity(escaped.len());
    for (i, part) in escaped.split('`').enumerate() {
        if i > 0 {
            out.push_str(if i % 2 == 1 { "<code>" } else { "</code>" });
        }
        out.push_str(part);
    }
    out
}

/// The HTML of a `scenes` block.
/// `prefix` makes the ids of the figure unique in the page.
pub fn expand(body: &str, dir: Option<&Path>, prefix: &str) -> Result<String> {
    let spec: Spec = toml::from_str(body).context("the block does not read as TOML")?;
    let in_dir = |name: &str| dir.map_or_else(|| name.into(), |d| d.join(name));
    let svg_path = in_dir(&spec.figure);
    let svg = std::fs::read_to_string(&svg_path)
        .with_context(|| format!("the block names {}, which cannot be read", spec.figure))?;
    let source = match (&spec.program, &spec.script) {
        (Some(_), Some(_)) => bail!("a block has a program or a script, not both"),
        (Some(file), None) => std::fs::read_to_string(in_dir(file))
            .with_context(|| format!("the block names {file}, which cannot be read"))?,
        (None, Some(text)) => text.clone(),
        (None, None) => bail!("a block needs a program or a script"),
    };
    let program = super::parse(&source).map_err(|e| anyhow::anyhow!("the story, {e}"))?;
    if let Some(first) = names::unknown(&program).first() {
        bail!("the story, {first}");
    }
    if spec.scene.is_empty() {
        bail!("a block needs at least 1 scene");
    }
    let mut keys = Vec::new();
    for s in &spec.scene {
        let Some(key) = s.get("key").and_then(toml::Value::as_str) else {
            bail!("a scene needs a key");
        };
        if !program.scenes.iter().any(|p| p.key == key) {
            bail!("the story has no scene {key}");
        }
        let steps = texts(s, "steps");
        let now = texts(s, "now");
        if !now.is_empty() && now.len() != steps.len() {
            bail!(
                "the scene {key} has {} steps and {} now texts",
                steps.len(),
                now.len()
            );
        }
        keys.push(key.to_string());
    }
    if let Some(p) = program.scenes.iter().find(|p| !keys.contains(&p.key)) {
        bail!(
            "the story has the scene {} that the block does not describe",
            p.key
        );
    }

    let mut data = serde_json::Map::new();
    data.insert("prefix".into(), prefix.into());
    for (k, v) in &spec.rest {
        data.insert(k.clone(), serde_json::to_value(v)?);
    }
    if let Some(title) = &spec.title {
        data.insert("title".into(), title.clone().into());
    }
    data.insert("scenes".into(), serde_json::to_value(&spec.scene)?);
    let tree = program.to_json();
    if names_a(&tree, "key") {
        data.insert("keys".into(), true.into());
    }
    data.insert("program".into(), tree);
    let json = serde_json::Value::Object(data)
        .to_string()
        .replace("</", "<\\/");

    let alt = spec.title.clone().unwrap_or_default();
    let figure = scene::plain_figure(&svg, prefix, &alt)?;
    let mut sheets = String::new();
    let named = match &spec.style {
        None => Vec::new(),
        Some(Styles::One(one)) => vec![one.clone()],
        Some(Styles::Many(many)) => many.clone(),
    };
    for name in &named {
        let css = std::fs::read_to_string(in_dir(name))
            .with_context(|| format!("the block names {name}, which cannot be read"))?;
        sheets.push_str(&css.replace("</", "<\\/"));
        sheets.push('\n');
    }
    let mut out = format!("<div class=\"dkt-scenes\" id=\"{prefix}-scenes\">\n");
    if !sheets.trim().is_empty() {
        let body: Vec<&str> = sheets.lines().filter(|l| !l.trim().is_empty()).collect();
        let _ = writeln!(out, "<style>{}</style>", body.join("\n"));
    }
    let _ = writeln!(
        out,
        "<script type=\"application/json\" class=\"dkt-scenes-data\">{json}</script>"
    );
    out.push_str(&figure);
    out.push_str("\n<div class=\"dkt-steps\">");
    for s in &spec.scene {
        let key = s
            .get("key")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        let title = s.get("title").and_then(toml::Value::as_str).unwrap_or(key);
        let _ = write!(
            out,
            "<section data-scene=\"{}\"><h3>{}</h3>",
            escape::html(key),
            escape::html(title)
        );
        if let Some(about) = s.get("about").and_then(toml::Value::as_str) {
            let _ = write!(out, "<p>{}</p>", inline(about));
        }
        out.push_str("<ol>");
        for step in texts(s, "steps") {
            let _ = write!(out, "<li>{}</li>", inline(&step));
        }
        out.push_str("</ol></section>");
    }
    out.push_str("</div>\n</div>");
    if spec.source == Some(true) {
        out.push_str(&source_of(
            prefix,
            body,
            spec.script.is_none().then_some(source.as_str()),
            &svg,
        ));
    }
    Ok(out)
}

/// The text of a block, of its story and of its drawing, as tabs under the figure.
/// The key that asks for it is left out of the block.
fn source_of(prefix: &str, body: &str, story: Option<&str>, svg: &str) -> String {
    let block: Vec<&str> = body
        .lines()
        .filter(|l| !l.trim_start().starts_with("source ="))
        .collect();
    let mut out = format!("\n\n<!-- site: widget tabs id={prefix}-source -->\n\n");
    let mut tab = |label: &str, language: &str, text: &str| {
        let _ = write!(
            out,
            "### {label}\n\n````{language}\n{}\n````\n\n",
            text.trim_end()
        );
    };
    tab("Block", "toml", &block.join("\n"));
    if let Some(story) = story {
        tab("Story", "text", story);
    }
    tab("Drawing", "xml", svg);
    out.push_str("<!-- site: end -->");
    out
}

/// Whether the tree of a story names `name` somewhere.
fn names_a(tree: &serde_json::Value, name: &str) -> bool {
    match tree {
        serde_json::Value::Object(o) => {
            (o.get("k").and_then(|k| k.as_str()) == Some("name")
                && o.get("name").and_then(|n| n.as_str()) == Some(name))
                || o.values().any(|v| names_a(v, name))
        }
        serde_json::Value::Array(a) => a.iter().any(|v| names_a(v, name)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><g class="anim" data-anim=""></g><rect id="a" data-stack="" data-track="card A" width="10" height="10"/></svg>"#;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/scenes-figure")
            .join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("f.svg"), SVG).unwrap();
        d
    }

    fn block(script: &str) -> String {
        format!(
            "figure = \"f.svg\"\nscript = '''\n{script}'''\n\n[[scene]]\nkey = \"one\"\ntitle = \"One <b>\"\nabout = \"What `it` shows\"\nsteps = [\"First\", \"Second\"]\nnow = [\"A\", \"B\"]\n"
        )
    }

    #[test]
    fn a_block_becomes_a_figure_with_its_data_and_its_steps() {
        let d = dir("ok");
        let html = expand(&block("scene one\n  wait 1s\nend\n"), Some(&d), "p1").unwrap();
        assert!(html.starts_with("<div class=\"dkt-scenes\""));
        assert!(html.contains("class=\"dkt-scenes-data\""));
        assert!(html.contains("<section data-scene=\"one\"><h3>One &lt;b&gt;</h3>"));
        assert!(html.contains("<li>Second</li>"));
        assert!(html.contains("<p>What <code>it</code> shows</p><ol>"));
        assert!(html.contains("data-stack"));
        assert!(!html.contains("\n\n"));
    }

    #[test]
    fn the_style_of_the_drawing_is_written_in_the_block() {
        let d = dir("style");
        std::fs::write(
            d.join("f.css"),
            ".dkt-scenes .a{fill:red}\n\n.dkt-scenes .b{fill:blue}\n",
        )
        .unwrap();
        let text = format!(
            "style = \"f.css\"\n{}",
            block("scene one\n  wait 1s\nend\n")
        );
        let html = expand(&text, Some(&d), "p").unwrap();
        assert!(
            html.contains("<style>.dkt-scenes .a{fill:red}\n.dkt-scenes .b{fill:blue}</style>")
        );
        assert!(!html.contains("\n\n"));
        let missing = format!(
            "style = \"nope.css\"\n{}",
            block("scene one\n  wait 1s\nend\n")
        );
        assert!(format!("{:#}", expand(&missing, Some(&d), "p").unwrap_err()).contains("nope.css"));
    }

    #[test]
    fn the_source_of_a_block_can_be_shown_under_the_figure() {
        let d = dir("source");
        let text = format!("source = true\n{}", block("scene one\n  wait 1s\nend\n"));
        let html = expand(&text, Some(&d), "p").unwrap();
        assert!(html.contains("<!-- site: widget tabs id=p-source -->"));
        assert!(html.contains("### Block\n\n````toml\nfigure = \"f.svg\""));
        assert!(html.contains("### Drawing\n\n````xml\n<svg"));
        assert!(!html.contains("source = true"));
        assert!(
            !expand(&block("scene one\n  wait 1s\nend\n"), Some(&d), "p")
                .unwrap()
                .contains("<details>")
        );
    }

    #[test]
    fn a_code_span_of_a_step_is_a_code_element() {
        assert_eq!(
            inline("use `min_speedup` now"),
            "use <code>min_speedup</code> now"
        );
        assert_eq!(inline("a ` b"), "a ` b");
    }

    #[test]
    fn a_mistake_of_the_story_stops_the_build_at_its_line() {
        let d = dir("bad");
        let err = expand(&block("scene one\n  wait\nend\n"), Some(&d), "p").unwrap_err();
        assert!(format!("{err:#}").contains("line 2"), "{err:#}");
        let err = expand(&block("scene one\n  say nope\nend\n"), Some(&d), "p").unwrap_err();
        assert!(format!("{err:#}").contains("unknown name nope"), "{err:#}");
    }

    #[test]
    fn the_scenes_of_the_block_and_of_the_story_must_match() {
        let d = dir("match");
        let err = expand(&block("scene two\n  wait 1s\nend\n"), Some(&d), "p").unwrap_err();
        assert!(format!("{err:#}").contains("no scene one"), "{err:#}");
        let err = expand(
            &block("scene one\n  wait 1s\nend\nscene two\n  wait 1s\nend\n"),
            Some(&d),
            "p",
        )
        .unwrap_err();
        assert!(format!("{err:#}").contains("scene two"), "{err:#}");
    }

    #[test]
    fn a_fenced_block_in_a_page_is_replaced() {
        let d = dir("page");
        let page = format!(
            "# T\n\n```scenes\n{}```\n\nafter\n",
            block("scene one\n  wait 1s\nend\n")
        );
        let out = crate::site::fromfile::expand(&page, Some(&d)).unwrap();
        assert!(out.contains("dkt-scenes"));
        assert!(!out.contains("```scenes"));
        assert!(out.trim_end().ends_with("after"));
    }
}
