// audited: 2026-12-29
// A port on a pseudo-terminal: its size, its echo and canonical modes, and the modes put back.
// docs/io/tty.md
//
// Elle opens the slave by path, and a thread at the master plays the user. Each
// step that must happen in order waits for a word Elle writes, so no test
// sleeps. The language suite cannot make a terminal, so its file pins the
// ports that are none (tests/lang/port-tty.lisp).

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

/// Run `source` in `rt` with `SLAVE` naming the slave, and expect it to answer
/// `:ok`.
fn run(rt: &mut Runtime, pty: &Pty, source: &str) -> Result<(), String> {
    let source = source.replace("SLAVE", &pty.slave_literal());
    eval_in(rt, &source, |result| match result {
        Ok(v) if v == Value::keyword("ok") => Ok(()),
        Ok(v) => Err(format!("answered {v:?}, not :ok")),
        Err(e) => Err(e),
    })
}

/// Run `source` while `peer` plays the user at the master.
fn with_peer<T: Send>(
    pty: &Pty,
    source: &str,
    peer: impl FnOnce(Peer) -> T + Send,
) -> (Result<(), String>, T) {
    with_peer_on(setup, pty, source, peer)
}

/// Run as `with_peer` does, in the `Runtime` that `boot` answers. The boot ends
/// before the peer starts, so it costs the peer none of its wait.
fn with_peer_on<T: Send>(
    boot: impl FnOnce() -> Runtime,
    pty: &Pty,
    source: &str,
    peer: impl FnOnce(Peer) -> T + Send,
) -> (Result<(), String>, T) {
    let mut rt = boot();
    let at_master = pty.peer();
    std::thread::scope(|s| {
        let user = s.spawn(move || peer(at_master));
        let ran = run(&mut rt, pty, source);
        (ran, user.join().expect("the peer thread"))
    })
}

#[test]
fn a_pty_slave_is_a_terminal_of_the_size_its_master_set() {
    let pty = Pty::new();
    pty.set_size(24, 80, 640, 480);
    let ran = run(
        &mut setup(),
        &pty,
        r#"(let [p (port/open SLAVE :read-write)]
             (assert (port/tty? p) "a pty slave is a terminal")
             (assert (= {:rows 24 :cols 80 :x-pixels 640 :y-pixels 480} (port/tty-size p))
                     "the size is the one the master set")
             (port/close p)
             :ok)"#,
    );
    assert_eq!(ran, Ok(()));
}

// The peer types a line and a byte with no newline in one write. Canonical mode
// answers the line alone, so the byte waits in the kernel. The counter-factual:
// a change that kept the modes answers no byte, and one made with TCSAFLUSH
// throws the byte away; either way the second read times out. The peer reads
// to Elle's last word, as a screen shows all output (tty/stall.rs).
#[test]
fn canonical_off_hands_a_read_the_byte_after_the_line() {
    let pty = Pty::new();
    let (ran, peer) = with_peer(
        &pty,
        r#"(let [p (port/open SLAVE :read-write)]
             (port/write p "ready\n")
             (assert (= "line" (port/read-line p :timeout 5)) "canonical input answers a line")
             (port/set-options p :canonical false)
             (assert (= "x" (port/read p 8 :timeout 5)) "the byte with no newline is input now")
             (port/write p "done\n")
             :ok)"#,
        |mut user| {
            user.until("ready")?;
            user.type_in("line\nx");
            user.until("done").map(|_| ())
        },
    );
    assert_eq!(ran, Ok(()));
    assert_eq!(peer, Some(()), "the peer saw Elle's word");
}

/// What the screen shows between Elle's two words, with `change` run first.
fn screen_while_typing(change: &str) -> String {
    let pty = Pty::new();
    let source = r#"(let [p (port/open SLAVE :read-write)]
                      CHANGE
                      (port/write p "ready\n")
                      (assert (= "typed" (port/read-line p :timeout 5)) "the line typed")
                      (port/write p "done\n")
                      :ok)"#
        .replace("CHANGE", change);
    let (ran, shown) = with_peer(&pty, &source, |mut user| {
        user.until("ready")?;
        user.type_in("typed\n");
        user.until("done")
    });
    assert_eq!(ran, Ok(()));
    shown.expect("the peer saw both of Elle's words")
}

#[test]
fn echo_off_shows_nothing_of_what_is_typed() {
    assert!(
        screen_while_typing("nil").contains("typed"),
        "a terminal echoes by default, so the harness sees an echo"
    );
    assert!(
        !screen_while_typing("(port/set-options p :echo false)").contains("typed"),
        "with echo off, the screen shows nothing typed"
    );
}

