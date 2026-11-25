//! The output of the theme `embed`: each page as a fragment, and a manifest that an application
//! reads to show the site inside its own layout.
//!
//! The fragment of the page at `PATH` lies at `PATH/fragment.html`, and the home page at
//! `fragment.html`, so the output holds no `index.html` that a server would answer a folder with.
//! A fragment is a `<div class="dkt">` with the content of the page, and no executable script.
//! `dkt.mount` starts what it holds.
//!
//! A build that keeps conditions gives each page, menu entry, heading and file the full list of
//! names a reader needs to see it, in a key `if`, and writes the tables `reader`, `conditions`
//! and `files` that a host reads to prune the output for each reader.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;
use sha2::Digest;

/// The name of the file of a fragment, in the folder of its page.
pub const FRAGMENT: &str = "fragment.html";

/// The file that describes the site to the application.
pub const MANIFEST: &str = "manifest.json";

/// The version of the shape of the manifest.
const VERSION: u32 = 1;

/// A heading below the title, as the table of contents of the host lists it.
#[derive(Clone, Serialize)]
pub struct TocEntry {
    pub level: u8,
    pub id: String,
    pub title: String,
    #[serde(rename = "if", skip_serializing_if = "Vec::is_empty")]
    pub cond: Vec<String>,
}

/// The files that a page loads.
#[derive(Clone, Default, Serialize)]
pub struct Assets {
    pub css: Vec<String>,
    pub js: Vec<String>,
}

/// What the manifest says of a page.
#[derive(Clone, Serialize)]
pub struct PageInfo {
    pub title: String,
    pub description: String,
    pub fragment: String,
    pub lang: String,
    pub toc: Vec<TocEntry>,
    pub alternates: BTreeMap<String, String>,
    pub assets: Assets,
    /// The names a reader needs to see the page.
    #[serde(rename = "if", skip_serializing_if = "Vec::is_empty")]
    pub cond: Vec<String>,
}

/// An entry of the menu: a link, a section or a page, with the pages below it.
#[derive(Clone, Serialize)]
pub struct NavEntry {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<NavEntry>,
    #[serde(rename = "if", skip_serializing_if = "Vec::is_empty")]
    pub cond: Vec<String>,
}

/// What the manifest of a build that keeps conditions adds: the attributes of a reader, the
/// conditions the render admits, and the files cited under conditions only.
#[derive(Serialize)]
pub struct Gated {
    pub reader: serde_json::Value,
    pub conditions: serde_json::Value,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, Vec<String>>,
}

/// What the manifest says of the site: its title, its languages and its address.
#[derive(Serialize)]
pub struct SiteInfo<'a> {
    pub title: &'a str,
    pub lang: &'a str,
    pub languages: &'a [String],
    pub base_url: &'a str,
}

#[derive(Serialize)]
struct Manifest<'a> {
    version: u32,
    site: SiteInfo<'a>,
    assets: Assets,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    gated: Option<Gated>,
    nav: &'a [NavEntry],
    pages: &'a BTreeMap<String, PageInfo>,
}

/// The path of a page below the base path of the site, starting and ending with `/`.
pub fn page_path(base: &str, url: &str) -> String {
    let rel = url.strip_prefix(base).unwrap_or(url).trim_matches('/');
    if rel.is_empty() {
        "/".to_string()
    } else {
        format!("/{rel}/")
    }
}

/// The path of the fragment of the page at `path`, relative to the output folder.
pub fn fragment_path(path: &str) -> String {
    let rel = path.trim_matches('/');
    if rel.is_empty() {
        FRAGMENT.to_string()
    } else {
        format!("{rel}/{FRAGMENT}")
    }
}

/// The fragment of a page: its content in an element `.dkt` that names its language and its path.
/// The words of the interface in a language other than English go in a data block of the fragment.
/// `css` names the style sheet of the fragment, which `dkt.mount` loads.
pub fn fragment(
    lang: &str,
    path: &str,
    content: &str,
    strings_json: &str,
    css: Option<&str>,
) -> String {
    let mut out = format!(
        "<div class=\"dkt\" lang=\"{}\" data-dkt-page=\"{}\"{}>\n",
        crate::escape::html(lang),
        crate::escape::html(path),
        css.map(|c| format!(" data-dkt-css=\"{}\"", crate::escape::html(c)))
            .unwrap_or_default()
    );
    if !strings_json.is_empty() {
        out.push_str(&format!(
            "<script type=\"application/json\" class=\"dkt-strings\">{strings_json}</script>\n"
        ));
    }
    out.push_str(content.trim_end());
    out.push_str("\n</div>\n");
    out
}

