// audited: 2026-12-20
//! A payload names the binding each slot and each capture holds, and a copy out of it keeps both.
//!
//! docs/spec/form.md
//! docs/impl/lir.md

use super::*;
use crate::value::SymbolId;

/// A payload names the binding each local slot holds and the binding each
/// capture holds, and a copy out of it keeps both. The data form reads them
/// off a closure (docs/spec/form.md), and a closure copied onto another heap
/// is such a copy.
///
/// The counter-factual is a payload that drops the slot names, as a payload
/// did while only a compile from source could name a slot: the closure runs
/// the same, and `compile/lir` of it reads every slot as nil.
#[test]
fn a_payload_names_each_slot_and_capture_and_a_copy_keeps_them() {
    let mut rt = Runtime::without_stdlib();
    let v = run(&mut rt, "((fn [c] (fn [x] (if x c 0))) 5)");
    let closure = v.as_closure().expect("a closure").clone();
    let lir = closure.template.lir().expect("the payload carries LIR");
    let copy = lir.to_owned();
    for (home, view) in [("payload", lir), ("copy", copy.view())] {
        assert_eq!(
            view.slot_name(0),
            Some(SymbolId::of("x")),
            "the {home} does not name the parameter's slot"
        );
        let captures: Vec<SymbolId> = view.captures().iter().map(|c| c.name()).collect();
        assert_eq!(
            captures,
            vec![SymbolId::of("c")],
            "the {home} does not name the capture"
        );
    }
}
