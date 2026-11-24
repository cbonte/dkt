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
use crate::narration::text::{names_audio, spoken};
use crate::narration::{ClipHook, Speech};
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
    vars: toml::Table,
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

/// What a scene speaks at each of its steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneVoice {
    /// The scene has no voice.
    Silent,
    /// The texts that dkt records, 1 for each step.
    Texts(Vec<String>),
    /// The names of the sounds of `[sounds]` that play, 1 for each step.
    Sounds(Vec<String>),
}

/// What a scene speaks: `narration = true` speaks its steps, a list of `narration` gives a text for
/// each step, and `audio` names a sound of the block for each step.
fn voice_of(
    scene: &toml::Table,
    sounds: &std::collections::BTreeMap<String, String>,
) -> Result<SceneVoice> {
    let key = scene
        .get("key")
        .and_then(toml::Value::as_str)
        .unwrap_or_default();
    let steps = texts(scene, "steps");
    let (narration, audio) = (scene.get("narration"), scene.get("audio"));
    let speaks = narration.is_some_and(|n| n.as_bool() != Some(false));
    if speaks && audio.is_some() {
        bail!("the scene {key} has a narration and an audio: keep one");
    }
    // The key of a scene that speaks names its clip files, so it stays inside their folder.
    let file_safe = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if speaks && (key.is_empty() || !key.chars().all(file_safe)) {
        bail!("the scene {key:?} has a narration: its key is made of letters, digits, - and _");
    }
    let listed = |name: &str, value: &toml::Value| -> Result<Vec<String>> {
        let Some(list) = value.as_array() else {
            bail!("the {name} of the scene {key} is a list, 1 for each step");
        };
        let items: Vec<String> = list
            .iter()
            .map(|v| v.as_str().map(str::to_string))
            .collect::<Option<_>>()
            .with_context(|| format!("the {name} of the scene {key} lists texts"))?;
        if items.len() != steps.len() {
            bail!(
                "the scene {key} has {} steps and {} texts in its {name}",
                steps.len(),
                items.len()
            );
        }
        Ok(items)
    };
    if let Some(audio) = audio {
        let names = listed("audio", audio)?;
        if let Some(name) = names.iter().find(|n| !sounds.contains_key(*n)) {
            bail!("the scene {key} plays {name}, which is not in [sounds]");
        }
        return Ok(SceneVoice::Sounds(names));
    }
    match narration {
        None => Ok(SceneVoice::Silent),
        Some(toml::Value::Boolean(false)) => Ok(SceneVoice::Silent),
        Some(toml::Value::Boolean(true)) => Ok(SceneVoice::Texts(
            steps.iter().map(|t| spoken(t, true)).collect(),
        )),
        Some(list) => {
            let items = listed("narration", list)?;
            if let Some(name) = items.iter().find(|t| sounds.contains_key(t.as_str())) {
                bail!(
                    "the scene {key} speaks {name}, which is a sound of [sounds]: write audio = [...]"
                );
            }
            if let Some(file) = items.iter().find(|t| names_audio(t)) {
                bail!(
                    "the scene {key} speaks {file}, which names an audio file: add it to [sounds] and write audio = [...]"
                );
            }
            Ok(SceneVoice::Texts(
                items.iter().map(|t| spoken(t, false)).collect(),
            ))
        }
    }
}

/// What each step of a block speaks, with the id `KEY-N` of its clip, `N` counting from 1.
/// A sound of `[sounds]` is given by its file, as the block writes it.
pub fn voices(body: &str) -> Result<Vec<(String, Speech)>> {
    let spec: Spec = toml::from_str(body).context("the block does not read as TOML")?;
    let mut out = Vec::new();
    for s in &spec.scene {
        let key = s
            .get("key")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        let speeches: Vec<Speech> = match voice_of(s, &spec.sounds)? {
            SceneVoice::Silent => Vec::new(),
            SceneVoice::Texts(texts) => texts.into_iter().map(Speech::Text).collect(),
            SceneVoice::Sounds(names) => names
                .iter()
                .map(|n| Speech::File(spec.sounds[n].clone()))
                .collect(),
        };
        for (n, speech) in speeches.into_iter().enumerate() {
            out.push((format!("{key}-{}", n + 1), speech));
        }
    }
    Ok(out)
}

