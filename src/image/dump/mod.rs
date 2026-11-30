// audited: 2026-11-30
//! The dumper: a compacting copy of a value graph into a scratch region under
//! a policy, written out as an image's bytes.
//!
//! docs/impl/image/dumping.md
//! docs/impl/image/format.md
//! docs/impl/send/walk.md
//!
//! This file holds `seal`, and `image`, which seals a graph and answers its
//! image as bytes; file.rs assembles those bytes and writes a dump's file. The
//! file policy.rs owns the column a seal runs under, copy.rs the walk, walk.rs
//! what the walk carries, and finish.rs the pass after it. code.rs owns the
//! half of the walk that copies a code object, crossing.rs the two fields that
//! may name a process-owned resource, immediate.rs a value with no heap
//! object, mutable.rs a store and a capture cell, outside.rs what no body
//! holds, and carry.rs what a move carries. The file emit.rs owns the page
//! bytes and the streams that point into them, and payload.rs the part of that
//! pass that walks a code payload and its LIR body. The file backing.rs owns
//! the writers that put a slice's bytes into their place.
//!
//! Determinism is engineered: the copy visits children in order, no map is
//! ever iterated, the finish pass settles in the order the copies completed,
//! and every table is sorted before it is written. Two dumps of one graph are
//! byte-identical whole files.

mod backing;
mod carry;
mod code;
mod copy;
mod crossing;
mod emit;
mod file;
mod finish;
mod immediate;
mod mutable;
mod outside;
mod payload;
mod policy;
mod walk;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use crate::hir::region::RuntimeRegion;
use crate::symbol::SymbolTable;
use crate::value::fiberheap::{FiberHeap, SlotAddr};
use crate::value::Value;

use self::copy::copy_value;
use self::file::Body;
use self::policy::{portable_signals, primitive_name};
use self::walk::Walk;
use super::parcel::carried::Carried;
use super::ImageError;

pub use self::policy::Policy;

/// Dump `root`'s value graph to `path`, atomically (temp file + rename).
/// The graph must be sealed data; a refused value fails the dump before any
/// byte is written, and the scratch region is dropped either way.
///
/// `symbols` is the dumping instance's display memo. Every symbol and keyword
/// the walk meets takes its spelling from it into the image's name table; a
/// spelling this instance never learned is simply absent.
pub fn dump(
    heap: &mut FiberHeap,
    symbols: &SymbolTable,
    root: Value,
    path: &Path,
) -> Result<(), ImageError> {
    dump_marked(heap, symbols, root, path, 0).map(drop)
}

/// [`dump`], recording `static_region_watermark` in the header: the mark a
/// boot left, which only the boot configuration has (docs/impl/image/format.md).
/// Answers the file it wrote, open, so a caller can map the bytes it dumped
/// whatever renames over `path` later.
pub(crate) fn dump_marked(
    heap: &mut FiberHeap,
    symbols: &SymbolTable,
    root: Value,
    path: &Path,
    static_region_watermark: u32,
) -> Result<File, ImageError> {
    let bytes = image(heap, symbols, root, Policy::Boot, static_region_watermark)?;
    file::write_atomically(path, &bytes)
}

/// The image of `root`'s graph under `policy`, as the bytes of an image file
/// whose header records `static_region_watermark`. An immediate root seals no
/// region, and its image has no pages. A sealed root's scratch region is
/// dropped either way.
pub(crate) fn image(
    heap: &mut FiberHeap,
    symbols: &SymbolTable,
    root: Value,
    policy: Policy,
    static_region_watermark: u32,
) -> Result<Vec<u8>, ImageError> {
    if !root.is_heap() {
        let names = seal_immediate(symbols, root, policy)?;
        let body = Body {
            pool: None,
            root,
            names: &names,
            reconstructions: &HashMap::new(),
        };
        return file::bytes(body, static_region_watermark);
    }
    let sealed = seal(heap, symbols, root, policy)?;
    let body = Body {
        pool: heap.region_pool(sealed.region),
        root: sealed.root,
        names: &sealed.names,
        reconstructions: &sealed.reconstructions,
    };
    let bytes = file::bytes(body, static_region_watermark);
    heap.decref_region_if_present(sealed.region);
    bytes
}

/// A sealed copy of a value graph: its root, the scratch region that holds
/// it at one reference, the caller's, and what the copy recorded on the way.
pub struct Sealed {
    pub root: Value,
    pub region: RuntimeRegion,
    pub(crate) names: Vec<Box<str>>,
    pub(crate) reconstructions: HashMap<usize, super::format::Ctor>,
    /// Each slot reserved for a carried value, with its entry.
    pub(crate) carried: Vec<(SlotAddr, Carried)>,
}

impl Sealed {
    /// The address of every slot the seal reserved for a carried value.
    #[cfg(test)]
    pub(crate) fn carried_slots(&self) -> Vec<usize> {
        self.carried.iter().map(|(slot, _)| slot.addr()).collect()
    }
}

/// Answer what `policy` makes of the immediate `root`, which needs no scratch
/// region: the spellings it leaves, or a refusal (docs/impl/send/parcel.md).
pub(crate) fn seal_immediate(
    symbols: &SymbolTable,
    root: Value,
    policy: Policy,
) -> Result<Vec<Box<str>>, ImageError> {
    debug_assert!(!root.is_heap(), "seal_immediate takes an immediate");
    let mut walk = Walk::new(symbols, policy);
    immediate::copy_immediate(root, &mut walk)?;
    Ok(walk.into_tables().names)
}

/// Copy `root`'s graph into a fresh scratch region under `policy`, then run
/// the finish pass (docs/impl/send/walk.md).
///
/// The scratch region belongs to this heap, so the seal lifts the heap's
/// object limit for its own run and puts it back. A refusal frees the scratch
/// region and changes nothing else.
pub fn seal(
    heap: &mut FiberHeap,
    symbols: &SymbolTable,
    root: Value,
    policy: Policy,
) -> Result<Sealed, ImageError> {
    let limit = heap.set_object_limit(None);
    let region = heap.new_runtime_region();
    let mut walk = Walk::new(symbols, policy);
    let copied = copy_value(heap, region, root, &mut walk).and_then(|copy| {
        let carried = walk.carried_slots();
        finish::finish(heap, walk.take_pending(), policy, &carried)?;
        Ok(copy)
    });
    heap.set_object_limit(limit);
    match copied {
        Ok(root) => {
            let tables = walk.into_tables();
            Ok(Sealed {
                root,
                region,
                names: tables.names,
                reconstructions: tables.reconstructions,
                carried: tables.carried,
            })
        }
        Err(e) => {
            heap.decref_region_if_present(region);
            Err(e)
        }
    }
}
