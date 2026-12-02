// audited: 2026-12-01
//! Placement pins for the relocation point a `break` opens at the end of the block it leaves.
//!
//! docs/impl/region/breakpoint.md
//! docs/impl/region/breakloop.md

use super::*;

// ── The break's replica ──────────────────────────────────────────
// A region the loop body ALLOCATES is released once per iteration, so the break
// window refuses to hoist that release to the block's exit label. The iteration
// that BREAKS is then unserved: its value has no successor to displace it and no
// later release to reach it. The close is a replica at the break, which is a
// question of POSITION alone — the counts are identical either way, so only
// where each release sits can tell the two apart.

/// Every stack slot this function releases by value in two or more DISTINCT
/// blocks — the signature of a replicated release, since a slot the lowerer
/// releases once appears in exactly one block.
fn slots_released_in_several_blocks(func: &LirOwned) -> Vec<u16> {
    let mut per_slot: rustc_hash::FxHashMap<u16, rustc_hash::FxHashSet<usize>> =
        rustc_hash::FxHashMap::default();
    for (bi, b) in func.view().blocks().enumerate() {
        for slot in value_released(b.instrs()) {
            per_slot.entry(slot).or_default().insert(bi);
        }
    }
    let mut out: Vec<u16> = per_slot
        .into_iter()
        .filter(|(_, blocks)| blocks.len() > 1)
        .map(|(slot, _)| slot)
        .collect();
    out.sort_unstable();
    out
}

/// The same reading over every function in the module.
fn replicated_slots(module: &FrozenModule) -> Vec<u16> {
    std::iter::once(&module.entry)
        .chain(module.closures.iter())
        .flat_map(slots_released_in_several_blocks)
        .collect()
}

#[test]
fn a_cond_clause_body_that_breaks_out_of_a_loop_takes_a_replica() {
    // The reported shape. `msg`'s last use is the second clause's TEST, so the
    // branch-arm window anchors its release at the `cond`'s own merge — a block
    // both breaking clause bodies jump straight past. Without a replica at each
    // break the breaking iteration's region is held to fiber teardown.
    let module = compile_to_lir(
        "(begin (def mk (fn () {:type :data :n 1}))
                (def f (fn ()
                  (while true
                    (let [msg (mk)]
                      (cond
                        (= (get msg :type) :data) (break nil)
                        (= (get msg :type) :error) (break nil)
                        true (break nil))))))
                (f))",
    );
    assert!(
        !replicated_slots(&module).is_empty(),
        "the merge release was not replicated into the breaking arms — the \
         breaking iteration's region is stranded once per call",
    );
}

#[test]
fn a_release_past_the_branchs_merge_still_takes_a_replica() {
    // The point has to outlive the branch that carried the break, not die at its
    // merge: here `msg`'s last use is AFTER the `when`, so the release the break
    // jumps over is emitted once the branch has already closed.
    let module = compile_to_lir(
        "(begin (def mk (fn () {:type :data :n 1}))
                (def f (fn (k)
                  (while true
                    (let [msg (mk)]
                      (if (= k 1) (break nil) nil)
                      (get msg :n)))))
                (f 1))",
    );
    assert!(
        !replicated_slots(&module).is_empty(),
        "a release emitted past the branch's merge took no replica — the point \
         died with the branch instead of with the block",
    );
}

#[test]
fn the_value_a_break_carries_takes_no_replica() {
    // The exemption, and the over-free face of the same placement. The break
    // TRANSFERS `msg` to its block, so the release is pinned where the block's
    // value is consumed — a point the jump reaches. A replica at the break would
    // free what the block is about to hand its consumer. The loop makes `msg`,
    // so its slot is released in several blocks by design: per pass, at the
    // exit, and by a replica at the `(break nil)` that does not carry it. So the
    // test reads the carrying break's own block.
    let module = compile_to_lir(
        "(begin (def mk (fn () {:type :data :n 1}))
                (def f (fn ()
                  (while true
                    (let [msg (mk)]
                      (cond
                        (= (get msg :type) :error) (break nil)
                        true (break msg))))))
                (f))",
    );
    assert!(
        slots_released_where_handed_on(&module).is_empty(),
        "the value the break carries was released at the break — the block is \
         about to hand it to its consumer",
    );
}

