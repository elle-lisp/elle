// audited: 2026-12-20
//! What a payload carries: the tables and masks a header reads out of it.
//!
//! docs/impl/region/template.md

use super::*;
use crate::error::LocationMap;
use crate::hir::region::StaticRegion;
use crate::reader::SourceLoc;
use crate::value::types::Arity;

/// A header over a code object of `bytes` with every other field empty but
/// what `fill` sets.
fn built(bytes: usize, arity: Arity, fill: impl FnOnce(CodeBuilder) -> CodeBuilder) -> TemplateRef {
    let mut heap = FiberHeap::new();
    let t = fill(CodeBuilder::new(vec![0; bytes], arity, Vec::new())).build(&mut heap);
    // The heap is leaked with the header: a test reads the payload after this
    // returns.
    std::mem::forget(heap);
    t
}

/// Source locations are a table ascending by bytecode offset, built from a
/// `LocationMap` whose iteration order is a hash order. A lookup is a binary
/// search, so an unsorted table would answer wrongly rather than slowly.
#[test]
fn the_location_table_is_ascending_and_answers_by_offset() {
    let mut map = LocationMap::default();
    map.insert(40, SourceLoc::new("b.lisp", 4, 1));
    map.insert(10, SourceLoc::new("a.lisp", 1, 2));
    map.insert(30, SourceLoc::new("a.lisp", 3, 3));
    map.insert(20, SourceLoc::new("b.lisp", 2, 4));

    let t = built(64, Arity::Exact(0), |b| b.location_map(map));
    let locs = t.locations();

    let offsets: Vec<u32> = locs.entries().iter().map(|e| e.offset).collect();
    assert_eq!(
        offsets,
        vec![10, 20, 30, 40],
        "the table must be ascending by offset — a binary search over an \
         unsorted table answers wrongly"
    );

    assert_eq!(locs.get(10), Some(SourceLoc::new("a.lisp", 1, 2)));
    assert_eq!(locs.get(20), Some(SourceLoc::new("b.lisp", 2, 4)));
    assert_eq!(locs.get(30), Some(SourceLoc::new("a.lisp", 3, 3)));
    assert_eq!(locs.get(40), Some(SourceLoc::new("b.lisp", 4, 1)));
    assert_eq!(
        locs.get(25),
        None,
        "an offset with no entry has no location"
    );
}

/// File names are interned once per payload: the two entries below that share
/// a file must share one region string, not carry a copy each.
#[test]
fn file_names_are_interned_once_per_payload() {
    let mut map = LocationMap::default();
    map.insert(10, SourceLoc::new("same.lisp", 1, 1));
    map.insert(20, SourceLoc::new("same.lisp", 2, 1));
    map.insert(30, SourceLoc::new("other.lisp", 3, 1));

    let t = built(64, Arity::Exact(0), |b| b.location_map(map));
    let locs = t.locations();
    let entries = locs.entries();

    assert_eq!(
        entries[0].file, entries[1].file,
        "two entries in one file must name one interned file entry"
    );
    assert_ne!(
        entries[0].file, entries[2].file,
        "entries in different files must name different interned entries"
    );
    assert_eq!(locs.files().len(), 2, "one entry per distinct file name");
}

/// A function's label is its name when it has one, else its smallest-offset
/// source location. With an ascending table that is the first entry, so the
/// label must not depend on which entry the builder happened to visit first.
#[test]
fn the_display_label_is_the_smallest_offset_location() {
    let mut map = LocationMap::default();
    map.insert(99, SourceLoc::new("late.lisp", 9, 9));
    map.insert(7, SourceLoc::new("early.lisp", 1, 1));

    let t = built(128, Arity::Exact(0), |b| b.location_map(map));
    assert_eq!(
        t.display_label(),
        format!("{}", SourceLoc::new("early.lisp", 1, 1)),
        "the label is the smallest-offset location"
    );
}

/// The capture-locals mask is unbounded in width — an uncaptured local at any
/// index gets a bare-NIL env slot, never a leaked dead cell — so the payload
/// carries the mask's words, not a `u64`.
#[test]
fn the_capture_locals_mask_survives_beyond_sixty_four_slots() {
    let mut mask = crate::value::CaptureMask::empty();
    mask.set(3);
    mask.set(130);

    let t = built(8, Arity::Exact(0), |b| b.capture_locals_mask(mask));
    let m = t.capture_locals_mask();
    assert!(m.is_set(3), "slot 3 is captured");
    assert!(
        m.is_set(130),
        "slot 130 is captured — the mask is not a u64"
    );
    assert!(
        !m.is_set(64),
        "an unset slot past the first word stays unset"
    );
    assert!(!m.is_empty());
}

/// A `&named` collector validates its argument keys against the key set the
/// lambda declared, so the key set is payload like any other variable-length
/// field.
#[test]
fn strict_struct_keys_survive_into_the_payload() {
    let t = built(8, Arity::AtLeast(0), |b| {
        b.vararg_kind(crate::hir::VarargKind::StrictStruct(vec![
            "alpha".to_string(),
            "beta".to_string(),
        ]))
    });
    assert_eq!(t.vararg_tag(), VarargTag::StrictStruct);
    let keys = t.strict_keys();
    assert!(keys.contains("alpha"));
    assert!(keys.contains("beta"));
    assert!(!keys.contains("gamma"), "an undeclared key is rejected");
}

