// audited: 2026-11-30
//! Tests for epoch 17: no rule moves a def that stands outside a body, in `elle rewrite` or in the tree migration.
//!
//! docs/epochs/bodies.md
//!
//! Each case runs the migration twice, over source text and over the syntax
//! tree, and holds both to the body as written. The counter-factual moved
//! each def into a let, or made it assign a binding it put in the body.

use super::*;

/// `body`, written at epoch 16, stays as written through the text rewrite
/// and through the tree migration, and `elle rewrite` makes no note.
fn stays(body: &str) {
    let source = format!("(elle/epoch 16)\n{body}\n");
    let rewritten = rewrite_file_with_notes(&source, "<test>").unwrap();
    let (text, _) = rewritten.change.expect("the epoch tag changes");
    assert_eq!(
        text,
        format!("(elle/epoch {CURRENT_EPOCH})\n{body}\n"),
        "the text rewrite"
    );
    assert!(rewritten.notes.is_empty(), "{:?}", rewritten.notes);
    assert_eq!(migrated_from(16, body).unwrap(), body, "the tree migration");
}

#[test]
fn a_def_after_a_test_stays_as_written() {
    stays("(defn f [c] (when c (def x 1) (g x)))");
    stays("(defn f [] (while (t) (def a 1) (var b 2) (g a b)))");
}

#[test]
fn a_def_in_an_operand_stays_as_written() {
    stays("(defn f [c] (if c (def x 1) 2))");
    stays("(def k (do (defn inner [] 1) (inner)))");
}

#[test]
fn a_def_read_after_its_form_assigns_nothing() {
    stays("(defn f [c] (when c (def x 1)) x)");
    stays("(defn f [c x] (when c (def x 1)) x)");
}

#[test]
fn a_def_in_a_form_no_rule_reads_has_no_note() {
    // The counter-factual named it as a def the epoch 17 rule left.
    stays("(defn f [] (protect (def x 1) x))");
}
