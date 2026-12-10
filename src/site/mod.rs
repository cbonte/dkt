//! A static site built from Markdown documents and a properties file.
//!
//! The documents stay as they are read on GitHub. The properties file says which of them the site
//! serves and where, and a template sets each page. A link between documents becomes a link
//! between pages, and the check of `dkt lint` runs before anything is written.

pub(crate) mod cited;
pub mod config;
mod contrast;
mod data;
pub(crate) mod dir;
pub(crate) mod embed;
pub mod exclude;
pub(crate) mod fresh;
pub(crate) mod fromfile;
pub(crate) mod gate;
pub(crate) mod include;
pub(crate) mod lang;
pub(crate) mod links;
mod llms;
pub(crate) mod scene;
mod snapshots;
pub(crate) mod sources;
mod terminal;
pub mod versions;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow, bail};
use clap::ValueEnum;
use minijinja::{Value, context};
use serde::Serialize;

use crate::cmd::lint::finding::{DEFAULT_RULES, Rule};
use crate::cmd::lint::rules;
use crate::conditions::Scan;
use crate::page::{self, Hooks, Page};
use crate::parallel;
use config::Config;
use links::{LinkMap, Mirrored, Served, normalize, normalize_outside};

/// The properties file that a command reads when it is given none.
pub const DEFAULT_CONFIG: &str = "dkt.toml";

/// File that marks a directory this module wrote, so that a build only clears its own output.
const MARKER: &str = ".dkt-site";
/// Line length for the check, which only matters if its rule is enabled.
const LINE_LENGTH: usize = 100;

/// What a build is asked to do.
pub struct Options {
    pub config: PathBuf,
    pub out: PathBuf,
    /// Replaces the base address of the properties file, to look at a build elsewhere.
    pub base_url: Option<String>,
    /// Runs the check of the documents first and stops on a finding.
    pub lint: bool,
    /// What to build when it is not the whole site: `home`, `static`, `section:NAME` or
    /// `page:SRC`. The rest of the output directory is left as it is.
    /// `versions` refreshes the root of a set of versions instead.
    pub only: Vec<String>,
    /// The version of the documentation that the build writes into `out/NAME`.
    pub docs_version: Option<String>,
    /// `NAME=PATH`: the tree that a `[[source]]` of the properties file names lies at PATH.
    pub sources: Vec<String>,
    /// The render of `[render.NAME]` that sets which conditions the build keeps. None keeps none.
    pub render: Option<String>,
}

/// The part of a site that a build is asked for.
struct Scope {
    all: bool,
    home: bool,
    statics: bool,
    sections: HashSet<String>,
    pages: HashSet<String>,
    /// The root of a set of versions, which goes with nothing else.
    versions: bool,
}

impl Scope {
    fn parse(only: &[String]) -> Result<Scope> {
        let mut scope = Scope {
            all: only.is_empty(),
            home: false,
            statics: false,
            sections: HashSet::new(),
            pages: HashSet::new(),
            versions: false,
        };
        for what in only {
            match what.split_once(':') {
                None if what == "home" => scope.home = true,
                None if what == "static" => scope.statics = true,
                None if what == "versions" => scope.versions = true,
                Some(("section", name)) if !name.is_empty() => {
                    scope.sections.insert(name.to_string());
                }
                Some(("page", src)) if !src.is_empty() => {
                    scope.pages.insert(src.to_string());
                }
                _ => {
                    bail!(
                        "cannot build '{what}', expected home, static, versions, section:NAME or page:SRC"
                    )
                }
            }
        }
        if scope.versions && only.len() > 1 {
            bail!(
                "--only versions refreshes the root of the versions, and goes with no other part"
            );
        }
        Ok(scope)
    }

    fn partial(&self) -> bool {
        !self.all
    }

    fn covers(&self, entry: &Entry) -> bool {
        self.all
            || entry
                .section
                .as_ref()
                .is_some_and(|s| self.sections.contains(s))
            || self.pages.contains(&entry.origin)
    }

    fn builds_section(&self, name: &str) -> bool {
        self.all || self.sections.contains(name)
    }

    fn builds_home(&self) -> bool {
        self.all || self.home
    }

    fn builds_statics(&self) -> bool {
        self.all || self.statics
    }
}

/// What a build wrote.
pub struct Report {
    pub pages: usize,
    /// The directory the pages went to.
    pub dir: PathBuf,
    /// The number of versions listed, for a refresh of the root.
    pub versions: Option<usize>,
    /// The documents that have no twin in a language, as `CODE: SRC`, served from the default language there.
    pub missing: Vec<String>,
    /// What the narration rules report of the clips of the pages, as `PAGE: message`.
    pub narration: Vec<(Rule, String)>,
}

use crate::format::Format;

/// The variables of the theme that a site can give a colour.
const COLOR_NAMES: [&str; 10] = [
    "bg",
    "surface",
    "surface2",
    "line",
    "fg",
    "soft",
    "muted",
    "accent",
    "accent-bg",
    "link",
];

/// The style that gives a site its colours, or nothing when it has none. A value is a colour, so
/// it holds nothing that could end a declaration.
fn colors_css(colors: &config::Colors) -> Result<String> {
    let declarations = |set: &BTreeMap<String, String>| -> Result<String> {
        let mut out = String::new();
        for (name, value) in set {
            if !COLOR_NAMES.contains(&name.as_str()) {
                bail!(
                    "unknown color '{name}', expected one of {}",
                    COLOR_NAMES.join(", ")
                );
            }
            if value.is_empty()
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "#(),.% -".contains(c))
            {
                bail!("'{value}' is not a colour for '{name}'");
            }
            out.push_str(&format!("--{name}: {value}; "));
        }
        // Links have the colour of the accent unless the site gives them another one.
        if let Some(accent) = set.get("accent")
            && !set.contains_key("link")
        {
            out.push_str(&format!("--link: {accent}; "));
        }
        Ok(out)
    };
    let (light, dark) = (declarations(&colors.light)?, declarations(&colors.dark)?);
    let mut css = String::new();
    if !light.is_empty() {
        css.push_str(&format!(":root {{ {light}}}\n"));
    }
    if !dark.is_empty() {
        css.push_str(&format!(
            "@media (prefers-color-scheme: dark) {{ :root:not([data-theme=\"light\"]) {{ {dark}}} }}\n:root[data-theme=\"dark\"] {{ {dark}}}\n"
        ));
    }
    Ok(css)
}

/// The document of the home page, when the properties name one.
fn home_entry(cfg: &Config, base: &str) -> Result<Option<Entry>> {
    let Some(home) = &cfg.home else {
        return Ok(None);
    };
    let Some(src) = &home.src else {
        return Ok(None);
    };
    Ok(Some(Entry {
        src: src.clone(),
        origin: src.clone(),
        missing: false,
        format: Format::of(home.format.as_deref(), src)?,
        title: None,
        url: format!("{base}/"),
        section: None,
        template: home.template.clone(),
        order: 0,
    }))
}

/// The content of a page without its title and the paragraph that follows it, which a template
/// shows where it wants them.
fn after_lede(content: &str) -> String {
    let Some(rest) = content
        .strip_prefix("<h1")
        .and_then(|c| c.split_once("</h1>"))
        .map(|(_, r)| r.trim_start())
    else {
        return content.to_string();
    };
    match rest.strip_prefix("<p>").and_then(|r| r.split_once("</p>")) {
        Some((_, after)) => after.trim_start().to_string(),
        None => rest.to_string(),
    }
}

/// The Markdown of a document before its files are read: the file itself, or the conversion of a
/// text that is not Markdown.
fn source_markdown(root: &Path, entry: &Entry) -> Result<String> {
    let path = root.join(&entry.src);
    // A document at an address has no folder of its own: the files it names are read from the site.
    let at_address = crate::fetch::is_url(&entry.src);
    let text = if at_address {
        crate::fetch::fetch(&entry.src)?
    } else {
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", entry.src))?
    };
    let dir = if at_address { None } else { path.parent() };
    Ok(entry.format.markdown_in(&text, dir))
}

/// The Markdown of a document once its files are read, from the Markdown before: the file
/// itself, or the conversion of a text that is not Markdown.
/// The clips that dkt records for its `scenes` blocks take the address that `clip` gives them.
fn expand_document(
    root: &Path,
    entry: &Entry,
    markdown: String,
    links: Option<&LinkMap>,
    clip: Option<crate::narration::ClipHook<'_>>,
) -> Result<String> {
    let path = root.join(&entry.src);
    let at_address = crate::fetch::is_url(&entry.src);
    let dir = if at_address { None } else { path.parent() };
    // An audio file is played from the address that an asset directory or the site serves it at.
    let served = |file: &str| -> Result<String> {
        links
            .map(|links| links.address(&entry.src, file))
            .transpose()
            .map_err(|why| anyhow!("{file}: {why}"))?
            .flatten()
            .ok_or_else(|| anyhow!("{file} is left out by the [[asset]] entry of its folder"))
    };
    let markdown = fromfile::expand_with(
        &markdown,
        dir.or(Some(root)),
        links.map(|_| &served as &dyn Fn(&str) -> Result<String>),
        clip,
    )
    .with_context(|| format!("in {}", entry.src))?;
    Ok(match &entry.title {
        Some(title) => with_title(&markdown, title),
        None => markdown,
    })
}

/// The Markdown with the first level one heading replaced by a title, or one added on top.
fn with_title(markdown: &str, title: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut done = false;
    for line in markdown.split_inclusive('\n') {
        if !done && line.starts_with("# ") {
            out.push_str(&format!("# {title}\n"));
            done = true;
        } else {
            out.push_str(line);
        }
    }
    if done {
        out
    } else {
        format!("# {title}\n\n{markdown}")
    }
}

#[derive(Clone)]
struct Entry {
    /// The file the page is read from: the document, or its twin in the language of the build.
    src: String,
    /// The document in the default language.
    origin: String,
    /// Whether the language of the build has no twin of the document, which is then served as it is.
    missing: bool,
    format: Format,
    /// The title the properties give, which replaces the one of the document.
    title: Option<String>,
    url: String,
    section: Option<String>,
    template: String,
    order: i64,
}

/// The file that tells a page of progress what each page holds that a reader can finish. It is
/// not written for a site that has nothing of the kind.
///
/// A build of a part of the site gives `order`, the addresses of the pages of the site in their
/// order. It keeps what the file says of the pages it did not build, and drops what it says of a
/// page that is not in `order`.
fn write_widgets(
    out: &Path,
    links: &[PageLink],
    pages: &[Searchable],
    order: Option<&[String]>,
) -> Result<()> {
    let mut built: HashMap<&str, String> = HashMap::new();
    let mut entries: Vec<String> = Vec::new();
    for (link, page) in links.iter().zip(pages) {
        if page.widgets.is_empty() {
            built.insert(&link.url, String::new());
            continue;
        }
        let mut json = String::from("{\"u\":");
        crate::search::quote(&link.url, &mut json);
        json.push_str(",\"t\":");
        crate::search::quote(&link.title, &mut json);
        json.push_str(",\"w\":[");
        for (k, widget) in page.widgets.iter().enumerate() {
            if k > 0 {
                json.push(',');
            }
            json.push_str("{\"i\":");
            crate::search::quote(&widget.id, &mut json);
            json.push_str(",\"k\":");
            crate::search::quote(&widget.kind, &mut json);
            json.push_str(&format!(",\"n\":{}", widget.total));
            push_if(
                &crate::conditions::joined([link.cond.as_slice(), widget.cond.as_slice()]),
                &mut json,
            );
            json.push('}');
        }
        json.push(']');
        push_if(&link.cond, &mut json);
        json.push('}');
        match order {
            Some(_) => {
                built.insert(&link.url, json);
            }
            None => entries.push(json),
        }
    }
    if let Some(order) = order {
        let existing = fs::read_to_string(out.join("widgets.json")).unwrap_or_default();
        let mut kept: HashMap<&str, Vec<&str>> = HashMap::new();
        for object in crate::search::objects(&existing) {
            let url = object
                .find("\"u\":\"")
                .and_then(|at| object[at + 5..].split('"').next())
                .unwrap_or_default();
            kept.entry(url).or_default().push(object);
        }
        for url in order {
            match built.get(url.as_str()) {
                Some(json) if !json.is_empty() => entries.push(json.clone()),
                Some(_) => {}
                None => entries.extend(
                    kept.get(url.as_str())
                        .into_iter()
                        .flatten()
                        .map(|o| o.to_string()),
                ),
            }
        }
    }
    let to = out.join("widgets.json");
    if entries.is_empty() {
        // A site with no such widget has no file.
        let _ = fs::remove_file(&to);
        return Ok(());
    }
    fs::write(&to, format!("[{}]", entries.join(",")))
        .with_context(|| format!("cannot write {}", to.display()))
}

/// Writes `,"if":[...]` when the list has names.
fn push_if(list: &[String], json: &mut String) {
    if list.is_empty() {
        return;
    }
    json.push_str(",\"if\":[");
    for (k, name) in list.iter().enumerate() {
        if k > 0 {
            json.push(',');
        }
        crate::search::quote(name, json);
    }
    json.push(']');
}

