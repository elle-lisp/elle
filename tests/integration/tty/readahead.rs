// audited: 2026-12-30
// A reset on stdin drops the bytes the stdin worker read past its line.
// docs/io/tty.md
//
// The stdin worker keeps a read-ahead of its own, apart from the one the backend
// keeps for a port opened by path (tests/lang/port-pty.lisp). Stdin is the one
// port a test cannot open by path, so the program runs in a child `elle` whose
// stdin and stdout are the slave. The counter-factual: a reset that flushes only
// the kernel's queue leaves `cd` with the worker, and the second line reads
// "cdef".

use super::pty::{Peer, Pty};
use crate::common::ScratchDir;
use std::process::{Command, Stdio};

/// Elle's half. The peer types `ab\ncd` in one write, so the read of `ab`
/// holds `cd`.
const READ_PAST_RESET: &str = r#"(let [p (port/stdin) out (port/stdout)]
    (port/set-options p :echo false :canonical false)
    (port/write out "ready\n")
    (assert (= "ab" (port/read-line p :timeout 5)))
    (port/tty-reset p)
    (port/write out "reset\n")
    (assert (= "ef" (port/read-line p :timeout 5)) "the reset dropped the bytes read past the line"))"#;

/// The peer's half of `READ_PAST_RESET`.
fn type_past_reset(mut user: Peer) -> Option<()> {
    user.until_first("ready")?;
    user.type_in("ab\ncd");
    user.until("reset")?;
    user.type_in("ef\n");
    Some(())
}

#[test]
fn tty_reset_on_stdin_drops_the_bytes_the_worker_read_past_its_line() {
    let pty = Pty::new();
    let dir = ScratchDir::new("tty-stdin");
    let program = dir.join("reset.lisp");
    std::fs::write(&program, READ_PAST_RESET).expect("write the program");
    let mut child = Command::new(env!("CARGO_BIN_EXE_elle"))
        .arg(&program)
        .stdin(pty.slave_stdio())
        .stdout(pty.slave_stdio())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn elle");
    // A peer that typed both lines gave the child all its input, so the child
    // ends. A peer that gave up leaves it waiting on stdin.
    let peer = type_past_reset(pty.peer());
    if peer.is_none() {
        let _ = child.kill();
    }
    let out = child.wait_with_output().expect("reap the child");
    assert_eq!(peer, Some(()), "the peer saw both of Elle's words");
    assert!(
        out.status.success(),
        "the child failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
