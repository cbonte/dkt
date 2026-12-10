//! End-to-end tests of `dkt confluence plan` and `dkt confluence push` against a Confluence in memory.

mod support;

use support::{Fake, TOKEN, TempDir, dkt, dkt_cloud, err, ok, on_cloud_under, site, writes};

/// The name of the attachment of a Mermaid diagram of this text.
fn drawn(text: &str) -> String {
    let hash = dkt::confluence::export::sha256(format!("mermaid\n{text}").as_bytes());
    format!("diagram-{}.svg", &hash[..12])
}

#[test]
fn a_push_creates_the_pages_under_their_sections_and_marks_them() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("create");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(fake.children(None), ["Guide", "Alone"]);
    assert_eq!(fake.children(Some("Guide")), ["Start", "Next"]);
    let start = fake.page("Start").unwrap();
    assert!(start.body.contains("<ri:page ri:content-title=\"Next\" />"));
    assert!(start.props.contains_key("dkt"));
    assert_eq!(start.attachments[0].1, "shot.png");
    assert_eq!(start.attachments[0].2, b"png bytes");
    assert_eq!(fake.comment("Start", "shot.png").unwrap(), SHOT);
}

/// The comment that dkt gives the file `docs/img/shot.png` of the site.
const SHOT: &str = "dkt sha256:d013614dc14a37ee20fe92005737ab7d3427e7e93580ad56ef8a42205e7f7a4e";

#[test]
fn the_plan_names_the_attachments_that_a_push_sends() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("plan-attachments");
    site(&dir, &fake);
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        plan.contains("create    attachments [shot.png]  Start (page:docs/start.md)"),
        "{plan}"
    );
    assert!(plan.contains("create  Next (page:docs/next.md)"), "{plan}");
}

#[test]
fn an_interrupted_push_sends_the_attachments_that_its_property_claims() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("interrupted-attachments");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    let before = fake.page("Start").unwrap();
    // The property holds the hash of the file, and the attachment holds an older file.
    fake.set_attachment(
        "Start",
        "shot.png",
        b"old bytes",
        &format!("dkt sha256:{}", "0".repeat(64)),
    );
    fake.mark_ahead("Start");
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        plan.contains(
            "update    interrupted push, attachments [shot.png]  Start (page:docs/start.md)"
        ),
        "{plan}"
    );
    assert_eq!(plan.matches("unchanged").count(), 3, "{plan}");
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    let start = fake.page("Start").unwrap();
    assert_eq!(start.attachments.len(), 1);
    assert_eq!(start.attachments[0].0, before.attachments[0].0);
    assert_eq!(start.attachments[0].2, b"png bytes");
    assert_eq!(fake.comment("Start", "shot.png").unwrap(), SHOT);
    assert_eq!(start.version, before.version + 1);
    let log = writes(&fake);
    let data = log
        .iter()
        .position(|l| l.ends_with("/data"))
        .expect("a replacement");
    let property = log
        .iter()
        .position(|l| l.contains("/property/"))
        .expect("a property");
    assert!(data < property, "{log:?}");
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(writes(&fake), Vec::<String>::new());
}

#[test]
fn an_attachment_without_the_comment_of_dkt_is_written_again() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("hand-attachment");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    let id = fake.page("Start").unwrap().attachments[0].0.clone();
    fake.set_attachment("Start", "shot.png", b"png bytes", "uploaded by hand");
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        plan.contains("update    attachments [shot.png]  Start (page:docs/start.md)"),
        "{plan}"
    );
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    let start = fake.page("Start").unwrap();
    assert_eq!(
        writes(&fake),
        [
            format!(
                "POST /rest/api/content/{}/child/attachment/{id}/data",
                start.id
            ),
            format!("PUT /rest/api/content/{}/property/dkt", start.id),
        ]
    );
    assert_eq!(start.version, 1);
    assert_eq!(fake.comment("Start", "shot.png").unwrap(), SHOT);
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(writes(&fake), Vec::<String>::new());
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert_eq!(plan.matches("unchanged").count(), 4, "{plan}");
}