/// The Markdown of a document before its files are read, with its conditions, when it is read.
type Raw = Option<(String, Scan)>;

/// What the search keeps of a page once it is written.
struct Searchable {
    headings: Vec<crate::page::Heading>,
    aliases: Vec<crate::page::Alias>,
    no_search: bool,
    widgets: Vec<crate::page::WidgetInfo>,
    /// The path of the page and what the manifest says of it, in an embed build.
    embedded: Option<(String, embed::PageInfo)>,
    /// The addresses the page cites, each with the full list of names a reader needs to see it.
    citations: Vec<(String, Vec<String>)>,
    /// The addresses that the blocks removed from the page cite.
    left: Vec<String>,
}

#[derive(Clone, Serialize)]
struct PageLink {
    /// Whether the page has no twin in the language of the build.
    missing: bool,
    title: String,
    nav_title: String,
    description: String,
    url: String,
    /// The place of the page in the order of the site.
    #[serde(skip)]
    order: i64,
    section: Option<String>,
    /// The names a reader needs to see the page, space separated, empty without conditions.
    #[serde(rename = "if")]
    if_attr: String,
    #[serde(skip)]
    cond: Vec<String>,
    /// The pages below it in the tree of its section, empty in a flat list.
    children: Vec<PageLink>,
    /// Whether it is a folder: a title and the pages below it, with no page of its own.
    folder: bool,
}

#[derive(Serialize)]
struct NavView {
    name: String,
    url: String,
}

#[derive(Serialize)]
struct SectionView {
    name: String,
    sidebar: bool,
    pager: bool,
    title: String,
    description: String,
    url: String,
    /// The pages of the section in the depth-first order of its tree, without its folders.
    pages: Vec<PageLink>,
    /// The pages and the folders directly below the index page of the section, each with the
    /// pages below it.
    tree: Vec<PageLink>,
    /// The names a reader needs to see the section: those of its index page.
    #[serde(rename = "if")]
    if_attr: String,
    #[serde(skip)]
    cond: Vec<String>,
    /// The place of the section among the sections of the site, first at 0.
    order: usize,
    /// Whether the index document of the section links its pages, so that its page lists them
    /// already and the template leaves out the list it would draw.
    listed: bool,
}

/// Whether the document `src` is named by `pattern`, an exact path or one with a single `*`.
pub(crate) fn names(pattern: &str, src: &str) -> bool {
    match pattern.split_once('*') {
        None => normalize_outside(pattern) == normalize_outside(src),
        Some((head, tail)) => {
            src.len() >= head.len() + tail.len()
                && src.starts_with(head)
                && src.ends_with(tail)
                && !src[head.len()..src.len() - tail.len()].contains('/')
        }
    }
}

/// Whether the address `url` lies below the address `above`.
fn is_below(url: &str, above: &str) -> bool {
    let above = above.trim_end_matches('/');
    url.len() > above.len() + 1 && url.starts_with(above) && url.as_bytes()[above.len()] == b'/'
}

/// The parent of each page, given as its section and its address.
/// The parent is the page of the same section whose address is the longest one above its address.
/// A page without one is a top page of its section: none.
fn parents(pages: &[(Option<&str>, &str)]) -> Vec<Option<usize>> {
    pages
        .iter()
        .map(|(section, url)| {
            pages
                .iter()
                .enumerate()
                .filter(|(_, (other, above))| other == section && is_below(url, above))
                .max_by_key(|(_, (_, above))| above.trim_end_matches('/').len())
                .map(|(at, _)| at)
        })
        .collect()
}

/// The tree of the pages of a section, kept in the order of the list among siblings.
struct PageTree {
    /// The top pages, each with the pages below it.
    tops: Vec<PageLink>,
    /// The pages in depth-first order, without their children and without the folders.
    flat: Vec<PageLink>,
    /// The addresses of the pages above each page and its own, outer first, by its address.
    trails: HashMap<String, Vec<String>>,
}

/// The tree of `pages`, the pages of one section without its index page.
fn page_tree(pages: &[PageLink]) -> PageTree {
    let keys: Vec<(Option<&str>, &str)> = pages.iter().map(|p| (None, p.url.as_str())).collect();
    let parent = parents(&keys);
    let mut below: Vec<Vec<usize>> = vec![Vec::new(); pages.len()];
    let mut tops = Vec::new();
    for (at, up) in parent.iter().enumerate() {
        match up {
            Some(up) => below[*up].push(at),
            None => tops.push(at),
        }
    }
    fn node(at: usize, below: &[Vec<usize>], pages: &[PageLink]) -> PageLink {
        let mut link = pages[at].clone();
        link.children = below[at].iter().map(|&k| node(k, below, pages)).collect();
        link
    }
    fn walk(at: usize, below: &[Vec<usize>], pages: &[PageLink], flat: &mut Vec<PageLink>) {
        if !pages[at].folder {
            flat.push(pages[at].clone());
        }
        for &k in &below[at] {
            walk(k, below, pages, flat);
        }
    }
    let mut flat = Vec::with_capacity(pages.len());
    for &at in &tops {
        walk(at, &below, pages, &mut flat);
    }
    let trails = (0..pages.len())
        .map(|at| {
            let mut trail = vec![pages[at].url.clone()];
            let mut up = parent[at];
            while let Some(k) = up {
                trail.push(pages[k].url.clone());
                up = parent[k];
            }
            trail.reverse();
            (pages[at].url.clone(), trail)
        })
        .collect();
    PageTree {
        tops: tops.iter().map(|&at| node(at, &below, pages)).collect(),
        flat,
        trails,
    }
}

/// The entry of the list of the pages of a section for a page of its tree.
/// A page stands alone, and a folder holds the entries below it.
fn listed(p: &PageLink) -> embed::Listed {
    embed::Listed {
        url: (!p.folder).then(|| p.url.clone()),
        title: p.title.clone(),
        description: p.description.clone(),
        cond: p.cond.clone(),
        children: if p.folder {
            p.children.iter().map(listed).collect()
        } else {
            Vec::new()
        },
    }
}

#[derive(Serialize)]
struct NavMark {
    name: String,
    url: String,
    current: bool,
}

#[derive(Serialize)]
struct SiteView<'a> {
    /// The code of the language of the pages.
    lang: &'a str,
    /// The path of the whole site, where the assets and the default language are.
    root_path: &'a str,
    title: &'a str,
    description: &'a str,
    base_url: &'a str,
    base_path: &'a str,
    colors_css: String,
    search: bool,
    previews: bool,
    nav: Vec<NavView>,
    sections: BTreeMap<String, SectionView>,
    /// The version being built, absent from a site without versions.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<versions::VersionView>,
}

#[derive(Serialize)]
struct HeadingView {
    level: u8,
    id: String,
    text: String,
    /// Whether the heading names a tab, which a menu of the page leaves out.
    tab: bool,
    /// The names a reader needs to see the heading, space separated.
    #[serde(rename = "if")]
    if_attr: String,
}

/// The path part of an address, without a trailing slash: `/recipes` for `https://x.io/recipes/`.
fn base_path(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let path = rest.find('/').map_or("", |i| &rest[i..]);
    path.trim_end_matches('/').to_string()
}

/// The files that match a pattern with one `*` in its file name, as paths from the root.
fn expand(root: &Path, pattern: &str) -> Result<Vec<String>> {
    let (dir, file) = pattern.rsplit_once('/').unwrap_or((".", pattern));
    let (before, after) = file
        .split_once('*')
        .with_context(|| format!("the pattern '{pattern}' has no *"))?;
    let mut found = Vec::new();
    let entries = fs::read_dir(root.join(dir)).with_context(|| format!("cannot read {dir}"))?;
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name.len() >= before.len() + after.len()
            && name.starts_with(before)
            && name.ends_with(after)
        {
            found.push(normalize(&format!("{dir}/{name}")).unwrap_or(name));
        }
    }
    found.sort();
    Ok(found)
}

fn stem(src: &str) -> String {
    // An address is named by its path, without its query and its fragment.
    let src = src.split(['?', '#']).next().unwrap_or(src);
    let name = src.rsplit('/').next().unwrap_or(src);
    name.rsplit_once('.').map_or(name, |(s, _)| s).to_string()
}

/// The documents the site serves, with the address each one gets.
fn entries(cfg: &Config, root: &Path, base: &str) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    for page in &cfg.page {
        let section = page.section.clone();
        match (&page.src, &page.glob) {
            (Some(src), None) => {
                let url = page.url.clone().unwrap_or_else(|| match &section {
                    Some(s) => format!("/{s}/{}/", stem(src)),
                    None => format!("/{}/", stem(src)),
                });
                out.push(Entry {
                    src: src.clone(),
                    origin: src.clone(),
                    missing: false,
                    format: Format::of(page.format.as_deref(), src)?,
                    title: page.title.clone(),
                    url: format!("{base}{url}"),
                    section,
                    template: page.template.clone(),
                    // The documents of a section come in the order they are written.
                    order: out.len() as i64,
                });
            }
            (None, Some(glob)) => {
                // The documents of a glob come in the order of the folder that holds them.
                let mut found: Vec<String> = expand(root, glob)?
                    .into_iter()
                    .filter(|src| !lang::is_twin(src, &cfg.site.languages))
                    .collect();
                let folder = glob.rsplit_once('/').map_or(".", |(dir, _)| dir);
                let links = dir::linked_in(&root.join(folder));
                found.sort_by_key(|src| {
                    let file = src.rsplit('/').next().unwrap_or(src);
                    links.iter().position(|l| l == file).unwrap_or(usize::MAX)
                });
                for src in found {
                    let name = stem(&src);
                    let url = match &section {
                        Some(s) => format!("{base}/{s}/{name}/"),
                        None => format!("{base}/{name}/"),
                    };
                    if page.title.is_some() {
                        bail!("a title goes with a src, and a glob gives many documents");
                    }
                    out.push(Entry {
                        format: Format::of(page.format.as_deref(), &src)?,
                        title: None,
                        origin: src.clone(),
                        missing: false,
                        src,
                        url,
                        section: section.clone(),
                        template: page.template.clone(),
                        order: out.len() as i64,
                    });
                }
            }
            _ => bail!("a [[page]] needs a src or a glob, and not both"),
        }
    }
    for section in &cfg.section {
        let Some(src) = &section.index else {
            continue;
        };
        let url = section
            .url
            .clone()
            .unwrap_or_else(|| format!("/{}/", section.name));
        out.push(Entry {
            src: src.clone(),
            origin: src.clone(),
            missing: false,
            format: Format::of(None, src)?,
            title: None,
            url: format!("{base}{url}"),
            section: Some(section.name.clone()),
            template: section.template.clone(),
            order: -1,
        });
    }
    let mut seen: HashMap<&str, &str> = HashMap::new();
    for entry in &out {
        if let Some(other) = seen.insert(&entry.url, &entry.src) {
            bail!(
                "{other} and {} have the same address {}: give one a url",
                entry.src,
                entry.url
            );
        }
    }
    Ok(out)
}

/// The check of a site that no document of `dkt lint` has: a link to a file that the site does not serve.
pub(crate) const UNSERVED: &str = "link-unserved";

fn rule(name: &str) -> Result<Rule> {
    Rule::from_str(name, true).map_err(|_| anyhow!("unknown lint rule '{name}'"))
}

/// Runs the check of `dkt lint` over the documents and returns what it found.
fn check(cfg: &Config, root: &Path, documents: &[(&Entry, &str)]) -> Result<Vec<String>> {
    let mut enabled: HashSet<Rule> = DEFAULT_RULES.into_iter().collect();
    for name in &cfg.lint.enable {
        enabled.insert(rule(name)?);
    }
    for name in cfg.lint.disable.iter().filter(|n| *n != UNSERVED) {
        enabled.remove(&rule(name)?);
    }
    let mut palette = Vec::new();
    if enabled.contains(&Rule::ColorsContrast) {
        palette = low_contrast(cfg, root)?;
    }
    let stale_after = cfg
        .lint
        .stale_after
        .filter(|_| !cfg.lint.disable.iter().any(|n| n == Rule::PageStale.name()));
    let today = crate::date::today();
    let found =
        parallel::map(documents, |(entry, text)| {
            let path = root.join(&entry.src);
            let mut lines: Vec<String> = rules::check(&path, text, &enabled, LINE_LENGTH)
                .into_iter()
                .map(|finding| finding.render(&entry.src))
                .collect();
            if let Some(days) = stale_after {
                lines.extend(fresh::stale(text, i64::from(days), today).into_iter().map(
                    |(line, why)| format!("{}:{line}:1: {}: {why}", entry.src, Rule::PageStale),
                ));
            }
            lines
        });
    let mut all: Vec<String> = found.into_iter().flatten().collect();
    all.extend(palette);
    Ok(all)
}

/// The style sheets of the theme of a site, which give the colours the site does not set.
fn theme_css(cfg: &Config, root: &Path) -> Result<String> {
    let (dir, builtin) = resolve_theme(root, cfg.site.theme.as_deref())?;
    let mut css = String::new();
    if let Some(builtin) = builtin {
        for (path, text) in builtin.static_files() {
            if path.ends_with(".css") {
                css.push_str(text);
            }
        }
    }
    if let Some(dir) = dir
        && let Ok(entries) = fs::read_dir(dir.join("static"))
    {
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|e| e == "css")
                && let Ok(text) = fs::read_to_string(entry.path())
            {
                css.push_str(&text);
            }
        }
    }
    Ok(css)
}

