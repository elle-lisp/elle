// audited: 2026-11-30
//! What one activation's dues record owes, and the surplus a repeated deferral hands back.
//!
//! docs/impl/region/owner.md

use super::*;

/// The ledger never dereferences a region — it only records and compares ids —
/// so any distinct real id serves. The trap: `RuntimeRegion::new` refuses the
/// reserved low ids, so a test id must start above them.
fn region(id: u32) -> RuntimeRegion {
    RuntimeRegion::new(id).expect("test region ids are above the reserved range")
}

#[test]
fn a_repeated_deferral_answers_its_surplus() {
    // Each tail call that defers a region strands a reference of its own: a
    // callee read through a cell is counted on every trip. The record keeps one
    // entry, which holds the region until the activation ends, and hands every
    // repeat back for the caller to release now.
    // Counter-factual: a record that swallows the repeat keeps one release for
    // three references, and the closure outlives the program.
    let mut dues = ActivationDues::default();
    assert_eq!(dues.defer(region(7)), None, "the first deferral is owed");
    assert_eq!(dues.defer(region(7)), Some(region(7)));
    assert_eq!(dues.defer(region(7)), Some(region(7)));
    assert_eq!(
        dues.deferred,
        vec![region(7)],
        "one entry stays owed, however many tail calls named the region",
    );
}

#[test]
fn distinct_deferrals_are_each_owed() {
    // A single tail call can strand both channels — a merged closure-cycle
    // arena and the callee closure's own region — and each names a reference
    // the frame separately owns.
    let mut dues = ActivationDues::default();
    assert_eq!(dues.defer(region(3)), None);
    assert_eq!(dues.defer(region(4)), None);
    assert_eq!(dues.deferred, vec![region(3), region(4)]);
}

#[test]
fn the_abandoned_take_leaves_the_node_standing() {
    // An abandoned exit runs the deferred set and nothing else: the node rides
    // out to the caller that may still park the frame.
    let mut dues = ActivationDues::with_owner_node(region(9));
    assert_eq!(dues.defer(region(2)), None);
    assert_eq!(dues.take_deferred(), vec![region(2)]);
    assert_eq!(
        dues.owner_node,
        Some(region(9)),
        "the node is not the abandoned walk's to release",
    );
    assert!(
        dues.take_deferred().is_empty(),
        "a second take finds nothing — the release ran once",
    );
}

#[test]
fn an_activation_that_neither_adopted_nor_tail_called_owes_nothing() {
    assert!(ActivationDues::default().is_empty());
    assert!(!ActivationDues::with_owner_node(region(5)).is_empty());
    let mut deferred_only = ActivationDues::default();
    assert_eq!(deferred_only.defer(region(6)), None);
    assert!(!deferred_only.is_empty());
}
