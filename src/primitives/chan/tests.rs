// audited: 2026-12-12
//! A receive that meets a heap message of another store panics in a debug build, which finds a route that skips the walk.
//!
//! docs/impl/send/channels.md

use super::*;
use crate::image::Parcel;
use crate::runtime::Runtime;
use crate::symbol::SymbolTable;

/// Evaluate `source` in `rt`.
fn eval(rt: &mut Runtime, source: &str) -> Value {
    let (vm, symbols, cctx) = rt.parts();
    crate::pipeline::eval_all(source, symbols, vm, cctx, "<chan-tests>").expect("eval")
}

/// The words a caught panic carries.
fn panic_text(panic: Box<dyn std::any::Any + Send>) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

// Every route to another thread runs the walk, so the message here is built by
// hand: a heap string of `home`, put straight into the buffer of a channel
// whose receiver has moved to `away`. The counter-factual is a receive with no
// assertion, which answers the string and leaves `away` reading pages `home`
// owns, with no count on them.
#[test]
#[cfg(debug_assertions)]
fn a_receive_panics_on_a_heap_message_of_another_store() {
    let mut home = Runtime::new();
    let mut away = Runtime::new();
    let pair = eval(&mut home, "(chan)");
    let halves = pair.as_array().expect("chan answers an array").to_vec();
    let word = eval(&mut home, "(string \"a far message\" 1)");
    let parcel = {
        let (heap, memo) = home.heap_and_symbols();
        Parcel::seal(heap, memo, halves[1]).expect("a receiver crosses")
    };
    let rx = parcel
        .attach(away.heap(), &mut SymbolTable::new())
        .expect("the receiver attaches")
        .root;
    let (sender, _) = clone_sender(&halves[0]).expect("the sender is open");
    sender
        .try_send(Message::Value(word))
        .expect("the buffer takes the message");

    let recv = eval(&mut away, "(fn [r] (chan/recv r))");
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (vm, _, _) = away.parts();
        vm.call_closure(recv, &[rx])
    }));
    let text = match caught {
        Err(panic) => panic_text(panic),
        Ok(got) => panic!("the receive answered a message of another store: {got:?}"),
    };
    assert!(
        text.contains("another store"),
        "the panic does not say whose message it met: {text}"
    );
    // The receive panicked inside a call, so `away` stands mid-call and its
    // teardown would read that state.
    std::mem::forget(away);
}
