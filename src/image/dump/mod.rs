// audited: 2026-11-29
//! The dumper: a compacting copy of a value graph into a scratch region under
//! a policy, written out as an image file.
//!
//! docs/impl/image/dumping.md
//! docs/impl/image/format.md
//! docs/impl/send/walk.md
//!
//! This file holds `seal`, and assembles the file: it seals the graph, asks
//! emit.rs what the sections hold, and writes the result out under a temporary
//! name. The file policy.rs owns the column a seal runs under, copy.rs the
//! walk, walk.rs what the walk carries, and finish.rs the pass after it.
//! code.rs owns the half of the walk that copies a code object, crossing.rs
//! the two fields that may name a process-owned resource, immediate.rs a value
//! with no heap object, mutable.rs a store and a capture cell, outside.rs what
//! no body holds, and carry.rs what a move carries. The file emit.rs owns
//! the page bytes and the streams that point into them, and payload.rs the
//! part of that pass that walks a code payload and its LIR body. The file
//! backing.rs owns the writers that put a slice's bytes into their place.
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
mod finish;
mod immediate;
mod mutable;
mod outside;
mod payload;
mod policy;
mod walk;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use crate::hir::region::RuntimeRegion;
use crate::symbol::SymbolTable;
use crate::value::fiberheap::{FiberHeap, SlotAddr};
use crate::value::Value;

use self::copy::copy_value;
use self::emit::Placement;
use self::policy::{portable_signals, primitive_name};
use self::walk::Walk;
use super::format::{self, Header, PageEntry};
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
    let sealed = seal(heap, symbols, root, Policy::Boot)?;
    let result = dump_into(heap, &sealed, path, static_region_watermark);
    heap.decref_region_if_present(sealed.region);
    result
}

/// A sealed copy of a value graph: its root, the scratch region that holds
/// it at one reference, the caller's, and what the copy recorded on the way.
pub struct Sealed {
    pub root: Value,
    pub region: RuntimeRegion,
    pub(crate) names: Vec<Box<str>>,
    pub(crate) reconstructions: std::collections::HashMap<usize, super::format::Ctor>,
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

fn dump_into(
    heap: &mut FiberHeap,
    sealed: &Sealed,
    path: &Path,
    static_region_watermark: u32,
) -> Result<File, ImageError> {
    let (scratch, copied) = (sealed.region, sealed.root);
    let (names, reconstructions) = (&sealed.names, &sealed.reconstructions);

    let mut layouts = heap
        .region_pool(scratch)
        .map(|p| p.page_layouts())
        .unwrap_or_default();
    let at = Placement::new(&mut layouts);
    let emitted = emit::emit(heap.region_pool(scratch), &at, reconstructions)?;

    let entries: Vec<PageEntry> = layouts
        .iter()
        .map(|l| PageEntry {
            size: l.len as u64,
            obj_cursor: l.obj_cursor as u64,
            data_cursor: l.data_cursor as u64,
        })
        .collect();

    // A primitive travels by name (docs/impl/image/format.md). The table holds
    // the spellings the body's slots name, plus the root's when the whole
    // image is one native-fn. That root rides in the header, where no stream
    // can reach it, so its payload is a table index and its tag says so.
    let root_prim = if copied.is_native_fn() {
        Some(primitive_name(copied)?)
    } else {
        None
    };
    let prims: Vec<Box<str>> = emitted
        .prims
        .iter()
        .map(|&(_, name)| Box::<str>::from(name))
        .chain(root_prim.map(Box::<str>::from))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let prim_index = |name: &str| -> u64 {
        prims
            .binary_search(&Box::<str>::from(name))
            .expect("every name the walk met is in the table") as u64
    };
    let mut prim_slots: Vec<(u64, u64)> = emitted
        .prims
        .iter()
        .map(|&(slot, name)| (slot, prim_index(name)))
        .collect();
    prim_slots.sort_unstable();

    let (root_is_heap, root_payload) = match copied.as_heap_ptr() {
        Some(p) => (true, at.offset(p as usize)?),
        None => (false, root_prim.map_or(copied.payload, prim_index)),
    };

    // A file travels by name, and the table's sorted order is what gives each
    // name the index its slots carry (docs/impl/image/format.md).
    let files: Vec<Box<str>> = emitted
        .files
        .iter()
        .map(|(_, name)| name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut file_slots: Vec<(u64, u64)> = emitted
        .files
        .iter()
        .map(|(slot, name)| {
            let i = files
                .binary_search(name)
                .expect("every name is in the table");
            (*slot, i as u64)
        })
        .collect();
    file_slots.sort_unstable();

    let name_table = string_table(names);
    let file_table = string_table(&files);
    let prim_table = string_table(&prims);
    let header = Header {
        pages_len: at.len(),
        n_pages: entries.len() as u64,
        n_relocs: emitted.relocs.len() as u64,
        n_objects: emitted.index.len() as u64,
        n_file_slots: file_slots.len() as u64,
        n_prim_slots: prim_slots.len() as u64,
        n_recons: emitted.recons.len() as u64,
        root_tag: copied.tag,
        root_payload,
        root_is_heap,
        names_len: name_table.len() as u64,
        files_len: file_table.len() as u64,
        prims_len: prim_table.len() as u64,
        param_watermark: emitted.param_watermark as u64,
        static_region_watermark: static_region_watermark as u64,
        fingerprint: format::fingerprint(),
    };

    let mut file_bytes = header.to_block()?;
    file_bytes.extend_from_slice(&emitted.pages);
    for e in &entries {
        format::write_page_entry(&mut file_bytes, *e);
    }
    // The file stream sits with the pointer stream, because both are
    // relocations: one rewrites an address, the other an interned id.
    for &(s, t) in &emitted.relocs {
        format::write_u64_pair(&mut file_bytes, s, t);
    }
    for &(s, i) in &file_slots {
        format::write_u64_pair(&mut file_bytes, s, i);
    }
    for &(s, i) in &prim_slots {
        format::write_u64_pair(&mut file_bytes, s, i);
    }
    for &(s, c) in &emitted.recons {
        format::write_u64_pair(&mut file_bytes, s, c);
    }
    for &(o, t) in &emitted.index {
        format::write_u64_pair(&mut file_bytes, o, t);
    }
    file_bytes.extend_from_slice(&name_table);
    file_bytes.extend_from_slice(&file_table);
    file_bytes.extend_from_slice(&prim_table);
    debug_assert_eq!(file_bytes.len() % 8, 0);
    debug_assert!(format::pages_offset() as u64 + at.len() <= file_bytes.len() as u64);

    write_atomically(path, &file_bytes)
}

/// Write `bytes` to `path` by way of a temporary file beside it, renamed over
/// the target.
///
/// Never rewrite an image file in place, because a hydration's mapping of the
/// old inode must stay stable while a new image replaces the path
/// (docs/impl/image/hydration.md). The temporary file's name
/// is this write's alone, because two threads of one process can dump to one
/// path at once. It sits in the target's directory because a rename is atomic
/// only within one filesystem, and a failed write removes it. Answers the file
/// the rename put in place.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<File, ImageError> {
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    Ok(tmp.persist(path).map_err(|e| e.error)?)
}

/// The name, file and primitive tables share one encoding: length-prefixed
/// spellings, already in the sorted order their writer put them in.
fn string_table(entries: &[Box<str>]) -> Vec<u8> {
    let mut out = Vec::new();
    for e in entries {
        format::write_name(&mut out, e);
    }
    out
}
