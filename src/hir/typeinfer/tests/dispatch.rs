// audited: 2026-12-05
//! What the fold leaves of a container dispatch once a graft proves the container: the one arm its type selects.
//!
//! docs/impl/graft.md
//!
//! The dispatch here is a stdlib wrapper's, or one written in its shape. The
//! pruning mechanism over a bare `(match (type-of x) …)` is `prune`'s subject.

use super::{compiled, count_calls_to, count_emits, count_ops};

/// A user-written container dispatch, the shape of the stdlib's `put`.
const MYP: &str = "(def dynamic-put %put) \
                   (defn myp [c k v] (match (type-of c) \
                     :@struct (%put-struct-mut c k v) \
                     :struct (%put-struct c k v) \
                     _ (dynamic-put c k v)))";

/// Every caller of `myp` passes a `@struct`, so the dispatch in the grafted
/// call and in the surviving definition alike keeps the one arm that type
/// selects. The counter-factual is the definition's own dispatch, which a
/// rewrite of the call alone leaves whole, fallback arm and all.
#[test]
fn a_type_of_dispatch_over_a_proven_container_keeps_one_arm() {
    let src = format!("{MYP} (let [s @{{:x 0}}] (myp s :x 9))");
    let (hir, arena) = compiled(&src);
    assert_eq!(count_calls_to(&hir, &arena, "myp"), 0, "the call grafts");
    assert!(
        count_ops(&hir, &arena, "%put-struct-mut") > 0,
        "the @struct arm stays"
    );
    assert_eq!(
        count_calls_to(&hir, &arena, "dynamic-put"),
        0,
        "no fallback arm is left anywhere"
    );
}

/// `g` is called with a `@struct` and an `@array`, so its parameter is unknown
/// and the dispatch in its definition keeps every arm.
#[test]
fn an_unproven_container_keeps_the_dispatch() {
    let src = format!("{MYP} (defn g [c] (myp c :x 9)) (g @{{:x 0}}) (g @[1])");
    let (hir, arena) = compiled(&src);
    assert!(
        count_calls_to(&hir, &arena, "dynamic-put") > 0,
        "an unproven container leaves the fallback arm"
    );
}

/// The stdlib's container wrappers take the same path from another unit: each
/// call on a proven container ends as the one op that container's arm reaches,
/// with no fallback arm left to emit an error. A string push keeps a guard,
/// which emits an error when the value's first grapheme joins the last. The
/// text decides that guard, and no type does, so a proven string keeps it. `g`
/// keeps its definition and grafts at `(g)` too, so its guard stands twice.
#[test]
fn a_stdlib_container_wrapper_on_a_proven_container_is_one_op() {
    for (src, op, wrapper, guarded) in [
        ("(put {:a 1} :b 2)", "%put-struct", "put", false),
        ("(push [1 2] 3)", "%push-array", "push", false),
        ("(add (set 1 2) 3)", "%add-set", "add", false),
        ("(push \"ab\" \"c\")", "%string-push", "push", true),
        (
            "(defn g [] (let [s @\"\"] (push s \"x\") s)) (g)",
            "%string-push-mut",
            "push",
            true,
        ),
    ] {
        let (hir, arena) = compiled(src);
        assert_eq!(
            count_calls_to(&hir, &arena, wrapper),
            0,
            "{src}: {wrapper} is gone"
        );
        assert!(
            count_ops(&hir, &arena, op) > 0,
            "{src}: {op} is what is left"
        );
        let joins = count_calls_to(&hir, &arena, "string/joins?");
        assert_eq!(
            joins > 0,
            guarded,
            "{src}: a string push keeps its join guard"
        );
        assert_eq!(
            count_emits(&hir),
            joins,
            "{src}: each emit left is a join guard's, and no fallback arm's"
        );
    }
}
