//! audited: 2026-12-04
//! `Usage::from_proc` reads each count from its own field of `/proc/PID/stat`, `status` and `io`.
//!
//! docs/subprocess.md

use super::*;

/// A `stat` line whose field N holds N × 1000, from field 4 on. The command
/// name, field 2, holds `) R `: a reader that stops at the first `)` counts
/// from the wrong field.
fn stat_line() -> String {
    let rest: Vec<String> = (4..=52).map(|n: i64| (n * 1000).to_string()).collect();
    format!("4242 (a) R b) S {}", rest.join(" "))
}

/// A `status` that carries the switch counts of the main thread alone.
const STATUS: &str = "Name:\ta\nVmPeak:\t    9999 kB\nVmHWM:\t    2048 kB\n\
                      VmRSS:\t    1024 kB\nvoluntary_ctxt_switches:\t7\n\
                      nonvoluntary_ctxt_switches:\t8\n";

/// An `io` whose character counts include what the page cache served, and
/// whose byte counts reached storage.
const IO: &str = "rchar: 100000\nwchar: 200000\nsyscr: 3\nsyscw: 4\n\
                  read_bytes: 5120\nwrite_bytes: 10240\ncancelled_write_bytes: 512\n";

/// The counter-factuals: `cminflt` (field 11) and `cmajflt` (field 13) sit
/// beside the faults and count reaped children; `rchar` counts cached reads.
#[test]
fn each_count_comes_from_its_own_field() {
    assert_eq!(
        Usage::from_proc(&stat_line(), STATUS, Some(IO), 100),
        Some(Usage {
            user_us: 140_000_000,
            sys_us: 150_000_000,
            max_rss_kb: 2048,
            minor_faults: Some(10_000),
            major_faults: Some(12_000),
            voluntary_switches: None,
            involuntary_switches: None,
            blocks_in: Some(10),
            blocks_out: Some(20),
        }),
    );
}

#[test]
fn an_unreadable_io_leaves_the_block_counts_out() {
    let usage = Usage::from_proc(&stat_line(), STATUS, None, 100).expect("a sample");
    assert_eq!((usage.blocks_in, usage.blocks_out), (None, None));
    assert_eq!(usage.minor_faults, Some(10_000));
}

/// An exited child's `status` carries no `VmHWM`, and it answers no sample.
#[test]
fn a_status_with_no_peak_answers_no_sample() {
    assert_eq!(
        Usage::from_proc(&stat_line(), "Name:\ta\n", Some(IO), 100),
        None
    );
}