/// The name of the style sheet of a fragment, beside it, which holds the styles that its markup carried.
pub const FRAGMENT_CSS: &str = "fragment.css";

/// The path of the style sheet of the page at `path`, relative to the output folder.
pub fn fragment_css_path(path: &str) -> String {
    let rel = path.trim_matches('/');
    if rel.is_empty() {
        FRAGMENT_CSS.to_string()
    } else {
        format!("{rel}/{FRAGMENT_CSS}")
    }
}

/// The layers of the style of an embed build, in the order they win.
/// `dkt-inline` holds what a `style` attribute of a page gave, which wins over the rules of `dkt`
/// as a style attribute does, and loses to a rule of the host page.
pub const LAYERS: &str = "@layer dkt, dkt-inline;\n";

/// The content of a page without its styles, and the styles as a style sheet.
///
/// A page that a strict content security policy shows holds no `<style>` and no `style` attribute.
/// A `<style>` element that `known` lists is dropped, since `dkt.css` holds its rules.
/// Another one goes to the layer `dkt`, in its order.
/// A `style` attribute becomes a class `dkt-st-` and a hash of its value, with a rule in the layer `dkt-inline`.
/// The text of a `<script>` element, such as a data block, is left as it is.
pub fn without_styles(html: &str, known: &[&str]) -> (String, String) {
    let mut out = String::with_capacity(html.len());
    let mut sheets = String::new();
    let mut rules: Vec<(String, String)> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = tag_end(rest) else {
            break;
        };
        let tag = &rest[..=end];
        let name: String = tag[1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if name == "script" || name == "style" {
            let close = format!("</{name}>");
            let body_end = rest[end + 1..]
                .find(&close)
                .map_or(rest.len(), |e| end + 1 + e);
            let after = (body_end + close.len()).min(rest.len());
            if name == "script" {
                out.push_str(&rest[..after]);
            } else {
                let body = &rest[end + 1..body_end];
                if !known.iter().any(|k| k.trim() == body.trim()) {
                    sheets.push_str(body.trim());
                    sheets.push('\n');
                }
            }
            rest = &rest[after..];
            continue;
        }
        out.push_str(&with_class_for_style(tag, &mut rules));
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    let mut css = String::new();
    if !sheets.is_empty() || !rules.is_empty() {
        css.push_str(LAYERS);
    }
    if !sheets.is_empty() {
        css.push_str(&crate::theme::layered(&[&sheets]));
    }
    if !rules.is_empty() {
        css.push_str("@layer dkt-inline {\n");
        for (class, style) in &rules {
            css.push_str(&format!(":where(.dkt) .{class} {{ {style} }}\n"));
        }
        css.push_str("}\n");
    }
    (out, css)
}

/// The position of the `>` that ends the tag at the start of `text`, a quoted value skipped.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text.char_indices().skip(1) {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// A start tag with its `style` attribute turned into a class, whose rule goes to `rules`.
fn with_class_for_style(tag: &str, rules: &mut Vec<(String, String)>) -> String {
    let Some(at) = tag.find(" style=\"") else {
        return tag.to_string();
    };
    let start = at + " style=\"".len();
    let Some(len) = tag[start..].find('"') else {
        return tag.to_string();
    };
    let style = tag[start..start + len]
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    let digest = sha2::Sha256::digest(style.as_bytes());
    let class: String = format!("dkt-st-{}", hex(&digest[..4]));
    if !rules.iter().any(|(c, _)| *c == class) {
        rules.push((
            class.clone(),
            style.trim().trim_end_matches(';').to_string() + ";",
        ));
    }
    let mut out = format!("{}{}", &tag[..at], &tag[start + len + 1..]);
    match out.find(" class=\"") {
        Some(c) => out.insert_str(c + " class=\"".len(), &format!("{class} ")),
        None => {
            let name_end = out[1..]
                .find(|ch: char| ch.is_whitespace() || ch == '>' || ch == '/')
                .map_or(out.len(), |e| e + 1);
            out.insert_str(name_end, &format!(" class=\"{class}\""));
        }
    }
    out
}

/// The bytes as lower case hexadecimal digits.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The style elements that dkt writes into a page, whose rules `dkt.css` of an embed build holds.
pub fn known_styles() -> [&'static str; 2] {
    [
        strip_style_tags(crate::mermaid::DIAGRAM_STYLE),
        strip_style_tags(super::snapshots::STYLE),
    ]
}

fn strip_style_tags(element: &'static str) -> &'static str {
    element
        .trim()
        .trim_start_matches("<style>")
        .trim_end_matches("</style>")
}

/// The rules of `known_styles` inside `.dkt`: each selector of a flat style sheet behind `:where(.dkt)`.
pub fn known_css() -> String {
    let mut out = String::new();
    for sheet in known_styles() {
        for rule in sheet.split_inclusive('}') {
            let Some((selectors, body)) = rule.split_once('{') else {
                continue;
            };
            let scoped: Vec<String> = selectors
                .split(',')
                .map(|s| format!(":where(.dkt) {}", s.trim()))
                .collect();
            out.push_str(&format!("{}{{{body}\n", scoped.join(",")));
        }
    }
    out
}

/// Writes the fragment of the page at `path` into the output folder, and its style sheet when its
/// content carries styles.
/// Gives the path of that style sheet, relative to the output folder.
pub fn write_fragment(
    out: &Path,
    lang: &str,
    path: &str,
    content: &str,
    strings_json: &str,
) -> Result<Option<String>> {
    let (content, css) = without_styles(content, &known_styles());
    let sheet = (!css.is_empty()).then(|| fragment_css_path(path));
    let html = fragment(lang, path, &content, strings_json, sheet.as_deref());
    let to = out.join(fragment_path(path));
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    fs::write(&to, html).with_context(|| format!("cannot write {}", to.display()))?;
    if let Some(sheet) = &sheet {
        let to = out.join(sheet);
        fs::write(&to, css).with_context(|| format!("cannot write {}", to.display()))?;
    }
    Ok(sheet)
}

/// An entry of the list of the pages of a section.
pub struct Listed {
    /// The address of the page, none for a folder.
    pub url: Option<String>,
    pub title: String,
    pub description: String,
    pub cond: Vec<String>,
    /// The entries below a folder, empty for a page.
    pub children: Vec<Listed>,
}

/// The items of `pages`, a page with conditions in an item that names them.
/// A folder is its title without a link, followed by the list of the entries below it.
fn listed_items(pages: &[Listed], out: &mut String) {
    for page in pages {
        let gate = if page.cond.is_empty() {
            String::new()
        } else {
            format!(
                " data-dkt-if=\"{}\"",
                crate::escape::html(&page.cond.join(" "))
            )
        };
        let title = crate::escape::html(&page.title);
        match &page.url {
            Some(url) => out.push_str(&format!(
                "<li{gate}><a href=\"{}\">{title}</a>",
                crate::escape::html(url)
            )),
            None => out.push_str(&format!("<li{gate}><b>{title}</b>")),
        }
        if !page.description.is_empty() {
            out.push_str(&format!(
                " <span>{}</span>",
                crate::escape::html(&page.description)
            ));
        }
        if !page.children.is_empty() {
            out.push_str("\n<ul>\n");
            listed_items(&page.children, out);
            out.push_str("</ul>\n");
        }
        out.push_str("</li>\n");
    }
}

/// The content of a section that has no document of its own: its title, its description and its
/// pages, a page with conditions in an item that names them.
pub fn section_content(title: &str, description: &str, pages: &[Listed]) -> String {
    let mut out = format!("<h1>{}</h1>\n", crate::escape::html(title));
    if !description.is_empty() {
        out.push_str(&format!("<p>{}</p>\n", crate::escape::html(description)));
    }
    if !pages.is_empty() {
        out.push_str("<ul class=\"dkt-section-pages\">\n");
        listed_items(pages, &mut out);
        out.push_str("</ul>\n");
    }
    out
}

/// The headings of a page below its title, the headings of tabs left out, each with the names of
/// the page then those of the blocks around it.
pub fn toc(headings: &[crate::page::Heading], page: &[String]) -> Vec<TocEntry> {
    headings
        .iter()
        .filter(|h| h.level >= 2 && !h.tab && !h.id.is_empty())
        .map(|h| TocEntry {
            level: h.level,
            id: h.id.clone(),
            title: h.text.clone(),
            cond: crate::conditions::joined([page, h.cond.as_slice()]),
        })
        .collect()
}

/// The files that the content of a page needs beyond `dkt.css` and `widgets.js`, with `sheet`, the
/// style sheet of its fragment.
/// `widgets.js` loads them by itself from the same folder, and the manifest lists them for a host
/// that loads them first.
pub fn page_assets(content: &str, sheet: Option<String>) -> Assets {
    let mut assets = Assets::default();
    let mut js = |name: &str| {
        if !assets.js.iter().any(|j| j == name) {
            assets.js.push(name.to_string());
        }
    };
    let built_in = ["tabs", "checklist", "steps", "quiz", "carousel"];
    let later = content
        .split("data-widget=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .any(|kind| !built_in.contains(&kind));
    if later {
        js("widgets-extra.js");
    }
    let slides = content.contains("class=\"dkt-slides\"");
    let audible = slides
        && content
            .split("class=\"dkt-slides\"")
            .nth(1)
            .and_then(|rest| rest.split('>').next())
            .is_some_and(|tag| tag.contains("data-sound=") || tag.contains("data-music="))
        || content.contains("data-narration=")
        || content.contains("class=\"slide-voice\"");
    if slides {
        js("slides-core.js");
        if audible {
            js("sound.js");
        }
    }
    let scenes = content.contains("class=\"dkt-scenes");
    if scenes {
        for name in ["sound.js", "scenes-run.js", "scenes-kit.js", "scenes.js"] {
            js(name);
        }
    }
    if scenes {
        assets.css.push("scenes.css".to_string());
    }
    if scenes || (slides && audible) {
        assets.css.push("sound.css".to_string());
    }
    assets.css.extend(sheet);
    assets
}

/// Writes the manifest of a build into the output folder.
pub fn write_manifest(
    out: &Path,
    site: SiteInfo<'_>,
    nav: &[NavEntry],
    pages: &BTreeMap<String, PageInfo>,
    gated: Option<Gated>,
) -> Result<()> {
    let manifest = Manifest {
        gated,
        version: VERSION,
        site,
        assets: Assets {
            css: vec!["dkt.css".to_string()],
            js: vec!["widgets.js".to_string()],
        },
        nav,
        pages,
    };
    let to = out.join(MANIFEST);
    let mut json = serde_json::to_string_pretty(&manifest)?;
    json.push('\n');
    fs::write(&to, json).with_context(|| format!("cannot write {}", to.display()))
}

/// Whether `out` holds an embed build: a manifest of the shape this module writes.
pub fn is_output(out: &Path) -> bool {
    fs::read_to_string(out.join(MANIFEST))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|v| {
            v.get("version").is_some() && v.get("pages").is_some_and(|p| p.is_object())
        })
}

/// Whether a file of the sources stays out of the embed output: a name that starts with `_` or
/// `.`, which tools that embed a folder skip, or an `index.html`, which a server answers a folder with.
pub fn left_out(name: &str) -> bool {
    name.starts_with('_') || name.starts_with('.') || name == "index.html"
}

/// Copies the files of `from` into `to`, the ones that `left_out` names and the patterns of
/// `exclude` left out.
/// `skip` names the files, by their path below `from`, that are left out too.
pub fn copy_dir(
    from: &Path,
    to: &Path,
    exclude: &[String],
    skip: &dyn Fn(&str) -> bool,
) -> Result<()> {
    fn walk(
        from: &Path,
        to: &Path,
        rel: &str,
        exclude: &[String],
        skip: &dyn Fn(&str) -> bool,
    ) -> Result<()> {
        fs::create_dir_all(to)?;
        for entry in
            fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))?
        {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if left_out(&name) {
                continue;
            }
            let path = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            let is_dir = entry.file_type()?.is_dir();
            if super::exclude::matches_any(exclude, &path, is_dir) {
                continue;
            }
            if is_dir {
                walk(&entry.path(), &to.join(&name), &path, exclude, skip)?;
            } else if !skip(&path) {
                fs::copy(entry.path(), to.join(&name))?;
            }
        }
        Ok(())
    }
    walk(from, to, "", exclude, skip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_path_is_below_the_base_and_ends_with_a_slash() {
        assert_eq!(page_path("/help", "/help/install/"), "/install/");
        assert_eq!(page_path("/help", "/help/"), "/");
        assert_eq!(page_path("", "/a/b/"), "/a/b/");
        assert_eq!(fragment_path("/"), "fragment.html");
        assert_eq!(fragment_path("/a/b/"), "a/b/fragment.html");
    }

    #[test]
    fn a_fragment_holds_the_content_and_its_words_in_a_data_block() {
        let html = fragment(
            "fr",
            "/install/",
            "<h1>Installer</h1>\n",
            "{\"Copy\":\"Copier\"}",
            None,
        );
        assert!(html.starts_with(
            "<div class=\"dkt\" lang=\"fr\" data-dkt-page=\"/install/\">\n<script type=\"application/json\" class=\"dkt-strings\">"
        ));
        assert!(html.ends_with("<h1>Installer</h1>\n</div>\n"));
        assert!(!fragment("en", "/", "<p>x</p>", "", None).contains("<script"));
    }

    #[test]
    fn the_assets_of_a_page_follow_what_it_holds() {
        let none = page_assets(
            "<p>x</p><div class=\"dkt-widget\" data-widget=\"tabs\">",
            None,
        );
        assert!(none.js.is_empty() && none.css.is_empty());
        let extra = page_assets(
            "<div class=\"dkt-widget\" data-widget=\"flashcards\">",
            None,
        );
        assert_eq!(extra.js, ["widgets-extra.js"]);
        let scenes = page_assets("<div class=\"dkt-scenes\" id=\"s\">", None);
        assert_eq!(
            scenes.js,
            ["sound.js", "scenes-run.js", "scenes-kit.js", "scenes.js"]
        );
        assert_eq!(scenes.css, ["scenes.css", "sound.css"]);
        let quiet = page_assets("<div class=\"dkt-slides\" data-reveal>", None);
        assert_eq!(quiet.js, ["slides-core.js"]);
        assert!(quiet.css.is_empty());
        let loud = page_assets("<div class=\"dkt-slides\" data-sound=\"soft\">", None);
        assert_eq!(loud.js, ["slides-core.js", "sound.js"]);
        assert_eq!(loud.css, ["sound.css"]);
    }

    #[test]
    fn a_style_attribute_becomes_a_class_with_a_rule() {
        let (html, css) = without_styles(
            "<p class=\"a\" style=\"color:red\">x</p><svg style=\"max-width:100%\" width=\"2\"/><i style=\"color:red\">y</i>",
            &[],
        );
        let class = html
            .split("class=\"")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .expect("a class");
        assert!(class.starts_with("dkt-st-"), "{html}");
        assert_eq!(
            html.matches(class).count(),
            2,
            "the same style, the same class: {html}"
        );
        assert!(html.contains("<p class=\"dkt-st-"), "{html}");
        assert!(html.contains(" a\">x</p>"), "{html}");
        assert!(html.contains("<svg class=\"dkt-st-"), "{html}");
        assert!(!html.contains("style="), "{html}");
        assert!(css.starts_with(LAYERS));
        assert!(css.contains(&format!(
            "@layer dkt-inline {{\n:where(.dkt) .{class} {{ color:red; }}"
        )));
        assert!(css.contains("{ max-width:100%; }"));
    }

    #[test]
    fn a_style_element_goes_to_the_sheet_unless_dkt_css_holds_it() {
        let known = ".k{fill:red}";
        let (html, css) = without_styles(
            "<svg><style>.k{fill:red}</style><g/></svg><figure><style>.own{fill:blue}</style></figure><script type=\"application/json\">{\"s\":\"<style>x</style>\"}</script>",
            &[known],
        );
        assert!(
            html.starts_with("<svg><g/></svg><figure></figure><script"),
            "{html}"
        );
        assert!(
            html.contains("<style>x</style>"),
            "a data block is left as it is: {html}"
        );
        assert!(css.contains("@layer dkt {\n.own{fill:blue}"), "{css}");
        assert!(!css.contains(".k{"), "{css}");
        let (plain, none) = without_styles("<p title=\"a > b\">x</p>", &[]);
        assert_eq!(plain, "<p title=\"a > b\">x</p>");
        assert!(none.is_empty());
    }

    #[test]
    fn the_rules_that_a_fragment_leaves_out_apply_inside_dkt() {
        let css = known_css();
        for rule in css.lines() {
            let selectors = rule.split('{').next().unwrap_or_default();
            for selector in selectors.split(',') {
                assert!(selector.starts_with(":where(.dkt) "), "{selector}");
            }
        }
        assert!(css.contains(":where(.dkt) .dkt-step{"));
        assert!(css.contains(":where(.dkt) .dkt-snaps:not(.dkt-live)>.dkt-snap:not(:last-child)"));
    }

    #[test]
    fn the_names_that_tools_skip_stay_out() {
        for name in ["_x", ".dkt-site", "index.html"] {
            assert!(left_out(name), "{name}");
        }
        for name in ["fragment.html", "a.css", "x_y"] {
            assert!(!left_out(name), "{name}");
        }
    }
}
