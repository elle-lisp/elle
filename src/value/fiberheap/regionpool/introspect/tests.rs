// audited: 2026-12-01
//! The cross-region scan reports every channel each heap variant holds a value in.
//!
//! docs/impl/region/diagnostics.md

use super::*;
use crate::hir::region::RuntimeRegion;
use crate::value::fiberheap::regionstore::RegionStore;
use crate::value::heap::{HeapObject, HeapTag, Pair};
use crate::value::store::{ArrayStore, ByteStore, CellStore, SetStore, StructStore};

/// Which `Value` channels a variant exposes to the scan. Declared per
/// arm in [`obj_with_value_in_every_channel`] — the single source of
/// truth the pin asserts against.
struct Channels {
    /// Variant content (elements, cell, env, constants, default, …)
    /// carries `v2`; the scan must report `v2`'s region.
    content: bool,
    /// The `traits` field carries `vt`; the scan must report `vt`'s
    /// region. (Only `ClosureTemplate` and the value-free variants lack a
    /// traits field.)
    traits: bool,
}

/// Construct one instance of `tag` with a cross-region value in EVERY
/// `Value` channel the variant has: `v2` in each content channel, `vt`
/// in the `traits` channel. The two live in DIFFERENT regions so each
/// channel is tested on its own — a dropped content arm cannot
/// hide behind the traits edge or vice versa. Returns `None` for
/// variants with no channel at all (provably value-free: the scan must
/// find nothing in them).
///
/// Exhaustive by construction: a new `HeapObject` variant does not
/// compile until it gets an arm here, that is an explicit scan decision
/// (docs/impl/region/diagnostics.md).
fn obj_with_value_in_every_channel(
    tag: HeapTag,
    v2: Value,
    vt: Value,
    store: &mut RegionStore,
    own: RuntimeRegion,
) -> Option<(HeapObject, Channels)> {
    use std::rc::Rc;
    let both = Channels {
        content: true,
        traits: true,
    };
    let traits_only = Channels {
        content: false,
        traits: true,
    };
    let vals_in_own = |store: &mut RegionStore| store.alloc_region_slice(own, &[v2]);
    let table_key = || crate::value::TableKey::from_value(&Value::int(1)).unwrap();
    // An immutable struct's entry slice is co-region with its header, so the
    // only cross-region channel it exposes is the value in the entry.
    let entries_in_own =
        |store: &mut RegionStore| store.alloc_region_slice(own, &[(table_key(), v2)]);
    // A code object with an empty payload, allocated into `own` — the header is
    // co-region with its payload here, so the payload backing is a self-edge and
    // the arm under test is the only channel.
    let empty_template = |store: &mut RegionStore| {
        let payload = crate::value::closure::CodePayload::test_with_constants(
            crate::value::region_slice::RegionSlice::empty(),
        );
        let payload = store.alloc_region_slice(own, &[payload]);
        crate::value::TemplateRef::region(store.alloc_obj(
            own,
            HeapObject::ClosureTemplate(crate::value::closure::ClosureTemplate::new(payload)),
        ))
    };
    Some(match tag {
        HeapTag::LString => (
            HeapObject::LString {
                s: RegionSlice::empty(),
                traits: vt,
            },
            traits_only,
        ),
        HeapTag::Pair => {
            let mut pair = Pair::new(v2, v2);
            pair.traits = vt;
            (HeapObject::Pair(pair), both)
        }
        HeapTag::LArrayMut => (
            HeapObject::LArrayMut {
                data: ArrayStore::new(&[v2], |n| store.alloc_room(own, n)),
                traits: vt,
            },
            both,
        ),
        HeapTag::LStructMut => (
            HeapObject::LStructMut {
                data: StructStore::new(&[(table_key(), v2)], |n| store.alloc_room(own, n)),
                traits: vt,
            },
            both,
        ),
        HeapTag::LStruct => (
            HeapObject::LStruct {
                data: entries_in_own(store),
                traits: vt,
            },
            both,
        ),
        HeapTag::Closure => (
            // Env contents are the channel; the env backing and the
            // template both live in `own` (the usual co-region layout), so
            // only `v2`'s region is a cross edge.
            HeapObject::Closure {
                closure: crate::value::closure::Closure::new(
                    empty_template(store),
                    vals_in_own(store),
                    crate::value::SignalBits::EMPTY,
                ),
                traits: vt,
            },
            both,
        ),
        HeapTag::Syntax => (
            // Syntax holds only region-resident compile-time data — no
            // `Value` content channel; traits only.
            HeapObject::Syntax {
                syntax: crate::syntax::Syntax::new(
                    crate::syntax::SyntaxKind::Nil,
                    crate::syntax::Span::new(0, 0, 0, 0),
                ),
                traits: vt,
            },
            traits_only,
        ),
        HeapTag::LArray => (
            HeapObject::LArray {
                elements: vals_in_own(store),
                traits: vt,
            },
            both,
        ),
        HeapTag::LBox => (
            HeapObject::LBox {
                cell: CellStore::new(v2),
                traits: vt,
            },
            both,
        ),
        // Value-free by construction: no `Value` field, no traits.
        HeapTag::Float => return None,
        HeapTag::LibHandle => return None,
        HeapTag::ThreadHandle => (
            // The box that holds the joined result is the content channel. A
            // `with-traits` copy in another region counts its reference to
            // the box's region through it (docs/impl/send/spawn.md). The
            // outcome itself crosses threads as a parcel, never as a value.
            HeapObject::ThreadHandle {
                handle: crate::value::heap::ThreadHandle::new(
                    std::sync::Arc::new(std::sync::Mutex::new(None)),
                    crossbeam_channel::unbounded().1,
                    crate::primitives::chan::Shared::new(std::sync::Arc::new(
                        std::sync::atomic::AtomicU32::new(0),
                    )),
                    crate::value::fiber::KillSwitch::new(),
                    v2,
                ),
                traits: vt,
            },
            both,
        ),
        HeapTag::Fiber => {
            // A parked fiber's channels: its closure's env contents (and
            // backing), its template, and its park-retained terminal
            // signal value. Empty env and a template in `own` here; the
            // signal value is the content channel under test (SIG_OK is
            // terminal).
            let closure = crate::value::closure::Closure::new(
                empty_template(store),
                RegionSlice::empty(),
                crate::value::SignalBits::EMPTY,
            );
            let mut fiber =
                crate::value::fiber::Fiber::new(Rc::new(closure), crate::value::SignalBits::EMPTY);
            fiber.signal = Some((crate::signals::SIG_OK, v2));
            (
                HeapObject::Fiber {
                    handle: crate::value::fiber::FiberHandle::new(fiber),
                    traits: vt,
                },
                both,
            )
        }
        HeapTag::FFISignature => return None,
        HeapTag::FFIType => return None,
        HeapTag::ManagedPointer => (
            HeapObject::ManagedPointer {
                addr: std::cell::Cell::new(None),
                traits: vt,
            },
            traits_only,
        ),
        HeapTag::LStringMut => (
            HeapObject::LStringMut {
                data: ByteStore::empty(),
                traits: vt,
            },
            traits_only,
        ),
        HeapTag::LBytes => (
            HeapObject::LBytes {
                data: RegionSlice::empty(),
                traits: vt,
            },
            traits_only,
        ),
        HeapTag::LBytesMut => (
            HeapObject::LBytesMut {
                data: ByteStore::empty(),
                traits: vt,
            },
            traits_only,
        ),
        HeapTag::External => (
            // The Rc<dyn Any> payload is opaque BY CONSTRUCTION, and
            // `an_opaque_external_reports_only_its_traits` pins what that
            // hides. Traits is the only visible channel.
            HeapObject::External {
                obj: crate::value::heap::ExternalObject::opaque("scan-pin", Rc::new(0u8)),
                traits: vt,
            },
            traits_only,
        ),
        HeapTag::Parameter => (
            HeapObject::Parameter {
                id: 0,
                default: v2,
                traits: vt,
            },
            both,
        ),
        HeapTag::LSet => (
            HeapObject::LSet {
                data: vals_in_own(store),
                traits: vt,
            },
            both,
        ),
        HeapTag::LSetMut => (
            HeapObject::LSetMut {
                data: SetStore::new(&[v2], |n| store.alloc_room(own, n)),
                traits: vt,
            },
            both,
        ),
        HeapTag::CaptureCell => (
            HeapObject::CaptureCell {
                cell: CellStore::new(v2),
                origin: crate::value::heap::CellOrigin::Runtime,
                traits: vt,
            },
            both,
        ),
        HeapTag::ClosureTemplate => (
            // The constant pool is the template's only channel: it has no
            // traits field, and its child table names headers in its own
            // code region.
            HeapObject::ClosureTemplate({
                let payload = crate::value::closure::CodePayload::test_with_constants(
                    store.alloc_region_slice(own, &[v2]),
                );
                let payload = store.alloc_region_slice(own, &[payload]);
                crate::value::closure::ClosureTemplate::new(payload)
            }),
            Channels {
                content: true,
                traits: false,
            },
        ),
        // The transformer slot is the content channel; the trees share the
        // macro's region (docs/macros/values.md).
        HeapTag::Macro => (
            HeapObject::Macro {
                mac: crate::value::macroval::Macro::new(Value::NIL, Value::NIL, Value::NIL, v2),
                traits: vt,
            },
            both,
        ),
    })
}

