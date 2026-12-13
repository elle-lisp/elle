// audited: 2026-12-12
//! The policy rows for what the instance or the process owns, and for code only this process can run.
//!
//! docs/impl/send.md
//! docs/impl/send/walk.md
//! docs/impl/image/sealing.md

use super::seal::*;
use super::*;
use crate::image::format::{Ctor, Stdio};
use crate::port::{Direction, Encoding, Port, PortKind};
use crate::value::build;
use crate::value::closure::CodeBuilder;
use crate::value::Arity;

/// Whether the copy's own bytes hold the slot `at`.
fn inside(copy: Value, at: usize) -> bool {
    let base = copy.as_heap_ptr().expect("the copy is a heap value") as usize;
    (base..base + std::mem::size_of::<HeapObject>()).contains(&at)
}

// A traits slot that names a default traitset is rebuilt in every column: the
// copy carries nil, and one entry names the slot inside the copy.
#[test]
fn a_default_traitset_is_rebuilt_in_every_column() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let text = build::string(&mut heap, "a traited string", region);
    let store = build::array_mut(&mut heap, [Value::int(1)], region);
    for (value, policies) in [(text, &EVERY[..]), (store, &[OPT_IN, MOVE][..])] {
        for &policy in policies {
            let s = sealed(&mut heap, value, policy);
            let traits = unsafe { deref(s.root) }.traits();
            assert!(traits.is_nil(), "{} copied the table", word(policy));
            let entries: Vec<_> = s.reconstructions.iter().collect();
            assert_eq!(entries.len(), 1, "{} recorded {entries:?}", word(policy));
            let (&at, ctor) = entries[0];
            assert!(
                matches!(ctor, Ctor::DefaultTraits(_)),
                "{} built {ctor:?}",
                word(policy)
            );
            assert!(
                inside(s.root, at),
                "{} names a slot outside the copy",
                word(policy)
            );
        }
    }
}

/// A port external over `port` in `region`.
fn port_value(heap: &mut FiberHeap, port: Port) -> Value {
    let region = heap.new_runtime_region();
    build::external(heap, "port", port, region)
}

// A parameter's standard-stream default is rebuilt by whoever reads the
// image; the same port anywhere else is refused. The parameter is one a boot
// made, because bytes refuse any other.
#[test]
fn a_stdio_port_is_rebuilt_as_a_default_and_refused_elsewhere() {
    let boot_id = booted_mark() - 1;
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let stdout = port_value(&mut heap, Port::stdout());
    let param = heap.alloc_in_region(
        HeapObject::Parameter {
            id: boot_id,
            default: stdout,
            traits: Value::NIL,
        },
        region,
    );
    let loose = build::array(&mut heap, [stdout], region);
    for policy in [BOOT, ENV, OPT_IN, BYTES] {
        let s = sealed(&mut heap, param, policy);
        let ctors: Vec<Ctor> = s.reconstructions.values().copied().collect();
        assert_eq!(
            ctors,
            [Ctor::StdioPort(Stdio::Out)],
            "under {}",
            word(policy)
        );
        refuses(&mut heap, loose, policy, "port");
    }
}

// A channel half and an FFI type descriptor belong to this process alone, so
// every column that writes an image refuses each by name.
#[test]
fn a_channel_half_and_a_type_descriptor_are_refused_by_an_image() {
    let mut rt = crate::runtime::Runtime::new();
    let pair = halves(&mut rt);
    let heap = rt.heap();
    let region = heap.new_runtime_region();
    let ffi = heap.alloc_in_region(
        HeapObject::FFIType(crate::ffi::types::TypeDesc::I32),
        region,
    );
    for policy in [BOOT, ENV, OPT_IN, BYTES] {
        refuses(heap, pair[0], policy, "chan/sender");
        refuses(heap, pair[1], policy, "chan/receiver");
        refuses(heap, ffi, policy, "FFIType");
    }
}

/// A channel's two halves, made in `rt`.
fn halves(rt: &mut crate::runtime::Runtime) -> Vec<Value> {
    let (vm, symbols, cctx) = rt.parts();
    let pair = crate::pipeline::eval_all("(chan)", symbols, vm, cctx, "<seal-chan>").expect("eval");
    elements(pair)
}

