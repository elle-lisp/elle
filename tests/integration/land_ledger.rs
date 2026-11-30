// audited: 2026-11-29
// tools/land applies each ledger row a commit removes, rewrites or adds to the row as main holds it, and adds where repin adopts.
// tools/land/overview.md
//
// The counter-factual every test here shares: git merges a ledger by its lines,
// so two branches that each touch the last rows of a file conflict there,
// though their rows have nothing to do with each other.

use crate::common::{landed, ledger, pr, refused, Landing, LEDGER};

/// A landing where main and `feat` each wrote the seeded ledger anew: MAIN on
/// main, after `feat` forked, and FEAT on `feat`. Pull request #7 lands `feat`.
fn both_edit(tag: &str, main: &[(&str, u32)], feat: &[(&str, u32)]) -> Landing {
    let l = Landing::new(tag);
    l.branch("feat", "main");
    l.commit(&[(LEDGER, &ledger(feat))], "feat: ledger");
    l.push("feat");
    l.git(&["checkout", "-q", "main"]);
    if !main.is_empty() {
        l.commit(&[(LEDGER, &ledger(main))], "main: ledger");
        l.push("main");
    }
    l.prs(&format!("[{}]", pr(7, "feat", "main", &["bugfix"], "")));
    l
}

/// The ledger as origin's `feat` holds it.
fn landed_ledger(l: &Landing) -> String {
    l.origin(&["show", &format!("feat:{LEDGER}")]) + "\n"
}

#[test]
fn a_row_added_at_the_tail_goes_where_repin_adopts_it() {
    let l = both_edit("land-adopt", &[], &[("a", 0), ("c", 0), ("b", 0)]);
    landed(&l.land(&["7"]));
    assert_eq!(landed_ledger(&l), ledger(&[("a", 0), ("b", 0), ("c", 0)]));
}

#[test]
fn two_rows_added_at_the_tail_by_main_and_the_branch_both_land() {
    let l = both_edit(
        "land-tails",
        &[("a", 0), ("c", 0), ("d", 0)],
        &[("a", 0), ("c", 0), ("b", 0)],
    );
    landed(&l.land(&["7"]));
    assert_eq!(
        landed_ledger(&l),
        ledger(&[("a", 0), ("b", 0), ("c", 0), ("d", 0)])
    );
}

#[test]
fn a_row_the_branch_removes_is_removed_beside_a_row_main_added() {
    let l = both_edit("land-remove", &[("a", 0), ("c", 0), ("d", 0)], &[("a", 0)]);
    landed(&l.land(&["7"]));
    assert_eq!(landed_ledger(&l), ledger(&[("a", 0), ("d", 0)]));
}

#[test]
fn a_bound_the_branch_moves_moves_where_the_row_stands() {
    let l = both_edit(
        "land-move",
        &[("a", 0), ("c", 0), ("d", 0)],
        &[("a", 0), ("c", 5)],
    );
    landed(&l.land(&["7"]));
    assert_eq!(landed_ledger(&l), ledger(&[("a", 0), ("c", 5), ("d", 0)]));
}

// The counter-factual: the tool took the branch's bound over main's, and a
// re-pin main needed was undone with no conflict to show it.
#[test]
fn a_row_main_and_the_branch_both_rewrote_is_refused() {
    let l = both_edit("land-both", &[("a", 0), ("c", 3)], &[("a", 0), ("c", 5)]);
    let head = l.origin_ref("feat");
    refused(&l.land(&["7"]), "tests/c.lisp");
    assert_eq!(l.origin_ref("feat"), head, "the head branch moved");
}