/// Resolve a pointer to the id its page header names, whatever region that is.
/// These pins ask which channels the scan reports, not how it resolves them.
fn any_header(store: &RegionStore) -> impl Fn(*const ()) -> u32 {
    let page_size = store.page_size();
    move |p| unsafe { region_of_page_ptr(p, page_size) }
}

/// Every `HeapTag`, for iteration. Completeness here forces nothing:
/// the exhaustive `match` above is what forces a decision for a new
/// variant (at compile time); this list only drives the runtime loop.
const ALL_TAGS: &[HeapTag] = &[
    HeapTag::LString,
    HeapTag::Pair,
    HeapTag::LArrayMut,
    HeapTag::LStructMut,
    HeapTag::LStruct,
    HeapTag::Closure,
    HeapTag::Syntax,
    HeapTag::LArray,
    HeapTag::LBox,
    HeapTag::Float,
    HeapTag::LibHandle,
    HeapTag::ThreadHandle,
    HeapTag::Fiber,
    HeapTag::FFISignature,
    HeapTag::FFIType,
    HeapTag::ManagedPointer,
    HeapTag::LStringMut,
    HeapTag::LBytes,
    HeapTag::LBytesMut,
    HeapTag::External,
    HeapTag::Parameter,
    HeapTag::LSet,
    HeapTag::LSetMut,
    HeapTag::CaptureCell,
    HeapTag::ClosureTemplate,
    HeapTag::Macro,
];

