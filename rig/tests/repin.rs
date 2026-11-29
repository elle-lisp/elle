// audited: 2026-11-29
// `elle-rig test --repin` moves the rows of the run's build to what it read, adopts what had none in order, and refuses a regression.
// docs/ratchet.md
// docs/test-cli.md
//
// The counter-factual: a pin moved by hand is how a pin stays loose, and a
// build that never had rows had no way to join the ratchet but a hand-written
// ledger. Each test writes its rows for the key this rig answers.

mod common;

use common::ratchet::*;
use common::stderr;

#[test]
fn repin_moves_a_stale_pin_and_keeps_the_comment_above_it() {
    // Moving a pin by hand is how a pin stays loose. The tool moves the token
    // and nothing else, so the comment survives.
    let b = Bench::new(
        "loose",
        &[
            "# the answer, pinned the day it was accepted".to_string(),
            own("[\"answer\" :count 43"),
        ],
        PRODUCER,
    );
    let out = b.run(&["--repin"]);
    let err = stderr(&out);
    assert!(
        err.contains("repin") && err.contains("answer") && err.contains("42"),
        "the tool prints the row it moved:\n{err}"
    );
    let text = b.ledger();
    assert!(
        text.contains(&own("[\"answer\" :count 42")),
        "the pin took the new reading, got:\n{text}"
    );
    assert!(
        text.contains("# the answer, pinned the day it was accepted\n"),
        "and the comment above the row survived, got:\n{text}"
    );
    let again = b.run(&[]);
    assert!(
        again.status.success(),
        "a run against the moved ledger gates green:\n{}",
        stderr(&again)
    );
}

#[test]
fn repin_adopts_an_unledgered_reading_as_a_row() {
    let b = Bench::new(
        "adopt",
        &[own("[\"answer\" :count 42")],
        "(def r ((import \"std/ratchet\")))\n\
         (r:read \"answer\" :count 42)\n\
         (r:read \"extra\" :count 7)\n",
    );
    let out = b.run(&["--repin"]);
    assert!(
        stderr(&out).contains("extra"),
        "the tool prints the row it adopted:\n{}",
        stderr(&out)
    );
    let text = b.ledger();
    assert!(
        text.ends_with(&format!("{}\n", adopted("[\"extra\" :count 7"))),
        "the reading is a row of this build after the last one, got:\n{text}"
    );
    let again = b.run(&[]);
    assert!(
        again.status.success(),
        "and the adopted row judges the next run green:\n{}",
        stderr(&again)
    );
}

#[test]
fn repin_adopts_a_growth_reading_as_a_growth_floor() {
    // The instrument's own live-growth reading carries its class and its
    // floor, so the adopted row is a floor and not a pin at 1.0.
    let b = Bench::new(
        "floor",
        &[own("[\"dropped\" :objects 0")],
        "(def r ((import \"std/ratchet\")))\n\
         (r:delta \"dropped\" (fn [] {:x 1}) :on [r:objects] :n 50)\n",
    );
    b.run(&["--repin"]);
    let text = b.ledger();
    assert!(
        text.contains(&adopted(
            "[\"objects gauge (live-growth)\" :objects :floor 0.5 :class :growth"
        )),
        "the discriminator is adopted as a growth floor, got:\n{text}"
    );
    let again = b.run(&[]);
    assert!(
        again.status.success(),
        "and the next run gates green:\n{}",
        stderr(&again)
    );
}

#[test]
fn repin_refuses_a_regression_and_leaves_the_ledger_alone() {
    let b = Bench::new("refuse", &[own("[\"answer\" :count 41")], PRODUCER);
    let before = b.ledger();
    let out = b.run(&["--repin"]);
    assert!(
        !out.status.success(),
        "the regression still gates:\n{}",
        stderr(&out)
    );
    let err = stderr(&out);
    assert!(
        err.contains("refuse") && err.contains("answer"),
        "the tool says which row it refused to move:\n{err}"
    );
    assert_eq!(
        b.ledger(),
        before,
        "and the ledger is byte for byte what it was"
    );
}