/// The page that a block sends the reader to once its last scene is over: its text and the address it has on the site.
fn continue_of(spec: &Spec, served: Served<'_>) -> Result<Option<(String, String)>> {
    let Some(link) = spec.rest.get("continue") else {
        return Ok(None);
    };
    let text = link.get("text").and_then(toml::Value::as_str);
    let href = link.get("href").and_then(toml::Value::as_str);
    let (Some(text), Some(href)) = (text, href) else {
        bail!("continue needs a text and an href");
    };
    let address = served
        .and_then(|address| address(href).ok())
        .unwrap_or_else(|| href.to_string());
    Ok(Some((text.to_string(), address)))
}

/// The `deeper` links of a scene: the text of each and the address it goes to.
/// An address that the site serves is written as the site serves it, and any other stays as written.
fn deeper_of(scene: &toml::Table, served: Served<'_>) -> Result<Vec<(String, String)>> {
    let key = scene
        .get("key")
        .and_then(toml::Value::as_str)
        .unwrap_or_default();
    let Some(list) = scene.get("deeper") else {
        return Ok(Vec::new());
    };
    let Some(list) = list.as_array() else {
        bail!("the scene {key} has a deeper that is not a list");
    };
    let mut out = Vec::new();
    for item in list {
        let text = item.get("text").and_then(toml::Value::as_str);
        let href = item.get("href").and_then(toml::Value::as_str);
        let (Some(text), Some(href)) = (text, href) else {
            bail!("a deeper link of the scene {key} needs a text and an href");
        };
        let address = served
            .and_then(|address| address(href).ok())
            .unwrap_or_else(|| href.to_string());
        out.push((text.to_string(), address));
    }
    Ok(out)
}

/// The drawing that a template writes: the text of `svg` rendered with the `vars` of the block.
/// A name that the template reads and the block does not give is an error, and an `include` or an
/// `import` names a file by its path from the folder of the page.
fn render_figure(svg: &str, dir: Option<&Path>, vars: &toml::Table) -> Result<String> {
    let mut env = minijinja::Environment::new();
    env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::None);
    env.set_loader(minijinja::path_loader(dir.unwrap_or(Path::new("."))));
    env.render_str(svg, minijinja::Value::from(minijinja::value::Serde(vars)))
        .map_err(|e| anyhow::anyhow!("{e:#}"))
}

/// The largest figure of a block that the lint lets through, in bytes.
const FIGURE_LIMIT: usize = 100 * 1024;

/// What `dkt lint` says of a `scenes` block: the mistakes that stop the build, and what a reader of
/// the page would meet that the build lets through.
/// `dir` is the folder of the page.
pub fn problems(body: &str, dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Err(why) = expand(body, Some(dir), "lint", None) {
        out.push(format!("{why:#}"));
        return out;
    }
    let Ok(spec) = toml::from_str::<Spec>(body) else {
        return out;
    };
    if let Ok(meta) = std::fs::metadata(dir.join(&spec.figure))
        && meta.len() as usize > FIGURE_LIMIT
    {
        out.push(format!(
            "the figure {} weighs {} KiB, above the {} KiB that a page carries well",
            spec.figure,
            meta.len() / 1024,
            FIGURE_LIMIT / 1024
        ));
    }
    if let Some(path) = spec
        .rest
        .get("continue")
        .and_then(|c| c.get("href"))
        .and_then(toml::Value::as_str)
        .and_then(|h| h.split('#').next())
        && !path.is_empty()
        && !path.contains("://")
        && !dir.join(path).exists()
    {
        out.push(format!("continue points to {path}, which does not exist"));
    }
    let speaks = |s: &toml::Table| voice_of(s, &spec.sounds).is_ok_and(|v| v != SceneVoice::Silent);
    let voiced: Vec<&str> = spec
        .scene
        .iter()
        .filter(|s| speaks(s))
        .filter_map(|s| s.get("key").and_then(toml::Value::as_str))
        .collect();
    for s in &spec.scene {
        let key = s
            .get("key")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        if !speaks(s) && !voiced.is_empty() {
            out.push(format!(
                "the scene {key} has no narration, while the scene {} has one",
                voiced[0]
            ));
        }
        for link in s
            .get("deeper")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(href) = link.get("href").and_then(toml::Value::as_str) else {
                continue;
            };
            let path = href.split('#').next().unwrap_or_default();
            if !path.is_empty() && !path.contains("://") && !dir.join(path).exists() {
                out.push(format!(
                    "a deeper link of the scene {key} points to {path}, which does not exist"
                ));
            }
        }
    }
    out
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
    expand_with(body, dir, prefix, served, None)
}

