// audited: 2026-12-01
//! Read a hydrated boot image's macros back into an expander.
//!
//! docs/impl/image/boot.md
//! docs/macros/values.md
//!
//! Each macro stays where it is: the hydrated region is a process root, so it
//! outlives every expansion that reads it. The expander takes a handle on each.

use crate::symbol::SymbolTable;
use crate::syntax::{Expander, MacroDef};
use crate::value::fiberheap::FiberHeap;

use super::super::ImageError;
use super::Boot;

/// Every value the image's macro array holds is a macro whose name has a
/// learned spelling.
///
/// The install reads each name out of the hydrating instance's memo, which the
/// image's name table has just been replayed into. A missing spelling means a
/// table that does not cover its own macros, so it is a refusal here rather
/// than a panic during the install.
pub(super) fn check_names(boot: &Boot, symbols: &SymbolTable) -> Result<(), ImageError> {
    for value in boot.macros_carried() {
        let Some(mac) = value.as_macro() else {
            return Err(ImageError::Corrupt(
                "a boot image's macro array holds something other than a macro".into(),
            ));
        };
        let spelled = mac.name().as_symbol().and_then(|id| symbols.name(id));
        if spelled.is_none() {
            return Err(ImageError::Corrupt(format!(
                "a boot image carries a macro named {:?}, whose spelling its name table omits",
                mac.name()
            )));
        }
    }
    Ok(())
}

/// Take a handle on every macro the image carries, in `expander`'s table.
pub(super) fn macros(
    heap: &mut FiberHeap,
    boot: &Boot,
    expander: &mut Expander,
    symbols: &SymbolTable,
) {
    let heap: *mut FiberHeap = heap;
    for value in boot.macros_carried() {
        let name = value
            .as_macro()
            .and_then(|mac| mac.name().as_symbol())
            .and_then(|id| symbols.name(id))
            .expect("check_names refused a macro with no spelled name");
        // Safe: the macro lives in the image's region on `heap`, and the
        // instance this installs into owns that heap and drops it last.
        expander.insert_macro(unsafe { MacroDef::hold(heap, name, *value) });
    }
}
