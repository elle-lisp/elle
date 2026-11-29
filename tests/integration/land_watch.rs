// audited: 2026-11-29
// tools/land --watch waits until a pull request merges or falls off its way, and --stack lands a stack bottom-up.
// tools/land/overview.md

use crate::common::{landed, pr, refused, stderr, Landing};

/// A landing with `feat` pushed, and #7 to land it, whose queue does ON_QUEUE.
fn queued(tag: &str, on_queue: &str) -> Landing {
    let l = Landing::new(tag);
    l.branch("feat", "main");
    l.commit(&[("feat.txt", "feat\n")], "feat: a change");
    l.push("feat");
    l.git(&["checkout", "-q", "main"]);
    let extra = format!(",\"on-queue\":\"{on_queue}\"");
    l.prs(&format!("[{}]", pr(7, "feat", "main", &["bugfix"], &extra)));
    l
}

#[test]
fn the_watch_exits_0_once_the_pull_request_merges() {
    let l = queued("land-watch-merge", "merge");
    landed(&l.land(&["--watch", "7"]));
    assert_eq!(l.origin(&["log", "-1", "--format=%s", "main"]), "squash #7");
}

// Entering the queue clears auto-merge. The counter-factual: a watch that
// read a missing auto-merge alone as a dequeue, or that waited on a pull
// request no queue held, which never ends.
#[test]
fn the_watch_exits_1_when_the_pull_request_leaves_the_queue() {
    let out = queued("land-watch-dequeue", "dequeue").land(&["--watch", "7"]);
    refused(&out, "#7");
}

#[test]
fn the_watch_exits_1_when_the_pull_request_conflicts() {
    let out = queued("land-watch-conflict", "conflict").land(&["--watch", "7"]);
    refused(&out, "#7");
}

// The counter-factual: each layer landed by hand, its cut copied from a note,
// and the second layer replayed its base's commits over the base's squash.
#[test]
fn a_stack_lands_bottom_up() {
    let l = Landing::new("land-stack");
    l.branch("base-branch", "main");
    l.commit(&[("base.txt", "base\n")], "base: one");
    l.push("base-branch");
    l.branch("kid", "base-branch");
    l.commit(&[("kid.txt", "kid\n")], "kid: one");
    l.push("kid");
    l.git(&["checkout", "-q", "main"]);
    let merge = ",\"on-queue\":\"merge\"";
    l.prs(&format!(
        "[{},{}]",
        pr(6, "base-branch", "main", &["bugfix"], merge),
        pr(7, "kid", "base-branch", &["bugfix"], merge)
    ));

    let out = l.land(&["--stack", "7"]);
    landed(&out);
    let subjects = l.origin(&["log", "--reverse", "--format=%s", "-2", "main"]);
    assert_eq!(subjects, "squash #6\nsquash #7", "{}", stderr(&out));
    assert_eq!(
        l.origin(&["show", "main:kid.txt"]),
        "kid",
        "the top layer landed"
    );
    let log = l.gh_log();
    let (six, seven) = (log.find("pr merge 6"), log.find("pr merge 7"));
    assert!(
        matches!((six, seven), (Some(a), Some(b)) if a < b),
        "the base is queued before the pull request on it:\n{log}"
    );
}