/// The HTML of a `scenes` block, whose clips recorded by dkt take the address that `clip` gives
/// their id.
/// A clip without an address leaves its step without a voice.
pub fn expand_with(
    body: &str,
    dir: Option<&Path>,
    prefix: &str,
    served: Served<'_>,
    clip: Option<ClipHook<'_>>,
) -> Result<String> {
    let spec: Spec = toml::from_str(body).context("the block does not read as TOML")?;
    // The build of a language reads the twin of a file when it exists.
    let in_dir =
        |name: &str| crate::site::lang::file(dir.map_or_else(|| name.into(), |d| d.join(name)));
    let svg_path = in_dir(&spec.figure);
    let svg = std::fs::read_to_string(&svg_path)
        .with_context(|| format!("the block names {}, which cannot be read", spec.figure))?;
    let svg = if spec.figure.ends_with(".j2") {
        render_figure(&svg, dir, &spec.vars)
            .with_context(|| format!("the figure {} does not render", spec.figure))?
    } else {
        svg
    };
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
        voice_of(s, &spec.sounds)?;
        keys.push(key.to_string());
    }
    if let Some(p) = program.scenes.iter().find(|p| !keys.contains(&p.key)) {
        bail!(
            "the story has the scene {} that the block does not describe",
            p.key
        );
    }

    if let Some(wait) = spec.rest.get("autonext") {
        let seconds = wait
            .as_integer()
            .map(|n| n as f64)
            .or_else(|| wait.as_float());
        if !seconds.is_some_and(|n| n >= 0.0) {
            bail!("autonext is a number of seconds, 0 or more");
        }
    }
    let mut scenes = spec.scene.clone();
    let mut deeper = Vec::new();
    for s in &mut scenes {
        let links = deeper_of(s, served)?;
        if !links.is_empty() {
            let resolved: Vec<toml::Value> = links
                .iter()
                .map(|(text, href)| {
                    let mut link = toml::Table::new();
                    link.insert("text".into(), text.clone().into());
                    link.insert("href".into(), href.clone().into());
                    toml::Value::Table(link)
                })
                .collect();
            s.insert("deeper".into(), toml::Value::Array(resolved));
        }
        deeper.push(links);
    }
    let mut sounds = sounds_of(&spec.sounds, &in_dir, served)?;
    // A step that speaks plays a sound: one of `[sounds]`, or the clip that dkt recorded for it.
    let mut voiced = false;
    for s in &mut scenes {
        let key = s
            .get("key")
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .to_string();
        let names: Vec<String> = match voice_of(s, &spec.sounds)? {
            SceneVoice::Silent => Vec::new(),
            SceneVoice::Sounds(names) => names,
            SceneVoice::Texts(texts) => (1..=texts.len())
                .map(|n| {
                    let id = format!("{key}-{n}");
                    match clip.and_then(|address| address(&id)) {
                        Some(url) => {
                            let name = format!("voice:{id}");
                            sounds.insert(name.clone(), url);
                            name
                        }
                        None => String::new(),
                    }
                })
                .collect(),
        };
        s.remove("audio");
        if names.iter().any(|n| !n.is_empty()) {
            voiced = true;
            s.insert(
                "narration".into(),
                toml::Value::Array(names.into_iter().map(toml::Value::String).collect()),
            );
        } else {
            s.remove("narration");
        }
    }
    let mut data = serde_json::Map::new();
    data.insert("prefix".into(), prefix.into());
    for (k, v) in &spec.rest {
        data.insert(k.clone(), serde_json::to_value(v)?);
    }
    if let Some(title) = &spec.title {
        data.insert("title".into(), title.clone().into());
    }
    data.insert("scenes".into(), serde_json::to_value(&scenes)?);
    if let Some((text, href)) = continue_of(&spec, served)? {
        data.insert(
            "continue".into(),
            serde_json::json!({"text": text, "href": href}),
        );
    }
    let tree = program.to_json();
    if names_a(&tree, "key") {
        data.insert("keys".into(), true.into());
    }
    if !sounds.is_empty() {
        data.insert("sounds".into(), serde_json::to_value(&sounds)?);
    }
    check_camera(&spec, &tree, &svg)?;
    let themed = check_sound(&spec, &tree, &sounds)? || voiced;
    if !sounds.is_empty() || themed || SOUND_NAMES.iter().any(|n| names_a(&tree, n)) {
        data.insert("sound".into(), true.into());
        data.insert("channels".into(), channels_of(&spec, &tree, voiced).into());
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
    let sheets = scene::figure_urls(&svg, prefix, &sheets)?;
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
    for (n, s) in spec.scene.iter().enumerate() {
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
        out.push_str("</ol>");
        if !deeper[n].is_empty() {
            out.push_str("<ul class=\"dkt-deeper\">");
            for (text, href) in &deeper[n] {
                let _ = write!(
                    out,
                    "<li><a href=\"{}\">{}</a></li>",
                    escape::html(href),
                    escape::html(text)
                );
            }
            out.push_str("</ul>");
        }
        out.push_str("</section>");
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
/// The address that the site serves ends in `?v=` and the version of the file.
/// A new recording gets a new address.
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
        Some(address) => {
            let url = address(file).with_context(|| format!("the sound {name} names {file}"))?;
            Ok(format!(
                "{url}?v={}",
                crate::narration::text::version(&path)?
            ))
        }
        None => Ok(file.to_string()),
    }
}

