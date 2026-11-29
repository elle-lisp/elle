// audited: 2026-11-29
// tools/land refuses a pull request that is not ready, and leaves its branch, the queue and QA alone.
// tools/land/overview.md
//
// The counter-factual every test here shares: a tool that went ahead pushed a
// rebuilt branch and queued it, so a pull request nobody meant to land ran the
// merge queue, and an unpushed commit was lost.

use crate::common::{pr, refused, Landing};

/// A landing whose clone holds `feat`, one commit over main, pushed: its head.
fn one_change(tag: &str) -> (Landing, String) {
    let l = Landing::new(tag);
    l.branch("feat", "main");
    let head = l.commit(&[("feat.txt", "feat\n")], "feat: a change");
    l.push("feat");
    l.git(&["checkout", "-q", "main"]);
    (l, head)
}

/// Nothing moved: origin's `feat` is HEAD, the client took no write, QA never ran.
fn untouched(l: &Landing, head: &str) {
    assert_eq!(
        l.origin_ref("feat").as_deref(),
        Some(head),
        "the head branch moved"
    );
    let log = l.gh_log();
    assert!(
        !log.contains("pr merge") && !log.contains("pr edit"),
        "a refused pull request was changed on GitHub:\n{log}"
    );
    assert_eq!(l.qa_log(), "", "QA ran on a pull request the tool refused");
}

#[test]
fn a_pull_request_with_no_label_is_refused() {
    let (l, head) = one_change("land-label");
    l.prs(&format!("[{}]", pr(7, "feat", "main", &[], "")));
    refused(&l.land(&["7"]), "label");
    untouched(&l, &head);
}

#[test]
fn a_pull_request_that_is_not_open_is_refused() {
    let (l, head) = one_change("land-closed");
    l.prs(&format!(
        "[{}]",
        pr(7, "feat", "main", &["bugfix"], ",\"state\":\"CLOSED\"")
    ));
    refused(&l.land(&["7"]), "not open");
    untouched(&l, &head);
}

#[test]
fn a_head_in_another_repository_is_refused() {
    let (l, head) = one_change("land-fork");
    l.prs(&format!(
        "[{}]",
        pr(7, "feat", "main", &["bugfix"], ",\"fork\":true")
    ));
    refused(&l.land(&["7"]), "another repository");
    untouched(&l, &head);
}

// The counter-factual: the tool replayed the stacked pull request onto main
// without its base, and the queue landed commits that need the base's.
#[test]
fn a_base_that_is_an_open_pull_request_is_refused_without_the_stack() {
    let (l, head) = one_change("land-open-base");
    l.prs(&format!(
        "[{},{}]",
        pr(6, "base-branch", "main", &["bugfix"], ""),
        pr(7, "feat", "base-branch", &["bugfix"], "")
    ));
    refused(&l.land(&["7"]), "#6");
    untouched(&l, &head);
}

// The counter-factual: the tool rebuilt the local head from GitHub's commits,
// and the commit only this clone held was gone.
#[test]
fn a_local_head_branch_with_an_unpushed_commit_is_refused() {
    let (l, head) = one_change("land-unpushed");
    l.git(&["checkout", "-q", "feat"]);
    let local = l.commit(&[("local.txt", "local\n")], "feat: not pushed");
    l.git(&["checkout", "-q", "main"]);
    l.prs(&format!("[{}]", pr(7, "feat", "main", &["bugfix"], "")));
    refused(&l.land(&["7"]), &local[..9]);
    untouched(&l, &head);
    assert_eq!(
        l.git(&["rev-parse", "feat"]),
        local,
        "the local commit is kept"
    );
}

// The counter-factual: `make qa` read a working tree that held more than the
// branch, and passed a branch that fails without it.
#[test]
fn a_working_tree_with_a_change_to_a_tracked_file_is_refused() {
    let (l, head) = one_change("land-dirty");
    std::fs::write(l.work().join("Makefile"), "qa:\n\t@true\n").expect("edit the Makefile");
    l.prs(&format!("[{}]", pr(7, "feat", "main", &["bugfix"], "")));
    refused(&l.land(&["7"]), "Makefile");
    untouched(&l, &head);
}

#[test]
fn a_command_line_with_no_pull_request_is_refused_as_a_usage() {
    let (l, _) = one_change("land-usage");
    let out = l.land(&[]);
    assert_eq!(out.status.code(), Some(2), "a usage error exits 2");
}
