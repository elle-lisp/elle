// audited: 2026-12-24
//! The heap-object half of the layout probe: exemplars and field extents for
//! every `HeapObject` variant the dumper can emit.
//!
//! docs/impl/image/format.md
//! docs/impl/graphemes.md

use std::mem::{offset_of, size_of};
use std::sync::OnceLock;

use crate::syntax::{Span, Syntax, SyntaxKind};
use crate::value::closure::{Closure, ClosureTemplate, TemplateRef};
use crate::value::fiber::SignalBits;
use crate::value::heap::{HeapObject, HeapTag, Pair};
use crate::value::macroval::Macro;
use crate::value::region_slice::RegionSlice;
use crate::value::store::GraphemeCache;
use crate::value::Value;

use super::{field_offset, probe, FieldExtent, Probed, VariantLayout};

mod intact;

/// The variants the dumper emits, and so the ones the verifier accepts.
const PROBED: [HeapTag; 12] = [
    HeapTag::LString,
    HeapTag::Pair,
    HeapTag::LArray,
    HeapTag::LBytes,
    HeapTag::Float,
    HeapTag::LSet,
    HeapTag::LStruct,
    HeapTag::Syntax,
    HeapTag::Parameter,
    HeapTag::Closure,
    HeapTag::ClosureTemplate,
    HeapTag::Macro,
];

impl Probed for HeapObject {
    type Tag = HeapTag;

    const TAGS: &'static [HeapTag] = &PROBED;
    const PREFIX: &'static str = "";
    /// A `HeapObject`'s discriminant is a whole word, its `HeapTag`, so the
    /// seven bytes above the low one are written zeros.
    const DISC_BYTES: usize = 8;

