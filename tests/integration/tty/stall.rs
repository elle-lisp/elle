// audited: 2026-12-29
// A terminal that stops reading its output: a change and a restore still return.
// docs/io/tty.md
//
// The peer types a line with echo on, so the echo waits in the terminal's
// output for a reader, and then the peer reads nothing more. The program runs
// in a child `elle` on the slave, so a call that waits is killed at a deadline
// and fails here instead of hanging the suite. The counter-factual is a change
// made with TCSADRAIN, or a restore made with TCSAFLUSH: on macOS each waits
// for that echo. A Linux pty never holds output back, so only macOS can fail.

use super::pty::Pty;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// How long the child may run once the peer has typed.
const CHILD_LIMIT: Duration = Duration::from_secs(10);

/// The child's output once it exits, or once it is killed at `limit`.
fn exit_within(child: Child, limit: Duration) -> Result<Output, Output> {
    let pid = child.id() as libc::pid_t;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(child.wait_with_output().expect("reap the child")));
    match rx.recv_timeout(limit) {
        Ok(out) => Ok(out),
        Err(_) => {
            // SAFETY: the child is not reaped until the watcher's wait returns.
            unsafe { libc::kill(pid, libc::SIGKILL) };
            Err(rx.recv().expect("the watcher reaps the killed child"))
        }
    }
}

#[test]
fn a_terminal_that_reads_no_output_never_holds_a_change_or_a_restore() {
    let pty = Pty::new();
    let dir = crate::common::ScratchDir::new("tty-stall");
    let program = dir.join("stall.lisp");
    std::fs::write(
        &program,
        r#"(let [p (port/stdin) out (port/stdout)]
             (port/write out "ready\n")
             (assert (= "typed" (port/read-line p :timeout 5)) "the line typed")
             (port/set-options p :canonical false)
             (port/tty-reset p)
             (port/set-options p :echo false)
             (port/close p))"#,
    )
    .expect("write the program");
    let child = Command::new(env!("CARGO_BIN_EXE_elle"))
        .arg(&program)
        .stdin(pty.slave_stdio())
        .stdout(pty.slave_stdio())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn elle");
    let mut user = pty.peer();
    let typed = user.until_first("ready").map(|_| user.type_in("typed\n"));
    let out = exit_within(child, CHILD_LIMIT);
    assert_eq!(typed, Some(()), "the peer saw Elle's word");
    match out {
        Ok(out) => assert!(
            out.status.success(),
            "the child failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ),
        Err(_) => panic!("a change or a restore waited on output the terminal never read"),
    }
}
