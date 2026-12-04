// audited: 2026-12-03
//! What filing a hold costs: one page compared per value it retains, however many regions are live.
//!
//! docs/impl/io/inflight.md
//! docs/impl/region/generations.md

use super::*;
use crate::value::fiberheap::regionpool::RegionPool;

/// Regions live beside the operand's: enough that a scan over them shows.
const LIVE: usize = 10_000;

// The trap: a program that keeps many small values live pays this on every
// submission, so a scan here turns each read into a walk of the whole heap.
//
// The counter-factual is a hold that asks every live region whether it owns
// the operand. It compares a page of each region before it reaches the
// operand's, which was minted last.
#[test]
fn a_hold_compares_one_page_per_value_however_many_regions_are_live() {
    let mut pool = BufferPool::new();
    let mut table = PendingTable::new();
    let heap = crate::value::arena::leaked_test_heap();
    // SAFETY: the heap is leaked for the process.
    let h = unsafe { &mut *heap };
    let live: Vec<_> = (0..LIVE)
        .map(|_| {
            let region = h.new_runtime_region();
            crate::value::build::lbox(h, Value::NIL, region);
            region
        })
        .collect();
    let region = h.new_runtime_region();
    let watcher = crate::value::build::lbox(h, Value::NIL, region);

    let before = RegionPool::page_probes();
    table.insert(
        id(1),
        watch_op(&mut pool, watcher),
        Submitter::detached(heap),
    );
    assert_eq!(
        RegionPool::page_probes() - before,
        1,
        "the hold compared more than one page for its one heap value",
    );

    match table.take(id(1)) {
        Taken::Live(op) => op.retire(0, &[], &mut pool),
        _ => panic!("a detached submission is never withheld"),
    }
    for r in live.into_iter().chain([region]) {
        h.decref_region(r);
    }
}
