// audited: 2026-11-29
// tools/land stops at a conflict it cannot resolve or a failed QA, pushes nothing, and leaves the clone as it was.
// tools/land/overview.md

use crate::common::{pr, refused, Landing};

/// Nothing left the clone, and the clone is back on main with nothing staged.
fn nothing_left(l: &Landing, head: &str) {
    assert_eq!(
        l.origin_ref("feat").as_deref(),
        Some(head),
        "the head branch moved"
    );
    assert!(
        !l.gh_log().contains("pr merge"),
        "a failed landing was queued"
    );
    assert_eq!(l.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    assert_eq!(
        l.git(&["status", "--porcelain"]),
        "",
        "the clone is left mid-replay"
    );
}

// The counter-factual: the tool took one side of the conflict and pushed a
// branch whose change was not the author's.
#[test]
fn a_conflict_outside_the_ledgers_stops_the_replay_and_names_the_commit() {
    let l = Landing::new("land-conflict");
    l.commit(&[("shared.txt", "one\n")], "main: shared");
    l.push("main");
    l.branch("feat", "main");
    let head = l.commit(&[("shared.txt", "feat\n")], "feat: shared");
    l.push("feat");
    l.git(&["checkout", "-q", "main"]);
    l.commit(&[("shared.txt", "main\n")], "main: shared again");
    l.push("main");
    l.prs(&format!("[{}]", pr(7, "feat", "main", &["bugfix"], "")));

    let out = l.land(&["7"]);
    refused(&out, &head[..9]);
    refused(&out, "shared.txt");
    nothing_left(&l, &head);
}

// The counter-factual: the tool pushed before QA, and the pull request's own QA
// job failed the branch an hour later in CI.
#[test]
fn a_failed_qa_pushes_nothing() {
    let l = Landing::new("land-qa");
    l.branch("feat", "main");
    let head = l.commit(&[("qa-fails", "")], "feat: fails QA");
    l.push("feat");
    l.git(&["checkout", "-q", "main"]);
    l.prs(&format!("[{}]", pr(7, "feat", "main", &["bugfix"], "")));

    refused(&l.land(&["7"]), "qa");
    assert_ne!(l.qa_log(), "", "QA ran");
    nothing_left(&l, &head);
}
