// audited: 2026-11-29
//! What a comparison with a keyword constant operand compiles to, and what it answers for each kind of value.
//!
//! docs/impl/jit.md

use super::clif::{branch_lines, called_refs, func_refs};
use super::*;
use crate::lir::{CmpOp, ConstRef};
use crate::value::{SymbolId, Value};

/// How a test builds the comparison: `InstrRef::compare` or
/// `InstrRef::keyword_compare`.
type Build = fn(Reg, CmpOp, Reg, Reg) -> InstrRef<'static>;

/// fn(x) -> `x op :foo`, or `:foo op x` with `keyword_first`.
fn against_foo(op: CmpOp, build: Build, keyword_first: bool) -> LirOwned {
    let (lhs, rhs) = if keyword_first {
        (Reg(1), Reg(0))
    } else {
        (Reg(0), Reg(1))
    };
    LirFixture::new(Arity::Exact(1))
        .signal(Signal::silent())
        .block(
            0,
            &[
                InstrRef::LoadCapture {
                    dst: Reg(0),
                    index: 0,
                },
                InstrRef::Const {
                    dst: Reg(1),
                    value: ConstRef::Keyword(crate::value::keyword::keyword_hash("foo")),
                },
                build(Reg(2), op, lhs, rhs),
            ],
            Terminator::Return(Reg(2)),
        )
        .build()
}

/// Whether the rendered `lir` calls the helper of `op`, and how many branches
/// it takes.
fn helper_and_branches(lir: &LirOwned, op: CmpOp) -> (bool, usize) {
    let compiler = verified();
    let helper = match op {
        CmpOp::Eq => compiler.helpers.eq,
        CmpOp::Ne => compiler.helpers.ne,
        other => panic!("no keyword comparison is {other:?}"),
    }
    .as_u32();
    let clif = compiler
        .clif_text(&lir.view(), crate::jit::ChildTable::EMPTY)
        .expect("Failed to translate");
    let refs = func_refs(&clif);
    let calls = called_refs(&clif)
        .iter()
        .filter_map(|name| refs.get(name).copied())
        .any(|id| id == helper);
    (calls, branch_lines(&clif).len())
}

/// The counter-factual for the test below: without the proof the tag test
/// finds no integer, and the helper decides.
#[test]
fn an_unproven_keyword_comparison_calls_its_helper() {
    for op in [CmpOp::Eq, CmpOp::Ne] {
        let (calls, _) = helper_and_branches(&against_foo(op, InstrRef::compare, false), op);
        assert!(calls, "{op:?}: an unproven comparison reaches its helper");
    }
}

#[test]
fn a_keyword_comparison_calls_no_helper_and_takes_no_branch() {
    for op in [CmpOp::Eq, CmpOp::Ne] {
        for keyword_first in [false, true] {
            let lir = against_foo(op, InstrRef::keyword_compare, keyword_first);
            let (calls, branches) = helper_and_branches(&lir, op);
            assert!(!calls, "{op:?}, keyword first {keyword_first}: no helper");
            assert_eq!(branches, 0, "{op:?}, keyword first {keyword_first}");
        }
    }
}

/// The value the compiled `lir` answers for `x`.
fn run(lir: &LirOwned, x: Value) -> Value {
    let code = verified()
        .compile(&lir.view(), crate::jit::ChildTable::EMPTY)
        .expect("Failed to compile");
    let mut vm = crate::vm::VM::new();
    let args = [x];
    unsafe {
        code.call(
            std::ptr::null(),
            args.as_ptr(),
            1,
            &mut vm as *mut crate::vm::VM as *mut (),
            0,
            0,
        )
    }
    .to_value()
}

/// The symbol `foo` and the integer whose bits are the keyword's hash each
/// share `:foo`'s payload. The counter-factual is an inline test of the
/// payload alone, which calls both equal to `:foo`; `=` calls neither so.
#[test]
fn a_keyword_comparison_answers_as_equality_does() {
    let foo = Value::keyword("foo");
    let cases = [
        (foo, true),
        (Value::keyword("bar"), false),
        (Value::symbol(SymbolId::of("foo")), false),
        (
            Value::int(crate::value::keyword::keyword_hash("foo") as i64),
            false,
        ),
        (Value::NIL, false),
        (Value::float(1.0), false),
    ];
    for keyword_first in [false, true] {
        let eq = against_foo(CmpOp::Eq, InstrRef::keyword_compare, keyword_first);
        let ne = against_foo(CmpOp::Ne, InstrRef::keyword_compare, keyword_first);
        for (x, equal) in cases {
            assert_eq!(run(&eq, x), Value::bool(equal), "(= {x:?} :foo)");
            assert_eq!(run(&ne, x), Value::bool(!equal), "(not= {x:?} :foo)");
        }
    }
}
