// audited: 2026-12-24
//! Detach in place: the checks that a region is its root's whole graph, and the move of that region into a parcel with no copy.
//!
//! docs/impl/send/detach.md
//! docs/impl/send/parcel.md
//! docs/impl/graphemes.md
//!
//! Every check runs before anything changes, so a refusal leaves the heap as
//! it was and the caller seals a copy. Only a data variant is admitted here; a
//! closure, a syntax object and every carried value take the copy.

use std::collections::BTreeSet;

use crate::hir::region::RuntimeRegion;
use crate::image::format::tag_from_u64;
use crate::symbol::SymbolTable;
use crate::value::fiberheap::{FiberHeap, SlotAddr};
use crate::value::heap::{HeapObject, HeapTag, TableKey};
use crate::value::Value;

use super::{ImageError, Parcel};

impl Parcel {
    /// Detach `root`'s own region into a parcel with no copy, where the caller
    /// holds the region's only reference and the region is `root`'s whole
    /// graph (docs/impl/send/detach.md). Answers nothing, and changes nothing,
    /// where either fails.
    pub fn detach_owned(heap: &mut FiberHeap, memo: &SymbolTable, root: Value) -> Option<Parcel> {
        let region = heap.owning_region_of(root)?;
        if !heap.region_held_alone(region) {
            return None;
        }
        let scan = Scan::of(heap, region, memo, root)?;
        // Each field counts an edge where the root region is a region of this
        // store, and none where it is not.
        let edges = heap.region_traits_edges(region)?;
        let counted = edges != 0;
        if counted && edges as usize != scan.traits.len() {
            return None;
        }
        // The receiver may segment by another Unicode generation.
        for obj in heap.region_pool(region)?.live_objects() {
            obj.forget_generation();
        }
        for &(field, _) in &scan.traits {
            // SAFETY: the scan named `field` as the `traits` field of an object
            // in `region`, which holds a default traitset.
            unsafe { *(field.addr() as *mut Value) = Value::NIL };
            if counted {
                heap.release_traits_edge(region);
            }
        }
        Some(Parcel {
            root,
            region: Some(heap.detach_region(region)),
            names: scan.names.into_iter().collect(),
            default_traits: scan.traits,
            carried: Vec::new(),
        })
    }

    /// Move `root`, whose only reference the caller holds and gives up, into a
    /// parcel: detach its own region where [`Self::detach_owned`] admits it,
    /// and seal a copy otherwise (docs/impl/send/detach.md).
    pub fn seal_owned(
        heap: &mut FiberHeap,
        memo: &SymbolTable,
        root: Value,
    ) -> Result<Parcel, ImageError> {
        match Self::detach_owned(heap, memo, root) {
            Some(parcel) => Ok(parcel),
            None => Self::seal(heap, memo, root),
        }
    }
}

/// What a region holds that a detach must answer for: the spelling of each
/// name, and each `traits` field that names a default traitset, with the tag
/// the receiver resolves it by.
struct Scan<'m> {
    memo: &'m SymbolTable,
    /// The `(base, end)` of each page of the region, sorted.
    pages: Vec<(usize, usize)>,
    defaults: Vec<Value>,
    names: BTreeSet<Box<str>>,
    traits: Vec<(SlotAddr, HeapTag)>,
}

impl<'m> Scan<'m> {
    /// Read every object `region` lists, and `root`, answering nothing at the
    /// first that a detach cannot carry.
    fn of(
        heap: &FiberHeap,
        region: RuntimeRegion,
        memo: &'m SymbolTable,
        root: Value,
    ) -> Option<Self> {
        let pool = heap.region_pool(region)?;
        let mut pages = pool.page_ranges();
        pages.sort_unstable();
        let mut scan = Scan {
            memo,
            pages,
            defaults: heap.default_traits_table().to_vec(),
            names: BTreeSet::new(),
            traits: Vec::new(),
        };
        // SAFETY: `root` lies in `region`, which owns its page.
        let tag = unsafe { crate::value::heap::deref(root) }.tag();
        if !admitted(tag) {
            return None;
        }
        for obj in pool.live_objects() {
            scan.object(obj)?;
        }
        scan.traits.sort_unstable_by_key(|&(slot, _)| slot);
        Some(scan)
    }

    /// Whether `addr` lies in one of the region's pages.
    fn inside(&self, addr: usize) -> bool {
        let at = self.pages.partition_point(|&(base, _)| base <= addr);
        at > 0 && addr < self.pages[at - 1].1
    }

