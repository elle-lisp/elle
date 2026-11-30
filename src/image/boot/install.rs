// audited: 2026-11-29
//! Read a hydrated boot image's macro table back into an expander.
//!
//! docs/impl/image/boot.md
//!
//! A macro entry is a struct, so reading one is three field lookups and a
//! borrow of the tree it names. The tree stays where it is: the hydrated
//! region is a process root, so it outlives every expansion that reads it.

use crate::symbol::SymbolTable;
use crate::syntax::{Expander, MacroDef, MacroParams};
use crate::value::fiberheap::FiberHeap;
use crate::value::{TableKey, Value};

use super::super::ImageError;
use super::{field, key, Boot};

/// Every macro name the image carries has a learned spelling.
///
/// The install reads each name out of the hydrating instance's memo, which the
/// image's name table has just been replayed into. A missing spelling means a
/// table that does not cover its own keys, so it is a refusal here rather than
/// a panic during the install.
pub(super) fn check_names(boot: &Boot, symbols: &SymbolTable) -> Result<(), ImageError> {
    for (key, _) in boot.macro_entries() {
        let TableKey::Keyword(hash) = key else {
            return Err(ImageError::Corrupt(
                "a boot image's macro table is keyed by something other than a name".into(),
            ));
        };
        if symbols.keyword_name(*hash).is_none() {
            return Err(ImageError::Corrupt(format!(
                "a boot image's macro table names {hash:#x}, whose spelling its name table omits"
            )));
        }
    }
    Ok(())
}

/// Define every macro the image carries on `expander`.
///
/// Each filled transformer cell takes a reference to the region its closure
/// lives in — the image's own — because a cell releases one when it empties,
/// at teardown or when its last definition drops. Without the reference here
/// that release would decref the whole boot graph once per macro.
pub(super) fn macros(
    heap: &mut FiberHeap,
    boot: &Boot,
    expander: &mut Expander,
    symbols: &SymbolTable,
) {
    // The names are read out before the definitions are built, because
    // building one borrows the heap and reading one borrows the image.
    let entries: Vec<(String, Value)> = boot
        .macro_entries()
        .iter()
        .map(|(key, entry)| {
            let TableKey::Keyword(hash) = key else {
                unreachable!("check_names refused a table keyed by anything else");
            };
            let name = symbols
                .keyword_name(*hash)
                .expect("check_names refused a name with no spelling");
            (name.to_owned(), *entry)
        })
        .collect();
    for (name, entry) in entries {
        if let Some(def) = macro_def(heap, &name, entry) {
            expander.define_macro(def);
        }
    }
}

/// One macro definition out of its entry struct.
fn macro_def(heap: &mut FiberHeap, name: &str, entry: Value) -> Option<MacroDef> {
    let template = *field(entry, key::TEMPLATE)?.as_syntax()?;
    let params = MacroParams::new(*field(entry, key::PARAMS)?.as_syntax()?);
    let def = MacroDef::new(name, params, template);
    if let Some(v) = field(entry, key::TRANSFORMER).filter(|v| !v.is_nil()) {
        let region = crate::value::arena::region_of(heap, v);
        crate::value::arena::incref_region(heap, region);
        // Safe: the transformer is in the image's region on `heap`, and the
        // instance this installs into owns that heap and drops it last.
        unsafe { def.transformer().fill(heap, v) };
    }
    Some(def)
}
