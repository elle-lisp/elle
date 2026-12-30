// audited: 2026-12-29
// A reset drops the bytes a read took past its line: on a port opened by path, and on a child's stdin.
// docs/io/tty.md
//
// The backend keeps a port's read-ahead, and the stdin worker keeps its own,
// so the reset must reach both. Stdin is the one port a test cannot open by
// path, so its program runs in a child `elle` whose stdin and stdout are the
// slave. The counter-factual for both: a reset that flushes only the kernel's
// queue leaves `cd` with the reader, and the second line reads "cdef".

use super::pty::{Peer, Pty};
use super::with_peer;
use crate::common::ScratchDir;
use std::process::{Command, Stdio};

/// Elle's half. The peer types `ab\ncd` in one write, so the read of `ab`
/// holds `cd`.
const READ_PAST_RESET: &str = r#"(port/set-options p :echo false :canonical false)
    (port/write OUT "ready\n")
    (assert (= "ab" (port/read-line p :timeout 5)))
    (port/tty-reset p)
    (port/write OUT "reset\n")
    (assert (= "ef" (port/read-line p :timeout 5)) "the reset dropped the bytes read past the line")"#;

/// The peer's half of `READ_PAST_RESET`.
fn type_past_reset(mut user: Peer) -> Option<()> {
    user.until_first("ready")?;
    user.type_in("ab\ncd");
    user.until("reset")?;
    user.type_in("ef\n");
    Some(())
}

#[test]
fn tty_reset_drops_the_bytes_a_read_took_past_its_line() {
    let pty = Pty::new();
    let source = format!(
        "(let [p (port/open SLAVE :read-write)] {} :ok)",
        READ_PAST_RESET.replace("OUT", "p")
    );
    let (ran, peer) = with_peer(&pty, &source, type_past_reset);
    assert_eq!(ran, Ok(()));
    assert_eq!(peer, Some(()), "the peer saw both of Elle's words");
}

#[test]
fn tty_reset_on_stdin_drops_the_bytes_the_worker_read_past_its_line() {
    let pty = Pty::new();
    let dir = ScratchDir::new("tty-stdin");
    let program = dir.join("reset.lisp");
    let source = format!(
        "(let [p (port/stdin) out (port/stdout)] {})",
        READ_PAST_RESET.replace("OUT", "out")
    );
    std::fs::write(&program, source).expect("write the program");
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
