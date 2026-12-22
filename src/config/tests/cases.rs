// audited: 2026-12-13
//! Pins `--check-cases=PATH`: the text it reads at startup, the path it
//! refuses, and the VM that starts from it.
//!
//! docs/config.md
//! docs/stdlib/check/store.md

use super::*;

/// A file under the temp root with a name no other run shares, removed when
/// the guard drops.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn with(text: &str) -> Scratch {
        let name = format!(
            "elle-check-cases-{}-{:?}.json",
            std::process::id(),
            std::thread::current().id()
        );
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, text).unwrap();
        Scratch(path)
    }

    fn flag(&self) -> String {
        format!("--check-cases={}", self.0.display())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// No flag leaves no cases.
#[test]
fn no_flag_names_no_cases() {
    assert_eq!(parse_args(&[]).unwrap().check_cases, None);
    assert_eq!(Config::default().check_cases, None);
}

/// The flag reads the file when elle starts, and keeps its text whole.
#[test]
fn the_flag_reads_the_file() {
    let text = r#"[{"origin":"a.lisp:1:1","choices":[3,0]}]"#;
    let file = Scratch::with(text);
    assert_eq!(
        parse_args(&[&file.flag()]).unwrap().check_cases.as_deref(),
        Some(text)
    );
}

/// A file elle cannot read is a usage error that names the flag. The
/// counter-factual: a missing file read as no cases, so a typo in the path
/// replayed nothing and said nothing.
#[test]
fn the_flag_refuses_a_file_it_cannot_read() {
    let missing = std::env::temp_dir().join(format!(
        "elle-check-cases-missing-{}.json",
        std::process::id()
    ));
    let err = parse_args(&[&format!("--check-cases={}", missing.display())]).unwrap_err();
    assert!(
        err.contains("--check-cases")
            && err.contains("cannot read")
            && err.contains(&missing.display().to_string()),
        "the refusal must say it cannot read the path, and name the flag and \
         the path, got {err:?}"
    );
}

/// Every VM starts from the process's cases, as it starts from its seed.
#[test]
fn a_vm_starts_from_the_process_cases() {
    use std::sync::atomic::AtomicU32;
    use std::sync::Arc;

    let file = Scratch::with("[]");
    let cfg = parse_args(&[&file.flag()]).unwrap();
    let rc = RuntimeConfig::from_static_config(&cfg, Arc::new(AtomicU32::new(0)));
    assert_eq!(rc.check_cases.as_deref(), Some("[]"));
}