/// The channels that a block plays: its effects, its music and its voice.
/// `voiced` tells that a step plays a voice.
fn channels_of(spec: &Spec, tree: &serde_json::Value, voiced: bool) -> Vec<&'static str> {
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
    if voiced {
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
/// Tells whether the block or one of its scenes asks for a theme.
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

/// The keys of the `camera` table of a block.
const CAMERA_KEYS: &[&str] = &["below", "margin", "duration", "ratio"];

/// The attributes that give a name to a part of the figure that `camera` frames.
const FRAMED_BY: &[&str] = &["data-part", "data-name"];

/// Stops the build on a `camera` table that does not read, on a `camera` in a block with no camera table,
/// and on a `camera` that names what the figure does not hold.
fn check_camera(spec: &Spec, tree: &serde_json::Value, svg: &str) -> Result<()> {
    let camera = match spec.rest.get("camera") {
        None => None,
        Some(toml::Value::Table(t)) => Some(t),
        Some(_) => bail!("the camera is a table, such as camera = {{below = 640}}"),
    };
    if let Some(t) = camera {
        if t.contains_key("over") {
            bail!("the camera key over is now duration, such as duration = 600");
        }
        if let Some(key) = t.keys().find(|k| !CAMERA_KEYS.contains(&k.as_str())) {
            bail!("the camera has no key {key}");
        }
        for (key, value) in t {
            let n = value
                .as_float()
                .or_else(|| value.as_integer().map(|i| i as f64));
            match n {
                Some(n) if key == "below" && n > 0.0 => {}
                Some(n) if key == "ratio" && n > 0.0 => {}
                Some(n) if key != "below" && key != "ratio" && n >= 0.0 => {}
                _ if key == "below" => bail!("the camera key below is a width above 0"),
                _ if key == "ratio" => bail!("the camera key ratio is a number above 0"),
                _ => bail!("the camera key {key} is a number of 0 or more"),
            }
        }
        if !t.contains_key("below") {
            bail!("the camera needs below, the width of the column under which it frames");
        }
    }
    let mut frames = Vec::new();
    camera_calls(tree, &mut frames);
    if camera.is_none()
        && let Some((line, _)) = frames.first()
    {
        bail!(
            "the story, line {line}: camera frames the figure, but the block has no [camera] table"
        );
    }
    let named = scene::attribute_values(svg, FRAMED_BY)?;
    for (line, names) in &frames {
        if let Some(name) = names.iter().find(|n| !named.contains(*n)) {
            bail!(
                "the story, line {line}: camera names {name}, which no data-part or data-name of the figure holds"
            );
        }
    }
    Ok(())
}

/// Each call of `camera` in a story: its line and the texts it names as targets.
fn camera_calls(tree: &serde_json::Value, out: &mut Vec<(u64, Vec<String>)>) {
    match tree {
        serde_json::Value::Object(o) => {
            let called = o.get("f").is_some_and(|f| {
                f.get("k").and_then(|k| k.as_str()) == Some("name")
                    && f.get("name").and_then(|n| n.as_str()) == Some("camera")
            });
            if called {
                let line = o.get("line").and_then(serde_json::Value::as_u64);
                let names = o
                    .get("list")
                    .and_then(|l| l.get(0))
                    .and_then(|t| t.get("items"))
                    .and_then(serde_json::Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|i| i.get("v").and_then(|v| v.as_str()))
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                out.push((line.unwrap_or_default(), names));
            }
            o.values().for_each(|v| camera_calls(v, out));
        }
        serde_json::Value::Array(a) => a.iter().for_each(|v| camera_calls(v, out)),
        _ => {}
    }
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
    fn the_key_of_a_scene_that_speaks_stays_inside_the_folder_of_its_clips() {
        let speaking = |key: &str| {
            format!(
                "figure = \"f.svg\"\n\n[[scene]]\nkey = \"{key}\"\nsteps = [\"A\"]\nnarration = true\n"
            )
        };
        assert_eq!(voices(&speaking("run_2-b")).unwrap()[0].0, "run_2-b-1");
        for key in ["../up", "a/b", "a.b", ""] {
            let err = voices(&speaking(key)).unwrap_err().to_string();
            assert!(err.contains("letters, digits"), "{key}: {err}");
        }
        let silent = "figure = \"f.svg\"\n\n[[scene]]\nkey = \"a.b\"\nsteps = [\"A\"]\n";
        assert!(voices(silent).unwrap().is_empty());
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
    fn a_scene_links_to_scenes_elsewhere_with_its_deeper_list() {
        let d = dir("deeper");
        let text = format!(
            "{}deeper = [{{ text = \"Ovens\", href = \"ovens.md#preheat\" }}, {{ text = \"Away\", href = \"https://x.io/a\" }}]\n",
            block("scene one\n  wait 1s\nend\n")
        );
        let site = |file: &str| -> Result<String> {
            match file.strip_suffix(".md#preheat") {
                Some(page) => Ok(format!("/kitchen/{page}/#preheat")),
                None => bail!("{file} is not served"),
            }
        };
        let html = expand(&text, Some(&d), "p", Some(&site)).unwrap();
        assert!(
            html.contains("\"href\":\"/kitchen/ovens/#preheat\""),
            "{html}"
        );
        assert!(html.contains("\"href\":\"https://x.io/a\""), "{html}");
        assert!(
            html.contains(
                "<ul class=\"dkt-deeper\"><li><a href=\"/kitchen/ovens/#preheat\">Ovens</a></li>"
            ),
            "{html}"
        );
        let plain = expand(&text, Some(&d), "p", None).unwrap();
        assert!(plain.contains("\"href\":\"ovens.md#preheat\""), "{plain}");
        let bad = format!(
            "{}deeper = [{{ text = \"x\" }}]\n",
            block("scene one\n  wait 1s\nend\n")
        );
        let err = expand(&bad, Some(&d), "p", None).unwrap_err();
        assert!(
            format!("{err:#}").contains("needs a text and an href"),
            "{err:#}"
        );
    }

    #[test]
    fn the_lint_reports_what_the_build_lets_through() {
        let d = dir("lint");
        let two = "scene one\n  wait 1s\nend\nscene two\n  wait 1s\nend\n";
        let block = |extra: &str, more: &str| {
            format!(
                "figure = \"f.svg\"\nscript = '''\n{two}'''\n[sounds]\na = \"a.wav\"\n\n[[scene]]\nkey = \"one\"\nsteps = [\"A\", \"B\"]\naudio = [{extra}]\n{more}\n[[scene]]\nkey = \"two\"\nsteps = [\"C\"]\n"
            )
        };
        std::fs::write(d.join("a.wav"), b"x").unwrap();
        let mismatch = problems(&block("\"a\"", ""), &d);
        assert!(
            mismatch
                .iter()
                .any(|m| m.contains("2 steps and 1 texts in its audio")),
            "{mismatch:?}"
        );
        let silent = problems(&block("\"a\", \"a\"", ""), &d);
        assert!(
            silent
                .iter()
                .any(|m| m.contains("scene two has no narration")),
            "{silent:?}"
        );
        let away = problems(
            &block(
                "\"a\", \"a\"",
                "deeper = [{ text = \"x\", href = \"gone.md#k\" }]\n",
            ),
            &d,
        );
        assert!(
            away.iter()
                .any(|m| m.contains("gone.md, which does not exist")),
            "{away:?}"
        );
        let broken = problems("figure = \"f.svg\"", &d);
        assert!(!broken.is_empty());
    }

    #[test]
    fn a_figure_can_be_a_template_of_the_block() {
        let d = dir("template");
        std::fs::write(
            d.join("f.svg.j2"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 20\" aria-label=\"a row\">{% for i in range(n) %}<rect id=\"r{{ i }}\" x=\"{{ i * 10 }}\" width=\"8\" height=\"8\"/>{% endfor %}<g data-anim=\"\"></g></svg>",
        )
        .unwrap();
        let block = |vars: &str| {
            block("scene one\n  wait 1s\nend\n").replace(
                "figure = \"f.svg\"",
                &format!("figure = \"f.svg.j2\"\n{vars}"),
            )
        };
        let html = expand(&block("vars = { n = 3 }\n"), Some(&d), "p", None).unwrap();
        assert!(html.contains("id=\"p-r2\""), "{html}");
        assert!(!html.contains("id=\"p-r3\""), "{html}");
        let err = expand(&block(""), Some(&d), "p", None).unwrap_err();
        assert!(format!("{err:#}").contains("does not render"), "{err:#}");
    }

    #[test]
    fn a_block_sends_the_reader_to_the_next_page_when_it_is_over() {
        let d = dir("continue");
        let text = format!(
            "continue = {{ text = \"Next page\", href = \"next.md\" }}\n{}",
            block("scene one\n  wait 1s\nend\n")
        );
        let site =
            |file: &str| -> Result<String> { Ok(format!("/site/{}", file.replace(".md", "/"))) };
        let html = expand(&text, Some(&d), "p", Some(&site)).unwrap();
        assert!(
            html.contains("\"continue\":{\"href\":\"/site/next/\",\"text\":\"Next page\"}"),
            "{html}"
        );
        let gone = problems(&text, &d);
        assert!(
            gone.iter()
                .any(|m| m.contains("next.md, which does not exist")),
            "{gone:?}"
        );
        let bad = format!(
            "continue = {{ text = \"x\" }}\n{}",
            block("scene one\n  wait 1s\nend\n")
        );
        assert!(expand(&bad, Some(&d), "p", None).is_err());
    }

    #[test]
    fn the_wait_before_the_next_scene_is_a_number_of_seconds() {
        let d = dir("autonext");
        let ok = format!("autonext = 8\n{}", block("scene one\n  wait 1s\nend\n"));
        assert!(
            expand(&ok, Some(&d), "p", None)
                .unwrap()
                .contains("\"autonext\":8")
        );
        let off = format!("autonext = 0\n{}", block("scene one\n  wait 1s\nend\n"));
        assert!(expand(&off, Some(&d), "p", None).is_ok());
        let bad = format!(
            "autonext = \"soon\"\n{}",
            block("scene one\n  wait 1s\nend\n")
        );
        let err = expand(&bad, Some(&d), "p", None).unwrap_err();
        assert!(format!("{err:#}").contains("autonext"), "{err:#}");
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
    fn the_style_of_the_block_names_the_ids_of_the_figure_as_the_page_does() {
        let d = dir("style-urls");
        std::fs::write(
            d.join("f.css"),
            ".x{fill:url(#a)}\n.y{fill:url(\"#a\")}\n.z{fill:url( '#a' )}\n.w{background:url(img/a.png)}\n.v{fill:url(#nope)}\n",
        )
        .unwrap();
        let text = format!(
            "style = \"f.css\"\n{}",
            block("scene one\n  wait 1s\nend\n")
        );
        let html = expand(&text, Some(&d), "p", None).unwrap();
        assert!(
            html.contains(
                "<style>.x{fill:url(#p-a)}\n.y{fill:url(#p-a)}\n.z{fill:url(#p-a)}\n.w{background:url(img/a.png)}\n.v{fill:url(#nope)}</style>"
            ),
            "{html}"
        );
        assert!(html.contains("id=\"p-a\""), "{html}");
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
        assert!(
            served.contains("\"hit\":\"/media/hit.wav?v=a40ff3d590\""),
            "{served}"
        );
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
            .replace("steps =", "audio = [\"hit\", \"hit\"]\nsteps =");
        let all = expand(&text, Some(&d), "p", None).unwrap();
        assert!(all.contains("\"channels\":[\"music\",\"voice\"]"), "{all}");
    }

    #[test]
    fn a_scene_speaks_its_steps_through_the_clips_that_dkt_recorded() {
        let d = dir("spoken");
        let text =
            block("scene one\n  wait 1s\nend\n").replace("steps =", "narration = true\nsteps =");
        let clip = |id: &str| (id == "one-1").then(|| format!("/p/narration/x-{id}.mp3?v=1"));
        let html = expand_with(&text, Some(&d), "p", None, Some(&clip)).unwrap();
        assert!(
            html.contains("\"voice:one-1\":\"/p/narration/x-one-1.mp3?v=1\""),
            "{html}"
        );
        assert!(
            html.contains("\"narration\":[\"voice:one-1\",\"\"]"),
            "{html}"
        );
        assert!(html.contains("\"channels\":[\"voice\"]"), "{html}");
        let silent = expand(&text, Some(&d), "p", None).unwrap();
        assert!(!silent.contains("\"narration\""), "{silent}");
        assert!(!silent.contains("\"sound\""), "{silent}");
        assert_eq!(
            voices(&text).unwrap(),
            vec![
                ("one-1".to_string(), Speech::Text("First".into())),
                ("one-2".to_string(), Speech::Text("Second".into())),
            ]
        );
        let own = block("scene one\n  wait 1s\nend\n").replace(
            "steps =",
            "narration = [\"The first.\", \"The  second.\"]\nsteps =",
        );
        assert_eq!(
            voices(&own).unwrap()[1].1,
            Speech::Text("The second.".into())
        );
        let played = with_sound("scene one\n  wait 1s\nend\n", "hit.wav")
            .replace("steps =", "audio = [\"hit\", \"hit\"]\nsteps =");
        assert_eq!(
            voices(&played).unwrap()[0].1,
            Speech::File("hit.wav".into())
        );
    }

    #[test]
    fn a_scene_voice_that_does_not_hold_stops_the_build() {
        let d = dir("badvoice");
        std::fs::write(d.join("hit.wav"), b"RIFF").unwrap();
        let cases = [
            (
                "narration = true\naudio = [\"hit\", \"hit\"]",
                "a narration and an audio",
            ),
            (
                "narration = [\"One.\"]",
                "2 steps and 1 texts in its narration",
            ),
            ("audio = [\"hit\"]", "2 steps and 1 texts in its audio"),
            (
                "narration = [\"hit\", \"x\"]",
                "which is a sound of [sounds]: write audio",
            ),
            ("narration = [\"a.mp3\", \"x\"]", "names an audio file"),
            ("narration = \"yes\"", "is a list"),
        ];
        for (keys, word) in cases {
            let text = with_sound("scene one\n  wait 1s\nend\n", "hit.wav")
                .replace("steps =", &format!("{keys}\nsteps ="));
            let err = expand(&text, Some(&d), "p", None).unwrap_err();
            assert!(format!("{err:#}").contains(word), "{keys}: {err:#}");
        }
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
            .replace("steps =", "audio = [\"voice\", \"voice\"]\nsteps =");
        let err = expand(&narrated, Some(&d), "p", None).unwrap_err();
        assert!(
            format!("{err:#}").contains("plays voice, which is not in [sounds]"),
            "{err:#}"
        );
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

    /// A block over a figure with a part `gate` and an element named `oven`, with `camera` before
    /// its scenes when it is given.
    fn framed(name: &str, script: &str, camera: Option<&str>) -> (std::path::PathBuf, String) {
        let d = dir(name);
        std::fs::write(
            d.join("g.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 500"><g data-part="gate"><rect x="10" y="10" width="50" height="50"/></g><rect data-name="oven" x="600" y="200" width="100" height="80"/><g data-anim=""></g></svg>"#,
        )
        .unwrap();
        let mut text = block(script).replace("figure = \"f.svg\"", "figure = \"g.svg\"");
        if let Some(camera) = camera {
            text = text.replace("\n[[scene]]", &format!("\n{camera}\n\n[[scene]]"));
        }
        (d, text)
    }

    #[test]
    fn a_block_with_no_camera_is_unchanged() {
        let (d, text) = framed("camera-none", "scene one\n  wait 1s\nend\n", None);
        let out = expand(&text, Some(&d), "p", None).unwrap();
        assert!(!out.contains("camera"), "{out}");
    }

    #[test]
    fn the_camera_goes_to_the_page_with_the_block() {
        let script = "scene one\n  camera \"gate\", \"oven\" in 600ms\n  camera (0, 0, 10, 10)\n  camera named(\"oven\")\n  camera all\nend\n";
        let (d, text) = framed(
            "camera-data",
            script,
            Some("[camera]\nbelow = 640\nmargin = 16\nduration = 400.5\nratio = 1.5"),
        );
        let out = expand(&text, Some(&d), "p", None).unwrap();
        assert!(
            out.contains(
                "\"camera\":{\"below\":640,\"duration\":400.5,\"margin\":16,\"ratio\":1.5}"
            ),
            "{out}"
        );
        let inline = text.replace(
            "[camera]\nbelow = 640\nmargin = 16\nduration = 400.5\nratio = 1.5",
            "camera = {below = 500}",
        );
        assert!(expand(&inline, Some(&d), "p", None).is_ok());
    }

    #[test]
    fn a_camera_that_does_not_read_stops_the_build() {
        let script = "scene one\n  wait 1s\nend\n";
        let cases = [
            ("camera = 640", "the camera is a table"),
            ("[camera]\nmargin = 4", "the camera needs below"),
            ("[camera]\nbelow = 0", "below is a width above 0"),
            (
                "[camera]\nbelow = 640\nratio = 0",
                "ratio is a number above 0",
            ),
            ("[camera]\nbelow = \"wide\"", "below is a width above 0"),
            (
                "[camera]\nbelow = 640\nduration = -1",
                "duration is a number of 0 or more",
            ),
            (
                "[camera]\nbelow = 640\nover = 600",
                "the camera key over is now duration, such as duration = 600",
            ),
            (
                "[camera]\nbelow = 640\nzoom = 2",
                "the camera has no key zoom",
            ),
        ];
        for (camera, word) in cases {
            let (d, text) = framed("camera-bad", script, Some(camera));
            let err = expand(&text, Some(&d), "p", None).unwrap_err();
            assert!(format!("{err:#}").contains(word), "{camera}: {err:#}");
        }
    }

    #[test]
    fn a_camera_that_cannot_frame_stops_the_build() {
        let camera = Some("[camera]\nbelow = 640");
        let (d, text) = framed(
            "camera-view",
            "scene one\n  wait 1s\n  camera \"nope\"\nend\n",
            camera,
        );
        let err = expand(&text, Some(&d), "p", None).unwrap_err();
        assert!(
            format!("{err:#}").contains(
                "the story, line 3: camera names nope, which no data-part or data-name of the figure holds"
            ),
            "{err:#}"
        );
        let (d, text) = framed(
            "camera-view",
            "scene one\n  camera (0, 0, 10, 0)\nend\n",
            camera,
        );
        let err = expand(&text, Some(&d), "p", None).unwrap_err();
        assert!(
            format!("{err:#}").contains("line 2: a frame needs a width and a height above 0"),
            "{err:#}"
        );
        let (d, text) = framed("camera-view", "scene one\n  camera \"gate\"\nend\n", None);
        let err = expand(&text, Some(&d), "p", None).unwrap_err();
        assert!(
            format!("{err:#}").contains(
                "the story, line 2: camera frames the figure, but the block has no [camera] table"
            ),
            "{err:#}"
        );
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
