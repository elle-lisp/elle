// audited: 2026-11-30
// The commit gate takes an `elle fmt` edit to a .lisp file with no stamp for today, and a hand edit beside it not.
// docs/impl/audit.md
//
// The counter-factual: the gate asked for today's stamp on every file an
// epoch migration rewrote, so a migration of many files claimed an audit of
// each that nobody made.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::common::{repo_root, write_fixture, ScratchDir};

/// A file of epoch 18 stamped long ago. Epoch 19 renames `syntax->datum`, so
/// `elle fmt` migrates it.
const OLD: &str =
    "(elle/epoch 18)\n# audited: 2020-01-01\n# An old file.\n(def x (syntax->datum 'a))\n";

/// A file of the current epoch stamped long ago, which `elle fmt` lays out
/// again.
const LOOSE: &str = "(elle/epoch 20)\n# audited: 2020-01-01\n# A loose file.\n(def   x\n     1)\n";

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=gate",
            "-c",
            "user.email=gate@example.invalid",
        ])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// What `elle fmt` makes of `text`.
fn formatted(text: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_elle"))
        .arg("fmt")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run elle fmt");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write stdin");
    let out = child.wait_with_output().expect("elle fmt output");
    assert!(out.status.success(), "elle fmt failed");
    String::from_utf8(out.stdout).expect("utf-8")
}

/// A repository whose one commit holds `text` at `rel`.
fn repo(tag: &str, rel: &str, text: &str) -> ScratchDir {
    let t = ScratchDir::new(tag);
    git(t.path(), &["init", "-q"]);
    write_fixture(t.path(), rel, text);
    git(t.path(), &["add", "-A"]);
    git(t.path(), &["commit", "-q", "-m", "the base"]);
    t
}

/// Stage `body` at `rel`, then ask the gate about everything staged, with the
/// built `elle` first on PATH, as the hook finds one there.
fn gate(t: &ScratchDir, rel: &str, body: &str) -> Output {
    write_fixture(t.path(), rel, body);
    git(t.path(), &["add", "-A"]);
    let bin = Path::new(env!("CARGO_BIN_EXE_elle"))
        .parent()
        .expect("the binary's directory");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Command::new(repo_root().join("scripts/audit"))
        .args(["--root", t.path().to_str().expect("utf-8 path"), "--staged"])
        .env("PATH", path)
        .output()
        .expect("run scripts/audit")
}

fn passes(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what} passes the gate unstamped:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn needs_the_stamp(out: &Output, file: &str, what: &str) {
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains(file),
        "{what} needs today's stamp on {file}:\n{err}"
    );
}

const FILE: &str = "tests/lang/old.lisp";

#[test]
fn an_epoch_migration_by_elle_fmt_passes_the_gate_unstamped() {
    let t = repo("gate-migrate", FILE, OLD);
    let migrated = formatted(OLD);
    assert!(migrated.contains("syntax/->datum"), "{migrated}");
    passes(&gate(&t, FILE, &migrated), "an epoch migration");
}

#[test]
fn a_layout_by_elle_fmt_passes_the_gate_unstamped() {
    let t = repo("gate-layout", FILE, LOOSE);
    let laid_out = formatted(LOOSE);
    assert_ne!(laid_out, LOOSE);
    passes(&gate(&t, FILE, &laid_out), "a new layout");
}

#[test]
fn a_hand_edit_beside_the_migration_needs_the_stamp() {
    let t = repo("gate-hand", FILE, OLD);
    let edited = formatted(OLD).replace("An old file.", "A new claim.");
    needs_the_stamp(&gate(&t, FILE, &edited), FILE, "a hand edit");
}

#[test]
fn a_new_file_needs_the_stamp_however_it_is_laid_out() {
    let t = repo("gate-new-lisp", FILE, OLD);
    let rel = "tests/lang/new.lisp";
    needs_the_stamp(&gate(&t, rel, &formatted(LOOSE)), rel, "a new file");
}