/// The findings about the colours that a site sets.
fn low_contrast(cfg: &Config, root: &Path) -> Result<Vec<String>> {
    if cfg.colors.light.is_empty() && cfg.colors.dark.is_empty() {
        return Ok(Vec::new());
    }
    let (light, dark) = contrast::defaults(&theme_css(cfg, root)?);
    let mut out = contrast::low("light", &cfg.colors.light, &light);
    out.extend(contrast::low("dark", &cfg.colors.dark, &dark));
    Ok(out
        .into_iter()
        .map(|why| format!("[colors]: {}: {why}", Rule::ColorsContrast))
        .collect())
}

/// The theme a site names, or the default one when it names none: a directory with `templates` or `static` next to the properties file,
/// or else a built-in theme. A directory that has neither, such as the `docs` of a project, is
/// not a theme.
fn resolve_theme(
    root: &Path,
    name: Option<&Path>,
) -> Result<(Option<PathBuf>, Option<&'static crate::theme::Builtin>)> {
    let Some(name) = name else {
        return Ok((None, crate::theme::builtin(crate::theme::DEFAULT)));
    };
    let dir = root.join(name);
    if dir.join("templates").is_dir() || dir.join("static").is_dir() {
        return Ok((Some(dir), None));
    }
    if let Some(builtin) = name.to_str().and_then(crate::theme::builtin) {
        return Ok((None, Some(builtin)));
    }
    bail!(
        "the theme {} is neither a directory nor one of the built-in themes: {}",
        name.display(),
        crate::theme::names().join(", ")
    )
}

/// Writes `text` to `path`, making the directories above it.
fn write_file(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("cannot write {}", path.display()))
}

/// Copies the files of `from` that none of the patterns leaves out, and that `skip` does not name
/// by their path below `from`.
fn copy_dir_excluding(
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
            let path = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            let is_dir = entry.file_type()?.is_dir();
            if exclude::matches_any(exclude, &path, is_dir) {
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

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Empties the output directory, but only one this module made.
///
/// A site build marks its directory with a file of its own.
/// An embed build writes no name that starts with `.`, and its manifest marks the directory.
fn prepare_out(out: &Path, embed: bool) -> Result<()> {
    if out.exists() {
        let empty = fs::read_dir(out)?.next().is_none();
        if !empty && !out.join(MARKER).exists() && !embed::is_output(out) {
            bail!(
                "{} is not empty and was not made by dkt site, so it is not cleared",
                out.display()
            );
        }
        fs::remove_dir_all(out)?;
    }
    fs::create_dir_all(out)?;
    if !embed {
        fs::write(out.join(MARKER), "")?;
    }
    Ok(())
}

fn write_page(out: &Path, base: &str, url: &str, html: &str) -> Result<()> {
    let rel = url.strip_prefix(base).unwrap_or(url).trim_matches('/');
    let dir = if rel.is_empty() {
        out.to_path_buf()
    } else {
        out.join(rel)
    };
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("index.html"),
        crate::theme::with_widgets(html, base),
    )?;
    Ok(())
}

/// What the text and the annotations make of a document, before the links are known.
struct Meta {
    title: String,
    nav_title: String,
    description: String,
    order: i64,
    hidden: bool,
    /// Whether the document is a folder, which has no page of its own.
    folder: bool,
    template: Option<String>,
    data: BTreeMap<String, String>,
}

fn meta(entry: &Entry, page: &Page) -> Meta {
    let title = page.title.clone().unwrap_or_else(|| stem(&entry.src));
    Meta {
        nav_title: page.nav_title.clone().unwrap_or_else(|| title.clone()),
        description: page.description.clone().unwrap_or_default(),
        order: entry.order,
        hidden: page.hidden,
        folder: page.folder,
        template: page.template.clone(),
        data: page.data.clone(),
        title,
    }
}

/// The data that the index documents above `src` give, the nearest one winning.
fn inherited_data(
    folders: &HashMap<String, BTreeMap<String, String>>,
    src: &str,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut dir = Path::new(src).parent();
    while let Some(d) = dir {
        if let Some(data) = folders.get(d.to_string_lossy().as_ref()) {
            for (key, value) in data {
                out.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
        dir = d.parent();
    }
    out
}

/// The data of the site with the keys that a page gives, written as `a.b` for the key `b` of the table `a`.
fn with_page_data(base: &toml::Table, page: &BTreeMap<String, String>) -> Value {
    minijinja::Value::from(minijinja::value::Serde(&page_data_table(base, page)))
}

/// The table of the data of the site with the keys that a page gives, as [`with_page_data`] reads them.
fn page_data_table(base: &toml::Table, page: &BTreeMap<String, String>) -> toml::Table {
    let mut data = base.clone();
    for (key, value) in page {
        let mut table = &mut data;
        let mut parts = key.split('.').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                table.insert(part.to_string(), toml::Value::String(value.clone()));
            } else {
                let entry = table
                    .entry(part.to_string())
                    .or_insert_with(|| toml::Value::Table(toml::Table::new()));
                if !entry.is_table() {
                    *entry = toml::Value::Table(toml::Table::new());
                }
                table = entry.as_table_mut().expect("a table");
            }
        }
    }
    data
}

/// The template that the nearest folder with an index document names, for a document in it or below.
fn inherited<'a>(templates: &'a HashMap<String, String>, src: &str) -> Option<&'a str> {
    let mut dir = Path::new(src).parent();
    while let Some(d) = dir {
        if let Some(template) = templates.get(d.to_string_lossy().as_ref()) {
            return Some(template);
        }
        dir = d.parent();
    }
    None
}

/// The anchors of the headings of a page, each once, in the order of the page.
/// A heading inside a conditional block is left out.
fn ids(headings: &[crate::page::Heading]) -> Vec<String> {
    let mut seen = HashSet::new();
    headings
        .iter()
        .filter(|h| h.cond.is_empty() && !h.id.is_empty() && seen.insert(h.id.as_str()))
        .map(|h| h.id.clone())
        .collect()
}

fn headings(page: &Page, cond: &[String]) -> Vec<HeadingView> {
    page.headings
        .iter()
        .map(|h| HeadingView {
            level: h.level,
            id: h.id.clone(),
            text: h.text.clone(),
            tab: h.tab,
            if_attr: gate::attr(&crate::conditions::joined([cond, h.cond.as_slice()])),
        })
        .collect()
}

/// Stops on a folder that the document `src` cannot be, read from `markdown`.
/// `origin` is the document in the default language, whose place in the tree of folders counts.
/// A folder is the index document of the folder of a section or of a folder below it.
/// A folder holds nothing besides its title and its annotations, since no page shows it.
fn check_folder(cfg: &Config, origin: &str, src: &str, markdown: &str) -> Result<()> {
    let dirs = cfg.section.iter().filter_map(|s| s.dir.as_deref());
    if !dir::is_folder_index(dirs, origin) {
        bail!(
            "{src}: only the index.md of the folder of a section, or of a folder below it, can be a folder"
        );
    }
    if !page::only_title_and_links(markdown) {
        bail!(
            "{src}: a folder shows only its title and the links that order it, and this one holds more: move the rest to a page below it"
        );
    }
    Ok(())
}

