// audited: 2026-12-14
//! The region-inference unit tests, one module per subject the solver decides.
//!
//! docs/impl/region/rules.md

use super::*;
use crate::hir::functionalize::functionalize;
use crate::hir::tailcall::mark_tail_calls;
use crate::hir::{Analyzer, BindingArena};
use crate::primitives::register_primitives;
use crate::reader::read_syntax;
use crate::symbol::SymbolTable;
use crate::syntax::Expander;
use crate::vm::VM;

// Test bodies and the helpers in `support` name `super::ownership`. Inside a
// submodule `super` is this module, not `crate::hir::region::infer`, so this
// re-export keeps that path resolving.
use crate::hir::region::infer::ownership;

mod helpers;
mod support;
use helpers::*;
use support::*;

mod adopt;
mod basics;
mod blocks;
mod borrow;
mod breakloop;
mod cells;
mod compensate;
mod declared;
mod effects;
mod emit;
mod escape;
mod feeder;
mod inline;
mod ionatives;
mod leafcell;
mod looprc;
mod merge;
mod owned;
mod passcell;
mod patterns;
mod realalloc;
mod reassign;
mod restlist;
mod seeds;
mod toplevel;
