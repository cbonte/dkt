//! The reader conditions at build: what stops a build, what a render admits, and what is
//! removed from every output.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Site(PathBuf);

impl Site {
    fn new(name: &str) -> Site {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("site-conditions-{}-{name}", std::process::id()));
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

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dkt"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("run dkt")
    }

    /// Every file of a folder of the site, joined, to look for a text in.
    fn all(&self, dir: &str) -> String {
        fn walk(dir: &Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    walk(&entry.path(), out);
                } else if let Ok(text) = std::fs::read_to_string(entry.path()) {
                    out.push_str(&text);
                }
            }
        }
        let mut out = String::new();
        walk(&self.0.join(dir), &mut out);
        out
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

const PROPERTIES: &str = r#"
[site]
title = "S"
theme = "THEME"
dir = "docs"
base_url = "https://x.example/s"
llms = true

[[asset]]
src = "img"
url = "/img"

[reader]
role = ["customer", "staff"]
feature = "*"

[conditions]
admin = { if = "role = staff", title = "Staff only" }
beta = { if = "feature = beta" }

[render.ui]
conditions = ["*"]

[render.partners]
conditions = ["beta"]

[render.public]
"#;

fn site(name: &str, theme: &str) -> Site {
    let s = Site::new(name);
    s.file("dkt.toml", &PROPERTIES.replace("THEME", theme));
    s.file(
        "docs/index.md",
        "# Home\n\nThe home.\n\nSee the [admin page](guide/admin.md).\n",
    );
    s.file(
        "docs/guide/open.md",
        "# Open\n\nOpen lede.\n\n![free](../../img/free.png)\n\n<!-- site: if admin -->\n\n## Staff heading\n\nStaff secret ![staff](../../img/staff.png)\n\n<!-- site: end if -->\n\n<!-- site: if beta -->\n\nBeta secret\n\n<!-- site: end if -->\n\nAfter.\n",
    );
    s.file(
        "docs/guide/admin.md",
        "<!-- site: page if=\"admin\" -->\n\n# Admin page\n\nAdmin lede ![admin](../../img/admin.png)\n",
    );
    for f in ["free", "staff", "admin"] {
        s.file(&format!("img/{f}.png"), f);
    }
    s
}

#[test]
fn without_a_render_only_what_has_no_condition_is_built() {
    for theme in ["embed", "docs"] {
        let s = site(&format!("public-{theme}"), theme);
        let out = s.run(&["site", "dkt.toml", "-o", "out"]);
        assert!(out.status.success(), "{}", stderr(&out));
        let all = s.all("out");
        for secret in [
            "Staff secret",
            "Staff heading",
            "Beta secret",
            "Admin page",
            "Admin lede",
            "Staff only",
            "dkt-if",
            "dkt-unless",
        ] {
            assert!(!all.contains(secret), "{theme}: the output holds {secret}");
        }
        assert!(s.exists("out/img/free.png"));
        assert!(
            !s.exists("out/img/staff.png"),
            "{theme}: a file of a removed block"
        );
        assert!(
            !s.exists("out/img/admin.png"),
            "{theme}: a file of a removed page"
        );
        if theme == "embed" {
            let home = s.read("out/fragment.html");
            assert!(
                home.contains("See the admin page."),
                "the link is its text: {home}"
            );
        }
    }
}

