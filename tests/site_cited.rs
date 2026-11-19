//! The files that the pages cite, served alone without an `[[asset]]` entry: where they go, what
//! stops the build, and how the reader conditions gate them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Site(PathBuf);

impl Site {
    fn new(name: &str) -> Site {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("site-cited-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the site folder");
        Site(dir)
    }

    fn file(&self, name: &str, content: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
        std::fs::write(&path, content).expect("write a file");
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap_or_else(|_| panic!("no file {name}"))
    }

    fn exists(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }

    /// The files of a folder of the site, by their path from it.
    fn files(&self, dir: &str) -> Vec<String> {
        fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir.join(rel))
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = if rel.is_empty() {
                    name
                } else {
                    format!("{rel}/{name}")
                };
                if entry.path().is_dir() {
                    walk(dir, &path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.0.join(dir), "", &mut out);
        out.sort();
        out
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dkt"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("run dkt")
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn built(s: &Site, args: &[&str]) {
    let out = s.run(args);
    assert!(out.status.success(), "{}", stderr(&out));
}

fn refused(s: &Site, args: &[&str]) -> String {
    let out = s.run(args);
    assert!(!out.status.success(), "the build passes");
    stderr(&out)
}

/// A site taken from the folder `docs`, with no `[[asset]]` entry.
fn folder_site(name: &str, theme: &str) -> Site {
    let s = Site::new(name);
    s.file(
        "dkt.toml",
        &format!(
            "[site]\ntitle = \"S\"\ntheme = \"{theme}\"\ndir = \"docs\"\nbase_url = \"https://x.example/s\"\n"
        ),
    );
    s.file(
        "docs/index.md",
        "# Home\n\nThe home ![logo](img/logo.png).\n",
    );
    s.file(
        "docs/guide/index.md",
        "# Guide\n\nThe guide ![logo](../img/logo.png).\n",
    );
    s.file(
        "docs/guide/page.md",
        "# Page\n\nRead [the manual](files/manual.pdf#page=2) and see ![a shot](shots/a.png).\n\n<!-- site: figure src=shots/b.png alt=\"B\" caption=\"B\" -->\n",
    );
    s.file("docs/img/logo.png", "logo");
    s.file("docs/img/unused.png", "unused");
    s.file("docs/guide/files/manual.pdf", "pdf");
    s.file("docs/guide/shots/a.png", "a");
    s.file("docs/guide/shots/b.png", "b");
    s.file("docs/guide/shots/draft.png", "draft");
    s
}

#[test]
fn a_cited_file_is_served_at_its_path_from_the_folder_of_the_site() {
    for theme in ["docs", "embed"] {
        let s = folder_site(&format!("folder-{theme}"), theme);
        built(&s, &["site", "dkt.toml", "-o", "out"]);
        let pages = if theme == "embed" {
            s.read("out/guide/page/fragment.html")
        } else {
            s.read("out/guide/page/index.html")
        };
        assert!(
            pages.contains("href=\"/s/guide/files/manual.pdf#page=2\""),
            "{theme}: {pages}"
        );
        assert!(pages.contains("src=\"/s/guide/shots/a.png\""), "{pages}");
        assert!(pages.contains("src=\"/s/guide/shots/b.png\""), "{pages}");
        let files = s.files("out");
        for kept in [
            "img/logo.png",
            "guide/files/manual.pdf",
            "guide/shots/a.png",
            "guide/shots/b.png",
        ] {
            assert!(
                files.iter().any(|f| f == kept),
                "{theme}: {kept} in {files:?}"
            );
            assert_eq!(
                s.read(&format!("out/{kept}")),
                s.read(&format!("docs/{kept}"))
            );
        }
        for left in ["img/unused.png", "guide/shots/draft.png"] {
            assert!(!s.exists(&format!("out/{left}")), "{theme}: {left}");
        }
        assert!(
            !files
                .iter()
                .any(|f| f.ends_with(".md") && f.starts_with("guide/")),
            "{theme}: no document is copied: {files:?}"
        );
        assert_eq!(
            files.iter().filter(|f| f.ends_with("logo.png")).count(),
            1,
            "{theme}: a file cited by 2 pages is written once: {files:?}"
        );
    }
}

#[test]
fn a_site_with_a_list_of_pages_serves_its_files_from_the_folder_of_the_properties() {
    let s = Site::new("list");
    s.file(
        "dkt.toml",
        "[site]\ntitle = \"S\"\ntheme = \"docs\"\nbase_url = \"https://x.example/s\"\n\n[[page]]\nsrc = \"guide/a.md\"\nurl = \"/a/\"\n",
    );
    s.file("guide/a.md", "# A\n\n![x](shots/x.png)\n");
    s.file("guide/shots/x.png", "x");
    built(&s, &["site", "dkt.toml", "-o", "out"]);
    assert!(
        s.read("out/a/index.html")
            .contains("src=\"/s/guide/shots/x.png\"")
    );
    assert_eq!(s.read("out/guide/shots/x.png"), "x");
}

#[test]
fn a_cited_file_that_does_not_exist_stops_the_build() {
    let s = folder_site("missing", "docs");
    s.file("docs/guide/page.md", "# Page\n\n![gone](shots/gone.png)\n");
    let err = refused(&s, &["site", "dkt.toml", "-o", "out"]);
    assert!(err.contains("shots/gone.png"), "{err}");
    let err = refused(&s, &["site", "dkt.toml", "-o", "out", "--no-lint"]);
    assert!(
        err.contains("docs/guide/page.md: shots/gone.png: it does not exist"),
        "{err}"
    );
    s.file(
        "docs/guide/page.md",
        "# Page\n\n<!-- site: page slides music=gone.ogg -->\n\nText.\n",
    );
    let err = refused(&s, &["site", "dkt.toml", "-o", "out", "--no-lint"]);
    assert!(err.contains("gone.ogg"), "{err}");
}

#[test]
fn a_cited_file_outside_the_folder_of_the_site_is_refused() {
    let s = folder_site("outside", "docs");
    s.file("outside.png", "outside");
    s.file(
        "docs/guide/page.md",
        "# Page\n\n![out](../../outside.png)\n",
    );
    let err = refused(&s, &["site", "dkt.toml", "-o", "out", "--no-lint"]);
    assert!(
        err.contains(
            "docs/guide/page.md: ../../outside.png: it lies outside docs, the folder of the site"
        ),
        "{err}"
    );
    assert!(err.contains("[[asset]]"), "{err}");
    s.file("docs/guide/page.md", "# Page\n\n![out](../../../up.png)\n");
    let err = refused(&s, &["site", "dkt.toml", "-o", "out", "--no-lint"]);
    assert!(err.contains("it lies outside docs"), "{err}");
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_out_of_the_folder_of_the_site_is_refused() {
    let s = folder_site("symlink", "docs");
    s.file("secret.txt", "secret");
    std::os::unix::fs::symlink(s.0.join("secret.txt"), s.0.join("docs/guide/shots/c.png"))
        .expect("a symbolic link");
    s.file("docs/guide/page.md", "# Page\n\n![c](shots/c.png)\n");
    let err = refused(&s, &["site", "dkt.toml", "-o", "out", "--no-lint"]);
    assert!(err.contains("through a symbolic link"), "{err}");
    assert!(!s.exists("out/guide/shots/c.png"));
}

#[test]
fn an_asset_entry_keeps_serving_its_files_and_a_clash_stops_the_build() {
    let s = folder_site("asset", "docs");
    let props = s.read("dkt.toml");
    s.file(
        "dkt.toml",
        &format!("{props}\n[[asset]]\nsrc = \"docs/img\"\nurl = \"/media\"\n"),
    );
    built(&s, &["site", "dkt.toml", "-o", "out"]);
    assert!(
        s.read("out/guide/index.html")
            .contains("src=\"/s/media/logo.png\"")
    );
    assert!(s.exists("out/media/logo.png"));
    assert!(!s.exists("out/img/logo.png"), "no copy beside the asset");

    s.file(
        "dkt.toml",
        &format!("{props}\n[[asset]]\nsrc = \"pics\"\nurl = \"/guide/shots\"\n"),
    );
    s.file("pics/a.png", "another a");
    let err = refused(&s, &["site", "dkt.toml", "-o", "out"]);
    assert!(
        err.contains("it would be served at /s/guide/shots/a.png, where an [[asset]] entry serves")
            && err.contains("pics/a.png"),
        "{err}"
    );

    let absolute = s.0.join("pics");
    s.file(
        "dkt.toml",
        &format!(
            "{props}\n[[asset]]\nsrc = \"{}\"\nurl = \"/guide/shots\"\n",
            absolute.display()
        ),
    );
    let err = refused(&s, &["site", "dkt.toml", "-o", "out"]);
    assert!(
        err.contains(&format!(
            "it would be served at /s/guide/shots/a.png, where an [[asset]] entry serves {}",
            absolute.join("a.png").display()
        )),
        "an asset named by an absolute path: {err}"
    );
}

#[test]
fn an_address_and_an_anchor_are_not_files() {
    let s = folder_site("addresses", "docs");
    s.file(
        "docs/guide/page.md",
        "# Page\n\n## Top\n\n[a](https://e.example/a.png), [b](#top), [c](/abs/c.png), [d](mailto:a@b.example) ![e](https://e.example/e.png)\n",
    );
    // The check refuses the address of the site that names no file, so it does not run.
    built(&s, &["site", "dkt.toml", "-o", "out", "--no-lint"]);
    let page = s.read("out/guide/page/index.html");
    for href in [
        "href=\"https://e.example/a.png\"",
        "href=\"#top\"",
        "href=\"/abs/c.png\"",
        "src=\"https://e.example/e.png\"",
    ] {
        assert!(page.contains(href), "{href}: {page}");
    }
    assert!(!s.exists("out/abs"));
    assert!(!s.exists("out/guide/shots"));
}

#[test]
fn a_cited_sound_is_signed_with_the_version_of_its_file() {
    let s = folder_site("sound", "docs");
    s.file(
        "docs/guide/page.md",
        "<!-- site: page slides music=snd/pad.ogg -->\n\n# Page\n\nText.\n\n<!-- site: slide audio=snd/intro.mp3 -->\n\n## Next\n\nMore.\n",
    );
    s.file("docs/guide/snd/pad.ogg", "OggS");
    s.file("docs/guide/snd/intro.mp3", "ID3");
    s.file("docs/guide/snd/unused.mp3", "ID3");
    built(&s, &["site", "dkt.toml", "-o", "out"]);
    let page = s.read("out/guide/page/index.html");
    for name in ["pad.ogg", "intro.mp3"] {
        let at = page
            .find(&format!("/s/guide/snd/{name}?v="))
            .unwrap_or_else(|| panic!("{name}: {page}"));
        let version: String = page[at..]
            .split("?v=")
            .nth(1)
            .unwrap()
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        assert_eq!(version.len(), 10, "{name}: {page}");
        assert!(s.exists(&format!("out/guide/snd/{name}")), "{name}");
    }
    assert!(!s.exists("out/guide/snd/unused.mp3"));
}

#[test]
fn the_theme_embed_refuses_a_cited_name_that_it_never_writes() {
    let s = folder_site("embed-names", "embed");
    s.file("docs/guide/page.md", "# Page\n\n![x](shots/_x.png)\n");
    s.file("docs/guide/shots/_x.png", "x");
    let err = refused(&s, &["site", "dkt.toml", "-o", "out"]);
    assert!(err.contains("the theme embed writes no name"), "{err}");
}

/// A folder site with conditions, whose pages cite files without an `[[asset]]` entry.
fn gated_site(name: &str, theme: &str) -> Site {
    let s = Site::new(name);
    s.file(
        "dkt.toml",
        &format!(
            r#"[site]
title = "S"
theme = "{theme}"
dir = "docs"
base_url = "https://x.example/s"

[reader]
role = ["customer", "staff"]
feature = "*"

[conditions]
admin = {{ if = "role = staff" }}
beta = {{ if = "feature = beta" }}

[render.ui]
conditions = ["*"]

[render.partners]
conditions = ["beta"]
"#
        ),
    );
    s.file(
        "docs/index.md",
        "# Home\n\nThe home ![both](img/both.png).\n",
    );
    s.file(
        "docs/guide/open.md",
        "# Open\n\nOpen lede ![free](../img/free.png).\n\n<!-- site: if admin -->\n\nStaff ![staff](../img/staff.png) and ![both](../img/both.png).\n\n<!-- site: end if -->\n\n<!-- site: if beta -->\n\nBeta ![beta](../img/beta.png).\n\n<!-- site: end if -->\n",
    );
    s.file(
        "docs/guide/admin.md",
        "<!-- site: page if=\"admin\" -->\n\n# Admin\n\nAdmin lede ![admin](../img/admin.png).\n",
    );
    for f in ["free", "both", "staff", "beta", "admin"] {
        s.file(&format!("docs/img/{f}.png"), f);
    }
    s
}

#[test]
fn a_file_cited_only_under_a_condition_follows_the_render() {
    for theme in ["docs", "embed"] {
        let s = gated_site(&format!("public-{theme}"), theme);
        built(&s, &["site", "dkt.toml", "-o", "out"]);
        for kept in ["free", "both"] {
            assert!(s.exists(&format!("out/img/{kept}.png")), "{theme}: {kept}");
        }
        for gated in ["staff", "beta", "admin"] {
            assert!(
                !s.exists(&format!("out/img/{gated}.png")),
                "{theme}: without a render, {gated} is written"
            );
        }

        let s = gated_site(&format!("partners-{theme}"), theme);
        built(
            &s,
            &["site", "dkt.toml", "-o", "out", "--render", "partners"],
        );
        for kept in ["free", "both", "beta"] {
            assert!(s.exists(&format!("out/img/{kept}.png")), "{theme}: {kept}");
        }
        for gated in ["staff", "admin"] {
            assert!(
                !s.exists(&format!("out/img/{gated}.png")),
                "{theme}: a render that drops {gated} writes it"
            );
        }
    }
}

#[test]
fn the_manifest_lists_a_gated_cited_file_and_prune_drops_it() {
    let s = gated_site("manifest", "embed");
    built(&s, &["site", "dkt.toml", "-o", "out", "--render", "ui"]);
    for f in ["free", "both", "staff", "beta", "admin"] {
        assert!(s.exists(&format!("out/img/{f}.png")), "{f}");
    }
    let manifest = s.read("out/manifest.json");
    for (file, list) in [
        ("staff", "\"admin\""),
        ("admin", "\"admin\""),
        ("beta", "\"beta\""),
    ] {
        assert!(
            manifest.contains(&format!("\"img/{file}.png\": [\n      {list}\n    ]")),
            "{file}: {manifest}"
        );
    }
    for public in ["free", "both"] {
        assert!(
            !manifest.contains(&format!("img/{public}.png")),
            "a file cited without a condition is public: {manifest}"
        );
    }
    s.file(
        "customer.json",
        "{\"role\": [\"customer\"], \"feature\": []}",
    );
    built(
        &s,
        &["prune", "out", "--reader", "customer.json", "-o", "seen"],
    );
    for kept in ["free", "both"] {
        assert!(s.exists(&format!("seen/img/{kept}.png")), "{kept}");
    }
    for gated in ["staff", "beta", "admin"] {
        assert!(!s.exists(&format!("seen/img/{gated}.png")), "{gated}");
    }
}

#[test]
fn a_language_serves_the_twin_of_a_cited_file_beside_it() {
    let s = folder_site("languages", "docs");
    let props = s.read("dkt.toml");
    s.file(
        "dkt.toml",
        &props.replace(
            "dir = \"docs\"\n",
            "dir = \"docs\"\nlanguages = [\"en\", \"fr\"]\n",
        ),
    );
    s.file(
        "docs/guide/page.fr.md",
        "# Page\n\n![une vue](shots/a.png)\n",
    );
    s.file("docs/guide/shots/a.fr.png", "a fr");
    built(&s, &["site", "dkt.toml", "-o", "out"]);
    assert!(
        s.read("out/fr/guide/page/index.html")
            .contains("src=\"/s/guide/shots/a.fr.png\"")
    );
    assert!(
        s.read("out/guide/page/index.html")
            .contains("src=\"/s/guide/shots/a.png\"")
    );
    assert_eq!(s.read("out/guide/shots/a.fr.png"), "a fr");
    assert_eq!(s.read("out/guide/shots/a.png"), "a");
    assert!(
        !s.exists("out/fr/guide/shots"),
        "the languages share the files"
    );
}
