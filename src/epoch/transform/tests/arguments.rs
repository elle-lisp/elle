// audited: 2026-12-30
//! Tests for the epoch 23 migration of the tree: `sys/args` becomes the parameter `*arguments*`.
//!
//! docs/parameters.md
//! docs/epochs.md

use super::migrated_text;

/// `source` migrated from epoch 22, the last epoch with `sys/args`.
fn from_22(source: &str) -> String {
    migrated_text(source, 22, 23).unwrap()
}

#[test]
fn a_call_of_sys_args_reads_the_parameter() {
    assert_eq!(
        from_22("(def port (get (sys/args) 0))"),
        "(def port (get (*arguments*) 0))"
    );
}

#[test]
fn sys_args_passed_as_a_value_becomes_the_parameter() {
    // The counter-factual is a rule that matches the call alone. It leaves this
    // name unbound, though a parameter is called with no arguments as the
    // primitive was, so it serves wherever the primitive did.
    assert_eq!(from_22("(run-with sys/args)"), "(run-with *arguments*)");
}

#[test]
fn sys_argv_keeps_its_name() {
    assert_eq!(from_22("(first (sys/argv))"), "(first (sys/argv))");
}
