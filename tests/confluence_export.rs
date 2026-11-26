//! End-to-end tests of `dkt confluence export`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("dkt-cf-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    fn file(&self, name: &str, content: &[u8]) {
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
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const CONFIG: &str = r#"
[site]
title = "T"

[[section]]
name = "guide"
title = "Guide"
description = "How to use it."

[[page]]
src = "docs/start.md"
section = "guide"

[[page]]
src = "docs/next.md"
section = "guide"

[[page]]
src = "docs/alone.md"
"#;

fn site(dir: &TempDir) {
    dir.file("dkt.toml", CONFIG.as_bytes());
    dir.file(
        "docs/start.md",
        b"# Start\n\nRead [next](next.md#more) and ![shot](img/shot.png).\n",
    );
    dir.file(
        "docs/next.md",
        b"# Next\n\n## More\n\nBack to [start](start.md).\n",
    );
    dir.file("docs/alone.md", b"# Alone\n\nText.\n");
    dir.file("docs/img/shot.png", b"png bytes");
}

fn export(dir: &TempDir, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dkt"))
        .args(["confluence", "export"])
        .arg(dir.path("dkt.toml"))
        .arg("-o")
        .arg(out)
        .output()
        .expect("run dkt")
}

fn manifest(out: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(out.join("manifest.json")).expect("manifest");
    serde_json::from_str(&text).expect("json")
}

#[test]
fn the_pages_come_with_a_section_and_a_manifest() {
    let dir = TempDir::new("pages");
    site(&dir);
    let out = dir.path("out");
    let run = export(&dir, &out);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let manifest = manifest(&out);
    let pages = manifest["pages"].as_array().expect("pages");
    let ids: Vec<&str> = pages.iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
            "section:guide",
            "page:docs/start.md",
            "page:docs/next.md",
            "page:docs/alone.md"
        ]
    );
    assert_eq!(pages[1]["parent"], "section:guide");
    assert!(pages[3]["parent"].is_null());
    let section =
        std::fs::read_to_string(out.join(pages[0]["body_file"].as_str().unwrap())).unwrap();
    assert!(section.contains("<p>How to use it.</p>"));
    assert!(section.contains("ac:name=\"children\""));
}

#[test]
fn a_link_between_documents_names_the_page_and_an_image_is_an_attachment() {
    let dir = TempDir::new("links");
    site(&dir);
    let out = dir.path("out");
    assert!(export(&dir, &out).status.success());
    let manifest = manifest(&out);
    let start = &manifest["pages"][1];
    let body = std::fs::read_to_string(out.join(start["body_file"].as_str().unwrap())).unwrap();
    assert!(body.contains(
        "<ac:link ac:anchor=\"more\"><ri:page ri:content-title=\"Next\" /><ac:link-body>next</ac:link-body></ac:link>"
    ));
    assert!(body.contains("<ri:attachment ri:filename=\"shot.png\" />"));
    let attachment = &start["attachments"][0];
    assert_eq!(attachment["name"], "shot.png");
    let copy = std::fs::read(out.join(attachment["file"].as_str().unwrap())).unwrap();
    assert_eq!(copy, b"png bytes");
}

#[test]
fn the_hash_of_a_page_changes_with_its_image() {
    let dir = TempDir::new("hash");
    site(&dir);
    let out = dir.path("out");
    assert!(export(&dir, &out).status.success());
    let before = manifest(&out)["pages"][1]["hash"].clone();
    dir.file("docs/img/shot.png", b"other bytes");
    assert!(export(&dir, &out).status.success());
    assert_ne!(manifest(&out)["pages"][1]["hash"], before);
}

#[test]
fn two_pages_with_a_title_are_refused() {
    let dir = TempDir::new("title");
    site(&dir);
    dir.file("docs/alone.md", b"# Next\n\nText.\n");
    let run = export(&dir, &dir.path("out"));
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("same title 'Next'"));
}

#[test]
fn a_directory_that_dkt_did_not_make_is_not_cleared() {
    let dir = TempDir::new("clear");
    site(&dir);
    dir.file("out/keep.txt", b"mine");
    let run = export(&dir, &dir.path("out"));
    assert!(!run.status.success());
    assert_eq!(dir.read("out/keep.txt"), "mine");
}

