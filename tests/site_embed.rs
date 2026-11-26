//! End-to-end tests of the theme `embed`: fragments, a manifest and the files of the content.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("dkt-embed-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    fn file(&self, name: &str, content: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
        std::fs::write(&path, content).expect("write file");
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap_or_else(|_| panic!("no file {name}"))
    }

    fn json(&self, name: &str) -> Value {
        serde_json::from_str(&self.read(name)).expect("JSON")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dkt(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dkt"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run dkt")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Every file and folder below `dir`, as paths relative to it.
fn walk(dir: &Path) -> Vec<String> {
    fn go(dir: &Path, rel: &str, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("read dir").flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            out.push(path.clone());
            if entry.path().is_dir() {
                go(&entry.path(), &path, out);
            }
        }
    }
    let mut out = Vec::new();
    go(dir, "", &mut out);
    out.sort();
    out
}

/// The names of the output that a host could not serve or embed as they are.
fn refused_names(files: &[String]) -> Vec<&String> {
    files
        .iter()
        .filter(|path| {
            path.split('/')
                .any(|n| n.starts_with('.') || n.starts_with('_') || n == "index.html")
        })
        .collect()
}

/// The script tags of `html` that a browser would run.
fn executable_scripts(html: &str) -> Vec<String> {
    html.match_indices("<script")
        .map(|(at, _)| {
            let end = html[at..].find('>').map_or(html.len(), |e| at + e + 1);
            html[at..end].to_string()
        })
        .filter(|tag| !tag.contains("type=\"application/json\""))
        .collect()
}

/// A site in 2 languages with a section, a page of widgets and a scene, built with the theme `embed`.
fn site(dir: &TempDir) {
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"Help\"\ntheme = \"embed\"\nbase_url = \"https://app.example.org/help\"\nlanguages = [\"en\", \"fr\"]\nstatic = \"static\"\n\n[home]\nsrc = \"home.md\"\n\n[[section]]\nname = \"start\"\ntitle = \"Get started\"\n\n[[page]]\nsrc = \"knead.md\"\nsection = \"start\"\n\n[[page]]\nsrc = \"cards.md\"\nsection = \"start\"\n",
    );
    dir.file("home.md", "# Help\n\nThe help of the application.\n");
    dir.file("home.fr.md", "# Aide\n\nL'aide de l'application.\n");
    dir.file(
        "knead.md",
        "# Knead\n\nKnead the dough on a floured board.\n\n## Ingredients\n\nSome flour.\n\n### Water\n\n300 g.\n",
    );
    dir.file(
        "knead.fr.md",
        "# Pétrir\n\nPétrir la pâte sur un plan fariné.\n\n## Ingrédients\n\nDe la farine.\n",
    );
    dir.file(
        "cards.md",
        "# Cards\n\n<!-- site: widget flashcards -->\n\n## One\n\nFirst.\n\n## Two\n\nSecond.\n\n<!-- site: end -->\n",
    );
    dir.file(
        "static/logo.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    );
    dir.file("static/.hidden", "x");
    dir.file("static/_draft.txt", "x");
    dir.file("static/index.html", "<p>x</p>");
}

