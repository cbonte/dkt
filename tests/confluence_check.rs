//! End-to-end tests of `dkt confluence check` against a Confluence in memory.

mod support;

use support::{Fake, TOKEN, TempDir, dkt, dkt_cloud, err, ok, on_cloud_under, site};

#[test]
fn the_check_says_who_pushes_and_where() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("check");
    site(&dir, &fake);
    let text = ok(&dkt(&dir, &["check"], TOKEN));
    assert!(text.contains("account  Me (acc-1)"), "{text}");
    assert!(text.contains("space    DOC Docs"));
    assert!(text.contains("create   yes"));
}

#[test]
fn the_check_stops_when_the_account_may_not_create_pages() {
    let fake = Fake::start(TOKEN);
    fake.state.lock().unwrap().can_create = false;
    let dir = TempDir::new("nocreate");
    site(&dir, &fake);
    assert!(err(&dkt(&dir, &["check"], TOKEN)).contains("may not create pages"));
}

#[test]
fn a_wrong_token_fails_without_showing_it() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("wrong");
    site(&dir, &fake);
    let message = err(&dkt(&dir, &["check"], "wr0ng-t0ken"));
    assert!(message.contains("401"), "{message}");
    assert!(!message.contains("wr0ng-t0ken"));
}

#[test]
fn the_check_names_the_parent_page() {
    let fake = Fake::start(TOKEN);
    let home = fake.add("Home", None, "someone");
    let dir = TempDir::new("parentpage");
    site(&dir, &fake);
    on_cloud_under(&dir, &home);
    let text = ok(&dkt_cloud(&dir, &["check"]));
    assert!(
        text.contains(&format!("parent   {home} \"Home\"\n")),
        "{text}"
    );
}

#[test]
fn the_check_names_a_parent_folder() {
    let fake = Fake::start(TOKEN);
    let folder = fake.add_other("folder", "2026");
    let dir = TempDir::new("parentfolder");
    site(&dir, &fake);
    on_cloud_under(&dir, &folder);
    let text = ok(&dkt_cloud(&dir, &["check"]));
    assert!(
        text.contains(&format!("parent   {folder} \"2026\" (folder)")),
        "{text}"
    );
}

#[test]
fn a_data_center_refuses_a_parent_that_is_not_a_page() {
    let fake = Fake::start(TOKEN);
    let folder = fake.add_other("folder", "2026");
    let dir = TempDir::new("dcfolder");
    site(&dir, &fake);
    let config = std::fs::read_to_string(dir.config()).unwrap();
    dir.file(
        "dkt.toml",
        config
            .replace(
                "kind = \"datacenter\"\n",
                &format!("kind = \"datacenter\"\nparent = \"{folder}\"\n"),
            )
            .as_bytes(),
    );
    let message = err(&dkt(&dir, &["check"], TOKEN));
    assert!(
        message.contains("is a folder: on Confluence Data Center the pages go under a page"),
        "{message}"
    );
}

#[test]
fn a_parent_that_is_neither_a_page_nor_a_folder_is_refused() {
    let fake = Fake::start(TOKEN);
    let post = fake.add_other("blogpost", "News");
    let dir = TempDir::new("blogpost");
    site(&dir, &fake);
    on_cloud_under(&dir, &post);
    let message = err(&dkt_cloud(&dir, &["check"]));
    assert!(
        message.contains(&format!("the parent {post} is a blogpost")),
        "{message}"
    );
    let message = err(&dkt_cloud(&dir, &["push"]));
    assert!(message.contains("is a blogpost"), "{message}");
    assert!(fake.titles().is_empty());
}

#[test]
fn a_parent_that_does_not_exist_is_refused() {
    let fake = Fake::start(TOKEN);
    let dir = TempDir::new("noparent");
    site(&dir, &fake);
    on_cloud_under(&dir, "999");
    let message = err(&dkt_cloud(&dir, &["check"]));
    assert!(message.contains("the parent 999"), "{message}");
}
