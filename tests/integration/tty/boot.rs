// audited: 2026-12-29
// The peer starts once Elle has booted, so a slow boot takes nothing from the peer's wait.
// tests/integration/overview.md
//
// The trap: a peer that gives up types nothing, so the test reports a timeout
// of Elle's read and never names the boot. The flag shows the order itself, so
// no assertion here depends on how long a boot takes. The counter-factual: a
// peer thread started before the boot reads the flag unset.

use super::pty::Pty;
use super::with_peer_on;
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn the_peer_starts_once_elle_has_booted() {
    let booted = AtomicBool::new(false);
    let boot = || {
        let rt = crate::common::setup();
        booted.store(true, Ordering::SeqCst);
        rt
    };
    let (ran, saw_boot) = with_peer_on(boot, &Pty::new(), ":ok", |_| booted.load(Ordering::SeqCst));
    assert_eq!(ran, Ok(()));
    assert!(saw_boot, "the peer started before Elle booted");
}
