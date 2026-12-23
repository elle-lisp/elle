// audited: 2026-12-12
//! Pins `--seed=N`: the integer it takes, the values it refuses, and the VM
//! that starts from it.
//!
//! docs/config.md

use super::*;

/// No flag leaves no seed, so a program falls back to its own default.
#[test]
fn no_flag_names_no_seed() {
    assert_eq!(parse_args(&[]).unwrap().seed, None);
    assert_eq!(Config::default().seed, None);
}

/// The flag takes any integer, a negative one included.
#[test]
fn the_flag_names_the_seed() {
    assert_eq!(parse_args(&["--seed=7"]).unwrap().seed, Some(7));
    assert_eq!(parse_args(&["--seed=-3"]).unwrap().seed, Some(-3));
}

/// A value that is not an integer is refused by name. The counter-factual: a
/// lenient parse that read `--seed=` as no seed, so a typo in a script ran
/// seed 0 and said nothing.
#[test]
fn the_flag_refuses_a_value_that_is_no_integer() {
    for flag in ["--seed=x", "--seed=", "--seed=1.5"] {
        let err = parse_args(&[flag]).unwrap_err();
        assert!(
            err.contains("--seed") && err.contains("integer"),
            "{flag} must be refused as no integer, in an error that names \
             --seed, got {err:?}"
        );
    }
}

/// Every VM starts from the process's seed, so a worker that `elle test`
/// spawns reads the seed its command line named (docs/test-cli.md).
#[test]
fn a_vm_starts_from_the_process_seed() {
    use std::sync::atomic::AtomicU32;
    use std::sync::Arc;

    let cfg = parse_args(&["--seed=11"]).unwrap();
    let rc = RuntimeConfig::from_static_config(&cfg, Arc::new(AtomicU32::new(0)));
    assert_eq!(rc.seed, Some(11));
}