#[test]
fn a_page_is_a_fragment_that_the_manifest_lists() {
    let dir = TempDir::new("site");
    site(&dir);
    let out = dkt(&dir.0, &["site", "-o", "out"]);
    assert!(out.status.success(), "{}", stderr(&out));

    let fragment = dir.read("out/start/knead/fragment.html");
    assert!(
        fragment
            .starts_with("<div class=\"dkt\" lang=\"en\" data-dkt-page=\"/start/knead/\">\n<h1"),
        "{fragment}"
    );
    assert!(fragment.ends_with("</div>\n"));
    assert!(!fragment.contains("<html") && !fragment.contains("<head"));
    assert!(fragment.contains("Knead the dough on a floured board."));
    assert!(
        dir.read("out/fragment.html")
            .contains("The help of the application.")
    );

    let manifest = dir.json("out/manifest.json");
    assert_eq!(manifest["version"], 1);
    assert_eq!(manifest["site"]["title"], "Help");
    assert_eq!(manifest["site"]["lang"], "en");
    assert_eq!(
        manifest["site"]["languages"],
        serde_json::json!(["en", "fr"])
    );
    assert_eq!(manifest["site"]["base_url"], "https://app.example.org/help");
    assert_eq!(manifest["assets"]["css"], serde_json::json!(["dkt.css"]));
    assert_eq!(manifest["assets"]["js"], serde_json::json!(["widgets.js"]));
    let nav = &manifest["nav"][0];
    assert_eq!(nav["title"], "Get started");
    assert_eq!(nav["url"], "/start/");
    let children: Vec<&str> = nav["children"]
        .as_array()
        .expect("children")
        .iter()
        .map(|c| c["url"].as_str().expect("a url"))
        .collect();
    assert_eq!(children, ["/start/knead/", "/start/cards/"]);
    let install = &manifest["pages"]["/start/knead/"];
    assert_eq!(install["title"], "Knead");
    assert_eq!(
        install["description"],
        "Knead the dough on a floured board."
    );
    assert_eq!(install["fragment"], "start/knead/fragment.html");
    assert_eq!(install["lang"], "en");
    assert_eq!(
        install["toc"],
        serde_json::json!([
            {"level": 2, "id": "ingredients", "title": "Ingredients"},
            {"level": 3, "id": "water", "title": "Water"}
        ])
    );
    assert_eq!(
        install["alternates"],
        serde_json::json!({"fr": "/fr/start/knead/"})
    );
    assert_eq!(install["assets"]["js"], serde_json::json!([]));
    let cards = &manifest["pages"]["/start/cards/"];
    assert_eq!(
        cards["assets"]["js"],
        serde_json::json!(["widgets-extra.js"])
    );
    assert_eq!(manifest["pages"]["/"]["fragment"], "fragment.html");
    let section = &manifest["pages"]["/start/"];
    assert_eq!(section["fragment"], "start/fragment.html");
    assert!(
        dir.read("out/start/fragment.html")
            .contains("href=\"/help/start/knead/\"")
    );
    for page in manifest["pages"].as_object().expect("pages").values() {
        let file = page["fragment"].as_str().expect("a fragment");
        assert!(dir.path("out").join(file).is_file(), "{file}");
    }
}