    /// Admit `v`: an immediate, whose name the parcel spells, or a heap value
    /// in the region.
    fn value(&mut self, v: Value) -> Option<()> {
        if let Some(ptr) = v.as_heap_ptr() {
            return self.inside(ptr as usize).then_some(());
        }
        let name = match v.as_symbol() {
            Some(id) => self.memo.name(id),
            None if v.is_keyword() => {
                crate::value::keyword::resolve_keyword_name(Some(self.memo), v.payload)
            }
            None => None,
        };
        if let Some(name) = name {
            self.names.insert(name.into());
        }
        Some(())
    }

    /// Admit a struct key: its name, and each heap value it holds.
    fn key(&mut self, k: &TableKey) -> Option<()> {
        match *k {
            TableKey::Symbol(id) => self.value(Value::symbol(id))?,
            TableKey::Keyword(hash) => self.value(Value::keyword_from_hash(hash))?,
            _ => {}
        }
        let mut ok = true;
        k.for_each_heap_value(&mut |v| {
            ok &= self.inside(v.as_heap_ptr().map_or(0, |p| p as usize))
        });
        ok.then_some(())
    }

    /// Admit a payload that starts at `ptr`, `len` items long.
    fn backing<T>(&self, ptr: *const T, len: usize) -> Option<()> {
        (len == 0 || self.inside(ptr as usize)).then_some(())
    }

    /// Admit one listed object: its variant, its `traits` field and every value
    /// it holds.
    fn object(&mut self, obj: &HeapObject) -> Option<()> {
        let tag = obj.tag();
        if !admitted(tag) {
            return None;
        }
        self.traits_field(obj)?;
        match obj {
            HeapObject::Pair(pair) => {
                self.value(pair.first)?;
                self.value(pair.rest)?;
            }
            HeapObject::LArray { elements, .. } => {
                self.backing(elements.as_ptr(), elements.len())?;
                elements.iter().try_for_each(|&v| self.value(v))?;
            }
            HeapObject::LArrayMut { data, .. } => {
                data.try_read()?.iter().try_for_each(|&v| self.value(v))?;
            }
            HeapObject::LString { s: payload, .. } | HeapObject::LBytes { data: payload, .. } => {
                self.backing(payload.as_ptr(), payload.len())?;
            }
            // An extent lies in its region's pages, so only a running write
            // refuses.
            HeapObject::LStringMut { data, .. } | HeapObject::LBytesMut { data, .. } => {
                data.try_read()?;
            }
            HeapObject::LStruct { data, .. } => {
                for (k, v) in data.iter() {
                    self.key(k)?;
                    self.value(*v)?;
                }
            }
            HeapObject::LStructMut { data, .. } => {
                for (k, &v) in data.try_read()?.iter() {
                    self.key(k)?;
                    self.value(v)?;
                }
            }
            HeapObject::LSet { data, .. } => data.iter().try_for_each(|&v| self.value(v))?,
            HeapObject::LSetMut { data, .. } => {
                data.try_read()?.iter().try_for_each(|&v| self.value(v))?;
            }
            HeapObject::LBox { cell, .. } => self.value(cell.get())?,
            _ => {}
        }
        Some(())
    }

    /// Admit `obj`'s `traits` field: nil, or a default traitset, which the
    /// parcel records for the receiver to answer with its own.
    fn traits_field(&mut self, obj: &HeapObject) -> Option<()> {
        let traits = obj.traits();
        let Some(ptr) = traits.as_heap_ptr() else {
            return Some(());
        };
        let i = self
            .defaults
            .iter()
            .position(|t| t.as_heap_ptr() == Some(ptr))?;
        let tag = tag_from_u64(i as u64).ok()?;
        let field = obj.traits_slot()? as *const Value as usize;
        self.traits.push((SlotAddr::at(field), tag));
        Some(())
    }
}

/// Whether a detach carries an object of `tag` as it lies. Every other variant
/// holds code, a Rust-side object or a name the copy rewrites.
fn admitted(tag: HeapTag) -> bool {
    matches!(
        tag,
        HeapTag::Pair
            | HeapTag::LArray
            | HeapTag::LArrayMut
            | HeapTag::LString
            | HeapTag::LStringMut
            | HeapTag::LBytes
            | HeapTag::LBytesMut
            | HeapTag::LStruct
            | HeapTag::LStructMut
            | HeapTag::LSet
            | HeapTag::LSetMut
            | HeapTag::LBox
            | HeapTag::Float
    )
}
