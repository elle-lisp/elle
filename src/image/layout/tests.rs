// audited: 2026-12-24
//! What the layout probe answers for: the probed set, what canonical bytes
//! keep and drop, and what the fingerprint names.
//!
//! docs/impl/image/format.md

use super::key::KeyTag;
use super::*;
use crate::value::heap::HeapObject;

// The probed set and the dumper's sealed set are the same set, spelled
// once (`dumpable`). The counter-factual: a variant added to the
// dumper without a probe panics in `write_canonical`. A probe for a
// variant the dumper cannot emit would widen the verifier's accept
// set. This pin catches both drifts.
#[test]
fn probes_cover_exactly_the_dumpable_set() {
    for &tag in HeapObject::TAGS {
        assert!(dumpable(tag), "{tag:?} probed but not dumpable");
    }
    assert_eq!(HeapObject::layouts().len(), HeapObject::TAGS.len());
    assert!(!dumpable(HeapTag::LArrayMut));
    assert!(dumpable(HeapTag::Closure));
    assert!(dumpable(HeapTag::ClosureTemplate));
}

// An object's first word is its `HeapTag`, in every build: `HeapObject` is
// `repr(u64)` and each variant's discriminant is its tag
// (docs/impl/values.md).
//
// The trap: a `repr(Rust)` enum lets rustc choose where the tag lives, and the
// choice moves with the variants a build's features change. With `ffi`, every
// payload started at byte 8 and the probe passed; without it, rustc hid the
// tag in a niche of the syntax node and laid a string's slice pointer over
// byte 0. The probe then panicked on every start of that build. The
// counter-factual is that `repr(Rust)` layout: its discriminant bytes follow
// rustc's own numbering, not the tags'.
#[test]
fn every_probed_discriminant_is_its_heap_tag() {
    for layout in HeapObject::layouts() {
        assert_eq!(
            layout.disc, layout.tag as u8,
            "{:?}: the object's first byte is {}, not its heap tag",
            layout.tag, layout.disc
        );
    }
}

// Every key an immutable struct can hold is probed, because a struct the
// dumper accepts may hold any of them — there is no key the dumper could
// refuse without refusing structs.
#[test]
fn every_key_variant_is_probed() {
    assert_eq!(TableKey::layouts().len(), TableKey::TAGS.len());
    for &tag in TableKey::TAGS {
        assert!(
            layout_of::<TableKey>(tag).is_some(),
            "{tag:?} is listed but not probed"
        );
    }
}

/// The canonical bytes of `tag`'s exemplar, and of a twin whose padding —
/// every byte the canonical mask excludes — is poisoned. The twin stays a
/// valid value to read: byte 0 and the probed fields are untouched.
fn clean_and_poisoned<T: Probed>(tag: T::Tag) -> (Vec<u8>, Vec<u8>) {
    let clean = T::exemplar(tag);
    let layout = layout_of::<T>(tag).expect("probed");

    let mut twin = std::mem::MaybeUninit::<T>::zeroed();
    let bytes = unsafe {
        std::ptr::copy_nonoverlapping(&clean as *const T, twin.as_mut_ptr(), 1);
        std::slice::from_raw_parts_mut(twin.as_mut_ptr() as *mut u8, size_of::<T>())
    };
    for (i, byte) in bytes.iter_mut().enumerate().skip(1) {
        let in_field = (i < T::DISC_BYTES)
            || layout
                .fields
                .iter()
                .any(|f| i >= f.offset && i < f.offset + f.len);
        if !in_field {
            *byte = 0xBD;
        }
    }
    let poisoned = unsafe { &*twin.as_ptr() };

    let mut a = vec![0u8; size_of::<T>()];
    let mut b = vec![0u8; size_of::<T>()];
    write_canonical(&clean, &mut a);
    write_canonical(poisoned, &mut b);
    (a, b)
}

// Canonicalization masks construction residue: an object whose padding
// bytes are deliberately poisoned canonicalizes to the same bytes as a
// clean twin. The trap this guards: enum copies carry
// uninitialized padding from their construction temporaries, so any
// slot byte outside the probed extents can differ between two
// identical constructions.
#[test]
fn canonical_bytes_are_construction_independent() {
    for &tag in HeapObject::TAGS {
        let (a, b) = clean_and_poisoned::<HeapObject>(tag);
        assert_eq!(
            a, b,
            "{tag:?}: poisoned padding leaked into canonical bytes"
        );
    }
}

// The same for a struct key, where the residue is larger than the datum.
// A `Bool` key writes one meaningful byte into a slot sized for a `Value`,
// so a wholesale copy would carry 23 bytes of its construction temporary
// into the artifact.
#[test]
fn canonical_key_bytes_are_construction_independent() {
    for &tag in TableKey::TAGS {
        let (a, b) = clean_and_poisoned::<TableKey>(tag);
        assert_eq!(
            a, b,
            "{tag:?}: poisoned padding leaked into canonical bytes"
        );
    }
    // A `Bool` key is the extreme case: one payload byte in a slot sized for
    // a `Value`, so all but two of its canonical bytes are zero.
    let (bool_bytes, _) = clean_and_poisoned::<TableKey>(KeyTag::Bool);
    assert!(
        bool_bytes[2..].iter().all(|&b| b == 0),
        "a Bool key's canonical bytes reach past its one payload byte"
    );
}

