// audited: 2026-11-30
//! Tests for the epoch 18 migration of the tree: its epoch, the forms it leaves as written, and where its error points.
//!
//! docs/epochs/bodies.md
//!
//! The cases the tree shares with `elle rewrite` live with the rewrite's tests,
//! which hold both to one answer. These are the tree's own.

use super::*;

const FORWARD: &str = "(def f (fn [] n))\n(println 1)\n(def n 1)\n(f)";

#[test]
fn the_rule_belongs_to_epoch_18() {
    assert_eq!(migrated_text(FORWARD, 16, 17).unwrap(), FORWARD);
    assert!(migrated_text(FORWARD, 17, 18).is_err());
}

#[test]
fn the_rule_rewrites_no_form() {
    // The counter-factual moved `g` above `f`, and counted the move.
    let arena = thread_arena();
    let source = "(defn f [] (g)) (defn g [] 1) (f)";
    let mut forms = crate::reader::read_syntax_all(arena, source, "<test>").unwrap();
    assert_eq!(migrate(&arena, &mut forms, 17, 18).unwrap(), 0);
    assert!(forms[0].as_list().unwrap()[1].is_symbol("f"));
}

#[test]
fn a_def_that_reads_its_own_name_is_left_to_the_compiler() {
    // The counter-factual made it a let over the forms after it.
    assert_eq!(
        migrated_text("(def n 1) (def n (+ n 1)) n", 17, 18).unwrap(),
        "(def n 1)\n(def n (+ n 1))\nn"
    );
}

#[test]
fn a_refused_read_names_where_it_stands() {
    let err = migrated_text(FORWARD, 17, 18).unwrap_err();
    assert!(err.contains("'n' is read before its def"), "{err}");
    assert!(err.contains("<test>:1:15"), "{err}");
}
