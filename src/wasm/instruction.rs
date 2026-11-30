// audited: 2026-11-30
// src/wasm/overview.md
//! LIR instruction → WASM instruction emission.
//!
//! Translates individual LIR instructions into WASM bytecode via
//! `wasm-encoder`. Covers arithmetic, comparisons, data operations,
//! calls, tail calls, constants, and memory access helpers.
//!
//! The per-instruction dispatch lives in [`dispatch`], and [`intrinsics`] takes
//! its tail. The concrete emitters are grouped by concern across [`calls`]
//! (closures/calls/tail calls), [`data`] (`rt_data_op` helpers), [`arith`]
//! (inline numeric/comparison), and [`mem`] (memory marshalling + constant
//! materialization).

use crate::lir::code::ConstRef;
use crate::lir::{BinOp, CmpOp, InstrRef, Reg, UnaryOp};
use crate::value::repr::*;
use crate::value::Value;
use wasm_encoder::*;

use super::emit::*;
use super::suspend::SignalExit;

mod arith;
mod calls;
mod data;
mod dispatch;
mod intrinsics;
mod mem;

#[cfg(test)]
mod tests;
