//! End-to-end tests of `dkt site`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("dkt-site-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    fn file(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
        std::fs::write(&path, content).expect("write file");
        path
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn exists(&self, name: &str) -> bool {
        self.0.join(name).exists()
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
base_url = "https://example.com/t"

[[nav]]
name = "Tour"
url = "/tour/"

[home]
template = "index.html"

[[section]]
name = "guides"
title = "Guides"

[[page]]
src = "README.md"
url = "/tour/"

[[page]]
glob = "docs/guides/*.md"
section = "guides"

[[asset]]
src = "docs/img"
url = "/img/"

[data]
repo = "https://github.com/o/r"

[data.home]
lede = "Hello"
"#;

fn site(dir: &TempDir) {
    dir.file("dkt.toml", CONFIG);
    dir.file(
        "templates/page.html",
        "<title>{{ page.title }} | {{ site.title }}</title><nav>{% for n in site.nav %}<a href=\"{{ n.url }}\">{{ n.name }}</a>{% endfor %}</nav>{{ page.content }}",
    );
    dir.file(
        "templates/section.html",
        "<h1>{{ section.title }}</h1>{% for p in section.pages %}<a href=\"{{ p.url }}\">{{ p.nav_title }}</a>{% endfor %}",
    );
    dir.file("templates/index.html", "<h1>{{ data.home.lede }}</h1>");
    dir.file(
        "README.md",
        "# Tour\n\nSee [the guide](docs/guides/a.md#start), [the code](https://example.com/main.rs) and ![shot](docs/img/x.png).\n",
    );
    dir.file(
        "docs/guides/a.md",
        "# A\n\nlede\n\n## Start\n\n<!-- site: page nav-title=\"Alpha\" -->\n",
    );
    dir.file(
        "docs/guides/b.md",
        "# B\n\nlede of b\n\nBack to [a](a.md#start).\n\n<!-- site: figure src=../img/shot-light.png dark=../img/shot-dark.png caption=Shot -->\n",
    );
    dir.file(
        "docs/guides/secret.md",
        "# Secret\n\n<!-- site: page hide -->\n",
    );
    dir.file("docs/img/x.png", "png");
    dir.file("docs/img/shot-light.png", "png");
    dir.file("docs/img/shot-dark.png", "png");
    dir.file("src/main.rs", "fn main() {}\n");
}

fn build(dir: &TempDir, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dkt"))
        .arg("site")
        .arg(dir.path("dkt.toml"))
        .arg("-o")
        .arg(dir.path("public"))
        .args(extra)
        .output()
        .expect("run dkt site")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn builds_the_pages_with_their_links() {
    let dir = TempDir::new("pages");
    site(&dir);
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));

    let tour = dir.read("public/tour/index.html");
    assert!(tour.contains("<title>Tour | T</title>"), "{tour}");
    assert!(tour.contains(r#"<a href="/t/tour/">Tour</a>"#), "{tour}");
    assert!(tour.contains(r#"href="/t/guides/a/#start""#), "{tour}");
    assert!(
        tour.contains(r#"href="https://example.com/main.rs""#),
        "{tour}"
    );
    assert!(tour.contains(r#"src="/t/img/x.png""#), "{tour}");

    let b = dir.read("public/guides/b/index.html");
    assert!(b.contains(r#"href="/t/guides/a/#start""#), "{b}");
    assert!(b.contains(r#"srcset="/t/img/shot-dark.png""#), "{b}");
    assert!(b.contains(r#"src="/t/img/shot-light.png""#), "{b}");

    assert!(dir.read("public/index.html").contains("<h1>Hello</h1>"));
    assert!(dir.path("public/img/x.png").exists());
}

#[test]
fn a_section_lists_its_pages_in_order_with_their_menu_titles() {
    let dir = TempDir::new("section");
    site(&dir);
    dir.file(
        "docs/guides/index.md",
        "# Guides\n\n- [B](b.md)\n- [A](a.md)\n",
    );
    assert!(build(&dir, &[]).status.success());
    let index = dir.read("public/guides/index.html");
    let b = index.find(">B<").expect("b is listed");
    let a = index
        .find(">Alpha<")
        .expect("a is listed by its menu title");
    assert!(b < a, "the index of the folder of the glob holds: {index}");
    assert!(!index.contains("Secret"), "{index}");
}

#[test]
fn a_hidden_page_is_not_written() {
    let dir = TempDir::new("hidden");
    site(&dir);
    assert!(build(&dir, &[]).status.success());
    assert!(!dir.path("public/guides/secret").exists());
}

#[test]
fn a_broken_link_stops_the_build_unless_the_check_is_off() {
    let dir = TempDir::new("lint");
    site(&dir);
    dir.file("docs/guides/b.md", "# B\n\n[nowhere](missing.md)\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("docs/guides/b.md:3:"),
        "{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains("link-file"), "{}", stderr(&out));
    assert!(
        !dir.path("public").exists(),
        "nothing is written when the check fails"
    );
    assert!(build(&dir, &["--no-lint"]).status.success());
}

#[test]
fn a_directory_dkt_did_not_make_is_not_cleared() {
    let dir = TempDir::new("clear");
    site(&dir);
    dir.file("public/mine.txt", "keep");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("not cleared"), "{}", stderr(&out));
    assert!(Path::new(&dir.path("public/mine.txt")).exists());
}

#[test]
fn a_second_build_replaces_the_first() {
    let dir = TempDir::new("again");
    site(&dir);
    assert!(build(&dir, &[]).status.success());
    dir.file("public/stale.html", "old");
    assert!(build(&dir, &[]).status.success());
    assert!(!dir.path("public/stale.html").exists());
}

#[test]
fn the_base_address_can_be_replaced() {
    let dir = TempDir::new("base");
    site(&dir);
    assert!(
        build(&dir, &["--base-url", "http://localhost:8/preview"])
            .status
            .success()
    );
    let tour = dir.read("public/tour/index.html");
    assert!(
        tour.contains(r#"href="/preview/guides/a/#start""#),
        "{tour}"
    );
}

#[test]
fn a_theme_supplies_templates_and_files_and_the_site_wins() {
    let dir = TempDir::new("theme");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"shared\"\nstatic = \"own\"\n\n[home]\ntemplate = \"index.html\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n\ntext\n");
    dir.file(
        "shared/templates/base.html",
        "<body>{% block main %}{% endblock %}</body>",
    );
    dir.file(
        "shared/templates/page.html",
        "{% extends \"base.html\" %}{% block main %}shared page{% endblock %}",
    );
    dir.file(
        "shared/templates/index.html",
        "{% extends \"base.html\" %}{% block main %}shared home{% endblock %}",
    );
    dir.file("shared/static/theme.css", "shared css");
    dir.file("shared/static/both.css", "from the theme");
    dir.file(
        "templates/page.html",
        "{% extends \"base.html\" %}{% block main %}own page: {{ page.content }}{% endblock %}",
    );
    dir.file("own/both.css", "from the site");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let widgets = "<link rel=\"stylesheet\" href=\"/theme-vars.css\">\n<link rel=\"stylesheet\" href=\"/content.css\">\n<link rel=\"stylesheet\" href=\"/widgets.css\">\n";
    let script = "<script src=\"/widgets.js\" defer></script>\n";
    assert_eq!(
        dir.read("public/a/index.html"),
        format!(
            "{widgets}<body class=\"dkt\">own page: <h1 id=\"a\">A</h1>\n<p>text</p>\n{script}</body>"
        )
    );
    assert_eq!(
        dir.read("public/index.html"),
        format!("{widgets}<body class=\"dkt\">shared home{script}</body>")
    );
    assert_eq!(dir.read("public/theme.css"), "shared css");
    assert_eq!(dir.read("public/both.css"), "from the site");
}

#[test]
fn a_built_in_theme_is_named_and_a_directory_of_that_name_wins() {
    let dir = TempDir::new("builtin");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[home]\ntemplate = \"index.html\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n\ntext\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.read("public/a/index.html").contains("docs.css"));
    assert!(dir.read("public/index.html").contains("<h1>T</h1>"));
    assert!(dir.read("public/docs.css").contains("--bg"));
    assert!(dir.read("public/docs.js").contains("theme"));

    dir.file("docs/templates/page.html", "own docs page");
    dir.file("docs/templates/index.html", "own docs home");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/a/index.html");
    assert!(page.contains("own docs page"), "{page}");
    assert!(!page.contains("docs.css"), "{page}");
}

#[test]
fn a_site_that_names_no_theme_gets_docs() {
    let dir = TempDir::new("default-theme");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n\ntext\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.read("public/a/index.html").contains("docs.css"));
    assert!(dir.read("public/docs.css").contains("--bg"));
}

#[test]
fn every_built_in_theme_builds_a_site() {
    for theme in ["docs", "paper", "plain"] {
        let dir = TempDir::new(&format!("each-{theme}"));
        dir.file(
            "dkt.toml",
            &format!("[site]\ntitle = \"T\"\ntheme = \"{theme}\"\n\n[[nav]]\nname = \"Home\"\nurl = \"/\"\n\n[home]\ntemplate = \"index.html\"\n\n[[section]]\nname = \"g\"\ntitle = \"Guides\"\nsidebar = true\n\n[[page]]\nsrc = \"a.md\"\nsection = \"g\"\n"),
        );
        dir.file("a.md", "# A\n\ntext\n\n## Part\n\nmore\n");
        let out = build(&dir, &[]);
        assert!(out.status.success(), "{theme}: {}", stderr(&out));
        assert!(
            dir.read("public/g/a/index.html").contains("Part"),
            "{theme}"
        );
        assert!(dir.read("public/index.html").contains("Guides"), "{theme}");
        assert!(
            dir.read("public/g/index.html").contains("Guides"),
            "{theme}"
        );
        assert!(
            dir.read(&format!("public/{theme}.css")).len() > 100,
            "{theme}"
        );
        assert!(
            dir.read("public/g/a/index.html").contains("search.js"),
            "{theme}"
        );
        assert!(dir.exists("public/search.js"), "{theme}");
        assert!(dir.exists("public/search.json"), "{theme}");
    }
}

#[test]
fn a_directory_that_is_not_a_theme_does_not_hide_a_built_in_theme() {
    let dir = TempDir::new("docs-folder");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"docs/a.md\"\n",
    );
    dir.file("docs/a.md", "# A\n\ntext\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.read("public/a/index.html").contains("docs.css"));
}

#[test]
fn an_unknown_theme_stops_the_build_and_names_the_built_in_ones() {
    let dir = TempDir::new("unknown-theme");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"nothing\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n\ntext\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(
        err.contains("nothing")
            && err.contains("docs")
            && err.contains("paper")
            && err.contains("plain"),
        "{err}"
    );
}

#[test]
fn a_template_cannot_reach_outside_its_directories() {
    let dir = TempDir::new("outside");
    dir.file("secret.txt", "secret");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n");
    dir.file("templates/page.html", "{% include \"../secret.txt\" %}");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
}

#[test]
fn a_site_gets_an_index_of_its_titles_unless_it_turns_search_off() {
    let dir = TempDir::new("search");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\nbase_url = \"https://x.io/p\"\n\n[[page]]\nsrc = \"a.md\"\n\n[[page]]\nsrc = \"b.md\"\n",
    );
    dir.file(
        "a.md",
        "# A page\n\nAbout whales.\n\n## The sea\n\n<!-- site: alias words=\"ocean deep\" -->\ntext\n\n### Deep water\n\ntext\n",
    );
    dir.file(
        "b.md",
        "# Hidden from search\n\n<!-- site: page no-search -->\n\ntext\n",
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let index = dir.read("public/search.json");
    assert_eq!(
        index,
        concat!(
            "[{\"t\":\"A page\",\"p\":\"A page\",\"u\":\"/p/a/\",\"l\":1,\"d\":\"About whales.\"},",
            "{\"t\":\"The sea\",\"p\":\"A page\",\"u\":\"/p/a/#the-sea\",\"l\":2,\"a\":\"ocean deep\"},",
            "{\"t\":\"Deep water\",\"p\":\"A page\",\"u\":\"/p/a/#deep-water\",\"l\":3,\"b\":\"The sea\"}]"
        )
    );
    assert!(dir.read("public/a/index.html").contains("search.js"));
    assert!(dir.exists("public/search.js"));
    assert!(dir.exists("public/b/index.html"));
}

#[test]
fn a_site_that_turns_search_off_has_no_index() {
    let dir = TempDir::new("no-search");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\nsearch = false\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n\ntext\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!dir.exists("public/search.json"));
    assert!(!dir.read("public/a/index.html").contains("search.js"));
}

#[test]
fn a_page_names_its_format_and_a_text_of_haproxy_is_converted() {
    let dir = TempDir::new("format");
    dir.file(
        "dkt.toml",
        r#"
[site]
title = "H"
base_url = "https://example.com/h"

[[nav]]
name = "Home"
url = "/"

[[section]]
name = "3.4"
title = "3.4"

[[page]]
src = "3.4/configuration.txt"
format = "haproxy"
section = "3.4"

[[page]]
src = "3.4/notes.md"
section = "3.4"
"#,
    );
    dir.file(
        "templates/page.html",
        "<title>{{ page.title }}</title>{{ page.content }}",
    );
    dir.file(
        "3.4/configuration.txt",
        "                          HAProxy\n                    Configuration Manual\n                       version 3.4\n\n\nSummary\n-------\n\n1.      First\n\n\n1. First\n--------\n\nSome text.\n",
    );
    dir.file("3.4/notes.md", "# Notes\n\nA note.\n");
    let out = build(&dir, &["--no-lint"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/3.4/configuration/index.html");
    assert!(page.contains("Configuration Manual"), "{page}");
    assert!(page.contains("Some text."), "{page}");
    assert!(dir.read("public/3.4/notes/index.html").contains("A note."));
}

#[test]
fn a_file_of_an_unknown_format_is_refused_with_the_way_to_name_it() {
    let dir = TempDir::new("noformat");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"H\"\nbase_url = \"https://example.com/h\"\n[[page]]\nsrc = \"a.xyz\"\n",
    );
    dir.file("a.xyz", "text\n");
    let out = build(&dir, &["--no-lint"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("format"), "{}", stderr(&out));
}

#[test]
fn the_home_page_shows_a_document_and_what_follows_its_first_paragraph() {
    let dir = TempDir::new("home");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"H\"\nbase_url = \"https://example.com/h\"\n[home]\ntemplate = \"index.html\"\nsrc = \"home.md\"\n",
    );
    dir.file(
        "templates/index.html",
        "<title>{{ page.title }}</title><p class=\"d\">{{ page.description }}</p><div class=\"rest\">{{ page.rest }}</div>",
    );
    dir.file(
        "home.md",
        "# The home\n\nThe lede.\n\n## More\n\nSee [x](#more) and https://example.org/a.\n",
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let home = dir.read("public/index.html");
    assert!(home.contains("<title>The home</title>"), "{home}");
    assert!(home.contains("<p class=\"d\">The lede.</p>"), "{home}");
    assert!(home.contains("<h2 id=\"more\">"), "{home}");
    assert!(!home.contains("<h1"), "{home}");
}

#[test]
fn a_site_gives_its_colours_for_both_appearances_and_refuses_a_bad_one() {
    let dir = TempDir::new("colors");
    let config = |extra: &str| {
        format!(
            "[site]\ntitle = \"H\"\nbase_url = \"https://example.com/h\"\n[home]\ntemplate = \"index.html\"\n{extra}"
        )
    };
    dir.file(
        "templates/index.html",
        "{% extends \"base.html\" %}{% block main %}x{% endblock %}",
    );
    dir.file(
        "dkt.toml",
        &config("[colors.light]\naccent = \"#1d4ed8\"\n[colors.dark]\naccent = \"#7aa2ff\"\n"),
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let home = dir.read("public/index.html");
    // The links follow the accent when the site does not colour them.
    assert!(
        home.contains(":root { --accent: #1d4ed8; --link: #1d4ed8; }"),
        "{home}"
    );
    assert!(
        home.contains("[data-theme=\"dark\"] { --accent: #7aa2ff; --link: #7aa2ff; }"),
        "{home}"
    );

    dir.file(
        "dkt.toml",
        &config("[colors.light]\naccent = \"red; } body { display: none\"\n"),
    );
    let out = build(&dir, &["--no-lint"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("not a colour"), "{}", stderr(&out));
}

fn two_sections(dir: &TempDir) {
    dir.file(
        "dkt.toml",
        r#"
[site]
title = "S"
base_url = "https://example.com/s"

[home]
template = "index.html"
src = "home.md"

[[section]]
name = "a"
title = "A"

[[section]]
name = "b"
title = "B"

[[page]]
src = "a/doc.md"
section = "a"

[[page]]
src = "b/doc.md"
section = "b"
"#,
    );
    dir.file(
        "templates/page.html",
        "<title>{{ page.title }}</title>{{ page.content }}",
    );
    dir.file(
        "templates/section.html",
        "<h1>{{ section.title }}</h1>{% for p in section.pages %}<a href=\"{{ p.url }}\">{{ p.title }}</a>{% endfor %}",
    );
    dir.file(
        "templates/index.html",
        "<title>{{ page.title }}</title>{{ page.rest }}",
    );
    dir.file("home.md", "# Home\n\nlede\n\n## First text\n");
    dir.file("a/doc.md", "# Doc of a\n\nold text\n");
    dir.file("b/doc.md", "# Doc of b\n\ntext of b\n");
}

#[test]
fn a_partial_build_rebuilds_what_it_is_asked_and_leaves_the_rest() {
    let dir = TempDir::new("partial");
    two_sections(&dir);
    assert!(build(&dir, &[]).status.success());
    let b_before = dir.read("public/b/doc/index.html");

    // The documents of the section b are not there any more, and the build does not need them.
    std::fs::remove_file(dir.path("b/doc.md")).expect("remove");
    dir.file("a/doc.md", "# Doc of a\n\nnew text\n");
    dir.file("home.md", "# Home\n\nlede\n\n## Second text\n");
    let out = build(&dir, &["--only", "section:a", "--only", "home"]);
    assert!(out.status.success(), "{}", stderr(&out));

    assert!(dir.read("public/a/doc/index.html").contains("new text"));
    assert!(dir.read("public/index.html").contains("Second text"));
    assert_eq!(dir.read("public/b/doc/index.html"), b_before);
    let index = dir.read("public/search.json");
    assert!(index.contains("Doc of b"), "{index}");
    assert!(index.contains("Doc of a"), "{index}");
    assert_eq!(index.matches("\"u\":\"/s/a/doc/\"").count(), 1, "{index}");
}

#[test]
fn a_partial_build_names_what_it_cannot_find() {
    let dir = TempDir::new("partial-names");
    two_sections(&dir);
    let out = build(&dir, &["--only", "section:nope"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("no section 'nope'"),
        "{}",
        stderr(&out)
    );
    let out = build(&dir, &["--only", "colour"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("expected home"), "{}", stderr(&out));
}

#[test]
fn a_page_takes_its_title_from_the_properties_and_tells_its_section_in_the_search() {
    let dir = TempDir::new("title");
    two_sections(&dir);
    let toml = dir.read("dkt.toml").replace(
        "src = \"a/doc.md\"\nsection = \"a\"",
        "src = \"a/doc.md\"\ntitle = \"Short\"\nsection = \"a\"",
    );
    dir.file("dkt.toml", &toml);
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/a/doc/index.html");
    assert!(page.contains("<h1 id=\"short\">"), "{page}");
    assert!(!page.contains("Doc of a"), "{page}");
    let index = dir.read("public/search.json");
    assert!(index.contains("\"t\":\"Short - A\""), "{index}");
    assert!(index.contains("\"t\":\"Doc of b - B\""), "{index}");
}

#[test]
fn a_title_does_not_go_with_a_glob() {
    let dir = TempDir::new("title-glob");
    two_sections(&dir);
    let toml = dir.read("dkt.toml").replace(
        "src = \"b/doc.md\"\nsection = \"b\"",
        "glob = \"b/*.md\"\ntitle = \"No\"\nsection = \"b\"",
    );
    dir.file("dkt.toml", &toml);
    let out = build(&dir, &["--no-lint"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("a title goes with a src"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn every_theme_demo_of_the_examples_has_a_home_and_its_pages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("theme-demos");
    let mut demos = 0;
    for entry in std::fs::read_dir(root.join("examples/themes")).expect("the demos") {
        let file = entry.expect("an entry").path();
        if file.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let out = tmp.join(file.file_stem().expect("a name"));
        let _ = std::fs::remove_dir_all(&out);
        let built = std::process::Command::new(env!("CARGO_BIN_EXE_dkt"))
            .arg("site")
            .arg(&file)
            .arg("-o")
            .arg(&out)
            .output()
            .expect("run dkt site");
        assert!(
            built.status.success(),
            "{}: {}",
            file.display(),
            String::from_utf8_lossy(&built.stderr)
        );
        for page in ["index.html", "guide/index.html", "guide/tour/index.html"] {
            assert!(out.join(page).exists(), "{} has no {page}", file.display());
        }
        demos += 1;
    }
    assert!(demos >= 4, "{demos} demos");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_theme_of_its_own_gets_the_widgets_without_naming_them() {
    let dir = TempDir::new("widgets-theme");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"mine\"\nbase_url = \"https://example.com/sub\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file(
        "a.md",
        "# A\n\n<!-- site: widget tabs -->\n## One\n\nx\n\n## Two\n\ny\n<!-- site: end -->\n",
    );
    dir.file(
        "mine/templates/base.html",
        "<html><head><title>T</title></head><body>{% block main %}{% endblock %}</body></html>",
    );
    dir.file(
        "mine/templates/page.html",
        "{% extends \"base.html\" %}{% block main %}{{ page.content }}{% endblock %}",
    );
    dir.file("mine/static/widgets.css", "from the theme");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/a/index.html");
    assert!(
        page.contains("<script src=\"/sub/widgets.js\" defer></script>"),
        "{page}"
    );
    assert!(
        page.contains("<link rel=\"stylesheet\" href=\"/sub/content.css\">"),
        "{page}"
    );
    assert!(dir.exists("public/widgets.js"));
    assert!(dir.exists("public/widgets-extra.js"));
    assert!(dir.exists("public/content.css"));
    assert_eq!(dir.read("public/widgets.css"), "from the theme");
}

#[test]
fn a_built_in_theme_loads_the_widgets_once() {
    let dir = TempDir::new("widgets-builtin");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n\ntext\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/a/index.html");
    assert_eq!(page.matches("widgets.js").count(), 1, "{page}");
    assert_eq!(page.matches("widgets.css").count(), 1, "{page}");
    assert_eq!(page.matches("content.css").count(), 1, "{page}");
}

#[test]
fn a_link_to_a_file_that_an_asset_directory_leaves_out_stops_the_build() {
    let dir = TempDir::new("unserved");
    site(&dir);
    let config = CONFIG.replace(
        "url = \"/img/\"\n",
        "url = \"/img/\"\nexclude = [\"*.psd\"]\n",
    );
    dir.file("dkt.toml", &config);
    dir.file("docs/img/raw.psd", "psd");
    dir.file(
        "docs/guides/b.md",
        "# B\n\nlede of b\n\nSee [the code](../../src/main.rs#L1), [the raw](../img/raw.psd) and ![a](../img/x.png).\n",
    );
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("docs/guides/b.md:5:"), "{err}");
    assert!(err.contains("link-unserved"), "{err}");
    assert!(err.contains("docs/img/raw.psd"), "{err}");
    assert!(!err.contains("img/x.png"), "an asset is served: {err}");
    assert!(
        !err.contains("src/main.rs"),
        "a cited file is served: {err}"
    );
    assert!(build(&dir, &["--no-lint"]).status.success());

    dir.file(
        "dkt.toml",
        &format!("{config}\n[lint]\ndisable = [\"link-unserved\"]\n"),
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/guides/b/index.html");
    assert!(page.contains(r#"href="../img/raw.psd""#), "{page}");
    assert!(page.contains(r#"href="/t/src/main.rs#L1""#), "{page}");
    assert!(!dir.exists("public/img/raw.psd"));
}

#[test]
fn the_repository_options_of_an_earlier_version_are_refused() {
    let dir = TempDir::new("repo-gone");
    site(&dir);
    dir.file(
        "dkt.toml",
        &CONFIG.replace("[site]\n", "[site]\nrepo = \"https://github.com/o/r\"\n"),
    );
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(
        err.contains("`repo` is no longer an option of [site]"),
        "{err}"
    );
    assert!(err.contains("[data]"), "{err}");
}

#[test]
fn an_asset_directory_leaves_out_what_its_patterns_name_at_any_depth() {
    let dir = TempDir::new("exclude");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[[page]]\nsrc = \"a.md\"\n\n[[asset]]\nsrc = \"img\"\nurl = \"/img/\"\nexclude = [\"*.psd\", \"raw/\", \"**/old-*\"]\n",
    );
    dir.file("templates/page.html", "{{ page.content }}");
    dir.file("a.md", "# A\n\ntext ![a](img/a.png)\n");
    for file in [
        "img/a.png",
        "img/x.psd",
        "img/sub/y.psd",
        "img/raw/z.png",
        "img/deep/old-1.png",
        "img/deep/ok.png",
    ] {
        dir.file(file, "x");
    }
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    for kept in ["img/a.png", "img/deep/ok.png"] {
        assert!(dir.exists(&format!("public/{kept}")), "{kept}");
    }
    for left_out in [
        "img/x.psd",
        "img/sub/y.psd",
        "img/raw/z.png",
        "img/deep/old-1.png",
    ] {
        assert!(!dir.exists(&format!("public/{left_out}")), "{left_out}");
    }

    dir.file("a.md", "# A\n\n![a](img/sub/y.psd)\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("img/sub/y.psd"), "{}", stderr(&out));
}

#[test]
fn a_partial_build_keeps_the_widgets_of_the_other_pages_and_replaces_its_own() {
    let dir = TempDir::new("partial-widgets");
    two_sections(&dir);
    let both = |extra: &str| {
        let config = std::fs::read_to_string(dir.path("dkt.toml")).expect("config");
        config.replace(
            "[[page]]\nsrc = \"b/doc.md\"",
            &format!("{extra}[[page]]\nsrc = \"b/doc.md\""),
        )
    };
    let widget = |id: &str| {
        format!(
            "# Doc\n\nlede\n\n<!-- site: widget checklist id={id} -->\n- [ ] one\n- [ ] two\n<!-- site: end -->\n"
        )
    };
    dir.file("a/doc.md", &widget("a-old"));
    dir.file("a/gone.md", &widget("a-gone"));
    dir.file("b/doc.md", &widget("b-first"));
    dir.file(
        "dkt.toml",
        &both("[[page]]\nsrc = \"a/gone.md\"\nsection = \"a\"\n\n"),
    );
    assert!(build(&dir, &[]).status.success());
    let first = dir.read("public/widgets.json");
    for id in ["a-old", "a-gone", "b-first"] {
        assert!(first.contains(id), "{first}");
    }

    // The section a loses a page and changes a widget, the section b is not read again.
    dir.file("a/doc.md", &widget("a-new"));
    dir.file("b/doc.md", &widget("b-changed-but-not-built"));
    let config = both("").replace("[[page]]\nsrc = \"a/gone.md\"\nsection = \"a\"\n\n", "");
    dir.file("dkt.toml", &config);
    let out = build(&dir, &["--only", "section:a"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let second = dir.read("public/widgets.json");
    assert!(second.contains("a-new"), "{second}");
    assert!(!second.contains("a-old"), "{second}");
    assert!(!second.contains("a-gone"), "{second}");
    assert!(second.contains("b-first"), "{second}");
    assert!(!second.contains("b-changed-but-not-built"), "{second}");
}

/// A file of the widget fixtures.
fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/widgets")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no fixture {name}"))
}

#[test]
fn a_table_reads_a_json_or_a_yaml_file_and_a_full_screen_session_is_a_series_of_snapshots() {
    let dir = TempDir::new("from-files");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    for name in ["widgets.json", "formats.yaml", "monitor.cast"] {
        dir.file(&format!("files/{name}"), &fixture(name));
    }
    dir.file(
        "a.md",
        "# A\n\n<!-- site: widget table src=files/widgets.json -->\n<!-- site: end -->\n\n\
         <!-- site: widget table src=files/formats.yaml columns=\"Format,Commands\" -->\n<!-- site: end -->\n\n\
         <!-- site: widget replay src=files/monitor.cast -->\n```\n$ monitor\n```\n<!-- site: end -->\n",
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/a/index.html");
    // The keys of the objects give the headings, in the order they first appear.
    assert!(
        page.contains("<th>widget</th><th>options</th><th>remembered</th><th>since</th>"),
        "{page}"
    );
    assert!(
        page.contains("<td>replay</td><td>speed, src</td><td></td><td>0.2</td>"),
        "{page}"
    );
    assert!(page.contains("<th>Format</th><th>Commands</th>"), "{page}");
    assert!(page.contains("<td>HAProxy documentation</td>"), "{page}");
    // The session draws each step of the screen, and the rows it repeats are drawn once.
    let steps = page.matches("<svg class=\"dkt-snap\"").count();
    assert!((10..=30).contains(&steps), "{steps} steps");
    // The title row is drawn once for each width of the screen.
    assert_eq!(
        page.matches(">monitor\u{a0}1.0</text>").count(),
        2,
        "{page}"
    );
    assert!(page.contains("┌──"), "the line drawing set: {page}");
    assert!(page.contains("report-sync"), "{page}");
    assert!(
        page.contains("viewBox=\"-6 -6 444 204\""),
        "the screen after the resize"
    );
    assert!(
        !page.contains("$ monitor\n</code>"),
        "the code block is replaced"
    );
}

#[test]
fn a_table_file_that_holds_no_table_stops_the_build() {
    let dir = TempDir::new("bad-table");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("t.json", "[{\"a\": {\"b\": 1}}]");
    dir.file(
        "a.md",
        "# A\n\n<!-- site: widget table src=t.json -->\n<!-- site: end -->\n",
    );
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("cannot read the table t.json"), "{err}");
    assert!(err.contains("the cell 'a' of item 1"), "{err}");
}

/// A figure of 3 parts, with a style and an animation of its own.
const MACHINE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 60">
<style>.box { fill: #ddd; } #gate { animation: hum 3s infinite; } @keyframes hum { 50% { opacity: .8 } }</style>
<rect id="gate" class="box" width="30" height="30"/>
<circle id="core" cx="60" cy="15" r="10"/>
<path id="wire" d="M30 15H50" stroke="black" fill="none"/>
</svg>
"##;

#[test]
fn a_scene_writes_its_figure_in_the_page_and_marks_what_its_steps_light() {
    let dir = TempDir::new("scene");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("img/machine.svg", MACHINE);
    dir.file(
        "a.md",
        "# A\n\n<!-- site: widget scene id=flows autoplay=3000 -->\n\
         ![A machine of 3 parts](img/machine.svg)\n\n\
         ## Start\n\n\
         1. The gate opens. <!-- site: light gate -->\n\
         2. The wire carries the signal.\n   <!-- site: light wire -->\n\
         3. The core answers. <!-- site: light core -gate -->\n\n\
         ## Stop\n\n\
         1. Everything stops. <!-- site: light -* core -->\n\
         <!-- site: end -->\n\n\
         <!-- site: widget scene -->\n\
         ![The same machine](img/machine.svg)\n\n\
         1. The gate alone. <!-- site: light gate -->\n\
         <!-- site: end -->\n",
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/a/index.html");
    assert!(
        page.contains("data-widget=\"scene\" data-id=\"flows\" data-autoplay=\"3000\""),
        "{page}"
    );
    // The figure is in the page, its ids prefixed apart from the other figure of the page.
    let open = "<figure class=\"dkt-stage\" id=\"";
    let figures: Vec<&str> = page
        .match_indices(open)
        .map(|(at, _)| {
            let rest = &page[at + open.len()..];
            &rest[..rest.find('"').unwrap()]
        })
        .collect();
    assert_eq!(figures.len(), 2, "{page}");
    assert_ne!(figures[0], figures[1]);
    let first = figures[0];
    assert!(
        page.contains(&format!(
            "<rect id=\"{first}-gate\" class=\"box\" width=\"30\" height=\"30\" data-dkt-part=\"gate\"/>"
        )),
        "{page}"
    );
    // Without the script, the figure shows what the first scene leaves lit.
    assert!(
        page.contains(&format!(
            "<circle id=\"{first}-core\" cx=\"60\" cy=\"15\" r=\"10\" data-dkt-part=\"core\" data-dkt-end/>"
        )),
        "{page}"
    );
    assert!(
        page.contains("data-dkt-part=\"wire\" data-dkt-end/>"),
        "{page}"
    );
    assert!(
        page.contains("role=\"img\" aria-label=\"A machine of 3 parts\""),
        "{page}"
    );
    // The style of the figure stays in the figure.
    assert!(
        page.contains(&format!(
            ":where(#{first}) #{first}-gate{{ animation: {first}-hum 3s infinite; }}"
        )),
        "{page}"
    );
    // The steps stay a numbered list, with the marks that the script reads.
    assert!(
        page.contains("The gate opens. <span class=\"dkt-cue\" data-cue=\"gate\" hidden></span>"),
        "{page}"
    );
    assert!(page.contains("data-cue=\"core -gate\""), "{page}");
    assert!(page.contains("data-cue=\"-* core\""), "{page}");
    assert!(page.contains("<h2 id=\"stop\">"), "{page}");
    assert!(!page.contains("site: light"), "{page}");
    assert!(
        !page.contains("img/machine.svg"),
        "the picture gives way to its figure"
    );
    let extra = dir.read("public/widgets-extra.js");
    assert!(extra.contains("builders.scene = scene;"));
}

#[test]
fn a_part_that_the_figure_lacks_stops_the_build() {
    let dir = TempDir::new("scene-missing");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("m.svg", MACHINE);
    dir.file(
        "a.md",
        "# A\n\n<!-- site: widget scene -->\n![M](m.svg)\n\n1. One <!-- site: light gate -->\n2. Two <!-- site: light gaet -->\n<!-- site: end -->\n",
    );
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("in the scene of line 3"), "{err}");
    assert!(
        err.contains("step 2 lights 'gaet', but no part of the figure has that id"),
        "{err}"
    );
}

#[test]
fn the_logic_of_the_scenes_holds() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed: the logic of the scenes is not checked");
        return;
    }
    let out = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/js/scene_core.js"
        ))
        .output()
        .expect("run node");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_live_session_holds_its_events_and_the_last_screen_as_text() {
    let dir = TempDir::new("live-session");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("files/monitor.cast", &fixture("monitor.cast"));
    dir.file(
        "a.md",
        "# A\n\n<!-- site: widget replay live src=files/monitor.cast -->\n```\n$ monitor\n```\n<!-- site: end -->\n",
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/a/index.html");
    assert!(page.contains("<div class=\"dkt-term\">"), "{page}");
    assert!(page.contains("class=\"dkt-term-cast\""));
    assert!(page.contains("\"cols\":60"));
    assert!(page.contains("class=\"dkt-term-last\""));
    assert!(!page.contains("<svg class=\"dkt-snap\""), "no snapshots");
    assert!(page.contains("data-live"), "{page}");
}

#[test]
fn a_site_that_turns_llms_on_writes_the_files_for_agents() {
    let dir = TempDir::new("llms");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ndescription = \"A site.\"\nbase_url = \"https://example.org/t\"\nllms = true\n\n\
         [[section]]\nname = \"guide\"\ntitle = \"Guide\"\n\n\
         [[page]]\nsrc = \"a.md\"\nsection = \"guide\"\n\n[[page]]\nsrc = \"b.md\"\n",
    );
    dir.file(
        "a.md",
        "# Alpha\n\n<!-- site: page description=\"The first.\" -->\n<!-- site: widget tabs -->\n## One\n\ntext\n<!-- site: end -->\n",
    );
    dir.file("b.md", "# Beta\n\nSecond.\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let index = dir.read("public/llms.txt");
    assert!(index.starts_with("# T\n\n> A site.\n\n"), "{index}");
    assert!(
        index.contains("## Pages\n\n- [Beta](https://example.org/t/b/index.md)"),
        "{index}"
    );
    assert!(
        index.contains("## Guide\n\n- [Alpha](https://example.org/t/guide/a/index.md): The first."),
        "{index}"
    );
    let page = dir.read("public/guide/a/index.md");
    assert!(
        page.contains("# Alpha") && page.contains("## One"),
        "{page}"
    );
    assert!(
        !page.contains("site:"),
        "the annotations are left out: {page}"
    );
    let full = dir.read("public/llms-full.txt");
    assert!(
        full.contains("Source: https://example.org/t/guide/a/\n\n# Alpha"),
        "{full}"
    );
    assert!(full.contains("# Beta"));
}

#[test]
fn a_site_writes_no_file_for_agents_unless_it_asks() {
    let dir = TempDir::new("no-llms");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n");
    assert!(build(&dir, &[]).status.success());
    assert!(!dir.exists("public/llms.txt"));
    assert!(!dir.exists("public/a/index.md"));
}

#[test]
fn a_page_shows_the_days_it_was_changed_and_read() {
    let dir = TempDir::new("fresh");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[page]]\nsrc = \"a.md\"\n\n[[page]]\nsrc = \"b.md\"\n",
    );
    dir.file(
        "a.md",
        "# A\n\n<!-- site: page updated=2026-01-02 reviewed=2026-03-04 -->\n\nText.\n",
    );
    dir.file("b.md", "# B\n\nText.\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let a = dir.read("public/a/index.html");
    assert!(
        a.contains("<p class=\"dkt-fresh\">Updated 2026-01-02. Reviewed 2026-03-04.</p>"),
        "{a}"
    );
    assert!(!dir.read("public/b/index.html").contains("dkt-fresh\">"));
}

#[test]
fn a_page_that_goes_past_the_days_it_may_is_reported() {
    let dir = TempDir::new("stale");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[lint]\nstale_after = 365\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file(
        "a.md",
        "# A\n\n<!-- site: page reviewed=2020-01-01 -->\n\nText.\n",
    );
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    let message = stderr(&out);
    assert!(
        message.contains("a.md:3:1: page-stale: the page was reviewed on 2020-01-01"),
        "{message}"
    );
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[lint]\nstale_after = 365\ndisable = [\"page-stale\"]\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    assert!(build(&dir, &[]).status.success());
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    assert!(build(&dir, &[]).status.success(), "no threshold, no check");
}

#[test]
fn colours_whose_contrast_is_too_low_are_reported() {
    let dir = TempDir::new("contrast");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[colors.light]\nbg = \"#ffffff\"\nmuted = \"#cccccc\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    let message = stderr(&out);
    assert!(
        message.contains(
            "[colors]: colors-contrast: light: muted #cccccc on bg #ffffff has a contrast of 1.6"
        ),
        "{message}"
    );
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[colors.light]\nbg = \"#ffffff\"\nmuted = \"#595959\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    assert!(build(&dir, &[]).status.success());
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[lint]\ndisable = [\"colors-contrast\"]\n\n[colors.light]\nmuted = \"#cccccc\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    assert!(build(&dir, &[]).status.success());
}

#[test]
fn two_pages_at_the_same_address_stop_the_build() {
    let dir = TempDir::new("same-address");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[[page]]\nsrc = \"a/x.md\"\n\n[[page]]\nsrc = \"b/x.md\"\n",
    );
    dir.file("a/x.md", "# A\n");
    dir.file("b/x.md", "# B\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("a/x.md and b/x.md have the same address /x/: give one a url"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_docs_theme_has_a_button_for_the_menu_of_its_header() {
    let dir = TempDir::new("menu-button");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"docs\"\n\n[[nav]]\nname = \"A\"\nurl = \"/a/\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n");
    assert!(build(&dir, &[]).status.success());
    let page = dir.read("public/a/index.html");
    assert!(page.contains("<nav id=\"site-nav\""), "{page}");
    assert!(page.contains("class=\"icon menu-toggle\""));
    assert!(page.contains("aria-controls=\"site-nav\""));
    let css = dir.read("public/docs.css");
    assert!(css.contains(".menu-js.menu-open .top nav"));
    assert!(dir.read("public/docs.js").contains("menu-open"));
}

#[test]
fn the_other_themes_have_a_button_for_the_menu_of_their_header() {
    for (theme, needle) in [
        ("paper", "class=\"aside menu-toggle\""),
        ("plain", "class=\"menu-toggle\""),
    ] {
        let dir = TempDir::new(&format!("menu-{theme}"));
        dir.file(
            "dkt.toml",
            &format!("[site]\ntitle = \"T\"\ntheme = \"{theme}\"\n\n[[nav]]\nname = \"A\"\nurl = \"/a/\"\n\n[[page]]\nsrc = \"a.md\"\n"),
        );
        dir.file("a.md", "# A\n");
        assert!(build(&dir, &[]).status.success());
        let page = dir.read("public/a/index.html");
        assert!(page.contains(needle), "{theme}: {page}");
        assert!(page.contains("<nav"), "{theme}");
    }
    let dir = TempDir::new("menu-paper-script");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\ntheme = \"paper\"\n\n[[page]]\nsrc = \"a.md\"\n",
    );
    dir.file("a.md", "# A\n");
    assert!(build(&dir, &[]).status.success());
    assert!(dir.read("public/paper.js").contains("menu-open"));
    assert!(
        dir.read("public/paper.css")
            .contains(".menu-js.menu-open .top nav")
    );
}

#[test]
fn the_pages_of_a_section_come_in_the_order_written_and_at_the_address_they_name() {
    let dir = TempDir::new("section-order");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\nbase_url = \"https://example.com/t\"\n\n[[nav]]\nname = \"Guides\"\nurl = \"/guides/\"\nsection = \"guides\"\n\n[[section]]\nname = \"guides\"\nsidebar = true\n\n[[page]]\nsrc = \"b.md\"\nsection = \"guides\"\n\n[[page]]\nsrc = \"a.md\"\nsection = \"guides\"\nurl = \"/start/a/\"\n",
    );
    dir.file("a.md", "# A\n\nlede\n");
    dir.file("b.md", "# B\n\nlede of b\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.exists("public/guides/b/index.html"));
    assert!(dir.exists("public/start/a/index.html"));
    let index = dir.read("public/guides/index.html");
    let b = index.find("/t/guides/b/").expect("b is listed");
    let a = index.find("/t/start/a/").expect("a is listed");
    assert!(b < a, "the order of the menu holds: {index}");
    let page = dir.read("public/guides/b/index.html");
    assert!(page.contains("href=\"/t/guides/\""), "{page}");
    assert!(page.contains("class=\"side\""), "{page}");
}

#[test]
fn the_files_of_the_data_folder_are_the_data_of_the_templates() {
    let dir = TempDir::new("data-folder");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\n\n[home]\ntemplate = \"index.html\"\n\n[data]\nrepo = \"r\"\n",
    );
    dir.file(
        "templates/index.html",
        "{{ data.repo }} {{ data.hero.lede }} {{ data.cards[1].name }}",
    );
    dir.file("data/hero.toml", "[hero]\nlede = \"Hello\"\n");
    dir.file(
        "data/cards.toml",
        "[[cards]]\nname = \"a\"\n\n[[cards]]\nname = \"b\"\n",
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.read("public/index.html").contains("r Hello b"));
    dir.file("data/more.toml", "[hero]\nlede = \"Again\"\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("data/hero.toml and in data/more.toml"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn an_included_file_gives_a_component_its_tables() {
    let dir = TempDir::new("include");
    dir.file(
        "dkt.toml",
        "include = [\"parts/one\", \"parts/two\"]\n\n[site]\ntitle = \"T\"\nbase_url = \"https://example.com/t\"\n",
    );
    dir.file(
        "parts/one.toml",
        "[[nav]]\nname = \"One\"\nurl = \"/one/\"\nsection = \"one\"\n\n[[section]]\nname = \"one\"\ndescription = \"First.\"\n\n[[page]]\nsrc = \"a.md\"\nsection = \"one\"\n",
    );
    dir.file(
        "parts/two.toml",
        "[[nav]]\nname = \"Two\"\nurl = \"/two/\"\nsection = \"two\"\n\n[[section]]\nname = \"two\"\n\n[[page]]\nsrc = \"b.md\"\nsection = \"two\"\n",
    );
    dir.file("a.md", "# A\n\nlede\n");
    dir.file("b.md", "# B\n\nlede\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.exists("public/one/a/index.html"));
    assert!(dir.exists("public/two/b/index.html"));
    let index = dir.read("public/one/index.html");
    assert!(index.contains("First."), "{index}");
    let page = dir.read("public/one/a/index.html");
    let one = page.find("href=\"/t/one/\"").expect("one in the bar");
    let two = page.find("href=\"/t/two/\"").expect("two in the bar");
    assert!(one < two, "the order of the list holds: {page}");
    dir.file("parts/two.toml", "[[section]]\nname = \"one\"\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
}

#[test]
fn a_document_is_the_index_page_of_its_section() {
    let dir = TempDir::new("section-index");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\nbase_url = \"https://example.com/t\"\n\n[[nav]]\nname = \"Guides\"\nurl = \"/guides/\"\nsection = \"guides\"\n\n[[section]]\nname = \"guides\"\nindex = \"intro.md\"\nsidebar = true\n\n[[page]]\nsrc = \"a.md\"\nsection = \"guides\"\n",
    );
    dir.file("intro.md", "# Welcome\n\nStart [here](a.md).\n");
    dir.file("a.md", "# A\n\nlede\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let index = dir.read("public/guides/index.html");
    assert!(index.contains("Welcome"), "{index}");
    assert!(index.contains("href=\"/t/guides/a/\""), "{index}");
    assert!(dir.exists("public/guides/a/index.html"));
    let page = dir.read("public/guides/a/index.html");
    assert!(page.contains("href=\"/t/guides/\""), "{page}");
    let side = page.split("class=\"side\"").nth(1).expect("a side menu");
    assert!(!side.contains("Welcome"), "the index is not listed: {side}");
}

/// A section `docs` from the folder `site`, 3 levels deep, with 2 documents of the same name.
fn tree_site(dir: &TempDir, extra: &str) {
    dir.file(
        "dkt.toml",
        &format!(
            "[site]\ntitle = \"T\"\nbase_url = \"https://example.com/t\"\n\n[[section]]\nname = \"docs\"\ndir = \"site\"\n{extra}"
        ),
    );
    dir.file("site/README.md", "# Docs\n\nThe start.\n");
    dir.file("site/01-start/index.md", "# Get started\n\nFirst steps.\n");
    dir.file("site/01-start/02-install.md", "# Install\n\nlede\n");
    dir.file("site/01-start/01-overview.md", "# Overview\n\nlede\n");
    dir.file("site/01-start/03-deep/index.md", "# Deep\n\nlede\n");
    dir.file("site/01-start/03-deep/x.md", "# X\n\nlede\n");
    dir.file("site/02-guides/index.md", "# Guides\n\nHow to.\n");
    dir.file(
        "site/02-guides/01-overview.md",
        "# Guide overview\n\nlede\n",
    );
    dir.file("site/02-guides/a.md", "# A guide\n\nlede\n");
    dir.file("other/API.md", "# API\n");
}

/// The side menu of a page.
fn side(page: &str) -> &str {
    let side = page
        .split("<aside class=\"side\">")
        .nth(1)
        .expect("a side menu");
    side.split("</aside>").next().unwrap_or(side)
}

/// The addresses of the previous and of the next page of a page.
fn pager(page: &str) -> (Option<String>, Option<String>) {
    let link = |rel: &str| {
        let at = page.find(&format!("rel=\"{rel}\""))?;
        let head = &page[..at];
        let href = head.rfind("href=\"")?;
        head[href + 6..].split('"').next().map(str::to_string)
    };
    (link("prev"), link("next"))
}

#[test]
fn a_folder_is_a_section_with_a_tree_of_pages() {
    let dir = TempDir::new("section-dir");
    tree_site(&dir, "");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    for page in [
        "01-start",
        "01-start/01-overview",
        "01-start/02-install",
        "01-start/03-deep",
        "01-start/03-deep/x",
        "02-guides",
        "02-guides/01-overview",
        "02-guides/a",
    ] {
        assert!(
            dir.exists(&format!("public/docs/{page}/index.html")),
            "{page}"
        );
    }
    assert!(!dir.exists("public/docs/api/index.html"));
    let index = dir.read("public/docs/index.html");
    assert!(index.contains("The start."), "{index}");
    assert!(index.contains("href=\"/t/docs/01-start/\""), "{index}");
    assert!(index.contains("href=\"/t/docs/02-guides/\""), "{index}");
    assert!(
        !index.contains("href=\"/t/docs/01-start/02-install/\""),
        "the section lists its top pages: {index}"
    );
    let start = dir.read("public/docs/01-start/index.html");
    assert!(start.contains("First steps."), "{start}");
    assert!(
        !start.contains("class=\"card\""),
        "the page of a folder is its document: {start}"
    );
    assert!(
        start.contains("href=\"/t/docs/\""),
        "the bar has the section: {start}"
    );
}

#[test]
fn the_side_menu_opens_the_branch_of_the_page() {
    let dir = TempDir::new("section-branch");
    tree_site(&dir, "");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/docs/01-start/01-overview/index.html");
    let menu = side(&page);
    let overview = menu
        .find("/t/docs/01-start/01-overview/")
        .expect("overview");
    let install = menu.find("/t/docs/01-start/02-install/").expect("install");
    let deep = menu.find("/t/docs/01-start/03-deep/").expect("deep");
    let guides = menu.find("/t/docs/02-guides/").expect("guides");
    assert!(
        overview < install && install < deep && deep < guides,
        "{menu}"
    );
    assert!(
        !menu.contains("/t/docs/01-start/03-deep/x/"),
        "a page off the branch is closed: {menu}"
    );
    assert!(
        !menu.contains("/t/docs/02-guides/a/"),
        "another top page is closed: {menu}"
    );
    let page = dir.read("public/docs/01-start/03-deep/index.html");
    let menu = side(&page);
    assert!(
        menu.contains("href=\"/t/docs/01-start/03-deep/x/\""),
        "the children of the page are open: {menu}"
    );
    assert!(menu.contains("/t/docs/01-start/02-install/"), "{menu}");
    let page = dir.read("public/docs/01-start/03-deep/x/index.html");
    let menu = side(&page);
    assert!(
        menu.contains("href=\"/t/docs/01-start/03-deep/x/\" title=\"X\" aria-current=\"page\""),
        "{menu}"
    );
    assert!(!menu.contains("/t/docs/02-guides/a/"), "{menu}");
}

#[test]
fn the_pager_follows_the_tree_depth_first() {
    let dir = TempDir::new("section-pager");
    tree_site(&dir, "");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let order = [
        "01-start",
        "01-start/01-overview",
        "01-start/02-install",
        "01-start/03-deep",
        "01-start/03-deep/x",
        "02-guides",
        "02-guides/01-overview",
        "02-guides/a",
    ];
    for (at, page) in order.iter().enumerate() {
        let html = dir.read(&format!("public/docs/{page}/index.html"));
        let (prev, next) = pager(&html);
        let want = |k: Option<usize>| {
            k.and_then(|k| order.get(k))
                .map(|p| format!("/t/docs/{p}/"))
        };
        assert_eq!(prev, want(at.checked_sub(1)), "previous of {page}");
        assert_eq!(next, want(Some(at + 1)), "next of {page}");
    }
}

#[test]
fn a_document_outside_the_folder_sits_under_the_page_of_its_address() {
    let dir = TempDir::new("page-tree");
    tree_site(
        &dir,
        "\n[[page]]\nsrc = \"OUTSIDE.md\"\nsection = \"docs\"\n\n[[page]]\nsrc = \"SECURITY.md\"\nsection = \"docs\"\nurl = \"/docs/01-start/security/\"\n",
    );
    dir.file("OUTSIDE.md", "# Outside\n\nlede\n");
    dir.file("SECURITY.md", "# Security\n\nlede\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/docs/01-start/index.html");
    let menu = side(&page);
    let deep = menu.find("/t/docs/01-start/03-deep/").expect("deep");
    let security = menu.find("/t/docs/01-start/security/").expect("security");
    let guides = menu.find("/t/docs/02-guides/").expect("guides");
    let outside = menu.find("/t/docs/OUTSIDE/").expect("outside");
    assert!(
        deep < security && security < guides && guides < outside,
        "{menu}"
    );
}

#[test]
fn a_group_in_the_properties_stops_the_build() {
    let dir = TempDir::new("group-refused");
    tree_site(
        &dir,
        "\n[[section.group]]\ntitle = \"Start\"\npages = [\"site/01-start/*.md\"]\n",
    );
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("[[section]] has no key `group`"),
        "{}",
        stderr(&out)
    );
    tree_site(
        &dir,
        "\n[[page]]\nsrc = \"OUTSIDE.md\"\nsection = \"docs\"\ngroup = \"Start\"\n",
    );
    dir.file("OUTSIDE.md", "# Outside\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("[[page]] has no key `group`"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_folder_with_documents_and_no_index_stops_the_build() {
    let dir = TempDir::new("no-index");
    tree_site(&dir, "");
    dir.file("site/03-loose/a.md", "# A\n");
    dir.file("site/04-media/a.mp3", "a");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("site/03-loose"), "{}", stderr(&out));
    assert!(!stderr(&out).contains("04-media"), "{}", stderr(&out));
}

#[test]
fn a_folder_is_a_site_with_its_home_and_a_section_for_each_subfolder() {
    let dir = TempDir::new("site-dir");
    dir.file(
        "dkt.toml",
        "[site]\ndir = \"site\"\nbase_url = \"https://example.com/t\"\n",
    );
    dir.file("site/index.md", "# Sample\n\nThe lede.\n");
    dir.file("site/02-guides/index.md", "# Guides\n\nHow to.\n");
    dir.file("site/02-guides/a.md", "# A\n\nlede\n");
    dir.file("site/01-start/index.md", "# Start\n\nFirst steps.\n");
    dir.file("site/01-start/b.md", "# B\n\nlede\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let home = dir.read("public/index.html");
    assert!(home.contains("Sample"), "{home}");
    assert!(home.contains("The lede."), "{home}");
    let index = dir.read("public/02-guides/index.html");
    assert!(index.contains("How to."), "{index}");
    assert!(dir.exists("public/02-guides/a/index.html"));
    let page = dir.read("public/01-start/b/index.html");
    let start = page
        .find("href=\"/t/01-start/\"")
        .expect("start in the bar");
    let guides = page
        .find("href=\"/t/02-guides/\"")
        .expect("guides in the bar");
    assert!(start < guides, "the folders are in order: {page}");
}

#[test]
fn a_folder_without_a_document_is_no_section_of_a_folder_site() {
    let dir = TempDir::new("site-dir-no-document");
    dir.file(
        "dkt.toml",
        "[site]\ndir = \"site\"\nbase_url = \"https://example.com/t\"\n",
    );
    dir.file("site/index.md", "# Sample\n\nThe lede.\n");
    dir.file("site/01-start/b.md", "# B\n\nlede\n");
    dir.file("site/img/a.png", "a");
    dir.file("site/03-media/raw/x.png", "x");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/01-start/b/index.html");
    assert!(page.contains("href=\"/t/01-start/\""), "{page}");
    for name in ["img", "media"] {
        assert!(
            !page.contains(&format!("href=\"/t/{name}/\"")),
            "{name}: {page}"
        );
        assert!(!dir.exists(&format!("public/{name}/index.html")), "{name}");
    }
}

#[test]
fn a_template_named_in_an_index_document_is_the_default_of_what_is_below_it() {
    let dir = TempDir::new("template-inherit");
    dir.file(
        "dkt.toml",
        "[site]\ndir = \"site\"\nbase_url = \"https://example.com/t\"\n",
    );
    dir.file("templates/index.html", "HOME");
    dir.file("templates/page.html", "DEFAULT {{ page.title }}");
    dir.file("templates/a.html", "TEMPLATE-A {{ page.title }}");
    dir.file("templates/b.html", "TEMPLATE-B {{ page.title }}");
    dir.file("site/index.md", "# Sample\n\nThe lede.\n");
    dir.file(
        "site/01-a/index.md",
        "<!-- site: page template=a.html -->\n\n# A\n\nlede\n",
    );
    dir.file("site/01-a/p.md", "# P\n\nlede\n");
    dir.file(
        "site/01-a/q.md",
        "<!-- site: page template=b.html -->\n\n# Q\n\nlede\n",
    );
    dir.file("site/02-b/index.md", "# B\n\nlede\n");
    dir.file("site/02-b/r.md", "# R\n\nlede\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.read("public/01-a/index.html").contains("TEMPLATE-A"));
    assert!(
        dir.read("public/01-a/p/index.html")
            .contains("TEMPLATE-A P")
    );
    assert!(
        dir.read("public/01-a/q/index.html")
            .contains("TEMPLATE-B Q")
    );
    assert!(dir.read("public/02-b/r/index.html").contains("DEFAULT R"));
    assert!(dir.read("public/index.html").contains("HOME"));
}

#[test]
fn the_data_of_an_index_document_is_inherited_over_the_data_of_the_site() {
    let dir = TempDir::new("data-inherit");
    dir.file(
        "dkt.toml",
        "[site]\ndir = \"site\"\nbase_url = \"https://example.com/t\"\n\n[data]\nshared = \"s\"\nrepo = \"site\"\n\n[data.t]\nk = \"base\"\n",
    );
    dir.file("templates/index.html", "{{ data.repo }}|{{ data.shared }}");
    let page = "{{ data.repo }}|{{ data.x }}|{{ data.shared }}|{{ data.t.k }}";
    dir.file("templates/page.html", page);
    dir.file("templates/section.html", page);
    dir.file(
        "site/index.md",
        "<!-- site: page data-repo=R -->\n\n# Sample\n\nThe lede.\n",
    );
    dir.file(
        "site/01-a/index.md",
        "<!-- site: page data-repo=S data-x=1 data-t-k=deep -->\n\n# A\n\nlede\n",
    );
    dir.file("site/01-a/p.md", "# P\n\nlede\n");
    dir.file(
        "site/01-a/q.md",
        "<!-- site: page data-x=2 -->\n\n# Q\n\nlede\n",
    );
    dir.file("site/02-b/index.md", "# B\n\nlede\n");
    dir.file("site/02-b/r.md", "# R\n\nlede\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.read("public/index.html").contains("R|s"));
    assert!(dir.read("public/01-a/p/index.html").contains("S|1|s|deep"));
    assert!(dir.read("public/01-a/q/index.html").contains("S|2|s|deep"));
    assert!(dir.read("public/02-b/r/index.html").contains("R||s|base"));
}

#[test]
fn the_docs_theme_puts_the_pages_of_the_section_in_the_menu_of_the_header() {
    let dir = TempDir::new("docs-menu");
    dir.file(
        "dkt.toml",
        "[site]\ntitle = \"T\"\nbase_url = \"https://example.com/t\"\ntheme = \"docs\"\n\n[[nav]]\nname = \"Guides\"\nurl = \"/guides/\"\nsection = \"guides\"\n\n[[section]]\nname = \"guides\"\ntitle = \"Guides\"\nsidebar = true\n\n[[page]]\nglob = \"*.md\"\nsection = \"guides\"\n",
    );
    dir.file("a.md", "# A\n\nlede\n");
    dir.file("b.md", "# B\n\nlede\n");
    assert!(build(&dir, &[]).status.success());
    let page = dir.read("public/guides/a/index.html");
    let nav = &page[page.find("<nav id=\"site-nav\"").expect("the nav")..];
    let nav = &nav[..nav.find("</nav>").expect("its end")];
    assert!(
        nav.contains("<div class=\"nav-section\"><b>Guides</b>"),
        "{nav}"
    );
    assert!(nav.contains("href=\"/t/guides/b/\""), "{nav}");
    assert!(nav.contains("aria-current=\"page\">A</a>"), "{nav}");
    // The index of the section has no side menu to move.
    assert!(
        !dir.read("public/guides/index.html")
            .contains("nav-section\">")
    );
}

/// A site in the theme `theme` whose section `poc` is a folder, which holds the folder `2026`.
fn folder_site(dir: &TempDir, theme: &str) {
    dir.file(
        "dkt.toml",
        &format!(
            "[site]\ntitle = \"T\"\ndir = \"site\"\nbase_url = \"https://example.com/t\"\ntheme = \"{theme}\"\n"
        ),
    );
    dir.file("site/index.md", "# Sample\n\nThe lede.\n");
    dir.file("site/guides/index.md", "# Guides\n\nHow to.\n");
    dir.file("site/guides/a.md", "# A\n\nlede\n");
    dir.file(
        "site/poc/index.md",
        "<!-- site: page folder -->\n# Poc & Design\n",
    );
    dir.file("site/poc/01-intro.md", "# Intro\n\nlede\n");
    dir.file(
        "site/poc/2026/index.md",
        "<!-- site: page folder -->\n\n# 2026\n",
    );
    dir.file(
        "site/poc/2026/credentials-api.md",
        "# Credentials API\n\nlede\n",
    );
}

#[test]
fn a_folder_has_no_page_and_opens_its_branch_in_the_menu() {
    let dir = TempDir::new("folder-flag");
    folder_site(&dir, "docs");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!dir.exists("public/poc/2026/index.html"));
    assert!(dir.exists("public/poc/2026/credentials-api/index.html"));
    let index = dir.read("public/poc/index.html");
    assert!(index.contains("<h1>Poc &amp; Design</h1>"), "{index}");
    assert!(index.contains("href=\"/t/poc/01-intro/\""), "{index}");
    assert!(
        index.contains(
            "<div class=\"card folder\"><b>2026</b><a href=\"/t/poc/2026/credentials-api/\">"
        ),
        "{index}"
    );
    let page = dir.read("public/poc/2026/credentials-api/index.html");
    let menu = side(&page);
    assert!(
        menu.contains("<span class=\"folder\" title=\"2026\">2026</span><div class=\"branch\"><a href=\"/t/poc/2026/credentials-api/\""),
        "{menu}"
    );
    assert_eq!(
        pager(&page),
        (Some("/t/poc/01-intro/".to_string()), None),
        "the pager skips the folder"
    );
    let intro = dir.read("public/poc/01-intro/index.html");
    let menu = side(&intro);
    assert!(
        menu.contains("<span class=\"folder\" title=\"2026\">2026</span>"),
        "{menu}"
    );
    assert!(
        !menu.contains("credentials-api"),
        "a folder off the branch is closed: {menu}"
    );
    assert_eq!(
        pager(&intro),
        (None, Some("/t/poc/2026/credentials-api/".to_string()))
    );
}

#[test]
fn every_built_in_theme_shows_a_folder_without_a_link() {
    for theme in ["docs", "paper", "plain"] {
        let dir = TempDir::new(&format!("folder-{theme}"));
        folder_site(&dir, theme);
        let out = build(&dir, &[]);
        assert!(out.status.success(), "{theme}: {}", stderr(&out));
        for page in [
            "poc",
            "poc/01-intro",
            "poc/2026/credentials-api",
            "guides/a",
        ] {
            let html = dir.read(&format!("public/{page}/index.html"));
            assert!(
                !html.contains("href=\"/t/poc/2026/\""),
                "{theme} {page}: {html}"
            );
        }
        let index = dir.read("public/poc/index.html");
        assert!(index.contains("2026"), "{theme}: {index}");
        assert!(
            index.contains("href=\"/t/poc/2026/credentials-api/\""),
            "{theme}: {index}"
        );
        assert!(!dir.exists("public/poc/2026/index.html"), "{theme}");
    }
}

#[test]
fn the_flag_folder_stops_the_build_outside_the_index_of_a_folder() {
    let dir = TempDir::new("folder-misplaced");
    folder_site(&dir, "docs");
    dir.file("site/guides/a.md", "<!-- site: page folder -->\n# A\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("site/guides/a.md: only the index.md"),
        "{}",
        stderr(&out)
    );
    folder_site(&dir, "docs");
    dir.file("site/index.md", "<!-- site: page folder -->\n# Sample\n");
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("site/index.md: the home page cannot be a folder"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_links_of_an_index_order_its_folder() {
    let dir = TempDir::new("order-links");
    folder_site(&dir, "docs");
    dir.file(
        "site/index.md",
        "# Sample\n\nThe lede.\n\n- [Poc](poc/)\n- [Guides](guides/index.md)\n",
    );
    dir.file(
        "site/poc/index.md",
        "<!-- site: page folder -->\n# Poc & Design\n\n- [2026](2026/)\n- [Intro](01-intro.md)\n",
    );
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let page = dir.read("public/guides/a/index.html");
    let at = |text: &str, what: &str| {
        text.find(what)
            .unwrap_or_else(|| panic!("no {what} in {text}"))
    };
    assert!(
        at(&page, "href=\"/t/poc/\"") < at(&page, "href=\"/t/guides/\""),
        "{page}"
    );
    let poc = dir.read("public/poc/index.html");
    assert!(
        at(&poc, "<b>2026</b>") < at(&poc, "href=\"/t/poc/01-intro/\""),
        "{poc}"
    );
    let home = dir.read("public/index.html");
    assert!(
        at(&home, "<h2>Poc &amp; Design</h2>") < at(&home, "<h2>Guides</h2>"),
        "{home}"
    );
}

#[test]
fn a_section_whose_index_links_its_pages_draws_no_list_of_its_own() {
    let dir = TempDir::new("listed");
    folder_site(&dir, "docs");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        dir.read("public/guides/index.html")
            .contains("<div class=\"cards\">")
    );
    dir.file("site/guides/index.md", "# Guides\n\n- [The A page](a.md)\n");
    let out = build(&dir, &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let guides = dir.read("public/guides/index.html");
    assert!(!guides.contains("class=\"cards\""), "{guides}");
    assert!(guides.contains(">The A page</a>"), "{guides}");
    assert!(
        dir.read("public/poc/index.html")
            .contains("<div class=\"cards\">"),
        "a folder shows no text and keeps its list"
    );
}

#[test]
fn a_folder_that_holds_more_than_its_title_stops_the_build() {
    let dir = TempDir::new("folder-content");
    folder_site(&dir, "docs");
    dir.file(
        "site/poc/2026/index.md",
        "<!-- site: page folder -->\n# 2026\n\nThe plans of the year.\n",
    );
    let out = build(&dir, &[]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("site/poc/2026/index.md: a folder shows only its title"),
        "{}",
        stderr(&out)
    );
}
