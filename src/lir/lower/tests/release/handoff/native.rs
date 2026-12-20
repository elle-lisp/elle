// audited: 2026-12-20
//! The offers a call makes a native: a `Sends` native receives one at each position it lists, and no other native receives any.
//!
//! docs/impl/region/handoff.md
//! docs/impl/send/detach.md
//!
//! The counter-factual is the lowerer that offers a constant callee nothing:
//! every send then copies, because no native learns that the frame gave up
//! its reference.

use super::*;

/// The positions of every offer the non-tail calls in `func` make.
fn offered_positions(func: &LirOwned) -> Vec<usize> {
    offers_in(func).into_iter().map(|(p, _)| p).collect()
}

#[test]
fn a_sends_native_is_offered_its_listed_position() {
    // `chan/send` lists the message, its position 1. `t` is read nowhere after
    // the send, so the call is where its region is released.
    let module = compile_to_lir(
        "(begin (def w (fn (c xs) (let [t (xs 0)] (begin (chan/send c t) 0)))) \
         (w nil [1]))",
    );
    let w = named(&module, "w");
    assert_eq!(
        offered_positions(w),
        vec![1],
        "the message is not offered (offers={:?})",
        offers_in(w)
    );
}

#[test]
fn a_sends_native_is_offered_only_its_listed_positions() {
    // `t` is the sender here, position 0, which `chan/send` does not list: a
    // native that keeps no reference to the channel half cannot take it.
    let module = compile_to_lir(
        "(begin (def w (fn (xs) (let [t (xs 0)] (begin (chan/send t 1) 0)))) \
         (w [nil]))",
    );
    let w = named(&module, "w");
    assert!(
        offers_in(w).is_empty(),
        "an unlisted position was offered (offers={:?})",
        offers_in(w)
    );
}

#[test]
fn a_spawn_is_offered_its_closure() {
    let module = compile_to_lir(
        "(begin (def mk (fn () (fn () 0))) \
         (def w (fn () (let [f (mk)] (begin (sys/spawn f) 0)))) \
         (w))",
    );
    let w = named(&module, "w");
    assert_eq!(
        offered_positions(w),
        vec![0],
        "the spawn's closure is not offered (offers={:?})",
        offers_in(w)
    );
}

#[test]
fn a_message_read_after_the_send_is_not_offered() {
    let module = compile_to_lir(
        "(begin (def w (fn (c xs) (let [t (xs 0)] (begin (chan/send c t) (length t))))) \
         (w nil [1]))",
    );
    let w = named(&module, "w");
    assert!(
        offers_in(w).is_empty(),
        "a message the frame reads after the send was offered (offers={:?})",
        offers_in(w)
    );
}
