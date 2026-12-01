// audited: 2026-11-30
//! Runtime tests for the ownership forest, one submodule per cut family, over the growth harnesses shared here.
//!
//! docs/impl/region/ownership.md
//! docs/impl/region/owner.md

use super::*;

mod alias;
mod anode;
mod cellcallee;
mod cycletail;
mod fnode;
mod frame;
mod jit;
mod native;
mod owner;
mod reassign;
mod rooted;
mod selfrec;
mod subtree;

/// A child fiber over a body of hand-emitted bytecode, plus its heap value.
///
/// The code object's header and the fiber value are built through one `Alloc`
/// ctx, so they share the region the caller releases per cycle. Building the
/// header anywhere else would leave a live code object behind on every cycle,
/// and the region-count harnesses below measure exactly that.
pub(super) fn child_fiber(
    heap: &mut crate::value::fiberheap::FiberHeap,
    bc: crate::compiler::bytecode::Bytecode,
) -> (crate::value::FiberHandle, crate::value::Value) {
    use std::rc::Rc;
    let ctx = crate::primitives::ctx::Alloc::new(heap);
    let template =
        crate::value::CodeBuilder::from_bytecode(bc).build_in(ctx.heap_mut(), ctx.test_region());
    let closure = Rc::new(crate::value::Closure::new(
        crate::value::TemplateRef::region(template),
        crate::value::region_slice::RegionSlice::empty(),
        crate::value::SignalBits::EMPTY,
    ));
    let handle = crate::value::FiberHandle::new(crate::value::Fiber::new(
        closure,
        crate::value::SignalBits::EMPTY,
    ));
    let fiber_value = ctx.fiber_from_handle(handle.clone());
    (handle, fiber_value)
}

/// Compile `src` once (isolating runtime region behavior from compile scratch),
/// warm up, then run the same bytecode 50 times, returning the net live-region
/// count delta. The shared steady-state harness every discarded-shape reclamation
/// pin below uses — the ownership forest is unconditional, so there is no flag to
/// vary; a shape reads bounded iff the forest reclaims it. `without_stdlib` keeps
/// the measurement to region count; the trustworthy UAF oracle is full-stdlib
/// `--trace=guardfree` (the elle corpus).
pub(super) fn steady_region_growth(src: &str) -> i64 {
    steady_region_growth_under(src, crate::config::GraftPolicy::On)
}

/// [`steady_region_growth`] with the graft off, for a shape whose subject is a
/// call: each call `src` writes stays a call (docs/impl/graft.md).
pub(super) fn steady_region_growth_ungrafted(src: &str) -> i64 {
    steady_region_growth_under(src, crate::config::GraftPolicy::Off)
}

fn steady_region_growth_under(src: &str, graft: crate::config::GraftPolicy) -> i64 {
    use crate::pipeline::compile_file_repl;
    let mut rt = Runtime::without_stdlib();
    rt.compile().set_graft(graft);
    let result = {
        let (_vm, symbols, cctx) = rt.parts();
        compile_file_repl(src, symbols, cctx, "<embed>")
            .expect("compiles")
            .0
    };
    {
        let (vm, _symbols, cctx) = rt.parts();
        let v = vm.execute_scheduled(&result, cctx).expect("runs");
        assert!(v.is_nil(), "the discarded-shape program returns nil");
    }
    let baseline = rt.heap().active_region_count() as i64;
    for _ in 0..50 {
        let (vm, _symbols, cctx) = rt.parts();
        let v = vm.execute_scheduled(&result, cctx).expect("runs");
        assert!(v.is_nil());
    }
    rt.heap().active_region_count() as i64 - baseline
}

/// Growth of `gauge` across 200 executions of `body`, sampled **mid-run by the
/// program** — after 50 warm-up iterations and again after 250 — and returned as
/// the raw delta the program computes.
///
/// The mid-run sampling makes this a per-call gauge rather than a per-program
/// one. A shape whose release is hoisted out of the driving loop fires once and
/// reads 0 either way, while a genuine per-call strand shows as ~200.
///
/// `rt` chooses the stdlib: a full runtime churns regions of its own, and an
/// isolated one keeps the reading to the shape under test. `gauge` chooses the
/// heap dimension: `arena/region-count` for whole regions, `arena/count` for
/// objects. A shape can strand a region without growing the object count, and
/// the reverse.
///
/// Every reading is void without a live-growth discriminator beside it: pair the
/// subject with a shape that legitimately retains (the self-referential
/// accumulator `(assign acc (%pair n acc))`) and assert that one grows.
///
/// The gauge natives are opaque to inference. So the closing subtraction is a
/// `%sub` under a `match` dispatch that proves both samples `:integer`, which
/// also keeps the harness working on a runtime with no stdlib `-`.
pub(super) fn mid_run_growth(mut rt: Runtime, prelude: &str, body: &str, gauge: &str) -> i64 {
    use crate::pipeline::compile_file_repl;
    let src = format!(
        "{prelude} (var n 0) \
         (while (%lt n 50) {body} (assign n (%add n 1))) \
         (def c50 ({gauge})) \
         (while (%lt n 250) {body} (assign n (%add n 1))) \
         (def c250 ({gauge})) \
         (match (type-of c250) :integer \
           (match (type-of c50) :integer (%sub c250 c50) _ -1) _ -1)"
    );
    let result = {
        let (_vm, symbols, cctx) = rt.parts();
        compile_file_repl(&src, symbols, cctx, "<embed>")
            .expect("compiles")
            .0
    };
    let (vm, _symbols, cctx) = rt.parts();
    vm.execute_scheduled(&result, cctx)
        .expect("runs")
        .as_int()
        .expect("program returns the gauge delta as an int")
}

/// The live-growth discriminator for [`mid_run_growth`]: a self-referential
/// accumulator retains every prior by reference, so both heap dimensions must
/// grow ~1 per iteration. A subject reading near zero is real reclamation only
/// beside a large reading here.
pub(super) fn mid_run_discriminator(rt: Runtime, gauge: &str) -> i64 {
    mid_run_growth(rt, "(def @acc nil)", "(assign acc (%pair n acc))", gauge)
}

/// The built-in live-growth discriminator: an `@array` holding a fiber whose
/// closure captures the array. Per-region RC cannot collect the cycle, and no
/// forest cut reclaims one through a fiber, whose region is never a forest member
/// (docs/impl/region/adopt.md). So re-run in the discarded top-level harness it
/// leaks every run.
///
/// A near-zero SUBJECT growth is real reclamation ONLY beside a positive
/// discriminator growth; otherwise the gauge is dead and every "bounded" reading
/// is void. The shape is uncollectable on purpose. If a later cut reclaims it,
/// this discriminator and the gauge-live preconditions that read it go red, and
/// a new one has to be chosen.
///
/// A single `@array` that holds itself is no discriminator: a reference from a
/// region to itself is counted nowhere (docs/impl/region/rules.md), so
/// the array frees at its last release.
pub(super) const LEAK_DISCRIMINATOR: &str =
    "(begin (let [a (@array)] (%array-push a (fiber/new (fn [] a) 0)) nil) nil)";

/// Per-run live-region growth of [`LEAK_DISCRIMINATOR`] over the shared harness.
/// Positive by construction — the gauge-live precondition for the bounded subject
/// assertions.
pub(super) fn leak_discriminator() -> i64 {
    steady_region_growth(LEAK_DISCRIMINATOR)
}
