// audited: 2026-11-30
//! Tests for epoch 17 in the tree migration: the epoch carries no rule, so a def outside a body stays as written.
//!
//! docs/epochs/bodies.md
//!
//! The cases the tree shares with `elle rewrite` live with the rewrite's tests,
//! which hold both to one answer. These are the tree's own.

use super::*;

#[test]
fn epoch_17_rewrites_no_form() {
    // The counter-factual moved two defs into lets, made a third assign, and
    // counted three rewrites.
    let source = "(defn f [c] (when c (def x 1) (g x)) (if c (def y 1) 2))\n\
                  (defn k [c] (when c (def w 1)) w)";
    let arena = thread_arena();
    let mut forms = crate::reader::read_syntax_all(arena, source, "<test>").unwrap();
    assert_eq!(migrate(&arena, &mut forms, 16, 17).unwrap(), 0);
    assert_eq!(
        migrated_text(source, 16, 17).unwrap(),
        "(defn f [c] (when c (def x 1) (g x)) (if c (def y 1) 2))\n\
         (defn k [c] (when c (def w 1)) w)"
    );
}
