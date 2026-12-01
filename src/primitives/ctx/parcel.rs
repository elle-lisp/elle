// audited: 2026-11-29
//! Seal and attach a parcel through a primitive's ctx: its heap, and the display memo of the instance it runs on.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/channels.md

use super::NativeCtx;
use crate::image::{Attached, ImageError, Parcel};
use crate::symbol::SymbolTable;
use crate::value::Value;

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

    /// Attach `parcel` to this ctx's heap, and teach the instance's memo the
    /// names it carries.
    pub(crate) fn attach_parcel(&mut self, parcel: Parcel) -> Result<Attached, ImageError> {
        let mut empty = SymbolTable::new();
        // SAFETY: as in `seal_parcel`.
        let memo = unsafe { self.vm().symbols_ptr.as_mut() }.unwrap_or(&mut empty);
        parcel.attach(self.heap_mut(), memo)
    }
}
