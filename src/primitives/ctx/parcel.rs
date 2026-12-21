// audited: 2026-12-20
//! Seal, detach and attach a parcel through a primitive's ctx: its heap, its call's offers, and its instance's memo.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/channels.md
//! docs/impl/send/detach.md

use super::NativeCtx;
use crate::image::{Attached, ImageError, Parcel};
use crate::symbol::SymbolTable;
use crate::value::Value;
use crate::vm::call::handoff::{Offered, Taken};

impl NativeCtx<'_> {
    /// Seal `root` out of this ctx's heap under the move policy. The
    /// instance's memo spells the names the parcel carries, and a VM that was
    /// never handed a memo spells none.
    pub(crate) fn seal_parcel(&mut self, root: Value) -> Result<Parcel, ImageError> {
        let empty = SymbolTable::new();
        // SAFETY: a non-null `symbols_ptr` names the memo of the instance that
        // runs this call, which outlives the call.
        let memo = unsafe { self.vm().symbols_ptr.as_ref() }.unwrap_or(&empty);
        Parcel::seal(self.heap_mut(), memo, root)
    }

    /// This ctx, told which of its call's arguments the frame offers to move
    /// (docs/impl/send/detach.md).
    pub(crate) fn with_offers(mut self, offered: Offered) -> Self {
        self.moves.offered = offered;
        self
    }

    /// Whether the call offered the argument at `position`: its last use is
    /// this call, so taking it leaves the frame no reference to release.
    pub(crate) fn offered(&self, position: usize) -> bool {
        self.moves.offered.contains(position)
    }

    /// Keep the offered argument at `position`: the frame stamps its slot
    /// `nil`, and the reference is this native's.
    pub(crate) fn take_offer(&mut self, position: usize) {
        debug_assert!(self.offered(position), "took an argument nobody offered");
        self.moves.taken = self.moves.taken.with(position);
    }

    /// The positions this native took.
    pub(crate) fn taken(&self) -> Taken {
        self.moves.taken
    }

    /// Detach `root`, the offered argument at `position`, in place, and take
    /// the offer where the detach answers a parcel. Answers nothing, and
    /// takes nothing, where the call did not offer it or the detach refuses.
    pub(crate) fn detach_offered(&mut self, position: usize, root: Value) -> Option<Parcel> {
        if !self.offered(position) {
            return None;
        }
        let empty = SymbolTable::new();
        // SAFETY: as in `seal_parcel`.
        let memo = unsafe { self.vm().symbols_ptr.as_ref() }.unwrap_or(&empty);
        let parcel = Parcel::detach_owned(self.heap_mut(), memo, root)?;
        self.take_offer(position);
        Some(parcel)
    }

    /// Attach `parcel` to this ctx's heap, and teach the instance's memo the
    /// names it carries.
    pub(crate) fn attach_parcel(&mut self, parcel: Parcel) -> Result<Attached, ImageError> {
        let mut empty = SymbolTable::new();
        // SAFETY: as in `seal_parcel`.
        let memo = unsafe { self.vm().symbols_ptr.as_mut() }.unwrap_or(&mut empty);
        parcel.attach(self.heap_mut(), memo)
    }
}
