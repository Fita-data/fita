//! `fita review <domain>`: the review screen in a real terminal, and the
//! queue as a list without one. Synthetic data only.

mod common;

#[cfg(unix)]
use std::time::{Duration, Instant};

use common::review::*;
use common::*;

#[cfg(unix)]
fn decisions(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("p/decisions/suppliers.yaml")).unwrap_or_default()
}

/// Waits until the decisions file passes `check`, reading the screen
/// meanwhile: a terminal holds little, and `fita` waits to draw the rest
/// before it reads the next key.
#[cfg(unix)]
fn wait_for(
    screen: &mut expectrl::session::OsSession,
    dir: &std::path::Path,
    check: impl Fn(&str) -> bool,
) -> String {
    let start = Instant::now();
    let mut drawn = vec![0u8; 64 * 1024];
    loop {
        while matches!(screen.try_read(&mut drawn), Ok(n) if n > 0) {}
        let text = decisions(dir);
        if check(&text) {
            return text;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the decisions file never got there:\n{text}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(unix)]
#[test]
fn keys_accept_reject_and_undo_in_a_terminal() {
    use expectrl::{Eof, Expect, Session};

    let dir = project_run();
    let mut command = command(dir.path());
    command.args(["review", "suppliers", "--project", "p"]);
    let mut screen = Session::spawn(command).unwrap();
    screen.set_expect_timeout(Some(Duration::from_secs(20)));
    // The screen moves the cursor over spaces, so one word at a time.
    screen.expect("pending").unwrap();

    // The conflict A + B goes first, at 0.9: accept it.
    screen.send("a").unwrap();
    let text = wait_for(&mut screen, dir.path(), |text| {
        text.contains("verdict: accept")
    });
    assert!(text.contains("erp/A") && text.contains("erp/B"), "{text}");
    assert!(text.contains(&format!("by: \"{TEST_USER}\"")), "{text}");

    // Then C + D, at 0.7: reject it, and take it back.
    screen.send("r").unwrap();
    wait_for(&mut screen, dir.path(), |text| {
        text.contains("verdict: reject")
    });
    screen.send("u").unwrap();
    let text = wait_for(&mut screen, dir.path(), |text| {
        !text.contains("verdict: reject")
    });
    assert!(text.contains("verdict: accept"), "{text}");

    screen.send("q").unwrap();
    screen
        .expect("Accepted 1, rejected 0, skipped 0; 1 pair(s) still pending.")
        .unwrap();
    screen.expect("fita run suppliers").unwrap();
    screen.expect(Eof).unwrap();

    // Only A + B is decided now.
    let list = json(LIST, dir.path());
    assert_eq!(list["pending"].as_array().unwrap().len(), 1);
    assert_eq!(list["decided_since_last_run"], 1);
}

#[test]
fn without_a_terminal_it_lists_the_queue() {
    let dir = project_run();
    let screen = ok(&["review", "suppliers", "--project", "p"], dir.path());
    let list = ok(LIST, dir.path());
    assert_eq!(screen, list);
}

#[test]
fn a_domain_is_needed_without_a_subcommand() {
    let dir = project_run();
    let error = fails(&["review", "--project", "p"], dir.path());
    assert!(error.contains("<DOMAIN>"), "{error}");
}