#[test]
fn a_title_given_in_the_settings_replaces_the_one_of_the_page() {
    let dir = TempDir::new("rename");
    site(&dir);
    dir.file("docs/alone.md", b"# Next\n\nText.\n");
    let config = std::fs::read_to_string(dir.path("dkt.toml")).unwrap();
    dir.file(
        "dkt.toml",
        format!("{config}\n[confluence.titles]\n\"docs/alone.md\" = \"Alone\"\n\"section:guide\" = \"The guide\"\n").as_bytes(),
    );
    let out = dir.path("out");
    let run = export(&dir, &out);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let manifest = manifest(&out);
    let titles: Vec<&str> = manifest["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["The guide", "Start", "Next", "Alone"]);
}

#[test]
fn a_link_to_a_file_that_the_site_lacks_is_reported() {
    let dir = TempDir::new("unresolved");
    site(&dir);
    dir.file("docs/alone.md", b"# Alone\n\nSee [code](../src/main.rs).\n");
    let out = dir.path("out");
    let run = export(&dir, &out);
    assert!(run.status.success());
    let message = String::from_utf8_lossy(&run.stderr);
    assert!(
        message.contains("docs/alone.md: the link to ../src/main.rs is not a page"),
        "{message}"
    );
}

#[test]
fn a_page_holds_its_labels_its_diagrams_and_a_top_in_order() {
    let dir = TempDir::new("extras");
    site(&dir);
    let config = CONFIG.replace(
        "[site]\ntitle = \"T\"\n",
        "[site]\ntitle = \"T\"\nlanguages = [\"fr\"]\n\n[reader]\nrole = [\"staff\"]\n\n[conditions]\nadmin = { if = \"role = staff\", title = \"Staff only\" }\n\n[render.ui]\nconditions = [\"*\"]\n\n[confluence]\nlabels = [\"Doc\"]\ntoc = true\nsource = \"https://git.example.org/-/blob/main/{path}\"\n",
    );
    dir.file("dkt.toml", config.as_bytes());
    dir.file(
        "docs/alone.md",
        b"<!-- site: page if=admin labels=\"pastry\" -->\n# Alone\n\n## Flow\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\n## Graph\n\n```dot\ndigraph { a -> b }\n```\n",
    );
    let out = dir.path("out");
    let run = Command::new(env!("CARGO_BIN_EXE_dkt"))
        .args(["confluence", "export", "--render", "ui"])
        .arg(dir.path("dkt.toml"))
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run dkt");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let manifest = manifest(&out);
    let alone = &manifest["pages"][3];
    assert_eq!(alone["labels"], serde_json::json!(["doc", "pastry"]));
    assert_eq!(manifest["pages"][0]["labels"], serde_json::json!(["doc"]));
    let names: Vec<&str> = alone["attachments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    let drawn = |text: &str| {
        let hash = dkt::confluence::export::sha256(text.as_bytes());
        format!("diagram-{}.svg", &hash[..12])
    };
    assert_eq!(
        names,
        [
            drawn("mermaid\nflowchart LR\n  A --> B\n"),
            drawn("dot\ndigraph { a -> b }\n"),
        ]
    );
    let svg = std::fs::read_to_string(out.join(alone["attachments"][1]["file"].as_str().unwrap()))
        .unwrap();
    assert!(svg.starts_with("<svg") && svg.contains("svg:root"), "{svg}");
    let body = std::fs::read_to_string(out.join(alone["body_file"].as_str().unwrap())).unwrap();
    let expected = "<ac:structured-macro ac:name=\"note\"><ac:rich-text-body><p>Page générée depuis <a href=\"https://git.example.org/-/blob/main/docs/alone.md\">docs/alone.md</a>. Modifier la source, pas cette page.</p></ac:rich-text-body></ac:structured-macro>\n\
<ac:structured-macro ac:name=\"panel\"><ac:parameter ac:name=\"title\">Staff only</ac:parameter><ac:rich-text-body>\n\
</ac:rich-text-body></ac:structured-macro>\n\
<ac:structured-macro ac:name=\"toc\" />\n";
    assert!(body.starts_with(expected), "{body}");
    let start = &manifest["pages"][1];
    let body = std::fs::read_to_string(out.join(start["body_file"].as_str().unwrap())).unwrap();
    assert!(!body.contains("ac:name=\"toc\""), "{body}");
}

#[test]
fn the_hash_of_a_page_changes_with_its_labels_and_its_diagrams() {
    let dir = TempDir::new("hashes");
    site(&dir);
    dir.file(
        "docs/alone.md",
        b"# Alone\n\n```dot\ndigraph { a -> b }\n```\n",
    );
    let out = dir.path("out");
    assert!(export(&dir, &out).status.success());
    let first = manifest(&out)["pages"][3]["hash"].clone();
    dir.file(
        "docs/alone.md",
        b"<!-- site: page labels=x -->\n# Alone\n\n```dot\ndigraph { a -> b }\n```\n",
    );
    assert!(export(&dir, &out).status.success());
    let labelled = manifest(&out)["pages"][3]["hash"].clone();
    assert_ne!(labelled, first);
    dir.file(
        "docs/alone.md",
        b"<!-- site: page labels=x -->\n# Alone\n\n```dot\ndigraph { a -> c }\n```\n",
    );
    assert!(export(&dir, &out).status.success());
    assert_ne!(manifest(&out)["pages"][3]["hash"], labelled);
}

#[test]
fn a_source_without_its_path_is_refused() {
    let dir = TempDir::new("nopath");
    site(&dir);
    dir.file(
        "dkt.toml",
        format!("{CONFIG}\n[confluence]\nsource = \"https://git.example.org/\"\n").as_bytes(),
    );
    let run = export(&dir, &dir.path("out"));
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("{path}"));
}