/// The rest-list layout is a payload scalar beside the vararg tag, so the
/// interpreter reads the gate's verdict off the header it calls
/// (docs/impl/region/restlist.md).
#[test]
fn the_rest_list_layout_survives_into_the_payload() {
    use crate::value::RestListLayout;
    for layout in [RestListLayout::PerCell, RestListLayout::OneRegion] {
        let t = built(8, Arity::AtLeast(0), |b| b.rest_list_layout(layout));
        assert_eq!(
            t.rest_list_layout(),
            layout,
            "the header answers the layout its code object was written with"
        );
    }
    assert_eq!(
        built(8, Arity::AtLeast(0), |b| b).rest_list_layout(),
        RestListLayout::PerCell,
        "a code object no gate has judged builds one region per cell"
    );
}

/// The merge set is a sorted slice searched by binary search, not a hash set.
/// Empty unless a builder-idiom merge fired, so the common case is a length
/// check (docs/impl/region/merging.md).
#[test]
fn merged_slot_membership_reads_the_sorted_slice() {
    let t = built(8, Arity::Exact(0), |b| b.merged_slots(vec![9, 4, 7]));
    let merged = t.merged_slots();
    assert_eq!(
        merged.as_slice(),
        &[4, 7, 9],
        "the merge set is stored ascending so membership is a binary search"
    );
    assert!(merged.contains(7));
    assert!(!merged.contains(8));
    assert!(built(0, Arity::Exact(0), |b| b).merged_slots().is_empty());
}

/// The region table carries typed `StaticRegion` slots, every one ≥ 2 — slot 1
/// is reserved and never minted into a function's table.
#[test]
fn the_region_table_holds_static_region_slots() {
    let t = built(8, Arity::Exact(0), |b| {
        b.region_table(vec![
            StaticRegion::new(2).unwrap(),
            StaticRegion::new(3).unwrap(),
        ])
    });
    for sr in t.region_table() {
        assert!(
            sr.get() >= 2,
            "a region-table slot must be >= 2 (slot 1 is reserved), got {}",
            sr.get()
        );
    }
}

/// A payload is copied whole into its code region, so every byte of the record
/// has to be written. A pad the compiler chose publishes whatever the writer's
/// stack held, and the page-base walk reads a page's bytes wherever they came
/// from (docs/impl/region/generations.md). One set of parts written over two
/// differently painted stacks must therefore give one set of bytes.
///
/// The counter-factual is a record with implicit padding, or an enum field
/// whose shorter variants leave payload bytes unwritten: the paint shows
/// through, and the two copies differ.
#[test]
fn one_set_of_parts_writes_one_set_of_bytes() {
    fn written(pattern: u8) -> Vec<u8> {
        let mut heap = FiberHeap::new();
        let arena = CodeArena::mint(&mut heap);
        let parts = PayloadParts::new(Vec::new(), Arity::Exact(0), Vec::new());
        crate::image::layout::paint_stack(pattern, 16);
        let payload = arena.write(parts);
        let bytes = unsafe {
            std::slice::from_raw_parts(payload.as_ptr() as *const u8, size_of::<CodePayload>())
        };
        bytes.to_vec()
    }
    let a = written(0xAA);
    let b = written(0x55);
    let differ: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    assert!(
        differ.is_empty(),
        "the payload record carries unwritten bytes at offsets {differ:?}"
    );
}

/// The sum of the named fields' sizes. A field added to a record and left out
/// here makes the record larger than the sum, so the list cannot fall behind.
macro_rules! fields {
    ($rec:expr; $($f:ident),* $(,)?) => {
        0 $(+ std::mem::size_of_val(&$rec.$f))*
    };
}

/// A record whose size exceeds its fields' carries implicit padding: bytes no
/// field names and no writer sets, which the copy into the code region
/// publishes to the page-base walk (docs/impl/region/generations.md). The
/// paint test above sees a pad only when the stack happens to differ under
/// it; this one fails on the layout alone.
#[test]
fn every_payload_record_is_exactly_its_fields() {
    let p = CodePayload::test_with_constants(crate::value::region_slice::RegionSlice::empty());
    assert_eq!(
        size_of::<CodePayload>(),
        fields!(p; bytecode, constants, locations, files, name, doc, region_table, merged_slots,
            frame_release_slots, frame_release_regions, capture_locals, strict_keys, children,
            fragment, captures, lir, capture_params_mask, signal_bits, origin, arity, signal_propagates,
            num_locals,
            num_captures, num_params, wasm_func_idx, has_origin, has_lir, has_wasm_idx, vararg,
            rest_list, has_name, has_doc, pad)
    );

    let b = crate::lir::LirBody::empty();
    assert_eq!(
        size_of::<crate::lir::LirBody>(),
        fields!(b; nodes, blocks, pool, consts, data, files, values, yield_points, call_sites,
            charge_sites, site_regs, slot_names, closure_id, entry, num_regs, num_captures,
            has_closure_id, pad)
    );

    let c = CaptureFact::new(crate::value::SymbolId(7), true);
    assert_eq!(size_of::<CaptureFact>(), fields!(c; name, assigned, pad));

    let s = crate::lir::code::SlotRec::of(Some(crate::value::SymbolId(7)));
    assert_eq!(
        size_of::<crate::lir::code::SlotRec>(),
        fields!(s; name, held, pad)
    );

    let a = ArityRec::from(Arity::Range(1, 4));
    assert_eq!(size_of::<ArityRec>(), fields!(a; min, max, kind, pad));
    assert_eq!(
        a.arity(),
        Arity::Range(1, 4),
        "the record answers the arity it stores"
    );
    assert_eq!(ArityRec::from(Arity::AtLeast(2)).arity(), Arity::AtLeast(2));
    assert_eq!(ArityRec::from(Arity::Exact(3)).arity(), Arity::Exact(3));
}