// The peer types a line and "stale" in one write, so "stale" waits in the
// kernel when the reset runs. The counter-factual: a reset made with TCSADRAIN
// keeps it, and the next line reads "stalefresh".
#[test]
fn tty_reset_puts_the_modes_back_and_drops_unread_input() {
    let pty = Pty::new();
    assert_eq!(
        pty.modes(),
        Modes::BOTH,
        "a fresh pty echoes and edits lines"
    );
    let (ran, modes) = with_peer(
        &pty,
        r#"(let [p (port/open SLAVE :read-write)]
             (port/write p "ready\n")
             (assert (= "line" (port/read-line p :timeout 5)))
             (port/set-options p :echo false :canonical false)
             (port/tty-reset p)
             (port/write p "reset\n")
             (assert (= "fresh" (port/read-line p :timeout 5)) "the reset dropped the stale input")
             (assert (nil? (port/tty-reset p)) "a second reset has nothing to put back")
             :ok)"#,
        |mut user| {
            user.until("ready")?;
            user.type_in("line\nstale");
            user.until("reset")?;
            let modes = user.modes();
            user.type_in("fresh\n");
            Some(modes)
        },
    );
    assert_eq!(ran, Ok(()));
    assert_eq!(modes, Some(Modes::BOTH), "the reset put both modes back");
}

/// The slave's modes as the peer saw them, and once the run is over.
struct Seen {
    /// After Elle writes "changed", and after it writes "after".
    during: Option<(Modes, Modes)>,
    at_end: Modes,
}

/// The modes around `end`, which runs on the changed port `p` between Elle's
/// two words.
fn modes_around(end: &str) -> Seen {
    let pty = Pty::new();
    let source = r#"(let [p (port/open SLAVE :read-write)
                          q (port/open SLAVE :read-write)]
                      (port/set-options p :echo false :canonical false)
                      (port/write q "changed\n")
                      (assert (= "ack" (port/read-line q :timeout 5)))
                      END
                      (port/write q "after\n")
                      (assert (= "ack" (port/read-line q :timeout 5)))
                      (port/tty? p)
                      (port/close q)
                      :ok)"#
        .replace("END", end);
    let (ran, seen) = with_peer(&pty, &source, |mut user| {
        user.until("changed")?;
        let changed = user.modes();
        user.type_in("ack\n");
        user.until("after")?;
        let after = user.modes();
        user.type_in("ack\n");
        Some((changed, after))
    });
    assert_eq!(ran, Ok(()));
    Seen {
        during: seen,
        at_end: pty.modes(),
    }
}

#[test]
fn close_puts_the_modes_back() {
    let seen = modes_around("(port/close p)");
    assert_eq!(seen.during, Some((Modes::NEITHER, Modes::BOTH)));
}

// The port `p` stays open past "after", because the run reads it once more
// there: a value is freed after its last use, so without that read the drop
// would come before "changed". The counter-factual: with no restore in Drop,
// the slave keeps both modes off after the run.
#[test]
fn a_port_dropped_unclosed_puts_the_modes_back() {
    let seen = modes_around("nil");
    assert_eq!(
        seen.during,
        Some((Modes::NEITHER, Modes::NEITHER)),
        "the open port keeps its change"
    );
    assert_eq!(seen.at_end, Modes::BOTH, "the drop put both modes back");
}

// The query a program sends to learn what the terminal draws. A terminal that
// does not answer leaves the read waiting, and the port's own :timeout ends it.
#[test]
fn a_query_unanswered_ends_at_the_ports_timeout() {
    let pty = Pty::new();
    let (ran, peer) = with_peer(
        &pty,
        r#"(let [p (port/open SLAVE :read-write)]
             (port/set-options p :echo false :canonical false :timeout 0.3)
             (port/write p "\x1b[c")
             (let [[ok? err] (protect (port/read p 64))]
               (assert (not ok?) "a terminal that does not answer")
               (assert (= (get err :error) :timeout) "ends the read at the port's timeout"))
             (port/write p "\x1b[c")
             (assert (= "\x1b[?62;4c" (port/read p 64 :timeout 5)) "the answer arrives as input")
             :ok)"#,
        |mut user| {
            user.until("\x1b[c")?;
            user.until("\x1b[c")?;
            user.type_in("\x1b[?62;4c");
            Some(())
        },
    );
    assert_eq!(ran, Ok(()));
    assert_eq!(peer, Some(()));
}
