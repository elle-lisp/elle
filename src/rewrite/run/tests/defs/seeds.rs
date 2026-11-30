// audited: 2026-11-30
//! Tests for the epoch 17 rule: the binding a def assigns holds the binding of its name before it, or nil.
//!
//! docs/epochs/bodies.md
//!
//! A seeded binding such as `(def @x x)` reads its own name, which is a compile
//! error from epoch 18. The epoch 18 rule leaves it to the compiler, so these
//! cases show the epoch 17 rule's output as written.

use super::*;

#[test]
fn a_parameter_seeds_the_binding() {
    // The counter-factual turned the binding into a let over the forms after it.
    moves(
        "(defn f [c x] (when c (def x 1)) x)",
        "(defn f [c x] (def @x x) (when c (assign x 1)) x)",
    );
}

#[test]
fn an_earlier_def_in_the_body_or_a_body_around_it_seeds_the_binding() {
    moves(
        "(defn f [c] (def x 0) (when c (def x 1)) x)",
        "(defn f [c] (def x 0) (def @x x) (when c (assign x 1)) x)",
    );
    moves(
        "(def x 0)\n(defn f [c] (when c (def x 1)) x)",
        "(def x 0)\n(defn f [c] (def @x x) (when c (assign x 1)) x)",
    );
}

#[test]
fn a_let_or_each_binding_seeds_the_binding() {
    moves(
        "(defn f [c] (let [x 0] (when c (def x 1)) x))",
        "(defn f [c] (let [x 0] (def @x x) (when c (assign x 1)) x))",
    );
    moves(
        "(defn f [c xs] (each x xs (when c (def x 1)) (g x)))",
        "(defn f [c xs] (each x xs (def @x x) (when c (assign x 1)) (g x)))",
    );
}

#[test]
fn a_later_def_in_a_body_around_it_seeds_nothing() {
    moves(
        "(defn f [c] (when c (def x 1)) x)\n(def x 0)",
        "(defn f [c] (def @x nil) (when c (assign x 1)) x)\n(def x 0)",
    );
}

#[test]
fn an_earlier_assign_of_the_name_seeds_the_next_binding() {
    moves(
        "(defn f [c d] (when c (def x 1)) (when d (def x 2)) x)",
        "(defn f [c d] (def @x nil) (when c (assign x 1)) (def @x x) (when d (assign x 2)) x)",
    );
}

#[test]
fn two_defs_of_a_name_in_one_form_share_one_binding() {
    moves(
        "(defn f [c d] (when c (def x 1) (when d (def x 2))) x)",
        "(defn f [c d] (def @x nil) (when c (assign x 1) (when d (assign x 2))) x)",
    );
}
