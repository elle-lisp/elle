//! Vendored Unicode 17.0.0 grapheme tables — the break classes of generation G17.
//!
//! `tables.rs` is byte-identical to the `unicode-segmentation` crate,
//! version 1.13.2, which is also the dependency that segments under G17.
//! The crate keeps its tables private, so the break classes read this copy.
//! Upstream is dual-licensed MIT/Apache-2.0; the license texts and COPYRIGHT
//! notice ship in this directory.
//!
//! Old table generations never change. Do not edit these files; a table
//! fix belongs in a NEW generation.

#[allow(clippy::all, dead_code, non_upper_case_globals)]
#[rustfmt::skip]
pub(crate) mod tables;
