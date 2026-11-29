// audited: 2026-11-29
//! What a seal settles after the copy: cycles through a store, a set's order, the object limit, and a refusal.
//!
//! docs/impl/send/walk.md
//! docs/impl/send/plan.md

use super::seal::*;
use super::*;
use crate::image::seal;
use crate::runtime::Runtime;
use crate::value::build;
use crate::value::heap::TableKey;

/// Evaluate `source` in a fresh runtime, answering the runtime and the value.
fn evaluated(source: &str) -> (Runtime, Value) {
    let mut rt = Runtime::new();
    let value = {
        let (vm, symbols, cctx) = rt.parts();
        crate::pipeline::eval_all(source, symbols, vm, cctx, "<seal-settle>").expect("eval")
    };
    (rt, value)
}

/// Seal `v`, a value on `rt`'s heap, under the move policy.
fn moved(rt: &mut Runtime, v: Value) -> Value {
    let (heap, symbols) = rt.heap_and_symbols();
    seal(heap, symbols, v, MOVE)
        .expect("the move policy refused")
        .root
}

/// What a closure holds in its first env slot, read through a capture cell
/// when the compiler put one between.
fn captured(f: Value) -> Value {
    let slot = f.as_closure().expect("a closure").env.as_slice()[0];
    slot.capture_cell_get().unwrap_or(slot)
}

/// Where a store holds its one element, read from the store's copy.
type Inside = fn(Value) -> Value;

// A closure stored in the store it captures arrives as that cycle: the copy
// of the closure names the copy of the store. Without the reservation the
// walk re-enters the store from the closure and names a second copy.
#[test]
fn a_store_that_holds_a_closure_over_itself_seals_to_one_store() {
    let cases: [(&str, Inside); 4] = [
        ("(let [a @[]] (push a (fn [] a)) a)", |c| {
            c.array_mut_read().expect("an @array")[0]
        }),
        ("(let [s @||] (add s (fn [] s)) s)", |c| {
            *c.set_mut_read()
                .expect("an @set")
                .iter()
                .next()
                .expect("a member")
        }),
        ("(let [m @{}] (put m :f (fn [] m)) m)", |c| {
            c.struct_mut_read()
                .expect("an @struct")
                .get(&TableKey::keyword("f"))
                .expect("an entry")
        }),
        ("(let [b (box nil)] (rebox b (fn [] b)) b)", |c| {
            c.lbox_get().expect("a box")
        }),
    ];
    for (source, inside) in cases {
        let (mut rt, store) = evaluated(source);
        let copy = moved(&mut rt, store);
        let f = inside(copy);
        assert_eq!(
            captured(f).payload,
            copy.payload,
            "{source}: the closure names a second copy of its store"
        );
    }
}

// The walk copies `b` first, as the array's first element, so the set's copy
// of `a` lands after it, at a higher address. A closure ranks by address, so
// the copied set is out of order until the finish pass sorts it again.
#[test]
fn a_set_of_closures_is_sorted_again_after_a_move() {
    let (mut rt, set) = evaluated("(let [f (fn [] 1) g (fn [] 2)] |f g|)");
    let members = set.as_set().expect("a set").to_vec();
    let b = members[1];
    let root = {
        let (heap, _) = rt.heap_and_symbols();
        let region = heap.new_runtime_region();
        build::array(heap, [b, set], region)
    };
    let copy = elements(moved(&mut rt, root));
    let got = copy[1].as_set().expect("the copy is a set").to_vec();
    assert!(got[0] < got[1], "the copied set is out of order");
    assert!(
        got.iter().any(|m| m.payload == copy[0].payload),
        "the copied set does not hold the copied b"
    );
}

// The scratch region is part of the sender's heap, so an object limit below
// the graph's size would refuse an allocation in the middle of the copy. The
// seal lifts the limit for its own run and puts it back.
#[test]
fn a_seal_under_an_object_limit_succeeds_and_keeps_the_limit() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let words: Vec<Value> = ["one", "two", "three"]
        .iter()
        .map(|w| build::string(&mut heap, w, region))
        .collect();
    let root = build::list(&mut heap, words, region);
    let limit = heap.len();
    heap.set_object_limit(Some(limit));
    for policy in [BOOT, MOVE] {
        let copy = admits(&mut heap, root, policy);
        assert_eq!(copy, root, "the {} copy differs", word(policy));
        assert_eq!(heap.object_limit(), Some(limit), "the limit moved");
        assert_eq!(heap.take_alloc_error(), None, "the seal hit the limit");
    }
}

// A refused seal frees its scratch region, so the heap holds the regions and
// objects it held before. The refusal comes last, after a store was reserved
// and filled and another reserved for the finish pass.
#[test]
fn a_refused_seal_leaves_the_heap_as_it_was() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let text = build::string(&mut heap, "kept", region);
    let array = build::array_mut(&mut heap, [Value::int(1), text], region);
    let table = build::struct_mut_from(&mut heap, [(TableKey::keyword("k"), text)].into(), region);
    let pointer = build::managed_pointer(&mut heap, 0x2000, region);
    let root = build::array(&mut heap, [array, table, pointer], region);
    let (regions, objects) = (heap.active_region_count(), heap.len());
    for policy in [OPT_IN, MOVE, BYTES] {
        refuses(&mut heap, root, policy, "ManagedPointer");
        assert_eq!(
            heap.active_region_count(),
            regions,
            "{} left a region",
            word(policy)
        );
        assert_eq!(heap.len(), objects, "{} left objects", word(policy));
    }
}

// A set or struct whose order reads an address keeps the copy's order for an
// image of boot or an environment, and bytes refuse it: an image's pages land
// at new offsets. A set of strings orders by content, so bytes take it.
#[test]
fn bytes_refuse_an_order_that_reads_an_address() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let a = closure(&mut heap, region, named("a"), &[]);
    let b = closure(&mut heap, region, named("b"), &[]);
    let set = build::set(&mut heap, [a, b].into(), region);
    let keyed = build::struct_from(
        &mut heap,
        [(TableKey::Heap(a), Value::int(1))].into(),
        region,
    );
    let words = [
        build::string(&mut heap, "x", region),
        build::string(&mut heap, "y", region),
    ];
    let strings = build::set(&mut heap, words.into(), region);
    let names = |s: Value| -> Vec<Option<String>> {
        s.as_set()
            .expect("a set")
            .iter()
            .map(|m| {
                m.as_closure()
                    .and_then(|c| c.template.name().map(str::to_owned))
            })
            .collect()
    };
    for policy in [BOOT, ENV, OPT_IN] {
        let copy = admits(&mut heap, set, policy);
        assert_eq!(
            names(copy),
            names(set),
            "{} reordered the set",
            word(policy)
        );
    }
    refuses(&mut heap, set, BYTES, "set");
    refuses(&mut heap, keyed, BYTES, "struct");
    assert_eq!(admits(&mut heap, strings, BYTES), strings);
}