/// Every stack slot a block both hands on and releases by value. A block hands
/// a slot on where it stores a value it loaded from the slot into another slot,
/// as a break stores its value into the result. Releasing that slot there frees
/// what the block hands its consumer.
fn slots_released_where_handed_on(module: &FrozenModule) -> Vec<u16> {
    let mut out = Vec::new();
    for f in functions(module) {
        for b in f.view().blocks() {
            let mut loaded_from: rustc_hash::FxHashMap<Reg, u16> = Default::default();
            let mut handed: rustc_hash::FxHashSet<u16> = Default::default();
            for i in b.instrs() {
                match i {
                    InstrRef::LoadLocal { dst, slot } => {
                        loaded_from.insert(dst, slot);
                    }
                    InstrRef::StoreLocal { slot, src } => {
                        if let Some(&from) = loaded_from.get(&src) {
                            if from != slot {
                                handed.insert(from);
                            }
                        }
                    }
                    _ => {}
                }
            }
            out.extend(
                value_released(b.instrs())
                    .into_iter()
                    .filter(|s| handed.contains(s)),
            );
        }
    }
    out
}

#[test]
fn a_break_out_of_a_plain_block_takes_no_replica() {
    // No loop, so the window's count argument holds and the release is hoisted
    // to the block's exit label — a point both paths reach. The point is dead by
    // then (the block has closed), so nothing is replicated and the release
    // stays single. The trap: a call as the block's last form is a tail call,
    // and a tail call on the fall-through makes the window decline the block.
    let module = compile_to_lir(
        "(begin (def mk (fn () {:type :data :n 1}))
                (def f (fn (k)
                  (block (let [msg (mk)]
                           (if (= k 1) (break 1) nil)
                           (get msg :n)
                           1))))
                (f 1))",
    );
    assert!(
        replicated_slots(&module).is_empty(),
        "a release the break window already hoisted to the block's exit was \
         replicated as well — one release is owed, not two",
    );
}

#[test]
fn a_break_before_a_moving_tail_call_releases_what_the_call_moves() {
    // The tail call after the break moves `a` and `b` into the callee, so their
    // releases stay behind the call as the ownership move. The break leaves the
    // block before the call, so on its path the frame still owns both. The
    // unused `&opt` keeps the call a call: a grafted callee moves nothing.
    // Counter-factual: the call dropped the break's point, each release ran
    // behind the call alone, and every call that broke stranded both regions.
    let module = compile_to_lir(
        "(begin (def mk (fn () {:type :data :n 1}))
                (def callee (fn (a b &opt _) 0))
                (def lk (fn (a b n)
                  (block (if (= n 1) (break 1) nil)
                         (callee a b))))
                (lk (mk) (mk) 1))",
    );
    let f = named(&module, "lk");
    // `a` and `b` claim the local slots of their index.
    let moved = [0u16, 1];
    let behind: Vec<u16> = tail_call_blocks_of(f)
        .flat_map(|(b, at)| {
            value_releases(b.instrs())
                .into_iter()
                .filter(move |&(i, _)| i > at)
        })
        .map(|(_, slot)| slot)
        .collect();
    let elsewhere: Vec<u16> = released_slots_by_block(f)
        .into_iter()
        .filter(|(exits, _)| !exits)
        .flat_map(|(_, slots)| slots)
        .collect();
    assert!(
        moved.iter().all(|s| behind.contains(s)),
        "the subject's tail call keeps no release of its moved arguments behind \
         it (behind {behind:?})",
    );
    assert!(
        moved.iter().all(|s| elsewhere.contains(s)),
        "a release the tail call keeps behind it took no replica at the break — \
         each call that breaks strands the argument's region \
         (elsewhere {elsewhere:?})",
    );
}
