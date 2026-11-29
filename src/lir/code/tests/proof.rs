// audited: 2026-11-29
//! What a comparison's keyword proof keeps through freezing, how the data form spells it, and what may carry one.
//!
//! docs/impl/lir.md

use super::*;
use crate::lir::code::form::{self, Field};

/// The counter-factual is an encoder with one proof bit, which freezes the
/// keyword proof to `Unproven`. Every reader then sees a keyword arm of a
/// `match` as unproven, and the JIT calls `elle_jit_eq` on it. The int proof
/// beside it shows that the two proofs keep apart.
#[test]
fn a_keyword_proof_survives_freezing() {
    let instrs = [
        InstrRef::keyword_compare(r(1), CmpOp::Eq, r(2), r(3)),
        InstrRef::keyword_compare(r(4), CmpOp::Ne, r(5), r(6)),
        InstrRef::int_compare(r(7), CmpOp::Eq, r(8), r(9)),
    ];
    let owned = frozen(&instrs);
    let back: Vec<InstrRef<'_>> = owned.view().nodes().map(|n| n.instr()).collect();
    assert_eq!(back, instrs);
}

#[test]
fn the_data_form_spells_a_keyword_proof() {
    let fields = form::instr(&InstrRef::keyword_compare(r(1), CmpOp::Eq, r(2), r(3))).fields;
    assert_eq!(fields[4], ("proof", Field::Keyword("keyword")));
}

/// `<` orders two keywords by name, so tag and payload do not decide it. A
/// keyword proof on an ordering claims what no backend can spend.
#[test]
#[should_panic(expected = "keyword_compare")]
fn keyword_compare_refuses_an_ordering() {
    let _ = InstrRef::keyword_compare(r(1), CmpOp::Lt, r(2), r(3));
}
