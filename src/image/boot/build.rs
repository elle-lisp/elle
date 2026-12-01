// audited: 2026-12-01
//! Assemble a booted instance's boot state as one immutable struct, the root
//! a boot image is dumped from.
//!
//! docs/impl/image/boot.md
//!
//! Every field is ordinary sealed data, so the ordinary dumper carries it. The
//! aggregate is built in a scratch region and names values the instance owns
//! without taking a reference to any of them: the dump reads through it, and
//! the region goes when the dump is done.

use std::collections::BTreeMap;

use crate::hir::region::RuntimeRegion;
use crate::pipeline::CompileCtx;
use crate::symbol::SymbolTable;
use crate::value::fiberheap::FiberHeap;
use crate::value::{build, TableKey, Value};

use super::super::ImageError;
use super::{key, sources_digest};

/// The boot root struct: the source digest, the two export structs, and the
/// macros.
pub(super) fn root(
    heap: &mut FiberHeap,
    symbols: &mut SymbolTable,
    cctx: &CompileCtx,
    region: RuntimeRegion,
) -> Result<Value, ImageError> {
    let exports = cctx.boot_exports();
    if exports.core.as_struct().is_none() {
        return Err(ImageError::Unsupported(
            "this instance has no core exports to dump".into(),
        ));
    }
    if exports.stdlib.as_struct().is_none() {
        return Err(ImageError::Unsupported(
            "this instance has no stdlib exports to dump".into(),
        ));
    }
    let digest = build::string(heap, sources_digest(), region);
    let macros = macro_table(heap, symbols, cctx, region);
    Ok(structure(
        heap,
        symbols,
        &[
            (key::SOURCES, digest),
            (key::CORE, exports.core),
            (key::STDLIB, exports.stdlib),
            (key::MACROS, macros),
        ],
        region,
    ))
}

/// The macros, as an array of macro values in name order. Each carries its own
/// name, so the array needs no keys (docs/macros/values.md).
fn macro_table(
    heap: &mut FiberHeap,
    symbols: &mut SymbolTable,
    cctx: &CompileCtx,
    region: RuntimeRegion,
) -> Value {
    // The names come off a hash map, so they are sorted here rather than
    // wherever the map happened to put them: one boot state must write one
    // file (docs/impl/image/dumping.md).
    let mut defs: Vec<&crate::syntax::MacroDef> = cctx.macros().values().collect();
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    let mut macros: Vec<Value> = Vec::with_capacity(defs.len());
    for def in defs {
        // A symbol payload is its name's hash, so recording the spelling is
        // what puts the name in the image's name table.
        symbols.intern(&def.name);
        macros.push(def.value());
    }
    build::array(heap, macros, region)
}

/// An immutable struct over keyword keys, with each key's spelling recorded in
/// the memo the dump reads its name table out of.
fn structure(
    heap: &mut FiberHeap,
    symbols: &mut SymbolTable,
    entries: &[(&str, Value)],
    region: RuntimeRegion,
) -> Value {
    let mut fields: BTreeMap<TableKey, Value> = BTreeMap::new();
    for (name, value) in entries {
        // A keyword payload is its name's hash, so the spelling is what has to
        // travel; recording it here is what puts it in the image's name table.
        symbols.keyword(name);
        fields.insert(TableKey::keyword(name), *value);
    }
    build::struct_from(heap, fields, region)
}