#[test]
fn repin_on_a_build_with_no_rows_adopts_every_reading() {
    // How a build joins the ratchet: its first --repin writes a row of its
    // own for every reading, and another build's row is left as it was.
    let b = Bench::new("join", &[foreign("[\"answer\" :count 41")], PRODUCER);
    let out = b.run(&["--repin"]);
    assert!(
        out.status.success(),
        "a build with no rows gates nothing:\n{}",
        stderr(&out)
    );
    let text = b.ledger();
    assert!(
        text.contains(&adopted("[\"answer\" :count 42")),
        "the reading is adopted as a row of this build, got:\n{text}"
    );
    assert!(
        text.contains(&foreign("[\"answer\" :count 41")),
        "and the other build's row is untouched, got:\n{text}"
    );
    let again = b.run(&[]);
    assert!(
        again.status.success(),
        "the next run judges the adopted rows green:\n{}",
        stderr(&again)
    );
    assert!(
        b.rows().contains(":verdict \"ok\""),
        "against this build's rows:\n{}",
        b.rows()
    );
}

/// A producer that reads `apple`, `banana` and `cherry`.
const FRUIT: &str = "(def r ((import \"std/ratchet\")))\n\
                     (r:read \"apple\" :count 1)\n\
                     (r:read \"banana\" :count 2)\n\
                     (r:read \"cherry\" :count 3)\n";

#[test]
fn repin_adopts_a_row_in_order_among_the_rows_of_its_file() {
    // The counter-factual: an adopted row went after the file's last row, so
    // two branches that each adopted one wrote the same line and conflicted.
    let b = Bench::new(
        "order",
        &[own("[\"apple\" :count 1"), own("[\"cherry\" :count 3")],
        FRUIT,
    );
    let out = b.run(&["--repin"]);
    let want = format!(
        "{}\n{}\n{}\n",
        own("[\"apple\" :count 1"),
        adopted("[\"banana\" :count 2"),
        own("[\"cherry\" :count 3")
    );
    let text = b.ledger();
    assert!(
        text.contains(&want),
        "the row sits between the rows it sorts between, got:\n{text}\n{}",
        stderr(&out)
    );
    assert!(b.run(&[]).status.success(), "and the next run gates green");
}

#[test]
fn repin_adopts_a_row_that_sorts_first_above_the_first_rows_comment() {
    // The comment above a row belongs to that row, so the first row keeps it.
    let b = Bench::new(
        "first",
        &[
            "# why banana is pinned".to_string(),
            own("[\"banana\" :count 2"),
            own("[\"cherry\" :count 3"),
        ],
        FRUIT,
    );
    let out = b.run(&["--repin"]);
    let want = format!(
        "(producer \"producer.lisp\")\n{}\n# why banana is pinned\n{}\n",
        adopted("[\"apple\" :count 1"),
        own("[\"banana\" :count 2")
    );
    let text = b.ledger();
    assert!(
        text.contains(&want),
        "the row opens the rows, above the first row's comment, got:\n{text}\n{}",
        stderr(&out)
    );
    assert!(b.run(&[]).status.success(), "and the next run gates green");
}

#[test]
fn repin_adopts_a_reading_into_the_file_of_its_axis() {
    // The trap: a producer's rows of two axes span two files, and the file
    // that sorts last holds the other axis. Appending to the last file put a
    // residue row in the runner's charge ledger.
    let b = Bench::new(
        "axis",
        &[own("[\"answer\" :count 42")],
        "(def r ((import \"std/ratchet\")))\n\
         (r:read \"answer\" :count 42)\n\
         (r:read \"size\" :bytes 7)\n\
         (r:read \"extra\" :count 3)\n",
    );
    let bytes = format!(
        "(elle/epoch 13)\n(producer \"producer.lisp\")\n{}\n",
        own("[\"size\" :bytes 7")
    );
    b.dir.write("tests/ledger/zz-bytes.lisp", &bytes);
    let out = b.run(&["--repin"]);
    let text = b.ledger();
    assert!(
        text.ends_with(&format!("{}\n", adopted("[\"extra\" :count 3"))),
        "the reading joins the file that holds its axis's rows, got:\n{text}\n{}",
        stderr(&out)
    );
    let other = std::fs::read_to_string(b.dir.path().join("tests/ledger/zz-bytes.lisp"))
        .expect("read the bytes ledger");
    assert_eq!(other, bytes, "and the file of the other axis is untouched");
    let again = b.run(&[]);
    assert!(
        again.status.success(),
        "the next run judges the adopted row green:\n{}",
        stderr(&again)
    );
}