#[test]
fn an_adopted_page_gets_the_attachments_that_dkt_did_not_write() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("adopt-attachments");
    site(&dir, &fake);
    dir.file(
        "docs/alone.md",
        b"# Alone\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    let name = drawn("flowchart LR\n  A --> B\n");
    fake.add("Alone", None, "someone");
    fake.set_attachment("Alone", &name, b"<svg>by hand</svg>", "");
    fake.set_attachment("Alone", "notes.png", b"png", "");
    let id = fake.page("Alone").unwrap().attachments[0].0.clone();
    let plan = ok(&dkt(&dir, &["plan", "--adopt"], TOKEN));
    assert!(
        plan.contains(&format!(
            "adopt     attachments [{name}]  Alone (page:docs/alone.md)"
        )),
        "{plan}"
    );
    ok(&dkt(&dir, &["push", "--adopt"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(alone.attachments.len(), 2, "an attachment by hand stays");
    assert_eq!(alone.attachments[0].0, id);
    assert!(alone.attachments[0].2.starts_with(b"<svg"));
    assert_ne!(alone.attachments[0].2, b"<svg>by hand</svg>");
    assert!(
        fake.comment("Alone", &name)
            .unwrap()
            .starts_with("dkt sha256:")
    );
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(writes(&fake), Vec::<String>::new());
}

#[test]
fn a_second_push_writes_nothing() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("again");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(writes(&fake), Vec::<String>::new());
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert_eq!(plan.matches("unchanged").count(), 4, "{plan}");
}

#[test]
fn a_push_updates_only_the_page_that_changed() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("update");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    dir.file("docs/alone.md", b"# Alone\n\nNew text.\n");
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        plan.contains("update    body  Alone (page:docs/alone.md)"),
        "{plan}"
    );
    assert_eq!(plan.matches("unchanged").count(), 3);
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert!(alone.body.contains("New text."));
    assert_eq!(alone.version, 2);
    assert!(
        writes(&fake).iter().all(|l| l.contains(&alone.id)),
        "{:?}",
        writes(&fake)
    );
}

#[test]
fn a_page_edited_by_a_person_is_skipped_and_fails_the_run() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("conflict");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    fake.edit("Alone", "<p>by hand</p>");
    dir.file("docs/alone.md", b"# Alone\n\nNew text.\n");
    dir.file("docs/next.md", b"# Next\n\nNew second.\n");
    let message = err(&dkt(&dir, &["push"], TOKEN));
    assert!(message.contains("a person edited the page"), "{message}");
    assert_eq!(fake.page("Alone").unwrap().body, "<p>by hand</p>");
    assert!(fake.page("Next").unwrap().body.contains("New second."));
    ok(&dkt(&dir, &["push", "--overwrite"], TOKEN));
    assert!(fake.page("Alone").unwrap().body.contains("New text."));
}

#[test]
fn a_page_with_the_same_title_is_not_touched_unless_it_is_adopted() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("adopt");
    site(&dir, &fake);
    let id = fake.add("Alone", None, "someone");
    let message = err(&dkt(&dir, &["push"], TOKEN));
    assert!(message.contains("dkt did not write it"), "{message}");
    assert_eq!(fake.page("Alone").unwrap().version, 1);
    ok(&dkt(&dir, &["push", "--adopt"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(alone.id, id);
    assert!(alone.body.contains("Text."));
    assert!(alone.props.contains_key("dkt"));
}

#[test]
fn a_page_is_adopted_by_its_identifier() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("adoptid");
    site(&dir, &fake);
    let id = fake.add("Old name", None, "someone");
    ok(&dkt(
        &dir,
        &["push", "--adopt-id", &format!("{id}=docs/alone.md")],
        TOKEN,
    ));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(alone.id, id);
    assert!(fake.page("Old name").is_none());
}

#[test]
fn the_pages_the_site_no_longer_holds_are_reported_then_removed_on_request() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("orphans");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    let mine = fake.add("Written by hand", None, "someone");
    let config = std::fs::read_to_string(dir.config()).unwrap();
    dir.file(
        "dkt.toml",
        config
            .replace("[[page]]\nsrc = \"docs/alone.md\"\n", "")
            .as_bytes(),
    );
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(plan.contains("orphan    Alone"), "{plan}");
    assert!(!plan.contains("Written by hand"));
    ok(&dkt(&dir, &["push"], TOKEN));
    assert!(fake.page("Alone").is_some());
    ok(&dkt(&dir, &["push", "--orphans", "delete"], TOKEN));
    assert!(fake.page("Alone").is_none());
    assert!(fake.page("Written by hand").is_some(), "{mine}");
}

#[test]
fn a_push_resumes_after_a_response_was_lost() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("lost");
    site(&dir, &fake);
    fake.lose("POST /rest/api/content");
    err(&dkt(&dir, &["push"], TOKEN));
    ok(&dkt(&dir, &["push"], TOKEN));
    for title in ["Guide", "Start", "Next", "Alone"] {
        let page = fake.page(title).unwrap_or_else(|| panic!("no {title}"));
        assert!(page.props.contains_key("dkt"), "{title}");
    }
    assert_eq!(fake.titles().len(), 4);
}

