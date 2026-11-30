// audited: 2026-11-30
//! What the policy pins share: the columns, the parameter mark, a traited heap, and a seal read as admitted or refused.
//!
//! docs/impl/send.md
//! docs/impl/send/walk.md
//! docs/impl/send/bytes.md

use super::*;
use crate::hir::region::RuntimeRegion;
use crate::image::ImageError;
use crate::image::{seal, Policy, Sealed};
use crate::value::closure::{Closure, CodeBuilder, TemplateRef};
use crate::value::fiber::SignalBits;
use crate::value::Arity;

pub(super) const BOOT: Policy = Policy::Boot;
pub(super) const ENV: Policy = Policy::Environment {
    allow_mutable: false,
};
pub(super) const OPT_IN: Policy = Policy::Environment {
    allow_mutable: true,
};
pub(super) const MOVE: Policy = Policy::Move;
pub(super) const BYTES: Policy = Policy::Bytes;

/// Every column of the policy table, the environment's with and without its
/// opt-in.
pub(super) const EVERY: [Policy; 5] = [BOOT, ENV, OPT_IN, MOVE, BYTES];

/// The word a refusal names its policy by.
pub(super) fn word(policy: Policy) -> &'static str {
    match policy {
        Policy::Boot => "boot",
        Policy::Environment { .. } => "environment",
        Policy::Move => "move",
        Policy::Bytes => "bytes",
    }
}

/// Boot a runtime, so the process has the parameter mark its first boot left,
/// and answer the mark (docs/impl/send/bytes.md).
pub(super) fn booted_mark() -> u32 {
    let _booted = crate::runtime::Runtime::new();
    crate::value::parameter::boot_mark().expect("a boot left no parameter mark")
}

/// A heap with its default trait tables built, as VM init leaves one.
pub(super) fn traited_heap() -> FiberHeap {
    let mut heap = FiberHeap::new();
    crate::primitives::traitregistry::init_default_traits(&mut heap);
    heap
}

/// Seal `root` under `policy`, answering the whole result.
pub(super) fn sealed(heap: &mut FiberHeap, root: Value, policy: Policy) -> Sealed {
    seal(heap, &SymbolTable::new(), root, policy)
        .unwrap_or_else(|e| panic!("the {} policy refused: {e}", word(policy)))
}

/// Seal `root` under `policy`, and answer the copy. The copy is a new object
/// in the sealed region whenever the source is a heap value.
pub(super) fn admits(heap: &mut FiberHeap, root: Value, policy: Policy) -> Value {
    let s = sealed(heap, root, policy);
    if root.is_heap() && s.root.is_heap() {
        assert_ne!(s.root.payload, root.payload, "the seal answered its source");
        assert_eq!(
            heap.owning_region_of(s.root),
            Some(s.region),
            "the copy lies outside the sealed region"
        );
    }
    s.root
}

/// Seal `root` under `policy`, and expect a refusal that names `what` and the
/// policy.
pub(super) fn refuses(heap: &mut FiberHeap, root: Value, policy: Policy, what: &str) {
    refuses_in(heap, &SymbolTable::new(), root, policy, what);
}

/// [`refuses`], sealing with `memo` as the display memo, for a refusal that
/// spells a name.
pub(super) fn refuses_in(
    heap: &mut FiberHeap,
    memo: &SymbolTable,
    root: Value,
    policy: Policy,
    what: &str,
) {
    match seal(heap, memo, root, policy) {
        Err(ImageError::Unsupported(text)) => {
            assert!(
                text.contains(what),
                "the refusal does not name {what}: {text}"
            );
            assert!(
                text.contains(word(policy)),
                "the refusal does not name the {} policy: {text}",
                word(policy)
            );
        }
        Err(e) => panic!("the {} policy failed otherwise: {e}", word(policy)),
        Ok(_) => panic!("the {} policy admitted {what}", word(policy)),
    }
}

/// A closure over `env` that runs `code`, both in `region`.
pub(super) fn closure(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    code: CodeBuilder,
    env: &[Value],
) -> Value {
    let header = code.build_in(heap, region);
    let env = heap.alloc_region_slice_in_region(env, region);
    crate::value::build::closure(
        heap,
        Closure::new(TemplateRef::region(header), env, SignalBits::EMPTY),
        region,
    )
}

/// The code of a closure named `name` that runs one instruction.
pub(super) fn named(name: &str) -> CodeBuilder {
    CodeBuilder::new(vec![1], Arity::Exact(0), Vec::new()).name(name)
}

/// The elements of an immutable array.
pub(super) fn elements(v: Value) -> Vec<Value> {
    v.as_array().expect("the copy is an array").to_vec()
}
