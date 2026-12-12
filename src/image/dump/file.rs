// audited: 2026-12-07
//! The image file's bytes, assembled from a sealed copy: the header, the pages, the streams and the tables.
//!
//! docs/impl/image/format.md
//! docs/impl/image/dumping.md
//!
//! The bytes are the whole file, so a dump writes them under a temporary name
//! and an encode answers them as a value (docs/impl/send/bytes.md).

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::Write;
use std::path::Path;

use crate::value::fiberheap::regionpool::RegionPool;
use crate::value::Value;

use super::super::format::{self, Ctor, Header, PageEntry};
use super::emit::{self, Placement};
use super::primitive_name;
use super::ImageError;

/// What an image is written from: the copied root, the pool of the scratch
/// region that holds it, and what the walk recorded. An image of an
/// immediate has no pool, and its pages section is empty.
pub(super) struct Body<'a> {
    pub(super) pool: Option<&'a RegionPool>,
    pub(super) root: Value,
    pub(super) names: &'a [Box<str>],
    pub(super) reconstructions: &'a HashMap<usize, Ctor>,
}

/// The bytes of the image file `body` makes, recording
/// `static_region_watermark` in the header.
pub(super) fn bytes(body: Body<'_>, static_region_watermark: u32) -> Result<Vec<u8>, ImageError> {
    let copied = body.root;
    let mut layouts = body.pool.map(|p| p.page_layouts()).unwrap_or_default();
    let at = Placement::new(&mut layouts);
    let emitted = emit::emit(body.pool, &at, body.reconstructions)?;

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

    let name_table = string_table(body.names);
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
        root_tag: copied.to_bits().0,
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
    Ok(file_bytes)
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
pub(super) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<File, ImageError> {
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
