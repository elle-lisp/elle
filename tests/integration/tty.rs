// audited: 2026-12-30
// A port on a pseudo-terminal, where the test needs Rust: a port dropped unclosed, and a child `elle` on the slave.
// docs/io/tty.md
//
// Elle opens the slave by path, and a thread at the master plays the user. Each
// step that must happen in order waits for a word Elle writes, so no test
// sleeps. What the language promises of a terminal is in
// tests/lang/port-pty.lisp, and of a port that is none in
// tests/lang/port-tty.lisp.

mod boot {
    include!("tty/boot.rs");
}
mod pty {
    include!("tty/pty.rs");
}
mod readahead {
    include!("tty/readahead.rs");
}
mod stall {
    include!("tty/stall.rs");
}

use crate::common::{eval_in, setup};
use elle::runtime::Runtime;
use elle::Value;
use pty::{Modes, Peer, Pty};

/// Run `source` in the `Runtime` that `boot` answers, with `SLAVE` naming the
/// slave, while `peer` plays the user at the master, and expect it to answer
/// `:ok`. The boot ends before the peer starts, so it costs the peer none of its
/// wait.
fn with_peer_on<T: Send>(
    boot: impl FnOnce() -> Runtime,
    pty: &Pty,
    source: &str,
    peer: impl FnOnce(Peer) -> T + Send,
) -> (Result<(), String>, T) {
    let mut rt = boot();
    let source = source.replace("SLAVE", &pty.slave_literal());
    let at_master = pty.peer();
    std::thread::scope(|s| {
        let user = s.spawn(move || peer(at_master));
        let ran = eval_in(&mut rt, &source, |result| match result {
            Ok(v) if v == Value::keyword("ok") => Ok(()),
            Ok(v) => Err(format!("answered {v:?}, not :ok")),
            Err(e) => Err(e),
        });
        (ran, user.join().expect("the peer thread"))
    })
}

// The port `p` stays open past "changed", because the run reads it once more
// there: a value is freed after its last use, so without that read the drop
// would come before the word. The counter-factual: with no restore in Drop, the
// slave keeps both modes off after the run.
#[test]
fn a_port_dropped_unclosed_puts_the_modes_back() {
    let pty = Pty::new();
    let (ran, open) = with_peer_on(
        setup,
        &pty,
        r#"(let [p (port/open SLAVE :read-write)
                 q (port/open SLAVE :read-write)]
             (port/set-options p :echo false :canonical false)
             (port/write q "changed\n")
             (assert (= "ack" (port/read-line q :timeout 5)))
             (port/tty? p)
             (port/close q)
             :ok)"#,
        |mut user| {
            user.until("changed")?;
            let modes = user.modes();
            user.type_in("ack\n");
            Some(modes)
        },
    );
    assert_eq!(ran, Ok(()));
    assert_eq!(open, Some(Modes::NEITHER), "the open port keeps its change");
    assert_eq!(pty.modes(), Modes::BOTH, "the drop put both modes back");
}
