// audited: 2026-11-29
// The commit gate takes a re-pin's edit to a ledger row with no stamp for today, and nothing else without one.
// docs/impl/audit.md
//
// The counter-factual: the gate asked for today's stamp on every ledger file
// a re-pin touched. Two branches that re-pinned one file on two days then
// conflicted on its stamp line, though their rows never met.

use std::path::Path;
use std::process::{Command, Output};

use crate::common::{repo_root, write_fixture, ScratchDir};

/// A ledger file stamped long ago, holding `rows` after its header.
fn ledger(rows: &str) -> String {
    format!(
        "(elle/epoch 19)\n# audited: 2020-01-01\n# The ledger of p.lisp.\n(producer \"p.lisp\")\n{rows}"
    )
}

const ROWS: &str = "[\"a\" :tokens 3000]\n[\"c\" :tokens 3000 :note\n  \"why c is over\"]\n";

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=gate",
            "-c",
            "user.email=gate@example.invalid",
        ])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A repository whose one commit holds the ledger and a Lisp source, each
/// stamped long ago.
fn repo(tag: &str) -> ScratchDir {
    let t = ScratchDir::new(tag);
    git(t.path(), &["init", "-q"]);
    write_fixture(t.path(), "tests/ledger/size-1.lisp", &ledger(ROWS));
    write_fixture(
        t.path(),
        "tests/lang/rows.lisp",
        "# audited: 2020-01-01\n# Rows of data.\n[1 2]\n",
    );
    git(t.path(), &["add", "-A"]);
    git(t.path(), &["commit", "-q", "-m", "the base"]);
    t
}

/// Stage `body` at `rel`, then ask the gate about everything staged.
fn gate(t: &ScratchDir, rel: &str, body: &str) -> Output {
    write_fixture(t.path(), rel, body);
    git(t.path(), &["add", "-A"]);
    Command::new(repo_root().join("scripts/audit"))
        .args(["--root", t.path().to_str().expect("utf-8 path"), "--staged"])
        .output()
        .expect("run scripts/audit")
}

fn passes(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what} passes the gate unstamped:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn needs_the_stamp(out: &Output, file: &str, what: &str) {
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains(file),
        "{what} needs today's stamp on {file}:\n{err}"
    );
}

#[test]
fn a_moved_bound_and_an_adopted_row_pass_the_gate_unstamped() {
    let t = repo("gate-repin");
    let rows = "[\"a\" :tokens 3500]\n[\"b\" :tokens 3000]\n[\"c\" :tokens 3000 :note\n  \"why c is over\"]\n";
    let out = gate(&t, "tests/ledger/size-1.lisp", &ledger(rows));
    passes(&out, "a re-pin's moved bound and adopted row");
}

#[test]
fn a_deleted_row_passes_the_gate_unstamped() {
    let t = repo("gate-delete");
    let rows = "[\"c\" :tokens 3000 :note\n  \"why c is over\"]\n";
    let out = gate(&t, "tests/ledger/size-1.lisp", &ledger(rows));
    passes(&out, "a missing row deleted by hand");
}

#[test]
fn a_changed_comment_in_a_ledger_needs_the_stamp() {
    let t = repo("gate-comment");
    let text = ledger(ROWS).replace("The ledger of p.lisp.", "The ledger of q.lisp.");
    let out = gate(&t, "tests/ledger/size-1.lisp", &text);
    needs_the_stamp(&out, "tests/ledger/size-1.lisp", "a changed comment");
}

#[test]
fn a_changed_note_on_a_line_of_its_own_needs_the_stamp() {
    // The trap: the note's line opens with a quote, not a bracket, so a gate
    // that read any line inside a row's brackets as data would pass prose.
    let t = repo("gate-note");
    let text = ledger(ROWS).replace("why c is over", "why c stays over");
    let out = gate(&t, "tests/ledger/size-1.lisp", &text);
    needs_the_stamp(&out, "tests/ledger/size-1.lisp", "a changed note");
}

#[test]
fn a_new_ledger_file_needs_the_stamp() {
    let t = repo("gate-new");
    let out = gate(
        &t,
        "tests/ledger/size-2.lisp",
        &ledger("[\"d\" :tokens 3000]\n"),
    );
    needs_the_stamp(&out, "tests/ledger/size-2.lisp", "a new ledger file");
}

#[test]
fn a_row_shaped_change_outside_the_ledger_needs_the_stamp() {
    // The counter-factual: an exemption read off the shape of a line alone
    // passes any Lisp source whose changed lines open with a bracket.
    let t = repo("gate-outside");
    let out = gate(
        &t,
        "tests/lang/rows.lisp",
        "# audited: 2020-01-01\n# Rows of data.\n[1 3]\n",
    );
    needs_the_stamp(&out, "tests/lang/rows.lisp", "a source outside the ledger");
}
