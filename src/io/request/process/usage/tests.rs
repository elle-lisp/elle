//! audited: 2026-12-05
//! `Usage::from_proc` leaves the block counts out when `/proc/PID/io` is unreadable.
//!
//! The kernel refuses a child's `io` only when the child is not dumpable, as
//! after a setuid exec, which a test cannot arrange without privilege. The
//! cases a live child reaches are in tests/lang/subprocess-rusage-proc.lisp.
//!
//! docs/subprocess.md

use super::*;

/// A `stat` line whose field N holds N × 1000, from field 4 on.
fn stat_line() -> String {
    let rest: Vec<String> = (4..=52).map(|n: i64| (n * 1000).to_string()).collect();
    format!("4242 (a) S {}", rest.join(" "))
}

const STATUS: &str = "Name:\ta\nVmHWM:\t    2048 kB\nVmRSS:\t    1024 kB\n";

/// The counter-factual: a reader that counts a missing `io` as zero blocks.
#[test]
fn an_unreadable_io_leaves_the_block_counts_out() {
    let usage = Usage::from_proc(&stat_line(), STATUS, None, 100).expect("a sample");
    assert_eq!((usage.blocks_in, usage.blocks_out), (None, None));
    assert_eq!(usage.minor_faults, Some(10_000));
}