#[test]
fn the_index_document_of_a_section_is_the_page_of_its_section() {
    let dir = TempDir::new("index");
    dir.file(
        "dkt.toml",
        br#"
[site]
title = "T"

[[section]]
name = "guide"
title = "Guide"
index = "docs/guide/index.md"

[[page]]
src = "docs/guide/start.md"
section = "guide"
"#,
    );
    dir.file(
        "docs/guide/index.md",
        b"<!-- site: page labels=\"intro\" -->\n\n# Guide\n\nThe guide, with ![map](map.png).\n",
    );
    dir.file(
        "docs/guide/start.md",
        b"# Start\n\nBack to the [guide](index.md).\n",
    );
    dir.file("docs/guide/map.png", b"png bytes");
    let out = dir.path("out");
    let run = export(&dir, &out);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let manifest = manifest(&out);
    let pages = manifest["pages"].as_array().expect("pages");
    let ids: Vec<&str> = pages.iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["section:guide", "page:docs/guide/start.md"]);
    let section = &pages[0];
    assert_eq!(section["title"], "Guide");
    assert_eq!(section["labels"], serde_json::json!(["intro"]));
    assert_eq!(section["attachments"][0]["name"], "map.png");
    let body = std::fs::read_to_string(out.join(section["body_file"].as_str().unwrap())).unwrap();
    assert!(body.contains("The guide, with"), "{body}");
    assert!(
        body.ends_with("<ac:structured-macro ac:name=\"children\" />\n"),
        "{body}"
    );
    let start = std::fs::read_to_string(out.join(pages[1]["body_file"].as_str().unwrap())).unwrap();
    assert!(start.contains("ri:content-title=\"Guide\""), "{start}");
}

#[test]
fn a_table_takes_the_widths_of_its_columns_on_confluence_cloud_only() {
    let table = "| Id | Requirement |\n|---|---|\n| P1 | The page lists every requirement. |\n";
    let body = |extra: &str, page: &str| {
        let dir = TempDir::new(&format!("table-{}", extra.len() + page.len()));
        site(&dir);
        dir.file(
            "dkt.toml",
            format!("{CONFIG}\n[confluence]\n{extra}\n").as_bytes(),
        );
        dir.file(
            "docs/alone.md",
            format!("{page}# Alone\n\n{table}").as_bytes(),
        );
        let out = dir.path("out");
        let run = export(&dir, &out);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let manifest = manifest(&out);
        std::fs::read_to_string(out.join(manifest["pages"][3]["body_file"].as_str().unwrap()))
            .unwrap()
    };
    let fixed = body("", "");
    assert!(
        fixed.contains("<table data-layout=\"center\" data-table-width=\"760\">"),
        "{fixed}"
    );
    assert!(
        fixed.contains("\"760\"><colgroup><col style=\"width: "),
        "{fixed}"
    );
    let full = body("width = \"full\"", "");
    assert!(
        full.contains("<table data-layout=\"center\" data-table-width=\"1800\">"),
        "{full}"
    );
    let own = body(
        "width = \"full\"",
        "<!-- site: page width=\"fixed\" -->\n\n",
    );
    assert!(own.contains("data-table-width=\"760\""), "{own}");
    let datacenter = body("kind = \"datacenter\"", "");
    assert!(datacenter.contains("<table><tbody>\n"), "{datacenter}");
}