    fn layouts() -> &'static [VariantLayout<HeapTag>] {
        static LAYOUTS: OnceLock<Vec<VariantLayout<HeapTag>>> = OnceLock::new();
        LAYOUTS.get_or_init(probe::<HeapObject>)
    }

    fn tag_of(&self) -> HeapTag {
        self.tag()
    }

    fn exemplar(tag: HeapTag) -> HeapObject {
        match tag {
            HeapTag::LString => HeapObject::string(RegionSlice::empty(), Value::NIL),
            HeapTag::LBytes => HeapObject::LBytes {
                data: RegionSlice::empty(),
                traits: Value::NIL,
            },
            HeapTag::LArray => HeapObject::LArray {
                elements: RegionSlice::empty(),
                traits: Value::NIL,
            },
            HeapTag::LSet => HeapObject::LSet {
                data: RegionSlice::empty(),
                traits: Value::NIL,
            },
            HeapTag::LStruct => HeapObject::LStruct {
                data: RegionSlice::empty(),
                traits: Value::NIL,
            },
            HeapTag::Syntax => HeapObject::Syntax {
                syntax: Syntax::new(SyntaxKind::Nil, Span::synthetic()),
                traits: Value::NIL,
            },
            HeapTag::Pair => HeapObject::Pair(Pair::new(Value::int(1), Value::int(2))),
            HeapTag::Parameter => HeapObject::Parameter {
                id: 1,
                default: Value::int(3),
                traits: Value::NIL,
            },
            HeapTag::Float => HeapObject::Float(1.5),
            // The template `Value` names no object: the probe measures where
            // the field sits and never dereferences it.
            HeapTag::Closure => HeapObject::Closure {
                closure: Closure::new(
                    TemplateRef::region(Value::int(3)),
                    RegionSlice::empty(),
                    SignalBits::EMPTY,
                ),
                traits: Value::NIL,
            },
            HeapTag::ClosureTemplate => {
                HeapObject::ClosureTemplate(ClosureTemplate::new(RegionSlice::empty()))
            }
            HeapTag::Macro => HeapObject::Macro {
                mac: Macro::new(Value::int(1), Value::int(2), Value::int(3), Value::int(4)),
                traits: Value::NIL,
            },
            other => panic!("no exemplar for {other:?} (src/image/layout/heap.rs)"),
        }
    }

    fn extents(&self) -> Vec<FieldExtent> {
        let value = size_of::<Value>();
        match self {
            // Of the cache, the count alone: the copy knows only a count that
            // proves plain text, and the other fields read as empty when zero.
            HeapObject::LString {
                s,
                graphemes,
                traits,
            } => {
                let (count, len) = GraphemeCache::count_extent();
                let cache = field_offset(self, graphemes as *const _ as _);
                let mut out = payload_extents(self, ["s.ptr", "s.len"], s as *const _ as _, traits);
                out.push(FieldExtent::new("graphemes.count", cache + count, len));
                out
            }
            HeapObject::LBytes { data, traits } => payload_extents(
                self,
                ["data.ptr", "data.len"],
                data as *const _ as _,
                traits,
            ),
            HeapObject::LArray { elements, traits } => payload_extents(
                self,
                ["elements.ptr", "elements.len"],
                elements as *const _ as _,
                traits,
            ),
            HeapObject::LSet { data, traits } => payload_extents(
                self,
                ["data.ptr", "data.len"],
                data as *const _ as _,
                traits,
            ),
            HeapObject::LStruct { data, traits } => payload_extents(
                self,
                ["data.ptr", "data.len"],
                data as *const _ as _,
                traits,
            ),
            // A syntax object's extents cover `traits` and stop: the node
            // inside it is a record of its own, written by
            // `write_canonical_node` at its own offset. Reaching it through
            // an extent would copy the padding the node probe exists to
            // leave out.
            HeapObject::Syntax { traits, .. } => vec![FieldExtent::new(
                "traits",
                field_offset(self, traits as *const _ as _),
                value,
            )],
            HeapObject::Pair(p) => {
                let base = field_offset(self, p as *const _ as _);
                vec![
                    FieldExtent::new("first", base + offset_of!(Pair, first), value),
                    FieldExtent::new("rest", base + offset_of!(Pair, rest), value),
                    FieldExtent::new("traits", base + offset_of!(Pair, traits), value),
                ]
            }
            // A parameter is three leaf fields and nothing behind them. `id`
            // is four bytes in a word-aligned slot, so the extent stops at the
            // four that mean something and the padding beside it stays zero.
            HeapObject::Parameter {
                id,
                default,
                traits,
            } => vec![
                FieldExtent::new(
                    "id",
                    field_offset(self, id as *const _ as _),
                    size_of::<u32>(),
                ),
                FieldExtent::new(
                    "default",
                    field_offset(self, default as *const _ as _),
                    value,
                ),
                FieldExtent::new("traits", field_offset(self, traits as *const _ as _), value),
            ],
            HeapObject::Float(f) => vec![FieldExtent::new(
                "0",
                field_offset(self, f as *const _ as _),
                size_of::<f64>(),
            )],
            // A closure is a template `Value`, an env slice, and one squelch
            // word. `assert_nested_layout` pins that the first is a bare
            // `Value` and the last a bare word, so each is one extent.
            HeapObject::Closure { closure, traits } => {
                let (slice_ptr, slice_len, slice_len_size) = RegionSlice::<u8>::header_layout();
                let env = field_offset(self, &closure.env as *const _ as _);
                vec![
                    FieldExtent::new(
                        "template",
                        field_offset(self, &closure.template as *const _ as _),
                        size_of::<Value>(),
                    ),
                    FieldExtent::new("env.ptr", env + slice_ptr, size_of::<*const u8>()),
                    FieldExtent::new("env.len", env + slice_len, slice_len_size),
                    FieldExtent::new(
                        "squelch",
                        field_offset(self, &closure.squelch_mask as *const _ as _),
                        size_of::<SignalBits>(),
                    ),
                    FieldExtent::new("traits", field_offset(self, traits as *const _ as _), value),
                ]
            }
            // A header is the payload slice and nothing else
            // (docs/impl/image/sealing.md).
            HeapObject::ClosureTemplate(t) => {
                let (slice_ptr, slice_len, slice_len_size) = RegionSlice::<u8>::header_layout();
                let base = field_offset(self, t as *const _ as _)
                    + ClosureTemplate::payload_slice_offset();
                vec![
                    FieldExtent::new("payload.ptr", base + slice_ptr, size_of::<*const u8>()),
                    FieldExtent::new("payload.len", base + slice_len, slice_len_size),
                ]
            }
            // A macro is five values (docs/macros/values.md).
            HeapObject::Macro { mac, traits } => {
                let names = ["name", "params", "template", "transformer"];
                let at = |addr: *const Value| field_offset(self, addr as _);
                let mut out: Vec<FieldExtent> = names
                    .into_iter()
                    .zip(mac.slots())
                    .map(|(name, slot)| FieldExtent::new(name, at(slot), value))
                    .collect();
                out.push(FieldExtent::new("traits", at(traits), value));
                out
            }
            other => panic!(
                "no exemplar for {:?} (src/image/layout/heap.rs)",
                other.tag()
            ),
        }
    }

    fn fields_intact(original: &HeapObject, rebuilt: &HeapObject) -> bool {
        intact::fields_intact(original, rebuilt)
    }
}

/// The extents of a variant that is one `RegionSlice` payload plus `traits` —
/// the shape `LString`, `LBytes`, `LArray`, `LSet` and `LStruct` share.
fn payload_extents(
    obj: &HeapObject,
    names: [&'static str; 2],
    payload: *const u8,
    traits: &Value,
) -> Vec<FieldExtent> {
    let (slice_ptr, slice_len, slice_len_size) = RegionSlice::<u8>::header_layout();
    let base = field_offset(obj, payload);
    vec![
        FieldExtent::new(names[0], base + slice_ptr, size_of::<*const u8>()),
        FieldExtent::new(names[1], base + slice_len, slice_len_size),
        FieldExtent::new(
            "traits",
            field_offset(obj, traits as *const _ as _),
            size_of::<Value>(),
        ),
    ]
}