#[test]
fn only_a_page_and_the_pages_above_it_are_written() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("only");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push", "--only", "docs/next.md"], TOKEN));
    let mut titles = fake.titles();
    titles.sort();
    assert_eq!(titles, ["Guide", "Next"]);
}

#[test]
fn the_siblings_follow_the_order_of_the_site() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("order");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    let config = std::fs::read_to_string(dir.config()).unwrap();
    let start = "[[page]]\nsrc = \"docs/start.md\"\nsection = \"guide\"\n\n";
    dir.file(
        "dkt.toml",
        config
            .replace(start, "")
            .replace(
                "[[page]]\nsrc = \"docs/alone.md\"",
                &format!("{start}[[page]]\nsrc = \"docs/alone.md\""),
            )
            .as_bytes(),
    );
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(fake.children(Some("Guide")), ["Next", "Start"]);
}

#[test]
fn a_data_center_cannot_archive_and_a_cloud_can() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("archive");
    site(&dir, &fake);
    ok(&dkt(&dir, &["push"], TOKEN));
    let config = std::fs::read_to_string(dir.config()).unwrap();
    dir.file(
        "dkt.toml",
        config
            .replace("[[page]]\nsrc = \"docs/alone.md\"\n", "")
            .as_bytes(),
    );
    assert!(err(&dkt(&dir, &["push", "--orphans", "archive"], TOKEN)).contains("cannot archive"));
    assert!(fake.page("Alone").is_some());
    dir.file(
        "dkt.toml",
        config
            .replace("[[page]]\nsrc = \"docs/alone.md\"\n", "")
            .replace("kind = \"datacenter\"", "kind = \"cloud\"")
            .as_bytes(),
    );
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_dkt"))
        .args(["confluence", "push", "--orphans", "archive"])
        .arg(dir.config())
        .env("DKT_CONFLUENCE_TOKEN", TOKEN)
        .env("DKT_CONFLUENCE_USER", "me@example.org")
        .output()
        .unwrap();
    ok(&out);
    assert!(fake.page("Alone").is_none());
}

/// Adds `extra` to the `[confluence]` table of the site.
fn with_confluence(dir: &TempDir, extra: &str) {
    let config = std::fs::read_to_string(dir.config()).unwrap();
    dir.file(
        "dkt.toml",
        config
            .replace(
                "kind = \"datacenter\"\n",
                &format!("kind = \"datacenter\"\n{extra}"),
            )
            .as_bytes(),
    );
}

fn sorted(mut labels: Vec<String>) -> Vec<String> {
    labels.sort();
    labels
}

