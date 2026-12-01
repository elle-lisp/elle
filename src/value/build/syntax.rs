// audited: 2026-12-01
//! Syntax objects and macros: values whose syntax trees live in the value's own region.
//!
//! docs/impl/region/ctx.md
//! docs/macros/values.md

use crate::hir::region::RuntimeRegion;
use crate::value::heap::HeapObject;
use crate::value::macroval::Macro;
use crate::value::FiberHeap;
use crate::value::Value;

/// Allocate a syntax object into `region` on `heap`, copying `s`'s tree into
/// that same region.
///
/// The copy is what makes the object self-contained. The source tree lives in
/// a compile-time arena whose life has nothing to do with this value's.
/// Sharing its child slices would be a cross-region reference into a region
/// that is free to die first (see `RegionSlice`'s module docs).
#[inline]
pub(crate) fn syntax(
    heap: &mut FiberHeap,
    s: crate::syntax::Syntax,
    region: RuntimeRegion,
) -> Value {
    let arena = unsafe { crate::syntax::SyntaxArena::from_raw(heap as *mut FiberHeap, region) };
    let owned = s.copy_into(&arena);
    syntax_resident(heap, owned, region)
}

/// Allocate a syntax object over `s` into `region` on `heap`, with no copy.
///
/// `s`'s tree must already live in `region`: a child of a syntax object that
/// region holds. The object is then self-contained as a copy is, at the cost
/// of one header.
#[inline]
pub(crate) fn syntax_resident(
    heap: &mut FiberHeap,
    s: crate::syntax::Syntax,
    region: RuntimeRegion,
) -> Value {
    heap.alloc_in_region(
        HeapObject::Syntax {
            syntax: s,
            traits: Value::NIL,
        },
        region,
    )
}

/// Allocate a macro named by the symbol `name` into `region` on `heap`, with
/// an empty transformer slot. `params` and `template` are copied into the same
/// region as syntax objects, so the macro is self-contained.
pub(crate) fn macro_value(
    heap: &mut FiberHeap,
    name: Value,
    params: crate::syntax::Syntax,
    template: crate::syntax::Syntax,
    region: RuntimeRegion,
) -> Value {
    let params = syntax(heap, params, region);
    let template = syntax(heap, template, region);
    let mac = Macro::new(name, params, template, Value::NIL);
    let traits = Value::NIL;
    heap.alloc_in_region(HeapObject::Macro { mac, traits }, region)
}
