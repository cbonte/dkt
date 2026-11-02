//! End-to-end tests of `dkt confluence check` against a Confluence in memory.

mod support;

use support::{Fake, TOKEN, TempDir, dkt, err, ok, site};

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