#[test]
fn the_menu_of_the_manifest_follows_the_tree_of_a_section() {
    let dir = TempDir::new("tree");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"Help\"\ntheme = \"embed\"\nbase_url = \"https://app.example.org/help\"\n\n[[section]]\nname = \"start\"\ntitle = \"Get started\"\ndir = \"docs\"\n",
    );
    dir.file("docs/01-a.md", "# A\n\nText.\n");
    dir.file("docs/02-apis/index.md", "# APIs\n\nText.\n");
    dir.file("docs/02-apis/01-deep/index.md", "# Deep\n\nText.\n");
    dir.file("docs/02-apis/01-deep/x.md", "# X\n\nText.\n");
    dir.file("docs/02-apis/02-b.md", "# B\n\nText.\n");
    let out = dkt(&dir.0, &["site", "-o", "out"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let manifest = dir.json("out/manifest.json");
    let nav = &manifest["nav"][0];
    let urls = |entry: &Value| -> Vec<String> {
        entry["children"]
            .as_array()
            .expect("children")
            .iter()
            .map(|c| c["url"].as_str().expect("a url").to_string())
            .collect()
    };
    assert_eq!(urls(nav), ["/start/01-a/", "/start/02-apis/"]);
    let apis = &nav["children"][1];
    assert_eq!(
        urls(apis),
        ["/start/02-apis/01-deep/", "/start/02-apis/02-b/"]
    );
    assert_eq!(urls(&apis["children"][0]), ["/start/02-apis/01-deep/x/"]);
    assert!(nav["children"][0].get("children").is_none());
    let section = dir.read("out/start/fragment.html");
    assert!(
        section.contains("href=\"/help/start/02-apis/\""),
        "{section}"
    );
    assert!(
        !section.contains("href=\"/help/start/02-apis/02-b/\""),
        "the section lists its top pages: {section}"
    );
}

#[test]
fn a_folder_is_a_menu_entry_without_an_address_and_without_a_fragment() {
    let dir = TempDir::new("folder");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"Help\"\ntheme = \"embed\"\nbase_url = \"https://app.example.org/help\"\n\n[[section]]\nname = \"poc\"\ndir = \"docs\"\n",
    );
    dir.file(
        "docs/index.md",
        "<!-- site: page folder -->\n# Poc & Design\n",
    );
    dir.file("docs/2026/index.md", "<!-- site: page folder -->\n# 2026\n");
    dir.file("docs/2026/x.md", "# X\n\nText.\n");
    let out = dkt(&dir.0, &["site", "-o", "out"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let manifest = dir.json("out/manifest.json");
    let nav = &manifest["nav"][0];
    assert_eq!(nav["title"], "Poc & Design");
    let folder = &nav["children"][0];
    assert_eq!(folder["title"], "2026");
    assert!(folder.get("url").is_none(), "{folder}");
    assert_eq!(folder["children"][0]["url"], "/poc/2026/x/");
    assert!(manifest["pages"].get("/poc/2026/").is_none());
    assert!(!dir.path("out/poc/2026/fragment.html").exists());
    let section = dir.read("out/poc/fragment.html");
    assert!(section.contains("<b>2026</b>"), "{section}");
    assert!(section.contains("href=\"/help/poc/2026/x/\""), "{section}");
}

#[test]
fn the_files_are_the_scoped_style_and_the_scripts_with_no_name_a_host_skips() {
    let dir = TempDir::new("files");
    site(&dir);
    let out = dkt(&dir.0, &["site", "-o", "out"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let files = walk(&dir.path("out"));
    assert!(
        refused_names(&files).is_empty(),
        "{:?}",
        refused_names(&files)
    );
    let css = dir.read("out/dkt.css");
    assert!(
        css.starts_with("@layer dkt, dkt-inline;\n@layer dkt {\n"),
        "{}",
        &css[..60]
    );
    assert!(css.trim_end().ends_with('}'));
    assert!(
        css.contains("markdown-alert-note"),
        "the style of the content"
    );
    assert!(css.contains("dkt-tablist"), "the style of the widgets");
    for name in ["scenes.css", "sound.css"] {
        assert!(
            dir.read(&format!("out/{name}"))
                .starts_with("@layer dkt, dkt-inline;\n@layer dkt {\n")
        );
    }
    for name in [
        "widgets.js",
        "widgets-extra.js",
        "sound.js",
        "slides-core.js",
        "scenes-run.js",
        "scenes-kit.js",
        "scenes.js",
        "search.json",
        "logo.svg",
    ] {
        assert!(dir.path("out").join(name).is_file(), "{name}");
    }
    for name in ["theme-vars.css", "content.css", "widgets.css", "embed.css"] {
        assert!(!dir.path("out").join(name).exists(), "{name}");
    }
    // A build again clears the output it wrote, which no marker names.
    let again = dkt(&dir.0, &["site", "-o", "out"]);
    assert!(again.status.success(), "{}", stderr(&again));
}

#[test]
fn each_language_has_its_fragments_its_manifest_and_its_words() {
    let dir = TempDir::new("languages");
    site(&dir);
    let out = dkt(&dir.0, &["site", "-o", "out"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let fragment = dir.read("out/fr/start/knead/fragment.html");
    assert!(
        fragment.starts_with("<div class=\"dkt\" lang=\"fr\" data-dkt-page=\"/start/knead/\">\n<script type=\"application/json\" class=\"dkt-strings\">"),
        "{fragment}"
    );
    assert!(fragment.contains("Pétrir la pâte sur un plan fariné."));
    let manifest = dir.json("out/fr/manifest.json");
    assert_eq!(manifest["site"]["lang"], "fr");
    assert_eq!(
        manifest["site"]["base_url"],
        "https://app.example.org/help/fr"
    );
    assert_eq!(manifest["pages"]["/start/knead/"]["title"], "Pétrir");
    assert_eq!(
        manifest["pages"]["/start/knead/"]["alternates"],
        serde_json::json!({"en": "/start/knead/"})
    );
    // A page with no twin is served in the default language, and says so.
    let cards = &manifest["pages"]["/start/cards/"];
    assert_eq!(cards["lang"], "en");
    assert!(
        dir.read("out/fr/start/cards/fragment.html")
            .contains("dkt-untranslated")
    );
    assert!(dir.path("out/fr/dkt.css").is_file());
}

#[test]
fn the_theme_embed_refuses_a_version_and_a_part_of_the_site() {
    let dir = TempDir::new("refused");
    site(&dir);
    let out = dkt(&dir.0, &["site", "-o", "out", "--docs-version", "1"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("embed"), "{}", stderr(&out));
    let out = dkt(&dir.0, &["site", "-o", "out", "--only", "home"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("embed"), "{}", stderr(&out));
}

/// The properties of the documentation of dkt with the theme `embed`, its paths made absolute.
fn docs_with_embed(dir: &TempDir) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("dkt.toml")).expect("dkt.toml");
    let mut out = String::new();
    for line in text.lines() {
        let line = match line.split_once(" = \"") {
            Some((key, value)) if ["dir", "static", "src"].contains(&key) => {
                format!("{key} = \"{}/{value}", root.display())
            }
            _ => line.to_string(),
        };
        out.push_str(&line);
        out.push('\n');
        if line == "[site]" {
            out.push_str("theme = \"embed\"\n");
        }
    }
    dir.file("dkt.toml", &out);
    dir.path("dkt.toml")
}

#[test]
fn the_documentation_of_dkt_embeds_with_no_executable_script_in_a_fragment() {
    let dir = TempDir::new("docs");
    let config = docs_with_embed(&dir);
    let out = dkt(
        &dir.0,
        &[
            "site",
            config.to_str().expect("a path"),
            "-o",
            "out",
            "--base-url",
            "https://app.example.org/help",
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let files = walk(&dir.path("out"));
    assert!(
        refused_names(&files).is_empty(),
        "{:?}",
        refused_names(&files)
    );
    let fragments: Vec<&String> = files
        .iter()
        .filter(|f| f.ends_with("fragment.html"))
        .collect();
    let manifest = dir.json("out/manifest.json");
    assert_eq!(
        fragments.len(),
        manifest["pages"].as_object().expect("pages").len()
    );
    for file in fragments {
        let html = dir.read(&format!("out/{file}"));
        let scripts = executable_scripts(&html);
        assert!(scripts.is_empty(), "{file}: {scripts:?}");
    }
}

#[test]
fn the_fragments_of_the_documentation_of_dkt_carry_no_style() {
    let dir = TempDir::new("docs-style");
    let config = docs_with_embed(&dir);
    let out = dkt(
        &dir.0,
        &["site", config.to_str().expect("a path"), "-o", "out"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let files = walk(&dir.path("out"));
    let manifest = dir.json("out/manifest.json");
    let mut sheets = 0;
    for (path, page) in manifest["pages"].as_object().expect("pages") {
        let file = page["fragment"].as_str().expect("a fragment");
        let html = dir.read(&format!("out/{file}"));
        // A data block may quote markup, and it is no style of the page.
        let markup: String = html
            .split("<script")
            .enumerate()
            .map(|(i, part)| {
                if i == 0 {
                    part
                } else {
                    part.split_once("</script>").map_or("", |(_, rest)| rest)
                }
            })
            .collect();
        assert!(!markup.contains("<style"), "{file} holds a style element");
        assert!(
            !markup.contains(" style=\""),
            "{file} holds a style attribute"
        );
        if let Some(sheet) = html
            .split("data-dkt-css=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
        {
            sheets += 1;
            assert!(files.iter().any(|f| f == sheet), "{sheet}");
            let assets = page["assets"]["css"].as_array().expect("css");
            assert!(assets.iter().any(|a| a == sheet), "{path}: {assets:?}");
            assert!(
                dir.read(&format!("out/{sheet}"))
                    .starts_with("@layer dkt, dkt-inline;\n")
            );
        }
    }
    assert!(sheets > 0, "a page with a diagram has a style sheet");
    let css = dir.read("out/dkt.css");
    assert!(
        css.contains(":where(.dkt) .dkt-step{"),
        "the rules of the diagrams"
    );
    assert!(
        css.contains(":where(.dkt) .dkt-snap{"),
        "the rules of the snapshots"
    );
}
