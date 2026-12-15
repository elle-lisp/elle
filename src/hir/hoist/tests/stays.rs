// audited: 2026-12-12
//! What the hoist leaves where it is, and the node ids it keeps.
//!
//! docs/impl/hoist.md
//!
//! The counter-factual for each: a pass that moved every literal it met would
//! share one mutable value across calls, build a raise's payload when the
//! unit starts, or move a constant that runs once already.

use super::*;

#[test]
fn a_mutable_string_literal_stays_and_the_string_it_thaws_moves() {
    let (hir, arena) = hoisted(r#"(fn [] (f @"an x string"))"#);
    assert_eq!(
        moved_strings(&hir),
        ["an x string"],
        "the thawed string moves"
    );
    // `@"an x string"` is a call through the `%thaw` binding, not an intrinsic node.
    assert_eq!(
        calls_in_fns(&hir, &arena, "%thaw"),
        1,
        "the thaw stays in the fn"
    );
}

#[test]
fn a_mutable_collection_literal_stays_and_its_constants_move() {
    for (form, ctor) in [
        (r#"@["an a string" 1]"#, "@array"),
        (r#"@{:k "an a string"}"#, "@struct"),
        (r#"@|"an a string"|"#, "@set"),
        ("@b[1 2]", "@bytes"),
    ] {
        let (hir, arena) = hoisted(&format!("(fn [] (f {form}))"));
        assert_eq!(
            calls_in_fns(&hir, &arena, ctor),
            1,
            "{form}: the constructor call stays in the fn"
        );
        assert!(
            moved(&hir).iter().all(|m| callee(m, &arena).is_none()),
            "{form}: no constructor call moves"
        );
    }
    let (hir, _) = hoisted(r#"(fn [] (f @["an a string" 1]))"#);
    assert_eq!(
        moved_strings(&hir),
        ["an a string"],
        "an item that is a string moves"
    );
}

#[test]
fn a_quoted_datum_with_a_mutable_part_stays() {
    for form in ["'@[1 2]", r#"'@"an x string""#, "'[1 @[2]]"] {
        let (hir, _) = hoisted(&format!("(fn [] (f {form}))"));
        assert!(moved(&hir).is_empty(), "{form}: nothing moves");
    }
}

#[test]
fn a_collection_literal_with_a_computed_item_stays_and_its_constants_move() {
    for (form, ctor) in [
        (r#"|"an a string" x|"#, "set"),
        (r#"["an a string" (g)]"#, "array"),
        (r#"{(g) "an a string"}"#, "struct"),
        (r#"["an a string" ...x]"#, "array"),
    ] {
        let (hir, arena) = hoisted(&format!("(fn [x] (f {form}))"));
        assert_eq!(
            calls_in_fns(&hir, &arena, ctor),
            1,
            "{form}: the literal stays in the fn"
        );
        assert_eq!(
            moved_strings(&hir),
            ["an a string"],
            "{form}: its string moves"
        );
    }
}

/// The struct refuses a float key at run time, so the literal can raise, and a
/// moved one would raise when the unit starts rather than under the `protect`
/// around it.
#[test]
fn a_struct_literal_with_a_float_key_stays() {
    for form in ["{1.5 :x}", r#"{:a 1 2.5 "a b string"}"#] {
        let (hir, arena) = hoisted(&format!("(fn [] (f {form}))"));
        assert_eq!(
            calls_in_fns(&hir, &arena, "struct"),
            1,
            "{form}: the literal stays in the fn"
        );
    }
}

#[test]
fn a_constant_a_raise_reads_stays() {
    for form in [
        r#"(if (f) (emit :error "a boom message") nil)"#,
        r#"(if (f) (emit :error {:error :x :message "a boom message"}) nil)"#,
    ] {
        let (hir, _) = hoisted(&format!("(fn [] {form})"));
        assert!(moved(&hir).is_empty(), "{form}: nothing moves");
        assert_eq!(strings_in_fns(&hir), ["a boom message"], "{form}");
    }
}

#[test]
fn a_constant_outside_every_fn_and_loop_stays() {
    let (hir, _) = hoisted(r#"(f "an x string" |"a y string"|)"#);
    assert!(root_let(&hir).is_none(), "nothing to move, so no let");
    assert_eq!(strings(&hir), ["an x string", "a y string"]);
}

#[test]
fn the_pass_keeps_every_node_id() {
    let source = r#"(begin (fn [] (f "an a string" |"a b string"| '(1 2))) (g @"a c string" (fn [] "a d string")))"#;
    let (mut after, mut arena, _) = HirFixture::new().stage(Stage::Functional).build(source);
    let mut before_ids = ids(&after);
    hoist_constants(&mut after, &mut arena);
    let after_ids = ids(&after);
    let seen: std::collections::HashSet<_> = after_ids.iter().collect();
    assert_eq!(seen.len(), after_ids.len(), "no id appears twice");
    before_ids.retain(|id| !after_ids.contains(id));
    assert!(
        before_ids.is_empty(),
        "every node keeps its id, a moved constant's included: lost {before_ids:?}"
    );
    assert!(
        !moved(&after).is_empty(),
        "the source has constants to move"
    );
}

#[test]
fn a_merged_constant_is_the_one_node_that_leaves() {
    let source = r#"(begin (fn [x] (f x "an a string")) (fn [y] (g y "an a string")))"#;
    let (mut after, mut arena, _) = HirFixture::new().stage(Stage::Functional).build(source);
    let before_ids = ids(&after);
    hoist_constants(&mut after, &mut arena);
    let after_ids = ids(&after);
    let lost: Vec<_> = before_ids
        .iter()
        .filter(|id| !after_ids.contains(id))
        .collect();
    assert_eq!(
        lost.len(),
        1,
        "only the second string's node leaves the tree: lost {lost:?}"
    );
}
