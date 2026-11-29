// audited: 2026-11-29
//! A carried channel half in a parcel: it delivers after the attach, arrives once, and goes with a parcel nobody attaches.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/walk.md

use super::*;
use crate::primitives::chan::{clone_receiver, clone_sender, ChanSender, SendableValue};
use crate::runtime::Runtime;
use crossbeam_channel::TryRecvError;

/// Evaluate `source` in `rt`.
fn eval(rt: &mut Runtime, source: &str) -> Value {
    let (vm, symbols, cctx) = rt.parts();
    crate::pipeline::eval_all(source, symbols, vm, cctx, "<parcel-carried>").expect("eval")
}

/// A fresh channel's two halves, made in `rt`.
fn halves(rt: &mut Runtime) -> (Value, Value) {
    let pair = eval(rt, "(chan)");
    let both = pair.as_array().expect("chan answers an array").to_vec();
    (both[0], both[1])
}

/// Seal `root`, a value of `rt`, into a parcel.
fn moved(rt: &mut Runtime, root: Value) -> Parcel {
    let (heap, memo) = rt.heap_and_symbols();
    parcel_of(heap, memo, root)
}

// The visited map keys the source object, so two references to one sender
// attach as one. The sender the receiver builds feeds the channel the sender
// made.
#[test]
fn a_carried_sender_delivers_after_the_attach() {
    let mut rt = Runtime::new();
    let (tx, rx) = halves(&mut rt);
    let root = {
        let heap = rt.heap();
        let region = heap.new_runtime_region();
        build::array(heap, [tx, tx], region)
    };
    let parcel = moved(&mut rt, root);
    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    let both = got.root.as_array().expect("the root is an array").to_vec();
    assert_eq!(
        both[0].payload, both[1].payload,
        "one sender attached as two"
    );
    assert_eq!(both[0].external_type_name(), Some("chan/sender"));
    assert_eq!(dst.owning_region_of(both[0]), got.region);

    let (sender, _) = clone_sender(&both[0]).expect("the attached sender is open");
    sender
        .try_send(SendableValue::new(Value::int(7)))
        .expect("the attached sender sends");
    let (receiver, _) = clone_receiver(&rx).expect("the receiver is open");
    assert!(receiver.try_recv().is_ok(), "the message did not arrive");
    drop(sender);
    dst.decref_region_if_present(region_of(&got));
}

// The parcel holds a clone of the crossbeam sender. Once the source's own half
// is closed, that clone alone keeps the channel connected, and the parcel's
// drop is what lets it go.
#[test]
fn a_parcel_dropped_unattached_disconnects_its_sender() {
    let mut rt = Runtime::new();
    let (tx, rx) = halves(&mut rt);
    let parcel = moved(&mut rt, tx);
    let own = tx.as_external::<ChanSender>().expect("a sender");
    own.0.borrow_mut().take();
    let (receiver, _) = clone_receiver(&rx).expect("the receiver is open");
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
    drop(parcel);
    assert!(
        matches!(receiver.try_recv(), Err(TryRecvError::Disconnected)),
        "the dropped parcel still holds its sender"
    );
}

// An external ranks by its handle, which the receiver builds, so a sorted
// container over one has no order the seal could keep. Each refusal names the
// container.
#[test]
fn a_sorted_container_of_senders_refuses_the_seal_by_name() {
    let cases = [
        (
            "(let [a (chan) b (chan)] |(get a 0) (get b 0)|)",
            "a set whose",
        ),
        (
            "(let [a (chan) b (chan) s @||] (add s (get a 0)) (add s (get b 0)) s)",
            "a @set whose",
        ),
        ("(let [a (chan)] {(get a 0) 1})", "a struct whose"),
    ];
    for (source, what) in cases {
        let mut rt = Runtime::new();
        let root = eval(&mut rt, source);
        let (heap, memo) = rt.heap_and_symbols();
        match Parcel::seal(heap, memo, root) {
            Err(ImageError::Unsupported(text)) => assert!(
                text.contains(what) && text.contains("carried slot"),
                "{source}: the refusal does not name the container: {text}"
            ),
            Err(e) => panic!("{source}: the seal failed otherwise: {e}"),
            Ok(_) => panic!("{source}: the seal took a sorted container of senders"),
        }
    }
}