#[test]
fn a_page_sits_under_the_page_of_its_folder() {
    let dir = TempDir::new("tree");
    dir.file(
        "dkt.toml",
        b"[site]\ntitle = \"T\"\n\n[[section]]\nname = \"guide\"\ntitle = \"Guide\"\ndir = \"docs\"\n",
    );
    dir.file("docs/index.md", b"# Guide\n\nThe guide.\n");
    dir.file("docs/01-start.md", b"# Start\n\nText.\n");
    dir.file(
        "docs/02-apis/index.md",
        b"# APIs\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    dir.file("docs/02-apis/01-deep/index.md", b"# Deep\n\nText.\n");
    dir.file("docs/02-apis/01-deep/x.md", b"# X\n\nText.\n");
    dir.file(
        "docs/02-apis/03-disponibilite.md",
        b"# Availability\n\nText.\n",
    );
    let out = dir.path("out");
    let run = export(&dir, &out);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let manifest = manifest(&out);
    let pages = manifest["pages"].as_array().expect("pages");
    let parent = |id: &str| {
        pages
            .iter()
            .find(|p| p["id"] == id)
            .unwrap_or_else(|| panic!("no page {id}"))["parent"]
            .clone()
    };
    assert_eq!(parent("page:docs/01-start.md"), "section:guide");
    assert_eq!(parent("page:docs/02-apis/index.md"), "section:guide");
    assert_eq!(
        parent("page:docs/02-apis/01-deep/index.md"),
        "page:docs/02-apis/index.md"
    );
    assert_eq!(
        parent("page:docs/02-apis/01-deep/x.md"),
        "page:docs/02-apis/01-deep/index.md"
    );
    assert_eq!(
        parent("page:docs/02-apis/03-disponibilite.md"),
        "page:docs/02-apis/index.md"
    );
    let ids: Vec<&str> = pages.iter().map(|p| p["id"].as_str().unwrap()).collect();
    for page in pages {
        if let Some(up) = page["parent"].as_str() {
            let at = ids.iter().position(|id| *id == up).expect("a parent");
            let me = ids.iter().position(|id| *id == page["id"]).unwrap();
            assert!(at < me, "{} comes after its parent: {ids:?}", page["id"]);
        }
    }
    let apis = pages
        .iter()
        .find(|p| p["id"] == "page:docs/02-apis/index.md")
        .unwrap();
    assert_eq!(apis["title"], "APIs");
    assert!(
        apis["attachments"][0]["name"]
            .as_str()
            .is_some_and(|n| n.ends_with(".svg")),
        "{apis}"
    );
    let body = dir.read(&format!("out/{}", apis["body_file"].as_str().unwrap()));
    assert!(!body.contains("ac:name=\"children\""), "{body}");
}

#[test]
fn the_sections_keep_the_order_of_their_folders() {
    let dir = TempDir::new("order");
    dir.file(
        "dkt.toml",
        b"[site]\ntitle = \"T\"\ndir = \"docs\"\n\n[confluence]\nspace = \"X\"\n",
    );
    dir.file("docs/index.md", b"# Home\n");
    dir.file("docs/01-zeta/index.md", b"# Zeta\n");
    dir.file("docs/01-zeta/a.md", b"# A\n");
    dir.file("docs/02-alpha/index.md", b"# Alpha\n");
    dir.file("docs/02-alpha/b.md", b"# B\n");
    let out = dir.path("out");
    let run = export(&dir, &out);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let pages = manifest(&out)["pages"].as_array().unwrap().clone();
    let weight = |id: &str| {
        pages.iter().find(|p| p["id"] == id).unwrap()["weight"]
            .as_i64()
            .unwrap()
    };
    assert!(weight("section:01-zeta") < weight("section:02-alpha"));
    assert!(weight("section:02-alpha") < weight("page:docs/index.md"));
}

#[test]
fn the_banner_fills_its_marks_with_the_page_and_its_data() {
    let dir = TempDir::new("banner");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ndir = \"docs\"\n\n[data]\nrepo = \"docs\"\nteam = \"Everyone\"\n\n[confluence]\nspace = \"X\"\nsource = \"https://e.org/{path}\"\nbanner_title = \"Made from {data.repo}\"\nbanner = \"Keep out. {data.team}: [Source]({url}), {title}.\"\n"
            .as_bytes(),
    );
    dir.file("docs/index.md", b"# Home\n");
    dir.file(
        "docs/01-guide/index.md",
        b"<!-- site: page data-team=Bakers -->\n\n# Guide\n",
    );
    dir.file("docs/01-guide/a.md", b"# A\n\nText.\n");
    let out = dir.path("out");
    let run = export(&dir, &out);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let pages = manifest(&out)["pages"].as_array().unwrap().clone();
    let page = pages
        .iter()
        .find(|p| p["id"] == "page:docs/01-guide/a.md")
        .unwrap();
    let body = std::fs::read_to_string(out.join(page["body_file"].as_str().unwrap())).unwrap();
    assert!(
        body.contains("<ac:parameter ac:name=\"title\">Made from docs</ac:parameter>"),
        "{body}"
    );
    assert!(
        body.contains(
            "Keep out. Bakers: <a href=\"https://e.org/docs/01-guide/a.md\">Source</a>, A."
        ),
        "{body}"
    );
}