// The move column carries a channel half, an FFI type descriptor and a
// standard-stream port. Each copy points at a slot the seal reserved in its
// own region, and the seal records one entry for it, however many references
// name the source. A parameter's stdio default is carried too, not rebuilt.
#[test]
fn the_move_column_carries_a_channel_half_a_type_and_a_port() {
    let mut rt = crate::runtime::Runtime::new();
    let pair = halves(&mut rt);
    let heap = rt.heap();
    let region = heap.new_runtime_region();
    let ffi = heap.alloc_in_region(
        HeapObject::FFIType(crate::ffi::types::TypeDesc::I32),
        region,
    );
    let stdout = port_value(heap, Port::stdout());
    for value in [pair[0], pair[1], ffi, stdout] {
        let s = sealed(heap, value, MOVE);
        let at = s.root.as_heap_ptr().expect("the copy is a heap value") as usize;
        assert_eq!(s.carried_slots(), [at], "the copy names no carried slot");
        assert_eq!(heap.owning_region_of(s.root), Some(s.region));
        heap.decref_region_if_present(s.region);
    }
    let twice = build::array(heap, [stdout, stdout], region);
    let s = sealed(heap, twice, MOVE);
    assert_eq!(s.carried_slots().len(), 1, "one port took two slots");
    heap.decref_region_if_present(s.region);

    let param = heap.alloc_in_region(
        HeapObject::Parameter {
            id: 5,
            default: stdout,
            traits: Value::NIL,
        },
        region,
    );
    let s = sealed(heap, param, MOVE);
    assert!(s.reconstructions.is_empty(), "the move rebuilt the default");
    let HeapObject::Parameter { default, .. } = (unsafe { deref(s.root) }) else {
        panic!("the copy of a parameter is not one");
    };
    let at = default.as_heap_ptr().expect("a carried default") as usize;
    assert_eq!(s.carried_slots(), [at], "the default names no carried slot");
    heap.decref_region_if_present(s.region);
}

// A closed half has no crossbeam end to clone, so a move refuses it by name.
#[test]
fn a_closed_channel_half_refuses_a_move() {
    use crate::primitives::chan::{ChanReceiver, ChanSender};
    let mut rt = crate::runtime::Runtime::new();
    let pair = halves(&mut rt);
    let sender = pair[0].as_external::<ChanSender>().expect("a sender");
    sender.0.borrow_mut().take();
    let receiver = pair[1].as_external::<ChanReceiver>().expect("a receiver");
    receiver.0.borrow_mut().take();
    let heap = rt.heap();
    refuses(heap, pair[0], MOVE, "closed chan/sender");
    refuses(heap, pair[1], MOVE, "closed chan/receiver");
}

// A native-fn outside the canonical tables is an id only this process can
// read, so it crosses a move as itself and nothing else. A declared signal's
// refusal is pinned by tests/image_boot_signal.rs, which runs in a process of
// its own, because declaring a signal changes the registry for every test in
// this one.
#[test]
fn a_process_local_def_crosses_only_a_move() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let noop = Value::native_fn(&crate::primitives::def::NOOP_PRIM);
    let root = build::array(&mut heap, [noop], region);
    for policy in [BOOT, ENV, OPT_IN, BYTES] {
        refuses(&mut heap, root, policy, "<noop>");
    }
    let copy = elements(admits(&mut heap, root, MOVE));
    assert_eq!(copy, [noop], "the moved native-fn is not itself");
}

// A closure a WASM module built crosses a move with its bytecode and without
// its dispatch index, and the worker runs the bytecode. One with no bytecode
// has nothing to run there.
#[test]
fn a_wasm_closure_crosses_a_move_without_its_dispatch_index() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let borne = closure(&mut heap, region, named("wasm-borne").wasm_func_idx(3), &[]);
    let only = closure(&mut heap, region, bytecode_free("wasm-only"), &[]);
    for policy in [BOOT, ENV, OPT_IN, BYTES] {
        refuses(&mut heap, borne, policy, "wasm-borne");
    }
    let copy = admits(&mut heap, borne, MOVE);
    let t = &copy.as_closure().expect("the copy is a closure").template;
    assert_eq!(t.wasm_func_idx(), None, "the copy kept its dispatch index");
    assert_eq!(t.bytecode(), &[1], "the copy lost its bytecode");
    refuses(&mut heap, only, MOVE, "wasm-only");
}

/// The code of a closure a WASM module built with no bytecode at all.
fn bytecode_free(name: &str) -> CodeBuilder {
    CodeBuilder::new(Vec::new(), Arity::Exact(0), Vec::new())
        .name(name)
        .wasm_func_idx(4)
}

// A resource owns something no copy can carry, so every column refuses it.
#[test]
fn a_resource_is_refused_by_every_column() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let pointer = build::managed_pointer(&mut heap, 0x1000, region);
    let file = Port::new_unopened(
        PortKind::File,
        Direction::Read,
        Encoding::Text,
        "seal.lisp".to_string(),
    );
    let file = port_value(&mut heap, file);
    let held = build::array(&mut heap, [file], region);
    for policy in EVERY {
        refuses(&mut heap, pointer, policy, "ManagedPointer");
        refuses(&mut heap, held, policy, "File");
    }
}
