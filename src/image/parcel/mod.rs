// audited: 2026-11-29
//! A parcel: a sealed region detached from one store, for another store of this process to attach.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/walk.md

use crate::hir::region::RuntimeRegion;
use crate::symbol::SymbolTable;
use crate::value::fiberheap::FiberHeap;
use crate::value::Value;

use super::ImageError;

/// A sealed region between two stores (docs/impl/send/parcel.md).
pub struct Parcel {
    _pages: Vec<u8>,
}

/// What an attach answers: the root, and the region that holds it at one
/// reference, the caller's. An immediate root has no region.
pub struct Attached {
    pub root: Value,
    pub region: Option<RuntimeRegion>,
}

impl Parcel {
    /// Seal `root`'s graph under the move policy and detach the copy.
    pub fn seal(
        _heap: &mut FiberHeap,
        _memo: &SymbolTable,
        _root: Value,
    ) -> Result<Parcel, ImageError> {
        Err(ImageError::Unsupported("no parcel seals yet".into()))
    }

    /// Attach this parcel's pages to `heap`, replaying its names into `memo`.
    pub fn attach(
        self,
        _heap: &mut FiberHeap,
        _memo: &mut SymbolTable,
    ) -> Result<Attached, ImageError> {
        Err(ImageError::Unsupported("no parcel attaches yet".into()))
    }
}

#[cfg(test)]
mod tests;
