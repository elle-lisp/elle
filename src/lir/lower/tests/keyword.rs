// audited: 2026-12-01
//! Which comparisons carry the keyword proof: one with a keyword constant operand does, and any other does not.
//!
//! docs/impl/lir.md

use super::*;
use crate::lir::OperandProof;

/// The comparisons carrying `OperandProof::Keyword` in every function `src`
/// compiles to, through the whole pipeline.
fn keyword_compares_in(src: &str) -> usize {
    let mut symbols = crate::symbol::SymbolTable::new();
    let mut cctx = crate::pipeline::CompileCtx::new(&mut symbols);
    let module = crate::pipeline::compile_file_to_lir(src, &mut symbols, &mut cctx, "<test>", 0)
        .expect("the source compiles");
    count_in_module(&module, |i| {
        matches!(
            i,
            InstrRef::Compare {
                proof: OperandProof::Keyword,
                ..
            }
        )
    })
}

/// Each keyword arm tests the scrutinee against a constant the lowerer
/// emitted itself. The counter-factual is the unproven compare, which the JIT
/// sends through `elle_jit_eq` on every arm of every call.
#[test]
fn a_keyword_literal_arm_carries_the_proof() {
    let src = "(def f (fn [x] (match x :a 1 :b 2 _ 3))) f";
    assert_eq!(keyword_compares_in(src), 2, "{src}");
}

/// The dispatch a grafted `<` or `inc` runs on an operand of unknown type.
#[test]
fn a_type_of_match_carries_the_proof_on_each_arm() {
    let src = "(def f (fn [x] (match (%type-of x) :integer 1 :float 2 _ 3))) f";
    assert_eq!(keyword_compares_in(src), 2, "{src}");
}

/// A number literal is no keyword: `(= 1 1.0)` is true, though the two differ
/// in tag and payload. A lowering that marked every literal arm would send
/// the float 1.0 past the arm for 1.
#[test]
fn a_number_literal_arm_claims_no_keyword_proof() {
    let src = "(def f (fn [x] (match x 1 :one 2.5 :two _ 3))) f";
    assert_eq!(keyword_compares_in(src), 0, "{src}");
}

/// A keyword literal argument, on either side, marks `%eq` and `%ne` alike.
#[test]
fn a_keyword_argument_of_eq_or_ne_carries_the_proof() {
    let src = "(def f (fn [x] (%eq x :a))) (def g (fn [x] (%ne :a x))) [f g]";
    assert_eq!(keyword_compares_in(src), 2, "{src}");
}

/// An immutable binding to a keyword is a keyword constant too: the lowerer
/// reads its value as it reads a literal.
#[test]
fn a_keyword_bound_by_an_immutable_def_carries_the_proof() {
    let src = "(def k :a) (def f (fn [x] (%eq x k))) f";
    assert_eq!(keyword_compares_in(src), 1, "{src}");
}

/// Two parameters may hold two numbers, so their comparison claims nothing.
#[test]
fn an_eq_of_two_parameters_claims_no_keyword_proof() {
    let src = "(def f (fn [x y] (%eq x y))) f";
    assert_eq!(keyword_compares_in(src), 0, "{src}");
}
