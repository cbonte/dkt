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
    sounds: std::collections::BTreeMap<String, String>,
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
pub fn expand(body: &str, dir: Option<&Path>, prefix: &str, served: Served<'_>) -> Result<String> {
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
    let sounds = sounds_of(&spec.sounds, &in_dir, served)?;
    if !sounds.is_empty() {
        data.insert("sounds".into(), serde_json::to_value(&sounds)?);
    }
    let themed = check_sound(&spec, &tree, &sounds)?;
    if !sounds.is_empty() || themed || SOUND_NAMES.iter().any(|n| names_a(&tree, n)) {
        data.insert("sound".into(), true.into());
        data.insert("channels".into(), channels_of(&spec, &tree).into());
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

/// The functions of a story that make a sound.
const SOUND_NAMES: &[&str] = &[
    "cue", "tone", "noise", "hum", "hiss", "sound", "loop", "fade",
];

/// The cues of the sound of a page, which a story asks for by name.
pub const CUES: &[&str] = &[
    "click", "tick", "pop", "ding", "whoosh", "success", "error", "riser", "drop", "typing",
];

/// The sound themes that give a cue to the events of a scene.
pub const THEMES: &[&str] = &["none", "soft", "arcade"];

/// The functions of a story whose first argument names a sound of the block.
const FILE_SOUNDS: &[&str] = &["sound", "loop"];

/// Where the site serves a file that a page names by its path: its address, or why it is not served.
pub type Served<'a> = Option<&'a dyn Fn(&str) -> Result<String>>;

/// The files of the `[sounds]` table as addresses, by name of sound.
fn sounds_of(
    files: &std::collections::BTreeMap<String, String>,
    in_dir: &dyn Fn(&str) -> std::path::PathBuf,
    served: Served<'_>,
) -> Result<std::collections::BTreeMap<String, String>> {
    let mut out = std::collections::BTreeMap::new();
    for (name, file) in files {
        out.insert(name.clone(), sound_uri(name, file, in_dir, served)?);
    }
    Ok(out)
}

/// The address that the page plays an audio file from.
/// An address is used as written. A file is checked, then given the address that the site serves it
/// at, or its path as written when the page has no site.
pub fn sound_uri(
    name: &str,
    file: &str,
    in_dir: &dyn Fn(&str) -> std::path::PathBuf,
    served: Served<'_>,
) -> Result<String> {
    if file.starts_with("http://") || file.starts_with("https://") || file.starts_with('/') {
        return Ok(file.to_string());
    }
    let path = in_dir(file);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(
        ext.as_str(),
        "ogg" | "oga" | "opus" | "mp3" | "wav" | "m4a" | "aac" | "flac" | "webm"
    ) {
        bail!("the sound {name} names {file}, which is not an audio file");
    }
    if !path.is_file() {
        bail!("the sound {name} names {file}, which cannot be read");
    }
    match served {
        Some(address) => address(file).with_context(|| format!("the sound {name} names {file}")),
        None => Ok(file.to_string()),
    }
}

/// The channels that a block plays: its effects, its music and its voice.
fn channels_of(spec: &Spec, tree: &serde_json::Value) -> Vec<&'static str> {
    let mut out = Vec::new();
    let effects = ["cue", "tone", "noise", "hum", "hiss", "sound"];
    let theme = |t: &toml::Table| {
        t.get("soundtheme")
            .and_then(toml::Value::as_str)
            .is_some_and(|name| name != "none")
    };
    let themed = theme(&spec.rest) || spec.scene.iter().any(theme);
    if themed || effects.iter().any(|n| names_a(tree, n)) {
        out.push("fx");
    }
    if names_a(tree, "loop") {
        out.push("music");
    }
    if spec.scene.iter().any(|s| !texts(s, "narration").is_empty()) {
        out.push("voice");
    }
    out
}

/// The texts that a story gives as the first argument of each call of `name`.
fn first_texts(tree: &serde_json::Value, name: &str, out: &mut Vec<String>) {
    match tree {
        serde_json::Value::Object(o) => {
            let called = o.get("f").is_some_and(|f| {
                f.get("k").and_then(|k| k.as_str()) == Some("name")
                    && f.get("name").and_then(|n| n.as_str()) == Some(name)
            });
            if called
                && let Some(text) = o
                    .get("list")
                    .and_then(|l| l.get(0))
                    .and_then(|a| a.get("v"))
                    .and_then(|v| v.as_str())
            {
                out.push(text.to_string());
            }
            o.values().for_each(|v| first_texts(v, name, out));
        }
        serde_json::Value::Array(a) => a.iter().for_each(|v| first_texts(v, name, out)),
        _ => {}
    }
}

/// Stops the build on a sound that the block does not hold, a cue or a theme that does not exist.
/// Tells whether the block or one of its scenes asks for a theme or a narration.
fn check_sound(
    spec: &Spec,
    tree: &serde_json::Value,
    sounds: &std::collections::BTreeMap<String, String>,
) -> Result<bool> {
    let mut asked = false;
    let theme_of = |t: &toml::Table, who: &str| -> Result<bool> {
        let Some(theme) = t.get("soundtheme").and_then(toml::Value::as_str) else {
            return Ok(false);
        };
        if !THEMES.contains(&theme) {
            bail!("{who} names the sound theme {theme}, which does not exist");
        }
        Ok(theme != "none")
    };
    asked |= theme_of(&spec.rest, "the block")?;
    for s in &spec.scene {
        let key = s
            .get("key")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        asked |= theme_of(s, &format!("the scene {key}"))?;
        for name in texts(s, "narration") {
            if !sounds.contains_key(&name) {
                bail!("the scene {key} narrates {name}, which is not in [sounds]");
            }
            asked = true;
        }
    }
    let mut named = Vec::new();
    for f in FILE_SOUNDS {
        first_texts(tree, f, &mut named);
    }
    first_texts(tree, "fade", &mut named);
    if let Some(name) = named.iter().find(|n| !sounds.contains_key(*n)) {
        bail!("the story plays {name}, which is not in [sounds]");
    }
    let mut cues = Vec::new();
    first_texts(tree, "cue", &mut cues);
    if let Some(cue) = cues.iter().find(|c| !CUES.contains(&c.as_str())) {
        bail!("the story asks for the cue {cue}, which does not exist");
    }
    Ok(asked)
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
        let html = expand(&block("scene one\n  wait 1s\nend\n"), Some(&d), "p1", None).unwrap();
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
        let html = expand(&text, Some(&d), "p", None).unwrap();
        assert!(
            html.contains("<style>.dkt-scenes .a{fill:red}\n.dkt-scenes .b{fill:blue}</style>")
        );
        assert!(!html.contains("\n\n"));
        let missing = format!(
            "style = \"nope.css\"\n{}",
            block("scene one\n  wait 1s\nend\n")
        );
        assert!(
            format!("{:#}", expand(&missing, Some(&d), "p", None).unwrap_err())
                .contains("nope.css")
        );
    }

    #[test]
    fn the_source_of_a_block_can_be_shown_under_the_figure() {
        let d = dir("source");
        let text = format!("source = true\n{}", block("scene one\n  wait 1s\nend\n"));
        let html = expand(&text, Some(&d), "p", None).unwrap();
        assert!(html.contains("<!-- site: widget tabs id=p-source -->"));
        assert!(html.contains("### Block\n\n````toml\nfigure = \"f.svg\""));
        assert!(html.contains("### Drawing\n\n````xml\n<svg"));
        assert!(!html.contains("source = true"));
        assert!(
            !expand(&block("scene one\n  wait 1s\nend\n"), Some(&d), "p", None)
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
        let err = expand(&block("scene one\n  wait\nend\n"), Some(&d), "p", None).unwrap_err();
        assert!(format!("{err:#}").contains("line 2"), "{err:#}");
        let err = expand(&block("scene one\n  say nope\nend\n"), Some(&d), "p", None).unwrap_err();
        assert!(format!("{err:#}").contains("unknown name nope"), "{err:#}");
    }

    #[test]
    fn the_scenes_of_the_block_and_of_the_story_must_match() {
        let d = dir("match");
        let err = expand(&block("scene two\n  wait 1s\nend\n"), Some(&d), "p", None).unwrap_err();
        assert!(format!("{err:#}").contains("no scene one"), "{err:#}");
        let err = expand(
            &block("scene one\n  wait 1s\nend\nscene two\n  wait 1s\nend\n"),
            Some(&d),
            "p",
            None,
        )
        .unwrap_err();
        assert!(format!("{err:#}").contains("scene two"), "{err:#}");
    }

    #[test]
    fn a_story_that_makes_a_sound_asks_for_the_sound_button() {
        let d = dir("sound");
        let out = expand(
            &block("scene one\n  tone(440, 100)\nend\n"),
            Some(&d),
            "p",
            None,
        )
        .unwrap();
        assert!(out.contains("\"sound\":true"), "{out}");
        let out = expand(&block("scene one\n  wait 1s\nend\n"), Some(&d), "p", None).unwrap();
        assert!(!out.contains("\"sound\""), "{out}");
    }

    /// A block whose `[sounds]` table names `file` as `hit`.
    fn with_sound(script: &str, file: &str) -> String {
        block(script).replace(
            "\n[[scene]]",
            &format!("\n[sounds]\nhit = \"{file}\"\n\n[[scene]]"),
        )
    }

    #[test]
    fn a_sound_file_is_played_from_the_address_that_the_site_serves_it_at() {
        let d = dir("file");
        std::fs::write(d.join("hit.wav"), b"RIFF").unwrap();
        let text = with_sound("scene one\n  sound(\"hit\")\nend\n", "hit.wav");
        let alone = expand(&text, Some(&d), "p", None).unwrap();
        assert!(alone.contains("\"hit\":\"hit.wav\""), "{alone}");
        assert!(!alone.contains("base64"), "{alone}");
        assert!(alone.contains("\"sound\":true"), "{alone}");
        let site = |file: &str| -> Result<String> { Ok(format!("/media/{file}")) };
        let served = expand(&text, Some(&d), "p", Some(&site)).unwrap();
        assert!(served.contains("\"hit\":\"/media/hit.wav\""), "{served}");
        let nowhere = |file: &str| -> Result<String> { bail!("{file} is not served") };
        let err = expand(&text, Some(&d), "p", Some(&nowhere)).unwrap_err();
        assert!(
            format!("{err:#}").contains("hit.wav is not served"),
            "{err:#}"
        );
    }

    #[test]
    fn a_sound_that_is_not_audio_or_not_there_stops_the_build() {
        let d = dir("badsound");
        std::fs::write(d.join("x.txt"), b"x").unwrap();
        for (file, word) in [
            ("x.txt", "not an audio file"),
            ("none.wav", "cannot be read"),
        ] {
            let text = with_sound("scene one\n  wait 1s\nend\n", file);
            let err = expand(&text, Some(&d), "p", None).unwrap_err();
            assert!(format!("{err:#}").contains(word), "{file}: {err:#}");
        }
    }

    #[test]
    fn a_theme_or_a_narration_asks_for_the_sound_button() {
        let d = dir("theme");
        let themed = block("scene one\n  wait 1s\nend\n").replace(
            "figure = \"f.svg\"\n",
            "figure = \"f.svg\"\nsoundtheme = \"soft\"\n",
        );
        let out = expand(&themed, Some(&d), "p", None).unwrap();
        assert!(out.contains("\"sound\":true"), "{out}");
        let none = themed.replace("\"soft\"", "\"none\"");
        assert!(
            !expand(&none, Some(&d), "p", None)
                .unwrap()
                .contains("\"sound\":true")
        );
    }

    #[test]
    fn a_block_tells_the_channels_that_it_plays() {
        let d = dir("channels");
        std::fs::write(d.join("a.wav"), b"RIFF").unwrap();
        let fx = expand(
            &block("scene one\n  tone(440, 100)\nend\n"),
            Some(&d),
            "p",
            None,
        )
        .unwrap();
        assert!(fx.contains("\"channels\":[\"fx\"]"), "{fx}");
        let text = with_sound("scene one\n  loop(\"hit\")\nend\n", "a.wav")
            .replace("steps =", "narration = [\"hit\"]\nsteps =");
        let all = expand(&text, Some(&d), "p", None).unwrap();
        assert!(all.contains("\"channels\":[\"music\",\"voice\"]"), "{all}");
    }

    #[test]
    fn a_name_that_the_sound_does_not_have_stops_the_build() {
        let d = dir("badnames");
        let cases = [
            ("scene one\n  cue(\"boom\")\nend\n", "the cue boom"),
            ("scene one\n  sound(\"hit\")\nend\n", "plays hit"),
            ("scene one\n  loop(\"song\")\nend\n", "plays song"),
            ("scene one\n  fade(\"song\", 0, 500)\nend\n", "plays song"),
        ];
        for (script, word) in cases {
            let err = expand(&block(script), Some(&d), "p", None).unwrap_err();
            assert!(format!("{err:#}").contains(word), "{script}: {err:#}");
        }
        let themed = block("scene one\n  wait 1s\nend\n").replace(
            "figure = \"f.svg\"\n",
            "figure = \"f.svg\"\nsoundtheme = \"loud\"\n",
        );
        let err = expand(&themed, Some(&d), "p", None).unwrap_err();
        assert!(format!("{err:#}").contains("sound theme loud"), "{err:#}");
        let narrated = block("scene one\n  wait 1s\nend\n")
            .replace("steps =", "narration = [\"voice\"]\nsteps =");
        let err = expand(&narrated, Some(&d), "p", None).unwrap_err();
        assert!(format!("{err:#}").contains("narrates voice"), "{err:#}");
    }

    #[test]
    fn a_cue_and_a_sound_of_the_block_pass() {
        let d = dir("goodnames");
        std::fs::write(d.join("a.wav"), b"RIFF").unwrap();
        let text = with_sound(
            "scene one\n  cue(\"pop\", 3)\n  sound(\"hit\")\n  loop(\"hit\", 0.2)\n  fade(\"hit\", 0, 500)\nend\n",
            "a.wav",
        );
        assert!(expand(&text, Some(&d), "p", None).is_ok());
    }

    #[test]
    fn a_sound_given_by_address_is_not_read() {
        let d = dir("address");
        let text = with_sound(
            "scene one\n  sound(\"hit\")\nend\n",
            "https://example.org/a.mp3",
        );
        let out = expand(&text, Some(&d), "p", None).unwrap();
        assert!(out.contains("https://example.org/a.mp3"), "{out}");
    }

    #[test]
    fn a_fenced_block_in_a_page_is_replaced() {
        let d = dir("page");
        let page = format!(
            "# T\n\n```scenes\n{}```\n\nafter\n",
            block("scene one\n  wait 1s\nend\n")
        );
        let out = crate::site::fromfile::expand(&page, Some(&d), None).unwrap();
        assert!(out.contains("dkt-scenes"));
        assert!(!out.contains("```scenes"));
        assert!(out.trim_end().ends_with("after"));
    }
}
