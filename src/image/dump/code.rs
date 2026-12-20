// audited: 2026-12-20
//! The code-object half of the compacting copy: a payload, its LIR body, and the
//! child code objects its `MakeClosure` instructions index.
//!
//! docs/impl/image/sealing.md
//! docs/impl/send/walk.md
//!
//! copy.rs owns the value walk and calls in here whenever it meets a code
//! object. A payload copies once however many headers name it, its constants
//! go back through the value walk, the names it holds outside its values are
//! spelled into the name table, and its child table copies header by header.

use crate::hir::region::RuntimeRegion;
use crate::lir::LirBody;
use crate::value::closure::{ClosureTemplate, CodePayload};
use crate::value::fiberheap::FiberHeap;
use crate::value::heap::HeapObject;
use crate::value::region_slice::RegionSlice;
use crate::value::Value;

use super::copy::copy_value;
use super::policy::{Class, Verdict};
use super::walk::Walk;
use super::ImageError;

/// Copy one code payload into the scratch region, deduplicated on the source
/// backing so every header over one payload keeps one copy. Constants, the
/// LIR body's values and the children go through walks of their own, the
/// names outside them leave their spellings in the walk's table, and every
/// other field is plain data.
///
/// The WASM verdict lives here because the payload is what names the
/// dispatch index: a WASM-built closure dispatches through a function table
/// this process holds (docs/impl/image/sealing.md). A column that admits one
/// copies the payload without the index, so the receiver runs the bytecode.
pub(super) fn copy_payload(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    t: &ClosureTemplate,
    walk: &mut Walk,
) -> Result<RegionSlice<CodePayload>, ImageError> {
    let wasm = t.wasm_func_idx().is_some();
    if wasm {
        let what = format!(
            "closure {} dispatches into a WASM module this process holds",
            t.display_label()
        );
        match walk.verdict(Class::Wasm) {
            Verdict::Body if !t.bytecode().is_empty() => {}
            Verdict::Body => {
                let what = format!("{what}, and has no bytecode to run anywhere else");
                return Err(walk.policy.refused(Class::Wasm, what));
            }
            _ => return Err(walk.policy.refused(Class::Wasm, what)),
        }
    }
    walk.unless_admitted(Class::ProcessLocal, || {
        super::portable_signals(t.signal().bits, &format!("closure {}", t.display_label()))
    })?;
    let key = t.payload_backing() as usize;
    if let Some(&copy) = walk.payloads.get(&key) {
        return Ok(copy);
    }
    walk.note_payload_names(t);
    let src = *t.payload();
    let mut constants = Vec::with_capacity(src.constants.len());
    for &c in src.constants.iter() {
        constants.push(copy_value(heap, region, c, walk)?);
    }
    // Each child is a header of its own, and its copy goes into the copied
    // table (docs/impl/image/sealing.md).
    let mut children = Vec::with_capacity(t.num_children());
    for i in 0..t.num_children() {
        children.push(copy_child(heap, region, &t.child(i), walk)?);
    }
    let children = heap.alloc_region_slice_in_region(&children, region);
    let payload = CodePayload {
        bytecode: heap.alloc_region_slice_in_region(src.bytecode.as_slice(), region),
        constants: heap.alloc_region_slice_in_region(&constants, region),
        locations: heap.alloc_region_slice_in_region(src.locations.as_slice(), region),
        files: copy_bytes_slices(heap, region, &src.files),
        name: heap.alloc_region_slice_in_region(src.name.as_slice(), region),
        doc: heap.alloc_region_slice_in_region(src.doc.as_slice(), region),
        region_table: heap.alloc_region_slice_in_region(src.region_table.as_slice(), region),
        merged_slots: heap.alloc_region_slice_in_region(src.merged_slots.as_slice(), region),
        frame_release_slots: heap
            .alloc_region_slice_in_region(src.frame_release_slots.as_slice(), region),
        frame_release_regions: heap
            .alloc_region_slice_in_region(src.frame_release_regions.as_slice(), region),
        capture_locals: heap.alloc_region_slice_in_region(src.capture_locals.as_slice(), region),
        strict_keys: copy_bytes_slices(heap, region, &src.strict_keys),
        children,
        fragment: heap.alloc_region_slice_in_region(src.fragment.as_slice(), region),
        captures: heap.alloc_region_slice_in_region(src.captures.as_slice(), region),
        lir: copy_lir(heap, region, &src.lir, walk)?,
        // An admitted WASM closure crosses without its dispatch index.
        wasm_func_idx: if wasm { 0 } else { src.wasm_func_idx },
        has_wasm_idx: src.has_wasm_idx && !wasm,
        ..src
    };
    let copy = heap.alloc_region_slice_in_region(&[payload], region);
    walk.payloads.insert(key, copy);
    Ok(copy)
}

/// Copy a payload's LIR body. The records are plain data and copy as they
/// stand. The values its `ValueConst`s load go through the value walk, which
/// the constant pool's copy has already taken them through. The file table is
/// spellings, copied like a string's bytes (docs/impl/image/sealing.md).
fn copy_lir(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    src: &LirBody,
    walk: &mut Walk,
) -> Result<LirBody, ImageError> {
    let mut values = Vec::with_capacity(src.values.len());
    for &v in src.values.iter() {
        values.push(copy_value(heap, region, v, walk)?);
    }
    Ok(LirBody {
        nodes: heap.alloc_region_slice_in_region(src.nodes.as_slice(), region),
        blocks: heap.alloc_region_slice_in_region(src.blocks.as_slice(), region),
        pool: heap.alloc_region_slice_in_region(src.pool.as_slice(), region),
        consts: heap.alloc_region_slice_in_region(src.consts.as_slice(), region),
        data: heap.alloc_region_slice_in_region(src.data.as_slice(), region),
        files: copy_bytes_slices(heap, region, &src.files),
        values: heap.alloc_region_slice_in_region(&values, region),
        yield_points: heap.alloc_region_slice_in_region(src.yield_points.as_slice(), region),
        call_sites: heap.alloc_region_slice_in_region(src.call_sites.as_slice(), region),
        charge_sites: heap.alloc_region_slice_in_region(src.charge_sites.as_slice(), region),
        site_regs: heap.alloc_region_slice_in_region(src.site_regs.as_slice(), region),
        slot_names: heap.alloc_region_slice_in_region(src.slot_names.as_slice(), region),
        ..*src
    })
}

/// Copy one child code object into the body as a header of its own. Two
/// parents naming one child keep one header as well as one payload
/// (docs/impl/image/sealing.md).
fn copy_child(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    header: &ClosureTemplate,
    walk: &mut Walk,
) -> Result<Value, ImageError> {
    let key = header.payload_backing() as usize;
    if let Some(&copy) = walk.children.get(&key) {
        return Ok(copy);
    }
    let payload = copy_payload(heap, region, header, walk)?;
    let copy = heap.alloc_in_region(
        HeapObject::ClosureTemplate(ClosureTemplate::new(payload)),
        region,
    );
    walk.children.insert(key, copy);
    Ok(copy)
}

/// Copy a slice of byte slices — a payload's interned file names, its
/// `&named` key set, or its LIR body's file spellings — every element's bytes
/// landing in the scratch region.
fn copy_bytes_slices(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    src: &RegionSlice<RegionSlice<u8>>,
) -> RegionSlice<RegionSlice<u8>> {
    let mut copies = Vec::with_capacity(src.len());
    for inner in src.iter() {
        copies.push(heap.alloc_region_slice_in_region(inner.as_slice(), region));
    }
    heap.alloc_region_slice_in_region(&copies, region)
}