/// The exhaustive-scan pin (docs/impl/region/diagnostics.md): every
/// variant that CAN hold a cross-region `Value` must surface it through
/// `find_object_cross_refs` — each channel independently — and every
/// variant that can't must surface nothing. A missing scan arm fails
/// here, not in review; the missing edge it would have caused (no
/// alloc-time incref, no free-time cascade decref) is a premature free.
#[test]
fn exhaustive_scan_finds_cross_region_refs_in_every_variant() {
    let mut store = RegionStore::default();
    let r2 = store.new_runtime_region();
    let v2 = store.alloc_obj(r2, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));
    let rt = store.new_runtime_region();
    let vt = store.alloc_obj(rt, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));
    let own = store.new_runtime_region();
    // `own` must exist so its self-edges are real (and filtered).
    store.alloc_obj(own, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));

    let scan = |obj: &HeapObject, store: &RegionStore| {
        let mut refs = Vec::new();
        RegionPool::find_object_cross_refs(obj, own.get(), &any_header(store), &mut refs);
        refs
    };

    for &tag in ALL_TAGS {
        match obj_with_value_in_every_channel(tag, v2, vt, &mut store, own) {
            Some((obj, channels)) => {
                let refs = scan(&obj, &store);
                if channels.content {
                    assert!(
                        refs.contains(&r2.get()),
                        "scan missed the content cross-region ref in {tag:?} \
                             (found {refs:?}): a value stored there gets no alloc-time \
                             incref and no free-time cascade decref — premature free"
                    );
                } else {
                    assert!(
                        !refs.contains(&r2.get()),
                        "scan found a content ref in {tag:?}, which declares \
                             no content channel — update the pin's Channels"
                    );
                }
                if channels.traits {
                    assert!(
                        refs.contains(&rt.get()),
                        "scan missed the traits cross-region ref in {tag:?} \
                             (found {refs:?})"
                    );
                }
                assert!(
                    !refs.contains(&own.get()),
                    "scan reported a self-edge for {tag:?}"
                );
            }
            None => {
                // Value-free variants: the scan must stay silent.
                let obj = match tag {
                    HeapTag::Float => HeapObject::Float(1.0),
                    HeapTag::LibHandle => HeapObject::LibHandle(0),
                    HeapTag::FFISignature => HeapObject::FFISignature(
                        crate::ffi::types::Signature {
                            convention: crate::ffi::types::CallingConvention::Default,
                            ret: crate::ffi::types::TypeDesc::Void,
                            args: vec![],
                            fixed_args: None,
                        },
                        crate::value::heap::CifCache::default(),
                    ),
                    HeapTag::FFIType => HeapObject::FFIType(crate::ffi::types::TypeDesc::Void),
                    other => unreachable!(
                        "{other:?} returned None from obj_with_value_in_every_channel \
                             but has no value-free construction here"
                    ),
                };
                let refs = scan(&obj, &store);
                assert!(
                    refs.is_empty(),
                    "scan found refs {refs:?} in supposedly value-free {tag:?}"
                );
            }
        }
    }
}

/// An external payload holding one heap value.
struct HoldsOne(#[allow(dead_code)] Value);

/// An external hides its payload from the scan, whatever the payload holds
/// (docs/impl/region/diagnostics.md). Only its `traits` edge is
/// visible.
///
/// The trap: the scan cannot downcast a `dyn Any`, so a value a payload holds
/// is invisible to it and counts for nothing. Such a payload must keep its
/// values alive some other way: the subprocess handle shares its ports'
/// region, and an io request is spent only while the park that raised it
/// stands.
#[test]
fn an_opaque_external_reports_only_its_traits() {
    let mut store = RegionStore::default();
    let r2 = store.new_runtime_region();
    let v2 = store.alloc_obj(r2, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));
    let rt = store.new_runtime_region();
    let vt = store.alloc_obj(rt, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));
    let own = store.new_runtime_region();
    store.alloc_obj(own, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));

    let obj = HeapObject::External {
        obj: crate::value::heap::ExternalObject::opaque("scan-pin", std::rc::Rc::new(HoldsOne(v2))),
        traits: vt,
    };
    let mut refs = Vec::new();
    RegionPool::find_object_cross_refs(&obj, own.get(), &any_header(&store), &mut refs);
    assert_eq!(
        refs,
        vec![rt.get()],
        "an opaque external reports its traits edge and nothing its payload holds",
    );
}