#[test]
fn a_push_writes_the_labels_and_keeps_those_a_person_added() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("labels");
    site(&dir, &fake);
    with_confluence(&dir, "labels = [\"doc\"]\n");
    dir.file(
        "docs/alone.md",
        b"<!-- site: page labels=\"pastry baking\" -->\n# Alone\n\nText.\n",
    );
    ok(&dkt(&dir, &["push"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(sorted(alone.labels), ["baking", "doc", "pastry"]);
    assert_eq!(fake.page("Guide").unwrap().labels, ["doc"]);
    fake.label("Alone", "by-hand");
    fake.label("Alone", "shared");
    dir.file(
        "docs/alone.md",
        b"<!-- site: page labels=\"pastry shared\" -->\n# Alone\n\nText.\n",
    );
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        plan.contains("update    labels [-baking]  Alone (page:docs/alone.md)"),
        "{plan}"
    );
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(sorted(alone.labels), ["by-hand", "doc", "pastry", "shared"]);
    assert_eq!(alone.version, 1, "a change of labels alone keeps the body");
    dir.file("docs/alone.md", b"# Alone\n\nText.\n");
    ok(&dkt(&dir, &["push"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(sorted(alone.labels), ["by-hand", "doc", "shared"]);
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(writes(&fake), Vec::<String>::new());
}

#[test]
fn a_changed_diagram_is_a_new_attachment_and_the_old_one_goes() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("diagram");
    site(&dir, &fake);
    dir.file(
        "docs/alone.md",
        b"# Alone\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\n```mermaid\nnot drawn\n```\n",
    );
    ok(&dkt(&dir, &["push"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    let first = drawn("flowchart LR\n  A --> B\n");
    assert!(
        alone
            .body
            .contains(&format!("<ri:attachment ri:filename=\"{first}\" />")),
        "{}",
        alone.body
    );
    assert!(alone.body.contains("<![CDATA[not drawn]]>"));
    let (_, name, data) = &alone.attachments[0];
    assert_eq!(*name, first);
    let svg = String::from_utf8_lossy(data).into_owned();
    assert!(svg.starts_with("<svg") && svg.contains("svg:root"), "{svg}");
    dir.file(
        "docs/alone.md",
        b"# Alone\n\n```mermaid\nflowchart LR\n  A --> C\n```\n\n```mermaid\nnot drawn\n```\n",
    );
    let second = drawn("flowchart LR\n  A --> C\n");
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        plan.contains(&format!(
            "update    body, attachments [{second} -{first}]  Alone (page:docs/alone.md)"
        )),
        "{plan}"
    );
    ok(&dkt(&dir, &["push"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(alone.attachments.len(), 1, "the old diagram goes");
    assert_eq!(alone.attachments[0].1, second);
    assert_ne!(&alone.attachments[0].2, data);
}

#[test]
fn a_changed_diagram_is_a_new_attachment_and_the_old_one_goes_on_cloud() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("cloud-diagram");
    site(&dir, &fake);
    let home = fake.add("Home", None, "someone");
    on_cloud_under(&dir, &home);
    dir.file(
        "docs/alone.md",
        b"# Alone\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    ok(&dkt_cloud(&dir, &["push"]));
    let before = fake.page("Alone").unwrap().attachments[0].clone();
    dir.file(
        "docs/alone.md",
        b"# Alone\n\n```mermaid\nflowchart LR\n  A --> C\n```\n",
    );
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(alone.attachments.len(), 1);
    assert_eq!(alone.attachments[0].1, drawn("flowchart LR\n  A --> C\n"));
    assert_ne!(alone.attachments[0].2, before.2);
    let log = writes(&fake);
    assert!(
        log.contains(&format!(
            "PUT /rest/api/content/{}/child/attachment",
            alone.id
        )),
        "{log:?}"
    );
    assert!(
        log.contains(&format!("DELETE /rest/api/content/{}", before.0)),
        "{log:?}"
    );
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(writes(&fake), Vec::<String>::new());
}

#[test]
fn a_page_starts_with_its_banner_and_its_table_of_contents() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("top");
    site(&dir, &fake);
    with_confluence(
        &dir,
        "source = \"https://git.example.org/doc/-/blob/main/{path}\"\n",
    );
    dir.file("docs/alone.md", b"# Alone\n\n[TOC]\n\n## One\n\n## Two\n");
    ok(&dkt(&dir, &["push"], TOKEN));
    let alone = fake.page("Alone").unwrap();
    assert!(
        alone.body.starts_with(
            "<ac:structured-macro ac:name=\"note\"><ac:rich-text-body><p>Page generated from <a href=\"https://git.example.org/doc/-/blob/main/docs/alone.md\">docs/alone.md</a>. Edit the source, not this page.</p></ac:rich-text-body></ac:structured-macro>\n<ac:structured-macro ac:name=\"toc\"><ac:parameter ac:name=\"minLevel\">2</ac:parameter><ac:parameter ac:name=\"maxLevel\">4</ac:parameter></ac:structured-macro>\n"
        ),
        "{}",
        alone.body
    );
    let next = fake.page("Next").unwrap();
    assert!(!next.body.contains("ac:name=\"toc\""), "{}", next.body);
    assert!(next.body.contains("ac:name=\"note\""));
}

/// The writes of the log that go through the REST API v2.
fn writes_v2(fake: &Fake) -> Vec<String> {
    writes(fake)
        .into_iter()
        .filter(|l| l.contains("/api/v2/"))
        .collect()
}

#[test]
fn a_push_under_a_folder_creates_the_root_pages_with_v2_and_marks_them() {
    let fake = Fake::start(TOKEN);
    let folder = fake.add_other("folder", "2026");
    let dir = TempDir::new("folder");
    site(&dir, &fake);
    on_cloud_under(&dir, &folder);
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(fake.children(Some("2026")), ["Guide", "Alone"]);
    assert_eq!(fake.children(Some("Guide")), ["Start", "Next"]);
    assert_eq!(
        writes_v2(&fake),
        ["POST /api/v2/pages", "POST /api/v2/pages"]
    );
    for title in ["Guide", "Start", "Next", "Alone"] {
        let page = fake.page(title).unwrap();
        assert!(page.props.contains_key("dkt"), "{title}");
    }
    assert!(fake.page("Alone").unwrap().body.contains("Text."));
}

#[test]
fn a_second_push_under_a_folder_writes_nothing() {
    let fake = Fake::start(TOKEN);
    let folder = fake.add_other("folder", "2026");
    let dir = TempDir::new("folderagain");
    site(&dir, &fake);
    on_cloud_under(&dir, &folder);
    ok(&dkt_cloud(&dir, &["push"]));
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(writes(&fake), Vec::<String>::new());
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert_eq!(plan.matches("unchanged").count(), 4, "{plan}");
}

#[test]
fn an_update_under_a_folder_goes_through_v2_and_keeps_the_folder() {
    let fake = Fake::start(TOKEN);
    let folder = fake.add_other("folder", "2026");
    let dir = TempDir::new("folderupdate");
    site(&dir, &fake);
    on_cloud_under(&dir, &folder);
    ok(&dkt_cloud(&dir, &["push"]));
    dir.file("docs/alone.md", b"# Alone\n\nNew text.\n");
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    let alone = fake.page("Alone").unwrap();
    assert!(alone.body.contains("New text."));
    assert_eq!(alone.version, 2);
    assert_eq!(alone.parent.as_deref(), Some(folder.as_str()));
    assert_eq!(
        writes_v2(&fake),
        [format!("PUT /api/v2/pages/{}", alone.id)]
    );
    assert!(
        !writes(&fake).contains(&format!("PUT /rest/api/content/{}", alone.id)),
        "{:?}",
        writes(&fake)
    );
}

#[test]
fn the_root_pages_under_a_folder_follow_the_order_of_the_site() {
    let fake = Fake::start(TOKEN);
    let folder = fake.add_other("folder", "2026");
    let dir = TempDir::new("folderorder");
    site(&dir, &fake);
    on_cloud_under(&dir, &folder);
    dir.file("docs/other.md", b"# Other\n\nText.\n");
    let config = std::fs::read_to_string(dir.config()).unwrap();
    let alone = "[[page]]\nsrc = \"docs/alone.md\"\n";
    let other = "[[page]]\nsrc = \"docs/other.md\"\n";
    dir.file("dkt.toml", format!("{config}\n{other}").as_bytes());
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(fake.children(Some("2026")), ["Guide", "Alone", "Other"]);
    dir.file(
        "dkt.toml",
        format!("{}\n{alone}", config.replace(alone, other)).as_bytes(),
    );
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(fake.children(Some("2026")), ["Guide", "Other", "Alone"]);
    assert!(
        writes(&fake).iter().any(|l| l.contains("/move/after/")),
        "{:?}",
        writes(&fake)
    );
}

/// The keys of the 2 content properties that hold the width of a page on Confluence Cloud.
const APPEARANCE: [&str; 2] = ["content-appearance-published", "content-appearance-draft"];

/// The values of the 2 properties of the width of a page, with their versions.
fn widths(fake: &Fake, title: &str) -> Vec<Option<(String, u64)>> {
    let page = fake.page(title).unwrap();
    APPEARANCE
        .iter()
        .map(|key| {
            page.props
                .get(*key)
                .map(|(v, n)| (v.as_str().unwrap_or_default().to_string(), *n))
        })
        .collect()
}

/// The site on Confluence Cloud under a page, with `extra` in its `[confluence]` table.
fn on_cloud(dir: &TempDir, fake: &Fake, extra: &str) {
    site(dir, fake);
    with_confluence(dir, extra);
    let home = fake.add("Home", None, "someone");
    on_cloud_under(dir, &home);
}

#[test]
fn a_full_width_on_confluence_cloud_writes_both_properties_on_create() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("width-create");
    on_cloud(&dir, &fake, "width = \"full\"\n");
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(plan.contains("create  Next (page:docs/next.md)"), "{plan}");
    ok(&dkt_cloud(&dir, &["push"]));
    for title in ["Guide", "Start", "Next", "Alone"] {
        let full = Some(("full-width".to_string(), 1));
        assert_eq!(widths(&fake, title), [full.clone(), full], "{title}");
        assert_eq!(fake.page(title).unwrap().version, 1, "{title}");
    }
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(writes(&fake), Vec::<String>::new());
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert_eq!(plan.matches("unchanged").count(), 4, "{plan}");
}

#[test]
fn a_change_of_width_alone_writes_the_2_properties_and_keeps_the_page() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("width-switch");
    on_cloud(&dir, &fake, "width = \"full\"\n");
    ok(&dkt_cloud(&dir, &["push"]));
    let config = std::fs::read_to_string(dir.config()).unwrap();
    dir.file(
        "dkt.toml",
        config
            .replace("width = \"full\"", "width = \"fixed\"")
            .as_bytes(),
    );
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(
        plan.contains("update    width  Alone (page:docs/alone.md)"),
        "{plan}"
    );
    assert_eq!(plan.matches("update    width  ").count(), 4, "{plan}");
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(
        writes(&fake)
            .into_iter()
            .filter(|l| l.contains(&format!("/content/{}/", alone.id)))
            .collect::<Vec<_>>(),
        APPEARANCE.map(|key| format!("PUT /rest/api/content/{}/property/{key}", alone.id))
    );
    assert_eq!(writes(&fake).len(), 8, "{:?}", writes(&fake));
    for title in ["Guide", "Start", "Next", "Alone"] {
        let fixed = Some(("fixed-width".to_string(), 2));
        assert_eq!(widths(&fake, title), [fixed.clone(), fixed], "{title}");
        assert_eq!(fake.page(title).unwrap().version, 1, "{title}");
    }
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(writes(&fake), Vec::<String>::new());
}

#[test]
fn the_width_of_a_page_annotation_wins_over_the_settings() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("width-override");
    on_cloud(&dir, &fake, "width = \"full\"\n");
    dir.file(
        "docs/next.md",
        b"<!-- site: page width=\"fixed\" -->\n# Next\n\nSecond.\n",
    );
    ok(&dkt_cloud(&dir, &["push"]));
    let fixed = Some(("fixed-width".to_string(), 1));
    assert_eq!(widths(&fake, "Next"), [fixed.clone(), fixed]);
    let full = Some(("full-width".to_string(), 1));
    assert_eq!(widths(&fake, "Alone"), [full.clone(), full]);
    dir.file(
        "docs/alone.md",
        b"<!-- site: page width=\"fixed\" -->\n# Alone\n\nNew text.\n",
    );
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(
        plan.contains("update    body, width  Alone (page:docs/alone.md)"),
        "{plan}"
    );
    ok(&dkt_cloud(&dir, &["push"]));
    let alone = fake.page("Alone").unwrap();
    assert_eq!(alone.version, 2);
    let fixed = Some(("fixed-width".to_string(), 2));
    assert_eq!(widths(&fake, "Alone"), [fixed.clone(), fixed]);
}

#[test]
fn without_a_width_a_push_writes_no_width_property() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("width-none");
    on_cloud(&dir, &fake, "");
    ok(&dkt_cloud(&dir, &["push"]));
    for title in ["Guide", "Start", "Next", "Alone"] {
        assert_eq!(widths(&fake, title), [None, None], "{title}");
    }
    assert!(
        !writes(&fake)
            .iter()
            .any(|l| l.contains("content-appearance")),
        "{:?}",
        writes(&fake)
    );
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert_eq!(plan.matches("unchanged").count(), 4, "{plan}");
}

#[test]
fn a_data_center_ignores_the_width_without_a_message() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("width-datacenter");
    site(&dir, &fake);
    with_confluence(&dir, "width = \"full\"\n");
    dir.file(
        "docs/next.md",
        b"<!-- site: page width=\"fixed\" -->\n# Next\n\nSecond.\n",
    );
    let out = dkt(&dir, &["push"], TOKEN);
    ok(&out);
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("width"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for title in ["Guide", "Start", "Next", "Alone"] {
        assert_eq!(widths(&fake, title), [None, None], "{title}");
    }
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(!plan.contains("width"), "{plan}");
    assert_eq!(plan.matches("unchanged").count(), 4, "{plan}");
}

#[test]
fn a_width_other_than_full_or_fixed_is_refused() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("width-invalid");
    site(&dir, &fake);
    with_confluence(&dir, "width = \"wide\"\n");
    for args in [&["check"][..], &["plan"], &["push"], &["export"]] {
        let error = err(&dkt(&dir, args, TOKEN));
        assert!(
            error.contains("width is \"full\" or \"fixed\", not \"wide\""),
            "{args:?}: {error}"
        );
    }
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    let config = std::fs::read_to_string(dir.config()).unwrap();
    dir.file(
        "dkt.toml",
        config.replace("width = \"wide\"\n", "").as_bytes(),
    );
    dir.file(
        "docs/alone.md",
        b"<!-- site: page width=\"wide\" -->\n# Alone\n\nText.\n",
    );
    let error = err(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        error.contains("page:docs/alone.md: width is \"full\" or \"fixed\", not \"wide\""),
        "{error}"
    );
}

/// A site whose section `poc` is a folder, which holds the folder `2026`, beside the section `guide`.
fn folder_site(dir: &TempDir, fake: &Fake) {
    dir.file(
        "dkt.toml",
        format!(
            "[site]\ntitle = \"T\"\ndir = \"site\"\n\n[confluence]\nurl = \"{}\"\nspace = \"DOC\"\nkind = \"datacenter\"\nlabels = [\"doc\"]\n",
            fake.url
        )
        .as_bytes(),
    );
    dir.file("site/guide/index.md", b"# Guide\n\nHow to.\n");
    dir.file("site/guide/a.md", b"# A\n\nText.\n");
    dir.file(
        "site/poc/index.md",
        b"<!-- site: page folder -->\n# Poc & Design\n",
    );
    dir.file("site/poc/01-intro.md", b"# Intro\n\nText.\n");
    dir.file(
        "site/poc/2026/index.md",
        b"<!-- site: page folder -->\n# 2026\n",
    );
    dir.file(
        "site/poc/2026/credentials-api.md",
        b"# Credentials API\n\nText.\n",
    );
}

/// The identifier of the only folder of a title.
fn folder_id(fake: &Fake, title: &str) -> String {
    let found = fake.folders(title);
    assert_eq!(found.len(), 1, "{title}: {found:?}");
    found[0].id.clone()
}

#[test]
fn a_push_on_cloud_creates_the_folders_and_writes_their_pages_under_them() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("folders-create");
    folder_site(&dir, &fake);
    let home = fake.add("Home", None, "someone");
    on_cloud_under(&dir, &home);
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(
        plan.contains("create    folder  Poc & Design (section:poc)"),
        "{plan}"
    );
    assert!(
        plan.contains("create    folder  2026 (page:site/poc/2026/index.md)"),
        "{plan}"
    );
    ok(&dkt_cloud(&dir, &["push"]));
    let poc = folder_id(&fake, "Poc & Design");
    let year = folder_id(&fake, "2026");
    assert_eq!(
        fake.folders("2026")[0].parent.as_deref(),
        Some(poc.as_str())
    );
    for folder in [fake.folders("Poc & Design"), fake.folders("2026")] {
        let (value, _, _) = &folder[0].props["dkt"];
        assert_eq!(value["site"], "T");
        assert!(value["labels"].as_array().unwrap().is_empty(), "{value}");
    }
    assert_eq!(fake.children(Some("Home")), ["Guide", "Poc & Design"]);
    assert_eq!(fake.children(Some("Poc & Design")), ["Intro", "2026"]);
    assert_eq!(fake.children(Some("2026")), ["Credentials API"]);
    let api = fake.page("Credentials API").unwrap();
    assert_eq!(api.parent.as_deref(), Some(year.as_str()));
    assert_eq!(api.labels, ["doc"]);
    let v2 = writes_v2(&fake);
    assert_eq!(
        v2.iter().filter(|l| *l == "POST /api/v2/folders").count(),
        2,
        "{v2:?}"
    );
    assert_eq!(
        v2.iter().filter(|l| *l == "POST /api/v2/pages").count(),
        2,
        "{v2:?}"
    );
    assert!(
        !writes(&fake)
            .iter()
            .any(|l| l.contains(&format!("/content/{poc}/")) && l.contains("label")),
        "a folder has no label: {:?}",
        writes(&fake)
    );
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(writes(&fake), Vec::<String>::new());
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(
        plan.contains("unchanged folder  Poc & Design (section:poc)"),
        "{plan}"
    );
    assert!(
        plan.contains("unchanged folder  2026 (page:site/poc/2026/index.md)"),
        "{plan}"
    );
    assert_eq!(plan.matches("unchanged").count(), 6, "{plan}");
}

#[test]
fn renamed_files_keep_their_pages_and_folders() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("folders-renamed");
    folder_site(&dir, &fake);
    dir.file(
        "site/poc/2026/credentials-api.md",
        b"# Credentials API\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    let home = fake.add("Home", None, "someone");
    on_cloud_under(&dir, &home);
    ok(&dkt_cloud(&dir, &["push"]));
    let root = dir.config().parent().unwrap().join("site");
    for (from, to) in [
        ("guide", "01-guide"),
        ("poc", "02-poc"),
        ("02-poc/2026", "02-poc/02-2026"),
        (
            "02-poc/02-2026/credentials-api.md",
            "02-poc/02-2026/01-credentials-api.md",
        ),
    ] {
        std::fs::rename(root.join(from), root.join(to)).unwrap();
    }
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    for word in ["create", "adopt", "conflict", "orphan", "update"] {
        assert!(!plan.contains(word), "{word}: {plan}");
    }
    assert!(
        plan.contains("unchanged folder  2026 (page:site/02-poc/02-2026/index.md)"),
        "{plan}"
    );
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(writes(&fake), Vec::<String>::new());
    assert_eq!(fake.folders("2026").len(), 1);
}

#[test]
fn a_push_on_cloud_adopts_a_folder_of_the_same_title_and_leaves_the_rest_in_place() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("folders-adopt");
    folder_site(&dir, &fake);
    let home = fake.add("Home", None, "someone");
    let archive = fake.add_other_under("folder", "Archive", Some(&home));
    let poc = fake.add_other_under("folder", "Poc & Design", Some(&home));
    let notes = fake.add("Notes", Some(&poc), "someone");
    on_cloud_under(&dir, &home);
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(
        plan.contains("adopt     folder  Poc & Design (section:poc)"),
        "{plan}"
    );
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(folder_id(&fake, "Poc & Design"), poc);
    assert!(fake.folders("Poc & Design")[0].props.contains_key("dkt"));
    assert_eq!(
        fake.children(Some("Poc & Design")),
        ["Notes", "Intro", "2026"]
    );
    assert_eq!(
        fake.children(Some("Home")),
        ["Archive", "Guide", "Poc & Design"]
    );
    for id in [&archive, &notes] {
        assert!(
            !writes(&fake).iter().any(|l| l.contains(&format!("/{id}/"))),
            "{id} is not the site's: {:?}",
            writes(&fake)
        );
    }
    dir.file(
        "site/poc/index.md",
        b"<!-- site: page folder -->\n# Poc & Design\n\n- [2026](2026/)\n- [Intro](01-intro.md)\n",
    );
    fake.clear_log();
    ok(&dkt_cloud(&dir, &["push"]));
    assert_eq!(
        fake.children(Some("Poc & Design")),
        ["Notes", "2026", "Intro"]
    );
    let year = folder_id(&fake, "2026");
    assert!(
        writes(&fake)
            .iter()
            .any(|l| l.starts_with(&format!("PUT /rest/api/content/{year}/move/before/"))),
        "{:?}",
        writes(&fake)
    );
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(
        plan.contains("unchanged folder  Poc & Design (section:poc)"),
        "{plan}"
    );
}