#[test]
fn a_render_keeps_what_it_admits_with_its_conditions() {
    let s = site("partners", "embed");
    let out = s.run(&["site", "dkt.toml", "-o", "out", "--render", "partners"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let open = s.read("out/guide/open/fragment.html");
    assert!(
        open.contains("<div data-dkt-if=\"beta\">\n<p>Beta secret</p>\n</div>"),
        "{open}"
    );
    assert!(!open.contains("Staff secret"), "{open}");
    let manifest = s.read("out/manifest.json");
    assert!(
        manifest.contains("\"beta\": {\n      \"eq\": ["),
        "{manifest}"
    );
    assert!(!manifest.contains("\"admin\""), "{manifest}");
    assert!(
        !manifest.contains("Staff only"),
        "a title stays out: {manifest}"
    );
    for name in ["llms.txt", "llms-full.txt", "guide/open/index.md"] {
        assert!(
            !s.exists(&format!("out/{name}")),
            "the theme embed writes no {name}"
        );
    }

    let all = site("ui", "embed");
    let out = all.run(&["site", "dkt.toml", "-o", "out", "--render", "ui"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let manifest = all.read("out/manifest.json");
    assert!(
        manifest.contains("\"img/staff.png\": [\n      \"admin\"\n    ]"),
        "{manifest}"
    );
    assert!(
        manifest.contains("\"img/admin.png\": [\n      \"admin\"\n    ]"),
        "{manifest}"
    );
    assert!(!manifest.contains("img/free.png"), "{manifest}");
    let home = all.read("out/fragment.html");
    assert!(
        home.contains("<a href=\"/s/guide/admin/\" data-dkt-if=\"admin\">admin page</a><span data-dkt-unless=\"admin\">admin page</span>"),
        "{home}"
    );
}

#[test]
fn the_files_for_agents_hold_no_condition() {
    let s = site("llms", "docs");
    let out = s.run(&["site", "dkt.toml", "-o", "out", "--render", "ui"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let agents = format!(
        "{}{}{}",
        s.read("out/llms.txt"),
        s.read("out/llms-full.txt"),
        s.read("out/guide/open/index.md")
    );
    for secret in ["Staff secret", "Beta secret", "Admin page", "site: if"] {
        assert!(!agents.contains(secret), "{secret}: {agents}");
    }
    assert!(!s.exists("out/guide/admin/index.md"));
    let page = s.read("out/guide/admin/index.html");
    assert!(page.contains("<html data-dkt-if=\"admin\""), "{page}");
    let open = s.read("out/guide/open/index.html");
    assert!(
        open.contains("<a href=\"/s/guide/admin/\" title=\"Admin page\" data-dkt-if=\"admin\">"),
        "the side menu names a page with a condition: {open}"
    );
}

#[test]
fn the_mistakes_stop_the_build_and_name_what_to_fix() {
    let cases: [(&str, &str, &str, &str); 9] = [
        (
            "docs/guide/open.md",
            "# Open\n\n<!-- site: if role = staff -->\n\nx\n\n<!-- site: end if -->\n",
            "",
            "declare it in [conditions]",
        ),
        (
            "docs/guide/open.md",
            "# Open\n\n<!-- site: if gamma -->\n\nx\n\n<!-- site: end if -->\n",
            "",
            "docs/guide/open.md:3: the condition 'gamma' is not declared",
        ),
        (
            "docs/guide/open.md",
            "# Open\n\n<!-- site: if admin -->\n\nx\n",
            "",
            "docs/guide/open.md:3: this if is never closed",
        ),
        (
            "docs/guide/open.md",
            "<!-- site: if admin -->\n\n# Open\n\n<!-- site: end if -->\n",
            "",
            "docs/guide/open.md:3: the h1 of the page",
        ),
        (
            "dkt.toml",
            "",
            "admin = { if = \"role = staff\" }\nbroken = { if = \"role ==\" }\n",
            "the condition 'broken' does not parse at position 7",
        ),
        (
            "dkt.toml",
            "",
            "admin = { if = \"role = staff\" }\nbeta = { if = \"team = x\" }\n",
            "the condition 'beta' reads 'team'",
        ),
        (
            "dkt.toml",
            "",
            "admin = { if = \"role = staff\" }\nbeta = { if = \"role = boss\" }\n",
            "the condition 'beta' compares 'role' with 'boss'",
        ),
        ("render", "nope", "", "the render 'nope' is not declared"),
        (
            "dkt.toml",
            "",
            "admin = { if = \"role = staff\" }\nbeta = { if = \"feature = beta\" }\n[render.bad]\nconditions = [\"gamma\"]\n",
            "[render.bad]: 'gamma' is not a condition",
        ),
    ];
    for (k, (file, text, conditions, message)) in cases.iter().enumerate() {
        let s = site(&format!("refused-{k}"), "embed");
        let mut args = vec!["site", "dkt.toml", "-o", "out", "--no-lint"];
        match *file {
            "render" => args.extend(["--render", text]),
            "dkt.toml" => {
                let props = PROPERTIES.replace("THEME", "embed");
                let (head, _) = props.split_once("[conditions]").unwrap();
                s.file(
                    "dkt.toml",
                    &format!(
                        "{head}[conditions]\n{conditions}\n[render.ui]\nconditions = [\"*\"]\n"
                    ),
                );
            }
            _ => s.file(file, text),
        }
        let out = s.run(&args);
        assert!(!out.status.success(), "case {k} builds");
        assert!(stderr(&out).contains(message), "case {k}: {}", stderr(&out));
    }

    let s = site("no-reader", "embed");
    let props = PROPERTIES.replace("THEME", "embed");
    let (head, rest) = props.split_once("[reader]").unwrap();
    let (_, tail) = rest.split_once("[conditions]").unwrap();
    s.file("dkt.toml", &format!("{head}[conditions]{tail}"));
    let out = s.run(&["site", "dkt.toml", "-o", "out"]);
    assert!(
        stderr(&out).contains("needs a [reader] table"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_reference_pruning_strips_every_trace() {
    let s = site("prune", "embed");
    let out = s.run(&["site", "dkt.toml", "-o", "out", "--render", "ui"]);
    assert!(out.status.success(), "{}", stderr(&out));
    s.file(
        "customer.json",
        "{\"role\": [\"customer\"], \"feature\": [\"beta\"]}",
    );
    let out = s.run(&["prune", "out", "--reader", "customer.json", "-o", "seen"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let all = s.all("seen");
    for trace in [
        "dkt-if",
        "dkt-unless",
        "\"conditions\"",
        "\"reader\"",
        "\"files\"",
        "Staff",
        "Admin",
    ] {
        assert!(!all.contains(trace), "the pruned output holds {trace}");
    }
    assert!(all.contains("Beta secret"));
    assert!(!s.exists("seen/img/staff.png") && !s.exists("seen/guide/admin/fragment.html"));
    assert!(s.exists("seen/img/free.png"));
    let out = s.run(&["prune", "docs", "--reader", "customer.json", "-o", "x"]);
    assert!(stderr(&out).contains("not the output of an embed build"));
}