#[test]
fn a_folder_is_marked_in_the_manifest_with_no_body_file() {
    let dir = TempDir::new("folders");
    dir.file(
        "dkt.toml",
        b"[site]\ntitle = \"T\"\ndir = \"site\"\n\n[confluence]\nurl = \"https://example.atlassian.net/wiki\"\nspace = \"DOC\"\nlabels = [\"doc\"]\nwidth = \"full\"\n",
    );
    dir.file("site/index.md", b"# T\n");
    dir.file("site/guide/index.md", b"# Guide\n\nHow to.\n");
    dir.file(
        "site/guide/a.md",
        b"# A\n\nSee [2026](../poc/2026/index.md).\n",
    );
    dir.file(
        "site/poc/index.md",
        b"<!-- site: page folder -->\n# Poc & Design\n",
    );
    dir.file(
        "site/poc/2026/index.md",
        b"<!-- site: page folder -->\n# 2026\n",
    );
    dir.file(
        "site/poc/2026/credentials-api.md",
        b"# Credentials API\n\nText.\n",
    );
    let out = dir.path("out");
    let run = export(&dir, &out);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
    assert!(
        stderr.contains("the link to ../poc/2026/index.md"),
        "{stderr}"
    );
    let manifest = manifest(&out);
    let pages = manifest["pages"].as_array().expect("pages");
    let find = |id: &str| {
        pages
            .iter()
            .find(|p| p["id"] == id)
            .unwrap_or_else(|| panic!("no {id}: {pages:?}"))
    };
    let section = find("section:poc");
    assert_eq!(section["folder"], true);
    assert_eq!(section["title"], "Poc & Design");
    assert!(section["parent"].is_null());
    assert!(section["weight"].is_i64());
    let year = find("page:site/poc/2026/index.md");
    assert_eq!(year["folder"], true);
    assert_eq!(year["title"], "2026");
    assert_eq!(year["parent"], "section:poc");
    assert!(year["weight"].is_i64());
    for folder in [section, year] {
        assert!(folder.get("body_file").is_none(), "{folder}");
        assert!(folder.get("hash").is_none(), "{folder}");
        assert!(folder.get("width").is_none(), "{folder}");
        assert_eq!(folder["labels"], serde_json::json!([]));
        assert_eq!(folder["attachments"], serde_json::json!([]));
    }
    let page = find("page:site/poc/2026/credentials-api.md");
    assert_eq!(page["parent"], "page:site/poc/2026/index.md");
    assert!(page.get("folder").is_none());
    assert_eq!(page["labels"], serde_json::json!(["doc"]));
    assert!(find("section:guide").get("folder").is_none());
    let files: Vec<String> = std::fs::read_dir(out.join("pages"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        files.len(),
        4,
        "the home page, A, the section guide and the page below 2026: {files:?}"
    );
}