// An entry is a key and a value in a tuple whose field order Rust does not
// promise, so both offsets are measured. The pin: the assembled entry has
// the key's canonical bytes at one offset and the value's whole 16 bytes at
// the other, with everything else zero.
#[test]
fn entry_bytes_carry_both_halves_and_nothing_else() {
    let entry = (TableKey::Bool(true), Value::int(42));
    let mut dst = vec![0u8; size_of::<(TableKey, Value)>()];
    write_canonical_entry(&entry, &mut dst);

    let (key_at, value_at) = entry_offsets();
    let mut key_bytes = vec![0u8; size_of::<TableKey>()];
    write_canonical(&entry.0, &mut key_bytes);
    assert_eq!(&dst[key_at..key_at + size_of::<TableKey>()], &key_bytes[..]);

    let mut slot = std::mem::MaybeUninit::<Value>::zeroed();
    unsafe {
        std::ptr::copy_nonoverlapping(
            dst[value_at..].as_ptr(),
            slot.as_mut_ptr() as *mut u8,
            size_of::<Value>(),
        );
        assert_eq!(*slot.as_ptr(), Value::int(42));
    }
}

// Non-empty field values survive canonicalization byte-exactly — the
// extents cover every meaningful byte, not just the exemplars' zeros.
#[test]
fn canonical_bytes_preserve_field_values() {
    static BACKING: [u8; 11] = *b"hello image";
    let bytes = unsafe { RegionSlice::from_raw(BACKING.as_ptr(), BACKING.len() as u32) };
    let obj = HeapObject::string(bytes, Value::NIL);
    let mut slot = std::mem::MaybeUninit::<HeapObject>::zeroed();
    let dst = unsafe {
        std::slice::from_raw_parts_mut(slot.as_mut_ptr() as *mut u8, size_of::<HeapObject>())
    };
    write_canonical(&obj, dst);
    let rebuilt = unsafe { &*slot.as_ptr() };
    let HeapObject::LString {
        s,
        graphemes,
        traits,
    } = rebuilt
    else {
        panic!("canonical bytes decode as {:?}", rebuilt.tag());
    };
    assert_eq!(s.as_slice(), BACKING);
    assert!(graphemes.is_plain(BACKING.len()), "the count was lost");
    assert_eq!(*traits, Value::NIL);
}

// A body stores two instruction sets as bytes: bytecode opcodes in a
// payload's bytecode, LIR opcodes in its body's nodes. Both number their
// opcodes in source order, so the fingerprint names each set, and the LIR
// body's own layout beside the payload's (docs/impl/image/format.md).
//
// The counter-factual is a fingerprint that names neither. A build that adds
// an opcode in the middle of either enum maps an image built before it, and
// every instruction past the insertion runs as its neighbor. No layout probe
// can see that, because no field moved.
#[test]
fn the_fingerprint_names_both_instruction_sets_and_the_lir_body() {
    let fp = crate::image::fingerprint();
    let isa = (0..=u8::MAX)
        .map_while(crate::compiler::bytecode::Instruction::from_byte)
        .count();
    assert!(
        fp.contains(&format!("isa={isa}:")),
        "the fingerprint does not name the bytecode set's {isa} opcodes: {fp}"
    );
    let ops = crate::lir::code::Op::ALL.len();
    assert!(
        fp.contains(&format!("lirops={ops}:")),
        "the fingerprint does not name the LIR's {ops} opcodes: {fp}"
    );
    assert!(
        fp.contains("lir:nodes@"),
        "the fingerprint does not record where a payload's LIR body keeps its slices: {fp}"
    );
}

// A payload's fragment is the bytes `bincode` wrote for a `LambdaFragment`,
// and a build whose fragment types changed shape reads them as another body or
// as none. No layout probe sees a serde shape, so the fingerprint names the
// encoding beside the slice's offset (docs/impl/image/format.md).
//
// The counter-factual is a fingerprint that names only the offset: an image
// built before a fragment field moved maps, and every graft decodes a body
// nobody wrote.
#[test]
fn the_fingerprint_names_the_fragment_encoding() {
    let fp = crate::image::fingerprint();
    let want = format!(
        "fragment-encoding={}",
        crate::hir::fragment::FRAGMENT_ENCODING
    );
    assert!(
        fp.split([';', ',']).any(|part| part == want),
        "the fingerprint does not name the fragment encoding: {fp}"
    );
    assert!(
        fp.contains(",fragment@"),
        "the fingerprint does not record where a payload keeps its fragment: {fp}"
    );
}