/// Stops on a key that a table of the properties does not have, naming the keys it has.
pub(crate) fn refuse_unknown(
    table: &toml::Table,
    name: &str,
    keys: &[&str],
    config: &Path,
) -> Result<()> {
    for key in table.keys() {
        if !keys.contains(&key.as_str()) {
            let near = keys
                .iter()
                .find(|k| k.starts_with(key.as_str()) || key.starts_with(*k))
                .map(|k| format!(", did you mean `{k}`?"))
                .unwrap_or_default();
            bail!(
                "{}: {name} has no key `{key}`{near} Its keys are {}",
                config.display(),
                keys.iter()
                    .map(|k| format!("`{k}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    Ok(())
}

/// Stops on a key that `[site]`, a `[[section]]` or a `[[page]]` does not have.
/// A properties file of an earlier version that still gives `repo` or `branch` is refused with
/// what replaces them.
fn refuse_unknown_keys(text: &str, config: &Path) -> Result<()> {
    let Ok(table) = text.parse::<toml::Table>() else {
        return Ok(());
    };
    if let Some(site) = table.get("site").and_then(|s| s.as_table()) {
        for key in ["repo", "branch"] {
            if site.contains_key(key) {
                bail!(
                    "{}: `{key}` is no longer an option of [site]: give the address of the repository as `repo` in [data], and write a link to a file that the site does not serve as a full address",
                    config.display()
                );
            }
        }
        refuse_unknown(site, "[site]", &SITE_KEYS, config)?;
    }
    for (list, name, keys) in [
        ("section", "[[section]]", &SECTION_KEYS[..]),
        ("page", "[[page]]", &PAGE_KEYS[..]),
    ] {
        for entry in table
            .get(list)
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(toml::Value::as_table)
        {
            refuse_unknown(entry, name, keys, config)?;
        }
    }
    Ok(())
}

/// The keys of each `[[section]]`.
const SECTION_KEYS: [&str; 9] = [
    "name",
    "url",
    "title",
    "description",
    "index",
    "template",
    "sidebar",
    "pager",
    "dir",
];

/// The keys of each `[[page]]`.
const PAGE_KEYS: [&str; 7] = [
    "src", "glob", "url", "section", "title", "format", "template",
];

/// The keys of `[site]`, so that a key written wrong stops the build instead of being dropped.
const SITE_KEYS: [&str; 13] = [
    "title",
    "description",
    "base_url",
    "templates",
    "static",
    "theme",
    "search",
    "previews",
    "llms",
    "versions",
    "latest",
    "languages",
    "dir",
];

/// A document of the site, as an export reads it.
pub struct Source {
    /// The path of the document from the properties file, or its address.
    pub src: String,
    pub section: Option<String>,
    /// The document of the page it sits under, none for a top page of its section.
    pub parent: Option<String>,
    pub title: String,
    pub description: String,
    /// The place among its siblings, lower first.
    pub order: i64,
    /// The Markdown, without the blocks that the render does not admit.
    pub markdown: String,
    /// The names of the conditions of the page, its own then those of the folders above it.
    pub cond: Vec<String>,
    /// The labels that the `page` annotations of the document name.
    pub labels: Vec<String>,
    /// The width that the `page` annotations of the document name, the last one when several do.
    pub width: Option<String>,
    /// The data of the page: `[data]`, then the data of the index documents above it, then its own.
    pub data: toml::Table,
    /// Whether the document is a folder: a title and the pages below it, with no body.
    pub folder: bool,
}

/// A section of the site, as an export reads it.
pub struct SectionInfo {
    pub name: String,
    pub title: String,
    pub description: String,
    /// The names of the conditions of its index document.
    pub cond: Vec<String>,
    /// The document that is its index page, as the `src` of a [`Source`].
    pub index: Option<String>,
}

/// What an export reads of a site: its title, its sections and its documents.
pub struct Layout {
    pub title: String,
    pub sections: Vec<SectionInfo>,
    pub sources: Vec<Source>,
    /// The code of the default language of the site.
    pub language: String,
}

/// The properties of a site, with their includes, their data, their trees and their folders read,
/// and the folder of the properties file.
pub(crate) fn read_config(config: &Path, sources: &[String]) -> Result<(Config, PathBuf)> {
    let text =
        fs::read_to_string(config).with_context(|| format!("cannot read {}", config.display()))?;
    let text = include::expand(text, config)?;
    let text = data::expand(text, config)?;
    let text = sources::resolve(&text, config, sources)?;
    let text = dir::expand(text, config)?;
    refuse_unknown_keys(&text, config)?;
    let cfg: Config = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))?;
    let root = config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    Ok((cfg, root))
}

/// The documents of a site in each of its languages, with their Markdown before their files are
/// read: each document in the default language, then each twin in another language.
/// A document at an address has no folder for clips, and is left out.
pub(crate) fn documents(
    config: &Path,
) -> Result<(Config, PathBuf, Vec<crate::narration::clips::Document>)> {
    let (cfg, root) = read_config(config, &[])?;
    let default = cfg
        .site
        .languages
        .first()
        .map_or(lang::DEFAULT, String::as_str)
        .to_string();
    let mut found = entries(&cfg, &root, "")?;
    if let Some(home) = home_entry(&cfg, "")? {
        found.insert(0, home);
    }
    found.retain(|e| !crate::fetch::is_url(&e.src));
    let mut seen = HashSet::new();
    found.retain(|e| seen.insert(e.src.clone()));
    let mut out = Vec::new();
    for entry in &found {
        out.push(crate::narration::clips::Document {
            src: entry.src.clone(),
            origin: entry.origin.clone(),
            language: default.clone(),
            twin: false,
            markdown: source_markdown(&root, entry)?,
        });
    }
    for code in lang::others(&cfg.site.languages) {
        for entry in &found {
            let mut twin = entry.clone();
            into_language(&mut twin, &root, code);
            if twin.missing {
                continue;
            }
            out.push(crate::narration::clips::Document {
                markdown: source_markdown(&root, &twin)?,
                src: twin.src,
                origin: twin.origin,
                language: code.clone(),
                twin: true,
            });
        }
    }
    Ok((cfg, root, out))
}

/// The documents of the site that a reader sees, in the order of the site.
/// A page or a block that the render does not admit is left out.
pub fn layout(config: &Path, render: Option<&str>) -> Result<Layout> {
    let text =
        fs::read_to_string(config).with_context(|| format!("cannot read {}", config.display()))?;
    let text = include::expand(text, config)?;
    let text = data::expand(text, config)?;
    let text = sources::resolve(&text, config, &[])?;
    let text = dir::expand(text, config)?;
    refuse_unknown_keys(&text, config)?;
    let cfg: Config = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", config.display()))?;
    let root = config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let gate = gate::Gate::new(&cfg, &root, render)?;
    let mut found = entries(&cfg, &root, "")?;
    if let Some(home) = home_entry(&cfg, "")? {
        found.insert(0, home);
    }
    let mut sources = Vec::new();
    // The data that each page gives itself, by its source.
    let mut own_data: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    // The data that the index document of a folder gives, by the folder.
    let mut folder_data: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    // The address of each document that is kept, by its source.
    let mut urls: HashMap<String, String> = HashMap::new();
    // The conditions of each document that is kept.
    let mut index_conds: HashMap<String, Vec<String>> = HashMap::new();
    // The documents removed at build, whose section goes with its index.
    let mut removed_indexes: HashSet<String> = HashSet::new();
    for entry in &found {
        let raw = source_markdown(&root, entry)?;
        let scan = gate.scan(&entry.src, &raw)?;
        let cond = gate.page(&entry.origin, &scan)?;
        if !gate.admit.admits(&cond) {
            removed_indexes.insert(entry.src.clone());
            continue;
        }
        index_conds.insert(entry.src.clone(), cond.clone());
        let (kept, _) = crate::conditions::keep(&raw, &scan, &gate.admit);
        let markdown = expand_document(&root, entry, kept, None, None)?;
        let page = page::render(&markdown, None);
        let meta = meta(entry, &page);
        if meta.folder {
            check_folder(&cfg, &entry.origin, &entry.src, &markdown)?;
        }
        if meta.hidden {
            continue;
        }
        urls.insert(entry.src.clone(), entry.url.clone());
        let path = Path::new(&entry.src);
        if path.file_name().is_some_and(|n| {
            matches!(
                n.to_string_lossy().to_lowercase().as_str(),
                "index.md" | "readme.md"
            )
        }) {
            let folder = path.parent().map(|d| d.to_string_lossy().into_owned());
            folder_data.insert(folder.unwrap_or_default(), page.data.clone());
        }
        own_data.insert(entry.src.clone(), page.data.clone());
        sources.push(Source {
            data: toml::Table::new(),
            labels: page.labels,
            width: page.width,
            src: entry.src.clone(),
            section: entry.section.clone(),
            parent: None,
            title: meta.title,
            description: meta.description,
            order: meta.order,
            markdown,
            cond,
            folder: meta.folder,
        });
    }
    for source in &mut sources {
        let mut data = inherited_data(&folder_data, &source.src);
        data.extend(own_data.remove(&source.src).unwrap_or_default());
        source.data = page_data_table(&cfg.data, &data);
    }
    sources.sort_by(|a, b| (a.order, &a.title).cmp(&(b.order, &b.title)));
    // The index document of a section is the page of its section, which is no parent.
    let indexes: HashSet<&str> = cfg
        .section
        .iter()
        .filter_map(|s| s.index.as_deref())
        .collect();
    let placed: Vec<usize> = (0..sources.len())
        .filter(|&at| sources[at].section.is_some() && !indexes.contains(sources[at].src.as_str()))
        .collect();
    let keys: Vec<(Option<&str>, &str)> = placed
        .iter()
        .map(|&at| {
            (
                sources[at].section.as_deref(),
                urls[&sources[at].src].as_str(),
            )
        })
        .collect();
    let found: Vec<Option<String>> = parents(&keys)
        .into_iter()
        .map(|up| up.map(|k| sources[placed[k]].src.clone()))
        .collect();
    for (&at, parent) in placed.iter().zip(found) {
        sources[at].parent = parent;
    }
    Ok(Layout {
        title: cfg.site.title.clone(),
        sections: cfg
            .section
            .iter()
            .filter(|s| {
                s.index
                    .as_ref()
                    .is_none_or(|src| !removed_indexes.contains(src))
            })
            .map(|s| SectionInfo {
                name: s.name.clone(),
                title: s.title.clone().unwrap_or_else(|| s.name.clone()),
                description: s.description.clone(),
                cond: s
                    .index
                    .as_ref()
                    .and_then(|src| index_conds.get(src))
                    .cloned()
                    .unwrap_or_default(),
                index: s.index.clone(),
            })
            .collect(),
        sources,
        language: cfg
            .site
            .languages
            .first()
            .map_or(lang::DEFAULT, String::as_str)
            .to_string(),
    })
}

/// The build of a language other than the default one, which the build of the default one runs.
struct Other<'a> {
    code: &'a str,
    /// The output directory of the default language.
    out: &'a Path,
    /// The base address of the default language.
    base_url: &'a str,
}

/// A link of the switch of languages: the same page in a language.
#[derive(Serialize)]
struct LanguageLink {
    code: String,
    name: String,
    url: String,
    current: bool,
    /// Whether the page has no twin in that language.
    missing: bool,
}

/// Points an entry at the twin of its document in `code`, or marks it as missing there.
fn into_language(entry: &mut Entry, root: &Path, code: &str) {
    let twin = lang::twin_name(&entry.origin, code);
    if root.join(&twin).is_file() {
        entry.src = twin;
    } else {
        entry.missing = true;
    }
}

/// The page with a `link rel="alternate"` in its head for each language.
fn with_alternates(html: &str, links: &[LanguageLink]) -> String {
    if links.is_empty() {
        return html.to_string();
    }
    let mut head = String::new();
    for link in links {
        head.push_str(&format!(
            "<link rel=\"alternate\" hreflang=\"{}\" href=\"{}\">\n",
            link.code, link.url
        ));
    }
    let mut out = html.to_string();
    let at = out.find("</head>").unwrap_or(0);
    out.insert_str(at, &head);
    out
}

/// The path of the same page in each other language, below the base path of the default language.
fn alternate_paths(links: &[LanguageLink], root_base: &str) -> BTreeMap<String, String> {
    links
        .iter()
        .filter(|l| !l.current)
        .map(|l| {
            let path = l.url.strip_prefix(root_base).unwrap_or(&l.url);
            (l.code.clone(), path.to_string())
        })
        .collect()
}

/// The menu of an embed build: the entries of `nav` in their order, a section with the tree of its
/// pages as children, then the sections that no entry names.
/// The addresses are paths below the base path of the site.
/// `kept` tells the entries of `nav` that stay, and `conds` gives the names that a page needs.
fn embed_nav(
    cfg: &Config,
    sections: &BTreeMap<String, SectionView>,
    base: &str,
    kept: &dyn Fn(&config::Nav) -> bool,
    conds: &HashMap<String, Vec<String>>,
) -> Vec<embed::NavEntry> {
    fn page(p: &PageLink, base: &str) -> embed::NavEntry {
        embed::NavEntry {
            title: p.nav_title.clone(),
            url: (!p.folder).then(|| embed::page_path(base, &p.url)),
            children: p.children.iter().map(|c| page(c, base)).collect(),
            cond: p.cond.clone(),
        }
    }
    let section = |view: &SectionView, title: &str| embed::NavEntry {
        title: title.to_string(),
        url: Some(embed::page_path(base, &view.url)),
        children: view.tree.iter().map(|p| page(p, base)).collect(),
        cond: view.cond.clone(),
    };
    let mut named = HashSet::new();
    let mut out = Vec::new();
    for n in cfg.nav.iter().filter(|n| kept(n)) {
        match n.section.as_ref().and_then(|s| sections.get(s)) {
            Some(view) => {
                named.insert(view.name.clone());
                out.push(section(view, &n.name));
            }
            None => out.push(embed::NavEntry {
                title: n.name.clone(),
                url: Some(n.url.clone()),
                children: Vec::new(),
                cond: conds
                    .get(&format!("{base}{}", n.url))
                    .cloned()
                    .unwrap_or_default(),
            }),
        }
    }
    for s in &cfg.section {
        if let Some(view) = sections.get(&s.name).filter(|v| !named.contains(&v.name)) {
            out.push(section(view, &view.title));
        }
    }
    out
}

/// Writes the style and the scripts of an embed build, then the static files of the site and its assets.
///
/// `dkt.css` joins the style of the theme and of the content inside the cascade layer `dkt`, with the
/// rules of the style elements that dkt writes into a page, which a fragment leaves out.
/// The style of the scenes and of the sound stays apart, in the same layer, for the pages that load it.
/// A file of the `static` folder of the site with the name of one of them replaces it.
/// A file that `left` names, by its path below the output, is not copied.
fn write_embed_statics(
    out: &Path,
    root: &Path,
    cfg: &Config,
    assets: bool,
    left: &HashSet<String>,
) -> Result<()> {
    let own = |name: &str| -> Option<String> {
        let dir = cfg.site.static_dir.as_ref()?;
        fs::read_to_string(root.join(dir).join(name)).ok()
    };
    let text = |name: &str| -> String {
        own(name).unwrap_or_else(|| {
            crate::theme::widget_file(name)
                .or_else(|| {
                    crate::theme::builtin(crate::theme::EMBED)
                        .and_then(|t| t.static_files().find(|(p, _)| *p == name).map(|(_, t)| t))
                })
                .unwrap_or_default()
                .to_string()
        })
    };
    if let Some(dir) = &cfg.site.static_dir {
        embed::copy_dir(&root.join(dir), out, &[], &|rel| left.contains(rel))?;
    }
    if assets {
        for asset in &cfg.asset {
            let to = asset.url.trim_matches('/');
            embed::copy_dir(
                &root.join(&asset.src),
                &out.join(to),
                &asset.exclude,
                &|rel| left.contains(&format!("{to}/{rel}")),
            )?;
        }
    }
    let mut sheets: Vec<String> = crate::theme::EMBED_CSS.iter().map(|n| text(n)).collect();
    sheets.push(embed::known_css());
    let sheets: Vec<&str> = sheets.iter().map(String::as_str).collect();
    let css = format!("{}{}", embed::LAYERS, crate::theme::layered(&sheets));
    write_file(&out.join("dkt.css"), &css)?;
    for name in crate::theme::EMBED_LATER_CSS {
        let css = format!("{}{}", embed::LAYERS, crate::theme::layered(&[&text(name)]));
        write_file(&out.join(name), &css)?;
    }
    for name in crate::theme::EMBED_SCRIPTS {
        write_file(&out.join(name), &text(name))?;
    }
    // The files of the content alone, which `dkt.css` already holds, are not written apart.
    for name in crate::theme::EMBED_CSS {
        let _ = fs::remove_file(out.join(name));
    }
    Ok(())
}

/// Builds the site described by the properties file and returns what it wrote.
pub fn build(opts: &Options) -> Result<Report> {
    build_in(opts, None)
}

/// Builds the default language of the site, then each other one below its code, or the language
/// that `other` names.
fn build_in(opts: &Options, other: Option<&Other>) -> Result<Report> {
    // The readers of files take the twins of the language until the build ends.
    let _current = other.map(|o| lang::enter(o.code));
    let text = fs::read_to_string(&opts.config)
        .with_context(|| format!("cannot read {}", opts.config.display()))?;
    let text = include::expand(text, &opts.config)?;
    let text = data::expand(text, &opts.config)?;
    let text = sources::resolve(&text, &opts.config, &opts.sources)?;
    let text = dir::expand(text, &opts.config)?;
    refuse_unknown_keys(&text, &opts.config)?;
    let cfg: Config = toml::from_str(&text)
        .with_context(|| format!("cannot read the properties in {}", opts.config.display()))?;
    let toc = crate::toc::TocOptions::of(&crate::project::read(&opts.config)?.toc);
    let root = opts
        .config
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let codes = cfg.site.languages.clone();
    let gate = gate::Gate::new(&cfg, &root, opts.render.as_deref())?;
    // The theme `embed` writes fragments and a manifest instead of pages.
    let embed = resolve_theme(&root, cfg.site.theme.as_deref())?
        .1
        .is_some_and(|b| b.name == crate::theme::EMBED);
    if embed && opts.docs_version.is_some() {
        bail!(
            "the theme embed builds no version: build each version of the documentation with its own base_url"
        );
    }
    if embed && !opts.only.is_empty() {
        bail!("--only does not go with the theme embed, whose manifest lists the whole site");
    }
    let code: &str = match other {
        Some(o) => o.code,
        None => codes.first().map_or(lang::DEFAULT, String::as_str),
    };
    let base_url = match other {
        Some(o) => format!("{}/{}", o.base_url.trim_end_matches('/'), o.code),
        None => opts
            .base_url
            .clone()
            .unwrap_or_else(|| cfg.site.base_url.clone()),
    };
    let scope = Scope::parse(&opts.only)?;
    let refreshing = scope.versions;
    if scope.versions {
        if opts.docs_version.is_some() {
            bail!(
                "--docs-version builds a version and --only versions refreshes the root: run one, then the other"
            );
        }
        let count = versions::refresh(&cfg, &opts.out, &base_url)?;
        if cfg.home.is_none() {
            return Ok(Report {
                pages: 0,
                dir: opts.out.clone(),
                versions: Some(count),
                missing: Vec::new(),
                narration: Vec::new(),
            });
        }
    }
    // The root of a set of versions is the home page of the site, which lists the versions.
    let root_list = if scope.versions {
        versions::root_links(&cfg, &base_url)
    } else {
        Vec::new()
    };
    let scope = if scope.versions {
        Scope::parse(&["home".to_string(), "static".to_string()])?
    } else {
        scope
    };
    let root_mode = !root_list.is_empty();
    // A version is built whole into its directory under the output directory, with its own base.
    let mut version = match &opts.docs_version {
        _ if other.is_some() => None,
        Some(name) if scope.partial() => {
            bail!("--only does not go with --docs-version '{name}': a version is built whole")
        }
        Some(name) => Some(versions::Build::prepare(&cfg, &opts.out, name, &base_url)?),
        None => None,
    };
    let base_url = version.as_ref().map_or(base_url, |v| v.base_url());
    let base = base_path(&base_url);
    // The assets and the default language are at the root of the site, the other languages below it.
    let root_base = other.map_or_else(|| base.clone(), |o| base_path(o.base_url));

    let mut entries = if root_mode {
        Vec::new()
    } else {
        entries(&cfg, &root, &base)?
    };
    for name in &scope.sections {
        if !cfg.section.iter().any(|s| &s.name == name) {
            bail!("the site has no section '{name}'");
        }
    }
    for src in &scope.pages {
        if !entries.iter().any(|e| &e.src == src) {
            bail!("the site has no page from '{src}'");
        }
    }
    if let Some(o) = other {
        for entry in &mut entries {
            into_language(entry, &root, o.code);
        }
    }
    // The asset directories, which serve the audio files that a document names.
    let asset_dirs = |cfg: &Config| -> Vec<Served> {
        cfg.asset
            .iter()
            .map(|a| Served {
                src: a.src.trim_matches('/').to_string(),
                url: format!("{root_base}{}", a.url),
                exclude: a.exclude.clone(),
                dir: root.join(&a.src),
            })
            .collect()
    };
    // The files that the documents cite, served alone at their path from the folder of the site.
    let documents: HashSet<String> = entries
        .iter()
        .flat_map(|e| [normalize_outside(&e.src), normalize_outside(&e.origin)])
        .chain(
            cfg.home
                .iter()
                .filter_map(|h| h.src.as_deref())
                .map(normalize_outside),
        )
        .collect();
    let cited = Arc::new(cited::Cited::new(
        &root,
        cfg.site.dir.as_deref().unwrap_or_default(),
        &root_base,
        documents,
    ));
    let sound_links =
        LinkMap::new(&root, HashMap::new(), asset_dirs(&cfg), Vec::new()).with_cited(cited.clone());
    let clip_ext = cfg.narration.format.name();
    // The clips that the pages play, each with the address that serves it beside its page.
    let clip_copies: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());
    // The address of the clip `id` of a page, ending in the version of its file, or none without a file.
    let clip_of = |entry: &Entry, id: &str| -> Option<String> {
        if crate::fetch::is_url(&entry.src) {
            return None;
        }
        let twin = (entry.src != entry.origin).then_some(code);
        let rel = crate::narration::clips::clip_path(&entry.origin, id, twin, clip_ext);
        let from = root.join(&rel);
        let version = crate::narration::text::version(&from).ok()?;
        let name = rel.rsplit('/').next().unwrap_or(&rel);
        let dir = if entry.url.ends_with('/') {
            entry.url.clone()
        } else {
            format!("{}/", entry.url)
        };
        let to = format!("{dir}narration/{name}");
        clip_copies
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((from, to.clone()));
        Some(format!("{to}?v={version}"))
    };
    // The conditions of every document are read, also outside the scope, so that a link to a page
    // knows whether it is removed or shown to some readers only.
    // A document outside the scope is read when it is a file that is there.
    let raws = parallel::map(&entries, |entry| -> Result<Raw> {
        let readable = !crate::fetch::is_url(&entry.src) && root.join(&entry.src).is_file();
        if !scope.covers(entry) && !readable {
            return Ok(None);
        }
        let md = source_markdown(&root, entry)?;
        let scan = gate.scan(&entry.src, &md)?;
        Ok(Some((md, scan)))
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    let conds = entries
        .iter()
        .zip(&raws)
        .map(|(entry, raw)| match raw {
            Some((_, scan)) => gate.page(&entry.origin, scan),
            None => gate.sections(&entry.origin),
        })
        .collect::<Result<Vec<Vec<String>>>>()?;
    // Each document is read and converted once, without the blocks the render does not admit,
    // and the three passes below share the result.
    // A page that the render does not admit is not read further, and what it holds is left.
    let jobs: Vec<(&Entry, &Raw, &Vec<String>)> = entries
        .iter()
        .zip(&raws)
        .zip(&conds)
        .map(|((e, r), c)| (e, r, c))
        .collect();
    let read = parallel::map(
        &jobs,
        |(entry, raw, cond)| -> Result<(Option<String>, String)> {
            let Some((md, scan)) = raw.as_ref().filter(|_| scope.covers(entry)) else {
                return Ok((None, String::new()));
            };
            if !gate.admit.admits(cond) {
                return Ok((None, md.clone()));
            }
            let (kept, left) = crate::conditions::keep(md, scan, &gate.admit);
            let hook = |id: &str| clip_of(entry, id);
            let md = expand_document(&root, entry, kept, Some(&sound_links), Some(&hook))?;
            Ok((Some(md), left))
        },
    )
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    drop(jobs);
    let (documents, mut left_md): (Vec<Option<String>>, Vec<String>) = read.into_iter().unzip();
    let removed_pages: HashSet<String> = entries
        .iter()
        .zip(&conds)
        .filter(|(_, c)| !gate.admit.admits(c))
        .flat_map(|(e, _)| [normalize_outside(&e.src), normalize_outside(&e.origin)])
        .collect();
    let home_doc = home_entry(&cfg, &base)?
        .filter(|_| scope.builds_home())
        .map(|mut entry| {
            if let Some(o) = other {
                into_language(&mut entry, &root, o.code);
            }
            entry
        });
    // The home page with conditions that the render does not admit shows no document.
    let mut home_cond: Vec<String> = Vec::new();
    let mut home_left = String::new();
    let home_md = match &home_doc {
        Some(entry) => {
            let md = source_markdown(&root, entry)?;
            let scan = gate.scan(&entry.src, &md)?;
            home_cond = gate.page(&entry.origin, &scan)?;
            if gate.admit.admits(&home_cond) {
                let (kept, left) = crate::conditions::keep(&md, &scan, &gate.admit);
                home_left = left;
                let hook = |id: &str| clip_of(entry, id);
                Some(expand_document(
                    &root,
                    entry,
                    kept,
                    Some(&sound_links),
                    Some(&hook),
                )?)
            } else {
                home_left = md;
                home_cond.clear();
                None
            }
        }
        None => None,
    };
    // What the narration rules report of the pages of the build, each page once in its language.
    let narration_lock = crate::narration::lock::Lock::read(&root)?;
    let voiced: Vec<&Entry> = entries
        .iter()
        .filter(|e| scope.covers(e))
        .chain(home_doc.iter())
        .filter(|e| !e.missing && !crate::fetch::is_url(&e.src))
        .collect();
    let mut narration: Vec<(Rule, String)> = parallel::map(&voiced, |entry| {
        // A document that never writes `narration` names no clip that dkt records.
        if !fs::read_to_string(root.join(&entry.src)).is_ok_and(|t| t.contains("narration")) {
            return Ok(Vec::new());
        }
        let doc = crate::narration::clips::Document {
            src: entry.src.clone(),
            origin: entry.origin.clone(),
            language: code.to_string(),
            twin: entry.src != entry.origin,
            markdown: source_markdown(&root, entry)?,
        };
        let clips =
            crate::narration::clips::of_document(&root, &cfg.narration, &narration_lock, &doc);
        Ok(crate::narration::clips::findings(&clips, true)
            .into_iter()
            .filter(|(rule, _)| !cfg.lint.disable.iter().any(|n| n == rule.name()))
            .map(|(rule, why)| (rule, format!("{}: {why}", entry.src)))
            .collect::<Vec<_>>())
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?
    .into_iter()
    .flatten()
    .collect();
    if opts.lint {
        let stops: Vec<String> = narration
            .iter()
            .filter(|(rule, _)| cfg.lint.enable.iter().any(|n| n == rule.name()))
            .map(|(rule, why)| format!("{rule}: {why}"))
            .collect();
        if !stops.is_empty() {
            bail!(
                "the narration does not pass the check:\n{}",
                stops.join("\n")
            );
        }
    }
    if opts.lint {
        let mut checked: Vec<(&Entry, &str)> = entries
            .iter()
            .zip(&documents)
            .filter(|(entry, _)| !entry.missing)
            .filter_map(|(entry, md)| Some((entry, md.as_deref()?)))
            .collect();
        if let (Some(entry), Some(md)) = (&home_doc, &home_md)
            && !entry.missing
        {
            checked.push((entry, md));
        }
        let findings = check(&cfg, &root, &checked)?;
        if !findings.is_empty() {
            bail!(
                "the documents do not pass the check:\n{}",
                findings.join("\n")
            );
        }
    }

    // The first pass reads what each document says of itself, so that a hidden one is not linked.
    // A document that is out of the scope is not read, and is taken as served.
    let jobs: Vec<(&Entry, Option<&String>)> = entries
        .iter()
        .zip(documents.iter().map(Option::as_ref))
        .collect();
    let metas = parallel::map(&jobs, |(entry, md)| {
        md.map(|md| meta(entry, &page::render(md, None)))
    });
    for ((entry, md), meta) in jobs.iter().zip(&metas) {
        if let (Some(md), Some(meta)) = (md, meta)
            && meta.folder
        {
            check_folder(&cfg, &entry.origin, &entry.src, md)?;
        }
    }
    if let (Some(entry), Some(md)) = (&home_doc, &home_md)
        && page::render(md, None).folder
    {
        bail!(
            "{}: the home page cannot be a folder, only the index.md of the folder of a section or of a folder below it",
            entry.src
        );
    }
    drop(jobs);
    let mut kept = Vec::new();
    let mut kept_meta = Vec::new();
    let mut kept_md = Vec::new();
    let mut kept_cond = Vec::new();
    let mut kept_left = Vec::new();
    // The pages removed at build, with what they hold, whose files the build does not copy.
    let mut removed_docs: Vec<(Entry, String)> = Vec::new();
    let mut served_entries = Vec::new();
    // The documents of the default language whose twin a page of the build is read from.
    let mut twins = Vec::new();
    // The folders, which take their place in the trees of the sections and have no page.
    let mut folder_links: Vec<PageLink> = Vec::new();
    // The template and the data that each folder names, by its document.
    let mut folder_indexes: Vec<(String, Option<String>, BTreeMap<String, String>)> = Vec::new();
    for ((((entry, meta), md), cond), left) in entries
        .drain(..)
        .zip(metas)
        .zip(documents)
        .zip(conds)
        .zip(left_md.drain(..))
    {
        if !gate.admit.admits(&cond) {
            removed_docs.push((entry, left));
            continue;
        }
        if meta.as_ref().is_some_and(|m| m.hidden) {
            continue;
        }
        if let Some(meta) = meta.as_ref().filter(|m| m.folder) {
            folder_links.push(PageLink {
                missing: entry.missing,
                title: meta.title.clone(),
                nav_title: meta.nav_title.clone(),
                description: meta.description.clone(),
                url: entry.url.clone(),
                order: meta.order,
                section: entry.section.clone(),
                if_attr: gate::attr(&cond),
                cond: cond.clone(),
                children: Vec::new(),
                folder: true,
            });
            folder_indexes.push((entry.src.clone(), meta.template.clone(), meta.data.clone()));
            continue;
        }
        served_entries.push((entry.src.clone(), entry.url.clone()));
        if entry.origin != entry.src {
            twins.push((entry.origin.clone(), entry.url.clone()));
        }
        if let (Some(meta), Some(md)) = (meta, md) {
            kept.push(entry);
            kept_meta.push(meta);
            kept_md.push(md);
            kept_cond.push(cond);
            kept_left.push(left);
        }
    }
    drop(left_md);
    let entries = kept;
    // The folders whose index document names a template, which the documents below them use.
    let mut folder_templates: HashMap<String, String> = HashMap::new();
    let home_template = home_md
        .as_ref()
        .and_then(|md| page::render(md, None).template);
    let home_data = home_md
        .as_ref()
        .map(|md| page::render(md, None).data)
        .unwrap_or_default();
    let mut folder_data: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    let indexes = entries
        .iter()
        .zip(&kept_meta)
        .map(|(entry, meta)| {
            (
                entry.src.as_str(),
                meta.template.as_ref(),
                meta.data.clone(),
            )
        })
        .chain(home_doc.iter().map(|entry| {
            (
                entry.src.as_str(),
                home_template.as_ref(),
                home_data.clone(),
            )
        }))
        .chain(
            folder_indexes
                .iter()
                .map(|(src, template, data)| (src.as_str(), template.as_ref(), data.clone())),
        );
    for (src, template, data) in indexes {
        let path = Path::new(src);
        let named = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| matches!(n.to_lowercase().as_str(), "index.md" | "readme.md"));
        let Some(dir) = path.parent().filter(|_| named) else {
            continue;
        };
        let dir = dir.to_string_lossy().into_owned();
        if let Some(template) = template {
            folder_templates.insert(dir.clone(), template.clone());
        }
        if !data.is_empty() {
            folder_data.insert(dir, data);
        }
    }

    let served: HashMap<String, String> = served_entries
        .iter()
        .chain(&twins)
        .map(|(src, url)| (normalize_outside(src), url.clone()))
        .collect();
    let assets: Vec<Served> = asset_dirs(&cfg);
    let mirrors: Vec<Mirrored> = cfg
        .mirror
        .iter()
        .map(|m| Mirrored {
            url: m.url.clone(),
            src: m.src.trim_matches('/').to_string(),
            exclude: m.exclude.clone(),
        })
        .collect();
    let links = LinkMap::new(&root, served, assets, mirrors)
        .with_removed(removed_pages)
        .with_cited(cited.clone());
    if opts.lint && !cfg.lint.disable.iter().any(|n| n == UNSERVED) {
        let mut found = Vec::new();
        for (entry, md) in entries.iter().zip(&kept_md).filter(|(e, _)| !e.missing) {
            let path = root.join(&entry.src);
            for (line, col, target) in rules::local_targets(&path, md) {
                if let Some(rel) = links.unserved(&entry.src, &target) {
                    found.push(format!(
                        "{}:{line}:{col}: {UNSERVED}: {rel} exists, and the site does not serve it",
                        entry.src
                    ));
                }
            }
        }
        for (entry, md) in entries.iter().zip(&kept_md).filter(|(e, _)| !e.missing) {
            let path = root.join(&entry.src);
            for (line, col, target) in rules::external_targets(&path, md) {
                if let Some(rel) = links.unserved_mirror(&target) {
                    let what = if links.exists(&rel) {
                        "exists, and the site does not serve it"
                    } else {
                        "is not a file of the sources"
                    };
                    found.push(format!(
                        "{}:{line}:{col}: {UNSERVED}: {rel} {what}",
                        entry.src
                    ));
                }
            }
        }
        if !found.is_empty() {
            bail!(
                "the documents link to files that the site does not serve:\n{}",
                found.join("\n")
            );
        }
    }

    let prefix = |url: String| {
        if url.starts_with('/') {
            format!("{base}{url}")
        } else {
            url
        }
    };
    let removed_srcs: HashSet<String> =
        removed_docs.iter().map(|(e, _)| e.origin.clone()).collect();
    let links_of_pages: Vec<PageLink> = entries
        .iter()
        .zip(&kept_meta)
        .zip(&kept_cond)
        .map(|((entry, meta), cond)| PageLink {
            missing: entry.missing,
            title: meta.title.clone(),
            nav_title: meta.nav_title.clone(),
            description: meta.description.clone(),
            url: entry.url.clone(),
            order: meta.order,
            section: entry.section.clone(),
            if_attr: gate::attr(cond),
            cond: cond.clone(),
            children: Vec::new(),
            folder: false,
        })
        .collect();
    // The names that each page with conditions needs, by its address.
    let mut page_conds: HashMap<String, Vec<String>> = links_of_pages
        .iter()
        .filter(|l| !l.cond.is_empty())
        .map(|l| (l.url.clone(), l.cond.clone()))
        .collect();
    if !home_cond.is_empty() {
        page_conds.insert(format!("{base}/"), home_cond.clone());
    }

    let mut sections: BTreeMap<String, SectionView> = BTreeMap::new();
    // A section whose index document is removed at build is removed with it, title included.
    for (order, s) in cfg.section.iter().enumerate().filter(|(_, s)| {
        s.index
            .as_ref()
            .is_none_or(|src| !removed_srcs.contains(src))
    }) {
        let url = prefix(s.url.clone().unwrap_or_else(|| format!("/{}/", s.name)));
        sections.insert(
            s.name.clone(),
            SectionView {
                name: s.name.clone(),
                sidebar: s.sidebar,
                pager: s.pager,
                title: s.title.clone().unwrap_or_else(|| s.name.clone()),
                description: s.description.clone(),
                url,
                pages: Vec::new(),
                tree: Vec::new(),
                if_attr: String::new(),
                cond: Vec::new(),
                order,
                listed: false,
            },
        );
    }
    // The sections whose index document is a folder, which get the page of a section without one.
    let mut folder_sections: HashSet<String> = HashSet::new();
    for link in links_of_pages.iter().chain(&folder_links) {
        if let Some(view) = link.section.as_ref().and_then(|n| sections.get_mut(n)) {
            if view.url != link.url {
                view.pages.push(link.clone());
            } else {
                view.cond = link.cond.clone();
                view.if_attr = link.if_attr.clone();
                if link.folder {
                    folder_sections.insert(view.name.clone());
                }
            }
        }
    }
    // A folder shows no text, so its section keeps the list that the template draws.
    for s in &cfg.section {
        if let (Some(index), Some(view)) = (&s.index, sections.get_mut(&s.name)) {
            view.listed =
                !folder_sections.contains(&s.name) && !dir::linked(&root.join(index)).is_empty();
        }
    }
    // The addresses of the pages above each page of a section and its own, by its address.
    let mut trails: HashMap<String, Vec<String>> = HashMap::new();
    for view in sections.values_mut() {
        view.pages
            .sort_by(|a, b| (a.order, &a.title).cmp(&(b.order, &b.title)));
        let tree = page_tree(&view.pages);
        view.pages = tree.flat;
        view.tree = tree.tops;
        trails.extend(tree.trails);
    }

    // The root of the versions holds no page of its own: an entry shows there when it leads to the
    // root or out of the site, and the other entries lead to pages inside the versions.
    // An entry that leads to a section or a page removed at build is removed with it.
    let removed_urls: HashSet<String> = removed_docs.iter().map(|(e, _)| e.url.clone()).collect();
    let removed_sections: HashSet<&str> = cfg
        .section
        .iter()
        .filter(|s| {
            s.index
                .as_ref()
                .is_some_and(|src| removed_srcs.contains(src))
        })
        .map(|s| s.name.as_str())
        .collect();
    let kept_nav = |n: &config::Nav| {
        n.section
            .as_deref()
            .is_none_or(|s| !removed_sections.contains(s))
            && !removed_urls.contains(&prefix(n.url.clone()))
    };
    let shown =
        |n: &config::Nav| (!root_mode || n.url == "/" || n.url.contains("://")) && kept_nav(n);
    let site = SiteView {
        lang: code,
        root_path: &root_base,
        title: &cfg.site.title,
        description: &cfg.site.description,
        base_url: &base_url,
        base_path: &base,
        colors_css: colors_css(&cfg.colors)?,
        search: cfg.site.search && !root_mode,
        previews: cfg.site.previews && cfg.site.search && !root_mode,
        nav: cfg
            .nav
            .iter()
            .filter(|n| shown(n))
            .map(|n| NavView {
                name: n.name.clone(),
                url: prefix(n.url.clone()),
            })
            .collect(),
        sections,
        version: version.as_ref().map(|v| v.view()),
    };
    let site_value = minijinja::Value::from(minijinja::value::Serde(&site));

    let (theme_dir, builtin) = resolve_theme(&root, cfg.site.theme.as_deref())?;
    let mut template_dirs = vec![root.join(&cfg.site.templates)];
    if let Some(dir) = &theme_dir {
        template_dirs.push(dir.join("templates"));
    }
    let env = crate::template::environment(template_dirs, builtin);
    let home_url = format!("{base}/");
    let nav_for = |url: &str, section: Option<&str>| -> Vec<NavMark> {
        cfg.nav
            .iter()
            .filter(|n| shown(n))
            .map(|n| {
                let target = prefix(n.url.clone());
                let current = url == target
                    || (n.section.is_some() && n.section.as_deref() == section)
                    || (target != home_url && url.starts_with(&target));
                NavMark {
                    name: n.name.clone(),
                    url: target,
                    current,
                }
            })
            .collect()
    };
    let strings = lang::strings(code);
    let strings_json = lang::strings_json(code);
    let strings_value = minijinja::Value::from(minijinja::value::Serde(&strings));
    // The same page in each language of the site, none for a site with 1 language.
    let alternates = |url: &str, origin: Option<&str>| -> Vec<LanguageLink> {
        if codes.len() < 2 {
            return Vec::new();
        }
        let rel = url.strip_prefix(base.as_str()).unwrap_or(url);
        codes
            .iter()
            .enumerate()
            .map(|(i, c)| LanguageLink {
                code: c.clone(),
                name: lang::name(c),
                url: if i == 0 {
                    format!("{root_base}{rel}")
                } else {
                    format!("{root_base}/{c}{rel}")
                },
                current: c == code,
                missing: i > 0
                    && origin.is_some_and(|o| !root.join(lang::twin_name(o, c)).is_file()),
            })
            .collect()
    };
    let render = |template: &str,
                  data: &BTreeMap<String, String>,
                  page: Value,
                  section: Value,
                  nav: Vec<NavMark>,
                  versions: Value,
                  languages: &[LanguageLink]|
     -> Result<String> {
        // A template `NAME.CODE.html` beside `NAME.html` sets the pages of the language CODE.
        let twin = other.map(|o| lang::twin_name(template, o.code));
        let found = match twin.as_deref().map(|name| env.get_template(name)) {
            Some(Ok(found)) => found,
            Some(Err(e)) if e.kind() != minijinja::ErrorKind::TemplateNotFound => {
                return Err(anyhow!(e).context(format!(
                    "cannot load the template {}",
                    twin.unwrap_or_default()
                )));
            }
            _ => env
                .get_template(template)
                .with_context(|| format!("cannot load the template {template}"))?,
        };
        found
            .render(context! {
                site => site_value.clone(),
                data => with_page_data(&cfg.data, data),
                page => page,
                section => section,
                nav => minijinja::Value::from(minijinja::value::Serde(nav)),
                versions => versions,
                languages => minijinja::Value::from(minijinja::value::Serde(languages)),
                strings => strings_value.clone(),
            })
            .with_context(|| format!("cannot render the template {template}"))
    };

    // A version goes to a sibling of its directory until the build ends.
    let out: PathBuf = match (&version, other) {
        (_, Some(o)) => o.out.join(o.code),
        (Some(v), None) => v.out().to_path_buf(),
        (None, None) => opts.out.clone(),
    };
    if other.is_some() {
        // The default language cleared the directory that holds this one.
        fs::create_dir_all(&out)?;
    } else if let Some(v) = version.as_mut() {
        v.start()?;
    } else if root_mode {
        fs::create_dir_all(&opts.out)?;
    } else if opts.out.join(versions::LIST).is_file() && !opts.out.join(MARKER).exists() {
        bail!(
            "{} holds the versions of a documentation: build a version with --docs-version NAME, or refresh the root with --only versions",
            opts.out.display()
        );
    } else if scope.partial() {
        // The rest of the site is already there, so nothing is cleared.
        fs::create_dir_all(&opts.out)?;
        let marker = opts.out.join(MARKER);
        if !marker.exists() {
            fs::write(marker, "")?;
        }
    } else {
        prepare_out(&opts.out, embed)?;
    }
    let version = version;
    // The path of a page inside the version, such as `guide/x/`.
    let inside = |url: &str| -> String {
        url.strip_prefix(base.as_str())
            .unwrap_or(url)
            .trim_start_matches('/')
            .to_string()
    };
    // The versions a page lists, none in a site without versions.
    let versions_of = |url: &str| -> Value {
        match &version {
            Some(v) => minijinja::Value::from(minijinja::value::Serde(v.links(&inside(url)))),
            None => minijinja::Value::from(minijinja::value::Serde(&root_list)),
        }
    };
    // The page with the meta, the style and the script of the versions, in a version only, the
    // links to its other languages and the words of its language.
    let with_versions = |html: String, languages: &[LanguageLink]| -> String {
        let html = match &version {
            Some(v) => versions::with_versions(&html, &base, &v.root_path, v.name()),
            None => html,
        };
        lang::with_strings(&with_alternates(&html, languages), &strings_json)
    };
    // The line that a page not translated yet starts with, in the language of the build.
    let untranslated = format!(
        "<p class=\"dkt-untranslated\" role=\"note\" lang=\"{code}\">{}</p>\n",
        crate::escape::html(
            strings
                .get("This page is not translated yet.")
                .map_or("This page is not translated yet.", String::as_str)
        )
    );
    let mut anchors: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // The second pass renders with the links of the site, and writes each page as soon as it is set.
    let jobs: Vec<(&Entry, &PageLink, &String, &String)> = entries
        .iter()
        .zip(&links_of_pages)
        .zip(&kept_md)
        .zip(&kept_left)
        .map(|(((entry, link), md), left)| (entry, link, md, left))
        .collect();
    // What becomes of a link from the document `from`.
    // A link to a page removed at build becomes its text alone.
    // A link to a page with conditions becomes a pair of a link and its text.
    let fate_of = |from: &str, target: &str| -> page::LinkFate {
        if links.removed(from, target) {
            return page::LinkFate::Drop;
        }
        match links.resolve(from, target) {
            Some(url) => match page_conds.get(url.split('#').next().unwrap_or_default()) {
                Some(cond) => page::LinkFate::If(gate::attr(cond)),
                None => page::LinkFate::Keep,
            },
            None => page::LinkFate::Keep,
        }
    };
    // The addresses that removed Markdown cites, read as the page would read it.
    let cited_by = |entry: &Entry, md: &str| -> Result<Vec<String>> {
        if md.trim().is_empty() {
            return Ok(Vec::new());
        }
        let md = expand_document(&root, entry, md.to_string(), None, None)?;
        let rewrite = |target: &str| links.resolve(&entry.src, target);
        let page = page::render(&md, Some(&rewrite));
        Ok(page.citations.into_iter().map(|(url, _)| url).collect())
    };
    let pages = parallel::map(&jobs, |(entry, link, md, left)| -> Result<Searchable> {
        let rewrite = |target: &str| links.resolve(&entry.src, target);
        let fate = |target: &str| fate_of(&entry.src, target);
        // The clips of the slides, which the page cites with its own conditions.
        let clips: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let clip = |id: &str| {
            let url = clip_of(entry, id);
            if let Some(url) = &url {
                clips
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(url.split('?').next().unwrap_or_default().to_string());
            }
            url
        };
        let mut page = page::render_with(
            md,
            &Hooks {
                rewrite: Some(&rewrite),
                clip: Some(&clip),
                fate: Some(&fate),
                toc: Some(&toc),
            },
        );
        if let Some(problem) = page.problems.first() {
            bail!("{}: {problem}", entry.src);
        }
        let mut citations: Vec<(String, Vec<String>)> = std::mem::take(&mut page.citations)
            .into_iter()
            .map(|(url, cond)| {
                (
                    url,
                    crate::conditions::joined([link.cond.as_slice(), &cond]),
                )
            })
            .collect();
        citations.extend(
            clips
                .into_inner()
                .unwrap_or_else(|e| e.into_inner())
                .into_iter()
                .map(|url| (url, link.cond.clone())),
        );
        let left = cited_by(entry, left)?;
        // A page served from the default language says so on top, in the language of the build.
        let note = if entry.missing {
            untranslated.as_str()
        } else {
            ""
        };
        let rest = format!("{note}{}", after_lede(&page.content));
        let content = format!("{note}{}", std::mem::take(&mut page.content));
        let lang = if entry.missing {
            codes.first().map_or(code, String::as_str)
        } else {
            code
        };
        let languages = alternates(&entry.url, Some(&entry.origin));
        if embed {
            let path = embed::page_path(&base, &entry.url);
            let sheet = embed::write_fragment(&out, lang, &path, &content, &strings_json)?;
            let info = embed::PageInfo {
                title: link.title.clone(),
                description: link.description.clone(),
                fragment: embed::fragment_path(&path),
                lang: lang.to_string(),
                toc: embed::toc(&page.headings, &link.cond),
                alternates: alternate_paths(&languages, &root_base),
                assets: embed::page_assets(&content, sheet),
                cond: link.cond.clone(),
            };
            return Ok(Searchable {
                headings: page.headings,
                aliases: page.aliases,
                no_search: page.no_search,
                widgets: page.widgets,
                embedded: Some((path, info)),
                citations,
                left,
            });
        }
        let view = context! {
            title => &link.title,
            description => &link.description,
            headings => minijinja::Value::from(minijinja::value::Serde(headings(&page, &link.cond))),
            rest => Value::from_safe_string(rest),
            content => Value::from_safe_string(content),
            lang => lang,
            missing => entry.missing,
            path => &entry.src,
            url => &entry.url,
            section => &entry.section,
            trail => trails.get(&entry.url).cloned().unwrap_or_default(),
            nav_title => &link.nav_title,
            updated => &page.updated,
            reviewed => &page.reviewed,
        };
        let nav = nav_for(&entry.url, entry.section.as_deref());
        let index_of = entry
            .section
            .as_ref()
            .and_then(|n| site.sections.get(n))
            .filter(|section| section.url == entry.url);
        let mut data = inherited_data(&folder_data, &entry.origin);
        data.extend(page.data.clone());
        let html = render(
            page.template
                .as_deref()
                .or_else(|| inherited(&folder_templates, &entry.origin))
                .unwrap_or(&entry.template),
            &data,
            view,
            index_of.map_or(Value::UNDEFINED, |v| Value::from(minijinja::value::Serde(v))),
            nav,
            versions_of(&entry.url),
            &languages,
        )?;
        let html = gate::mark_html(&html, &link.cond, &page_conds);
        write_page(&out, &base, &entry.url, &with_versions(html, &languages))?;
        Ok(Searchable {
            headings: page.headings,
            aliases: page.aliases,
            no_search: page.no_search,
            widgets: page.widgets,
            embedded: None,
            citations,
            left,
        })
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    // The theme embed writes no file for agents.
    // The files for agents hold the pages without conditions, and their text outside the blocks.
    if cfg.site.llms && !scope.partial() && !embed {
        let titles: Vec<String> = cfg
            .section
            .iter()
            .filter_map(|s| site.sections.get(&s.name))
            .map(|view| view.title.clone())
            .collect();
        let public: Vec<String> = kept_md
            .iter()
            .map(|md| crate::conditions::public(md))
            .collect();
        let listed: Vec<llms::Page> = links_of_pages
            .iter()
            .zip(&public)
            .filter(|(link, _)| link.cond.is_empty())
            .map(|(link, markdown)| llms::Page {
                title: &link.title,
                description: &link.description,
                url: &link.url,
                section: link
                    .section
                    .as_ref()
                    .and_then(|n| site.sections.get(n))
                    .map(|view| view.title.as_str()),
                markdown,
            })
            .collect();
        llms::write(
            &out,
            &base,
            &base_url,
            &cfg.site.title,
            &cfg.site.description,
            &titles,
            &listed,
        )?;
    }
    drop(kept_md);
    let mut written = pages.len();
    // The pages of an embed build that no document gives: the sections without an index, the home page.
    let mut embedded: Vec<(String, embed::PageInfo)> = Vec::new();
    for s in cfg.section.iter().filter(|s| {
        (s.index.is_none() || folder_sections.contains(&s.name)) && scope.builds_section(&s.name)
    }) {
        let Some(view) = site.sections.get(&s.name) else {
            continue;
        };
        if embed {
            let path = embed::page_path(&base, &view.url);
            let listed: Vec<embed::Listed> = view.tree.iter().map(listed).collect();
            let content = embed::section_content(&view.title, &view.description, &listed);
            let sheet = embed::write_fragment(&out, code, &path, &content, &strings_json)?;
            embedded.push((
                path.clone(),
                embed::PageInfo {
                    title: view.title.clone(),
                    description: view.description.clone(),
                    fragment: embed::fragment_path(&path),
                    lang: code.to_string(),
                    toc: Vec::new(),
                    alternates: alternate_paths(&alternates(&view.url, None), &root_base),
                    assets: embed::page_assets(&content, sheet),
                    cond: Vec::new(),
                },
            ));
            written += 1;
            continue;
        }
        let page =
            context! { title => &view.title, description => &view.description, url => &view.url };
        let nav = nav_for(&view.url, Some(&s.name));
        let languages = alternates(&view.url, None);
        let html = render(
            &s.template,
            &BTreeMap::new(),
            page,
            minijinja::Value::from(minijinja::value::Serde(view)),
            nav,
            versions_of(&view.url),
            &languages,
        )?;
        let html = gate::mark_html(&html, &[], &page_conds);
        write_page(&out, &base, &view.url, &with_versions(html, &languages))?;
        anchors.insert(inside(&view.url), Vec::new());
        written += 1;
    }
    // What the home page cites, and what the blocks removed from it cite.
    let mut home_cited: Vec<(String, Vec<String>)> = Vec::new();
    let mut home_left_cited: Vec<String> = Vec::new();
    if let Some(home) = cfg.home.as_ref().filter(|_| scope.builds_home()) {
        // The document of the home page gives its content, and its title when it has one.
        let doc =
            match (&home_doc, &home_md) {
                (Some(entry), Some(md)) => {
                    let rewrite = |target: &str| links.resolve(&entry.src, target);
                    let fate = |target: &str| fate_of(&entry.src, target);
                    let clips: Mutex<Vec<String>> = Mutex::new(Vec::new());
                    let clip = |id: &str| {
                        let url = clip_of(entry, id);
                        if let Some(url) = &url {
                            clips
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push(url.split('?').next().unwrap_or_default().to_string());
                        }
                        url
                    };
                    let mut doc = page::render_with(
                        md,
                        &Hooks {
                            rewrite: Some(&rewrite),
                            clip: Some(&clip),
                            fate: Some(&fate),
                            toc: Some(&toc),
                        },
                    );
                    home_cited.extend(std::mem::take(&mut doc.citations).into_iter().map(
                        |(url, c)| (url, crate::conditions::joined([home_cond.as_slice(), &c])),
                    ));
                    home_cited.extend(
                        clips
                            .into_inner()
                            .unwrap_or_else(|e| e.into_inner())
                            .into_iter()
                            .map(|url| (url, home_cond.clone())),
                    );
                    home_left_cited = cited_by(entry, &home_left)?;
                    Some(doc)
                }
                (Some(entry), None) => {
                    home_left_cited = cited_by(entry, &home_left)?;
                    None
                }
                _ => None,
            };
        let home_missing = home_doc.as_ref().is_some_and(|e| e.missing);
        let note = if home_missing {
            untranslated.as_str()
        } else {
            ""
        };
        if embed {
            let path = embed::page_path(&base, &home_url);
            let lang = if home_missing {
                codes.first().map_or(code, String::as_str)
            } else {
                code
            };
            let content = match &doc {
                Some(d) => format!("{note}{}", d.content),
                None => embed::section_content(&cfg.site.title, &cfg.site.description, &[]),
            };
            let sheet = embed::write_fragment(&out, lang, &path, &content, &strings_json)?;
            let languages = alternates(&home_url, home_doc.as_ref().map(|e| e.origin.as_str()));
            embedded.push((
                path.clone(),
                embed::PageInfo {
                    title: doc
                        .as_ref()
                        .and_then(|d| d.title.clone())
                        .unwrap_or_else(|| cfg.site.title.clone()),
                    description: doc
                        .as_ref()
                        .and_then(|d| d.description.clone())
                        .unwrap_or_else(|| cfg.site.description.clone()),
                    fragment: embed::fragment_path(&path),
                    lang: lang.to_string(),
                    toc: doc
                        .as_ref()
                        .map(|d| embed::toc(&d.headings, &home_cond))
                        .unwrap_or_default(),
                    alternates: alternate_paths(&languages, &root_base),
                    assets: embed::page_assets(&content, sheet),
                    cond: home_cond.clone(),
                },
            ));
        }
        let page = context! {
            title => doc.as_ref().and_then(|d| d.title.clone()).unwrap_or_else(|| cfg.site.title.clone()),
            description => doc.as_ref().and_then(|d| d.description.clone()).unwrap_or_else(|| cfg.site.description.clone()),
            content => Value::from_safe_string(format!("{note}{}", doc.as_ref().map(|d| d.content.clone()).unwrap_or_default())),
            rest => Value::from_safe_string(format!("{note}{}", doc.as_ref().map(|d| after_lede(&d.content)).unwrap_or_default())),
            lang => if home_missing { codes.first().map_or(code, String::as_str) } else { code },
            missing => home_missing,
            headings => minijinja::Value::from(minijinja::value::Serde(doc.as_ref().map(|d| headings(d, &home_cond)).unwrap_or_default())),
            url => format!("{base}/"),
        };
        let nav = nav_for(&format!("{base}/"), None);
        let template = doc
            .as_ref()
            .and_then(|d| d.template.as_deref())
            .unwrap_or(&home.template);
        let mut data = inherited_data(&folder_data, &home.src.clone().unwrap_or_default());
        data.extend(doc.as_ref().map(|d| d.data.clone()).unwrap_or_default());
        let languages = alternates(&home_url, home_doc.as_ref().map(|e| e.origin.as_str()));
        if !embed {
            let html = render(
                template,
                &data,
                page,
                Value::UNDEFINED,
                nav,
                versions_of(&home_url),
                &languages,
            )?;
            let html = gate::mark_html(&html, &home_cond, &page_conds);
            write_page(&out, &base, &home_url, &with_versions(html, &languages))?;
        }
        anchors.insert(
            inside(&home_url),
            doc.as_ref()
                .filter(|_| home_cond.is_empty())
                .map(|d| ids(&d.headings))
                .unwrap_or_default(),
        );
        written += 1;
    }
    // The clips that the pages play lie beside them.
    let mut copies = std::mem::take(&mut *clip_copies.lock().unwrap_or_else(|e| e.into_inner()));
    copies.sort();
    copies.dedup();
    for (from, url) in copies {
        let rel = url.strip_prefix(base.as_str()).unwrap_or(&url);
        let to = out.join(rel.trim_start_matches('/'));
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
        }
        fs::copy(&from, &to).with_context(|| format!("cannot copy {}", from.display()))?;
    }
    // The files that only removed content cites are not copied.
    let removed_cited = parallel::map(&removed_docs, |(entry, md)| cited_by(entry, md))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let removed_urls: Vec<String> = removed_cited
        .into_iter()
        .flatten()
        .chain(pages.iter().flat_map(|p| p.left.iter().cloned()))
        .chain(home_left_cited)
        .collect();
    let kept_cited: Vec<(String, Vec<String>)> = pages
        .iter()
        .flat_map(|p| p.citations.iter().cloned())
        .chain(home_cited)
        .collect();
    cited.check()?;
    let left = gate::left_behind(&removed_urls, &kept_cited, &root_base);
    if embed {
        write_embed_statics(&out, &root, &cfg, !root_mode && other.is_none(), &left)?;
    } else if scope.builds_statics() {
        // Every theme gets the widgets, and its own files and the site's replace them.
        for (path, text) in crate::theme::WIDGET_FILES {
            write_file(&out.join(path), text)?;
        }
        // A version also gets the files of its selector, which a theme or the site can replace.
        if version.is_some() {
            for (path, text) in crate::theme::VERSION_FILES {
                write_file(&out.join(path), text)?;
            }
        }
        if let Some(builtin) = builtin {
            for (path, text) in builtin.static_files() {
                write_file(&out.join(path), text)?;
            }
        }
        if let Some(dir) = &theme_dir {
            let shared = dir.join("static");
            if shared.is_dir() {
                copy_dir(&shared, &out)?;
            }
        }
        if let Some(dir) = &cfg.site.static_dir {
            copy_dir_excluding(&root.join(dir), &out, &[], &|rel| left.contains(rel))?;
        }
        // The assets belong to the pages, which the root does not hold, and every language shares them.
        for asset in cfg.asset.iter().filter(|_| !root_mode && other.is_none()) {
            let to = asset.url.trim_matches('/');
            copy_dir_excluding(
                &root.join(&asset.src),
                &out.join(to),
                &asset.exclude,
                &|rel| left.contains(&format!("{to}/{rel}")),
            )?;
        }
    }
    // The addresses of the pages of the site in the order of the properties, which a partial build
    // gives its index and its file of widgets.
    let order: Vec<String> = served_entries.iter().map(|(_, url)| url.clone()).collect();
    if cfg.site.search && !root_mode {
        // A page of a section is told from the same page of another section by the title of the
        // section, as in `Configuration Manual - HAProxy 3.4`.
        let titles: Vec<String> = links_of_pages
            .iter()
            .map(
                |link| match link.section.as_ref().and_then(|n| site.sections.get(n)) {
                    Some(view) => format!("{} - {}", link.title, view.title),
                    None => link.title.clone(),
                },
            )
            .collect();
        let index = crate::search::entries(
            links_of_pages
                .iter()
                .zip(&pages)
                .zip(&titles)
                .filter(|((_, page), _)| !page.no_search)
                .map(|((link, page), title)| crate::search::Source {
                    title,
                    description: &link.description,
                    url: &link.url,
                    headings: &page.headings,
                    aliases: &page.aliases,
                    cond: &link.cond,
                }),
        );
        let to = out.join(crate::search::FILE);
        let json = match fs::read_to_string(&to) {
            // A partial build keeps what the index says of the pages it did not build.
            Ok(existing) if scope.partial() => {
                let built: HashSet<String> = links_of_pages.iter().map(|l| l.url.clone()).collect();
                crate::search::merge(&existing, &order, &built, &index)
            }
            _ => crate::search::to_json(&index),
        };
        fs::write(&to, json).with_context(|| format!("cannot write {}", to.display()))?;
    }
    if scope.partial() {
        write_widgets(&out, &links_of_pages, &pages, Some(&order))?;
    } else {
        write_widgets(&out, &links_of_pages, &pages, None)?;
    }
    // The files that the kept content cites, below the folder of the default language.
    // They are written after every other file of the build.
    // A cited file at the path of another file of the build stops the build.
    let root_out = other.map_or(out.as_path(), |o| o.out);
    let wanted: HashSet<&str> = kept_cited
        .iter()
        .filter_map(|(url, _)| gate::output_path(url, &root_base))
        .collect();
    cited.write(root_out, &wanted, scope.partial(), embed)?;
    if embed {
        embedded.extend(pages.iter().filter_map(|p| p.embedded.clone()));
        let nav = embed_nav(&cfg, &site.sections, &base, &kept_nav, &page_conds);
        // A site with 1 language names none, and its manifest gives the language of the build.
        let languages = if codes.is_empty() {
            vec![code.to_string()]
        } else {
            codes.clone()
        };
        // The assets lie below the folder of the default language.
        // `files` names them from there.
        let files = gate::gated_files(&kept_cited, &root_base, root_out);
        embed::write_manifest(
            &out,
            embed::SiteInfo {
                title: &cfg.site.title,
                lang: code,
                languages: &languages,
                base_url: &base_url,
            },
            &nav,
            &embedded.into_iter().collect(),
            gate.manifest(files),
        )?;
    }
    let mut missing: Vec<String> = entries
        .iter()
        .chain(home_doc.iter())
        .filter(|e| e.missing)
        .map(|e| format!("{code}: {}", e.origin))
        .collect();
    if other.is_some()
        && opts.lint
        && !missing.is_empty()
        && cfg
            .lint
            .enable
            .iter()
            .any(|n| n == Rule::I18nMissing.name())
    {
        bail!("the documents have no translation:\n{}", missing.join("\n"));
    }
    if other.is_none() && !refreshing && !root_mode {
        for c in lang::others(&codes) {
            let report = build_in(
                opts,
                Some(&Other {
                    code: c,
                    out: &out,
                    base_url: &base_url,
                }),
            )?;
            written += report.pages;
            missing.extend(report.missing);
            narration.extend(report.narration);
        }
    }
    let Some(version) = version else {
        return Ok(Report {
            pages: written,
            dir: opts.out.clone(),
            versions: None,
            missing,
            narration,
        });
    };
    // The list of the pages of a version names no page with conditions.
    for (link, page) in links_of_pages.iter().zip(&pages) {
        if link.cond.is_empty() {
            anchors.insert(inside(&link.url), ids(&page.headings));
        }
    }
    let dir = version.dir().to_path_buf();
    version.finish(anchors)?;
    Ok(Report {
        pages: written,
        dir,
        versions: None,
        missing,
        narration,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_key_that_site_does_not_have_stops_the_build() {
        let config = Path::new("dkt.toml");
        let err = refuse_unknown_keys("[site]\ntitle = \"T\"\nlang = \"fr\"\n", config)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("no key `lang`, did you mean `languages`?"),
            "{err}"
        );
        let err = refuse_unknown_keys("[site]\ntitle = \"T\"\ncolour = 1\n", config)
            .unwrap_err()
            .to_string();
        assert!(err.contains("no key `colour` Its keys"), "{err}");
        assert!(refuse_unknown_keys("[site]\ntitle = \"T\"\ndir = \"d\"\n", config).is_ok());
    }

    #[test]
    fn a_group_of_a_section_or_of_a_page_stops_the_build() {
        let config = Path::new("dkt.toml");
        let text = "[[section]]\nname = \"s\"\n\n[[section.group]]\ntitle = \"G\"\npages = []\n";
        let err = refuse_unknown_keys(text, config).unwrap_err().to_string();
        assert!(err.contains("[[section]] has no key `group`"), "{err}");
        let text = "[[page]]\nsrc = \"a.md\"\nsection = \"s\"\ngroup = \"G\"\n";
        let err = refuse_unknown_keys(text, config).unwrap_err().to_string();
        assert!(err.contains("[[page]] has no key `group`"), "{err}");
        let text = "[[section]]\nname = \"s\"\ndir = \"d\"\nsidebar = true\npager = true\n\n[[page]]\nsrc = \"a.md\"\nsection = \"s\"\nurl = \"/a/\"\n";
        assert!(refuse_unknown_keys(text, config).is_ok());
    }

    use super::*;

    #[test]
    fn a_pattern_names_pages_by_path_or_by_pattern() {
        assert!(names("docs/a.md", "docs/a.md"));
        assert!(names("./docs/a.md", "docs/a.md"));
        assert!(names("docs/guides/*.md", "docs/guides/x.md"));
        assert!(!names("docs/guides/*.md", "docs/guides/sub/x.md"));
        assert!(!names("docs/guides/*.md", "docs/other/x.md"));
    }

    #[test]
    fn the_parent_of_a_page_is_the_longest_address_above_it_in_its_section() {
        let pages = [
            (Some("s"), "/s/apis/"),
            (Some("s"), "/s/apis/deep/x/"),
            (Some("s"), "/s/apis/deep/"),
            (Some("s"), "/s/apisx/"),
            (Some("t"), "/s/apis/other/"),
            (Some("s"), "/s/other/apis/"),
        ];
        assert_eq!(parents(&pages), [None, Some(2), Some(0), None, None, None]);
    }

    #[test]
    fn the_tree_of_a_section_gives_its_pages_depth_first_with_their_trail() {
        let link = |url: &str| PageLink {
            missing: false,
            title: url.to_string(),
            nav_title: url.to_string(),
            description: String::new(),
            url: url.to_string(),
            order: 0,
            section: Some("s".to_string()),
            if_attr: String::new(),
            cond: Vec::new(),
            children: Vec::new(),
            folder: false,
        };
        let pages = [
            link("/s/a/"),
            link("/s/b/"),
            link("/s/a/x/"),
            link("/s/b/y/"),
            link("/s/a/x/z/"),
        ];
        let tree = page_tree(&pages);
        let urls = |list: &[PageLink]| list.iter().map(|p| p.url.clone()).collect::<Vec<_>>();
        assert_eq!(urls(&tree.tops), ["/s/a/", "/s/b/"]);
        assert_eq!(urls(&tree.tops[0].children), ["/s/a/x/"]);
        assert_eq!(urls(&tree.tops[0].children[0].children), ["/s/a/x/z/"]);
        assert_eq!(
            urls(&tree.flat),
            ["/s/a/", "/s/a/x/", "/s/a/x/z/", "/s/b/", "/s/b/y/"]
        );
        assert!(tree.flat.iter().all(|p| p.children.is_empty()));
        assert_eq!(tree.trails["/s/a/x/z/"], ["/s/a/", "/s/a/x/", "/s/a/x/z/"]);
        assert_eq!(tree.trails["/s/b/"], ["/s/b/"]);
    }

    #[test]
    fn a_folder_holds_its_branch_and_the_pager_skips_it() {
        let link = |url: &str, folder: bool| PageLink {
            missing: false,
            title: url.to_string(),
            nav_title: url.to_string(),
            description: String::new(),
            url: url.to_string(),
            order: 0,
            section: Some("s".to_string()),
            if_attr: String::new(),
            cond: Vec::new(),
            children: Vec::new(),
            folder,
        };
        let pages = [
            link("/s/a/", false),
            link("/s/2026/", true),
            link("/s/2026/x/", false),
        ];
        let tree = page_tree(&pages);
        let urls = |list: &[PageLink]| list.iter().map(|p| p.url.clone()).collect::<Vec<_>>();
        assert_eq!(urls(&tree.tops), ["/s/a/", "/s/2026/"]);
        assert_eq!(urls(&tree.tops[1].children), ["/s/2026/x/"]);
        assert_eq!(urls(&tree.flat), ["/s/a/", "/s/2026/x/"]);
        assert_eq!(tree.trails["/s/2026/x/"], ["/s/2026/", "/s/2026/x/"]);
        let entry = listed(&tree.tops[1]);
        assert_eq!(entry.url, None);
        assert_eq!(entry.children[0].url.as_deref(), Some("/s/2026/x/"));
        assert!(listed(&tree.tops[0]).children.is_empty());
    }

    #[test]
    fn the_base_path_is_the_path_of_the_address() {
        assert_eq!(base_path("https://x.io/recipes/"), "/recipes");
        assert_eq!(base_path("https://x.io"), "");
        assert_eq!(base_path("http://h:8/a/b"), "/a/b");
        assert_eq!(base_path(""), "");
    }

    #[test]
    fn the_stem_is_the_name_without_extension_as_written() {
        assert_eq!(stem("docs/guides/Using.md"), "Using");
        assert_eq!(stem("docs/02-guides/01-start.md"), "01-start");
    }
}
