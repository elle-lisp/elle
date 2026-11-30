// audited: 2026-11-29
// tools/land replays a pull request's own commits onto the main it lands on, then runs QA, pushes and queues it.
// tools/land/overview.md

use crate::common::{landed, pr, Landing};

// The counter-factual: a tool that pushed the branch as it stood queued a
// branch two commits behind main, and QA had read neither.
#[test]
fn the_pull_requests_own_commits_land_on_the_main_that_moved() {
    let l = Landing::new("land-replay");
    l.branch("feat", "main");
    l.commit(&[("one.txt", "1\n")], "feat: one");
    l.commit(&[("two.txt", "2\n")], "feat: two");
    l.push("feat");
    l.git(&["checkout", "-q", "main"]);
    l.commit(&[("other.txt", "main moved\n")], "main: moved");
    l.push("main");
    let main = l.origin(&["rev-parse", "main"]);
    l.prs(&format!("[{}]", pr(7, "feat", "main", &["bugfix"], "")));

    landed(&l.land(&["7"]));
    assert_eq!(l.subjects_over_main("feat"), ["feat: one", "feat: two"]);
    assert_eq!(
        l.origin(&["merge-base", "main", "feat"]),
        main,
        "the rebuilt branch sits on the main that moved"
    );
    assert_eq!(
        l.qa_log(),
        format!("{main}\n"),
        "QA read the tree against main"
    );
    assert!(
        l.gh_log().contains("pr merge 7 --auto --squash"),
        "the pull request is queued:\n{}",
        l.gh_log()
    );
    assert_eq!(
        l.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
        "main",
        "the clone is back on the branch the tool started on"
    );
}

/// A base pull request #6 merged by squash, and #7 stacked on it: the landing.
fn after_the_base_landed(tag: &str, base_branch_kept: bool) -> Landing {
    let l = Landing::new(tag);
    l.branch("base-branch", "main");
    let base = l.commit(&[("base.txt", "base\n")], "base: one");
    l.push("base-branch");
    l.branch("kid", "base-branch");
    l.commit(&[("kid.txt", "kid\n")], "kid: one");
    l.push("kid");
    l.git(&["checkout", "-q", "main"]);
    l.squash_onto_main(&base);
    let merged = format!(",\"state\":\"MERGED\",\"final-head\":\"{base}\"");
    let kid = if base_branch_kept {
        pr(7, "kid", "base-branch", &["bugfix"], "")
    } else {
        l.origin(&["update-ref", "-d", "refs/heads/base-branch"]);
        pr(
            7,
            "kid",
            "main",
            &["bugfix"],
            ",\"previous-base\":\"base-branch\"",
        )
    };
    l.prs(&format!(
        "[{},{kid}]",
        pr(6, "base-branch", "main", &["bugfix"], &merged)
    ));
    l
}

// GitHub deletes the base branch and retargets #7 to main, and the squash holds
// none of the base's commits. The counter-factual: a tool that replayed every
// commit main lacks put `base: one` on top of its own squash.
#[test]
fn after_the_base_lands_the_cut_is_the_base_pull_requests_final_head() {
    let l = after_the_base_landed("land-cut", false);
    landed(&l.land(&["7"]));
    assert_eq!(l.subjects_over_main("kid"), ["kid: one"]);
}

// #7 was rebased onto main by hand after its base landed, so the base's final
// head is no longer under it, and main's squash sits between the two. The
// counter-factual: the tool replayed that squash onto main, which changes
// nothing, and an empty commit stopped the landing.
#[test]
fn a_pull_request_already_rebased_onto_main_replays_only_its_own_commits() {
    let l = after_the_base_landed("land-rebased", false);
    l.git(&["fetch", "-q", "origin"]);
    let base = l.git(&["rev-parse", "kid^"]);
    l.git(&["rebase", "-q", "--onto", "origin/main", &base, "kid"]);
    l.push("kid");
    l.git(&["checkout", "-q", "main"]);
    landed(&l.land(&["7"]));
    assert_eq!(l.subjects_over_main("kid"), ["kid: one"]);
}

// The counter-factual: the tool queued #7 against a base that had landed, and
// the queue never took it.
#[test]
fn a_pull_request_whose_base_landed_is_retargeted_to_main() {
    let l = after_the_base_landed("land-retarget", true);
    landed(&l.land(&["7"]));
    assert_eq!(l.subjects_over_main("kid"), ["kid: one"]);
    assert!(
        l.gh_log().contains("pr edit 7 --base main"),
        "the pull request is retargeted:\n{}",
        l.gh_log()
    );
}