#[test]
fn a_folder_the_site_no_longer_holds_is_reported_and_kept() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("folders-orphan");
    folder_site(&dir, &fake);
    let home = fake.add("Home", None, "someone");
    on_cloud_under(&dir, &home);
    ok(&dkt_cloud(&dir, &["push"]));
    let year = folder_id(&fake, "2026");
    dir.file(
        "site/poc/2026/index.md",
        b"<!-- site: page folder -->\n# 2027\n",
    );
    let plan = ok(&dkt_cloud(&dir, &["plan"]));
    assert!(plan.contains("create    folder  2027"), "{plan}");
    assert!(
        plan.contains(&format!("orphan    folder  2026 ({year})")),
        "{plan}"
    );
    ok(&dkt_cloud(&dir, &["push", "--orphans", "delete"]));
    assert_eq!(
        folder_id(&fake, "2026"),
        year,
        "an orphan folder is never removed"
    );
}

#[test]
fn a_folder_at_the_root_of_a_cloud_space_is_refused() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("folders-root");
    folder_site(&dir, &fake);
    let config = std::fs::read_to_string(dir.config()).unwrap();
    dir.file(
        "dkt.toml",
        config
            .replace("kind = \"datacenter\"", "kind = \"cloud\"")
            .as_bytes(),
    );
    let error = err(&dkt_cloud(&dir, &["plan"]));
    assert!(
        error.contains("section:poc: a folder at the root of the space cannot be found again"),
        "{error}"
    );
    assert!(fake.folders("Poc & Design").is_empty());
}

#[test]
fn a_folder_on_data_center_is_an_empty_page_with_the_labels_of_the_site() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("folders-datacenter");
    folder_site(&dir, &fake);
    let plan = ok(&dkt(&dir, &["plan"], TOKEN));
    assert!(
        plan.contains("create [+doc]  Poc & Design (section:poc)"),
        "{plan}"
    );
    assert!(!plan.contains("folder"), "{plan}");
    ok(&dkt(&dir, &["push"], TOKEN));
    let poc = fake.page("Poc & Design").unwrap();
    assert_eq!(poc.body, "");
    assert_eq!(poc.labels, ["doc"]);
    assert!(poc.props.contains_key("dkt"));
    let year = fake.page("2026").unwrap();
    assert_eq!(year.parent.as_deref(), Some(poc.id.as_str()));
    assert_eq!(fake.children(Some("2026")), ["Credentials API"]);
    assert!(fake.folders("2026").is_empty());
    assert_eq!(writes_v2(&fake), Vec::<String>::new());
    fake.clear_log();
    ok(&dkt(&dir, &["push"], TOKEN));
    assert_eq!(writes(&fake), Vec::<String>::new());
}
