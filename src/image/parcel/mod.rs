// audited: 2026-12-20
//! A parcel: a sealed region detached from one store, for another store of this process to attach.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/walk.md
//! docs/impl/send/detach.md
//!
//! A seal runs the walk under the move policy, settles the channel halves it
//! carries, and detaches the scratch region. An attach resolves every default
//! traitset first, so a refusal leaves the receiver as it was, then takes the
//! pages and fills the slots the sender left. carried.rs holds what a parcel
//! carries for a reserved slot, and stage.rs the channel step of the seal.

pub(super) mod carried;
mod stage;

use crate::hir::region::RuntimeRegion;
use crate::symbol::SymbolTable;
use crate::value::fiberheap::{Detached, FiberHeap, SlotAddr};
use crate::value::heap::HeapTag;
use crate::value::Value;

use self::carried::Carried;
use self::stage::Crossing;
use super::dump::{seal_immediate, Sealed};
use super::format::Ctor;
use super::{ImageError, Policy};

/// A sealed region between two stores (docs/impl/send/parcel.md). Not
/// `Clone`: a move is what makes a second owner unrepresentable.
pub struct Parcel {
    /// An immediate, or a pointer into `region`.
    root: Value,
    /// None when the root is an immediate.
    region: Option<Detached>,
    /// The spellings the receiver's memo learns.
    names: Vec<Box<str>>,
    /// Each traits field that names a default traitset, with its tag.
    default_traits: Vec<(SlotAddr, HeapTag)>,
    /// Each reserved slot, with what the attach builds in it.
    carried: Vec<(SlotAddr, Carried)>,
}

// SAFETY: a parcel owns every page it names, and no store indexes them. Every
// pointer in its lists, its root and every `SlotAddr` point into those pages.
// No object in them owns memory outside them, which the detach checks, and
// every carried entry is `Send` by its own types.
unsafe impl Send for Parcel {}

/// What an attach answers: the root, and the region that holds it at one
/// reference, the caller's. An immediate root has no region.
pub struct Attached {
    pub root: Value,
    pub region: Option<RuntimeRegion>,
}

impl Parcel {
    /// Seal `root`'s graph under the move policy, settle every channel half
    /// it carries, and detach the copy (docs/impl/send/channels.md). A
    /// refusal frees the scratch region and changes no channel.
    pub fn seal(
        heap: &mut FiberHeap,
        memo: &SymbolTable,
        root: Value,
    ) -> Result<Parcel, ImageError> {
        let mut crossing = Crossing::default();
        let parcel = Self::seal_within(heap, memo, root, &mut crossing)?;
        crossing.commit(heap);
        Ok(parcel)
    }

    /// Seal `root` as part of the send `crossing` settles, staging the buffer
    /// of each receiver it carries there. The outermost seal commits.
    fn seal_within(
        heap: &mut FiberHeap,
        memo: &SymbolTable,
        root: Value,
        crossing: &mut Crossing,
    ) -> Result<Parcel, ImageError> {
        if !root.is_heap() {
            return Ok(Parcel {
                root,
                region: None,
                names: seal_immediate(memo, root, Policy::Move)?,
                default_traits: Vec::new(),
                carried: Vec::new(),
            });
        }
        let Sealed {
            root,
            region,
            names,
            reconstructions,
            carried,
        } = super::seal(heap, memo, root, Policy::Move)?;
        if let Err(e) = crossing.stage(heap, memo, &carried) {
            heap.decref_region_if_present(region);
            return Err(e);
        }
        let mut default_traits: Vec<(SlotAddr, HeapTag)> = reconstructions
            .into_iter()
            .map(|(field, ctor)| match ctor {
                Ctor::DefaultTraits(tag) => (SlotAddr::at(field), tag),
                other => {
                    unreachable!("the move policy carries what it does not rebuild: {other:?}")
                }
            })
            .collect();
        default_traits.sort_unstable_by_key(|&(slot, _)| slot);
        Ok(Parcel {
            root,
            region: Some(heap.detach_region(region)),
            names,
            default_traits,
            carried,
        })
    }

    /// Detach `root`'s own region into a parcel with no copy, where the caller
    /// holds the region's only reference and the region is `root`'s whole
    /// graph (docs/impl/send/detach.md). Answers nothing, and changes nothing,
    /// where either fails.
    pub fn detach_owned(
        _heap: &mut FiberHeap,
        _memo: &SymbolTable,
        _root: Value,
    ) -> Option<Parcel> {
        todo!("detach in place")
    }

    /// Move `root`, whose only reference the caller holds and gives up, into a
    /// parcel: detach its own region where [`Self::detach_owned`] admits it,
    /// and seal a copy otherwise (docs/impl/send/detach.md).
    pub fn seal_owned(
        _heap: &mut FiberHeap,
        _memo: &SymbolTable,
        _root: Value,
    ) -> Result<Parcel, ImageError> {
        todo!("detach in place, or a copy")
    }

    /// Attach this parcel's pages to `heap`, replaying its names into `memo`.
    /// A heap with no default traitset for a tag the parcel names refuses
    /// before it changes, and the parcel drops.
    pub fn attach(
        self,
        heap: &mut FiberHeap,
        memo: &mut SymbolTable,
    ) -> Result<Attached, ImageError> {
        let tags = self
            .default_traits
            .iter()
            .map(|&(_, tag)| tag)
            .chain(self.carried.iter().filter_map(|(_, c)| c.default_tag()));
        for tag in tags {
            if heap.default_traits_for(tag).is_nil() {
                return Err(ImageError::Unsupported(format!(
                    "this instance has no default trait table for {tag:?}"
                )));
            }
        }
        for name in &self.names {
            memo.record_spelling(crate::namehash::name_hash(name), name);
        }
        let Some(detached) = self.region else {
            return Ok(Attached {
                root: self.root,
                region: None,
            });
        };
        let region = heap.attach_region(detached);
        for (slot, entry) in self.carried {
            let obj = entry.build(heap);
            // SAFETY: the walk reserved `slot` in the pages this region now
            // holds, and nothing has filled it.
            unsafe { heap.fill_slot(region, slot, obj) };
        }
        for (field, tag) in self.default_traits {
            let table = heap.default_traits_for(tag);
            // SAFETY: the walk named `field` as a traits field of a copy in
            // these pages, and left it nil.
            unsafe { heap.fill_field(region, field, table) };
        }
        Ok(Attached {
            root: self.root,
            region: Some(region),
        })
    }
}

#[cfg(test)]
mod tests;
