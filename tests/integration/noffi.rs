// audited: 2026-12-07
// The no-features build's pass: the language suite, less every file that calls libffi.
//
// docs/testing.md
// docs/analysis/ci.md
//
// The build compiles out `ffi/call`, `ffi/callback` and `ffi/callback-free`
// (src/primitives/loading.rs). A language file that calls one fails to compile
// there, so `ELLE_SKIP_FFI` in the Makefile leaves it out of the pass. Every
// assertion reads `make --dry-run`, as variants.rs does.

use crate::common::{lang_files, make_dry_run, make_expand, repo_root, the_pass};

/// The forms that reach a primitive the no-features build compiles out.
/// `ffi/defbind` expands to `ffi/call` (src/prelude.lisp).
const LIBFFI_FORMS: [&str; 4] = [
    "ffi/call",
    "ffi/callback",
    "ffi/callback-free",
    "ffi/defbind",
];

/// Whether `source` calls a form of `LIBFFI_FORMS`: an open paren, the name,
/// then whitespace or a close paren. A name in a comment's prose has no open
/// paren before it, and a longer name has another character after it.
fn calls_libffi(source: &str) -> bool {
    LIBFFI_FORMS.iter().any(|name| {
        let call = format!("({name}");
        source.match_indices(&call).any(|(at, _)| {
            source[at + call.len()..].starts_with(|c: char| c.is_whitespace() || c == ')')
        })
    })
}

// The build with no features cannot compile a file that calls an `ffi/`
// primitive, so its pass leaves those out and runs every other language file.
// Nor can it run the runner, whose store reaches SQLite through FFI, so the
// runner is the default build and each child is the no-features binary.
//
// The counter-factual for the host: with none, the runner is whatever `ELLE`
// names. If that is the no-features binary the pass dies importing its store,
// and if it is the default build the pass tests the default build twice.
#[test]
fn smoke_noffi_runs_the_language_suite_without_the_ffi_files() {
    let pass = &the_pass("smoke-noffi");
    assert!(pass.files.is_subset(&lang_files()));
    let skipped = lang_files().len() - pass.files.len();
    assert!(
        (1..=20).contains(&skipped),
        "the no-features pass leaves out {skipped} language files; the FFI \
         files are a handful"
    );
    assert_eq!(
        pass.isolate(),
        Some(""),
        "each no-features child runs with no flag"
    );
    let noffi = make_expand("ELLE_NOFFI");
    assert_ne!(
        noffi,
        make_expand("ELLE"),
        "the no-features binary is a file of its own, beside the runner's build"
    );
    assert_eq!(
        pass.host(),
        Some(noffi.as_str()),
        "each language file runs as a child of the no-features build"
    );
    let build = make_dry_run("elle-noffi").expect("dry run");
    assert!(
        build.contains(&noffi),
        "`make elle-noffi` leaves nothing at {noffi}, where the pass looks:\n{build}"
    );
}

// A file joins `ELLE_SKIP_FFI` by hand. The counter-factual: a language file
// that calls `ffi/callback` and is missing from the list passes `make qa` and
// `make smoke`, which never run the no-features build. It fails only in the
// No-Features CI job, with `undefined variable: ffi/callback`.
#[test]
fn no_file_in_the_noffi_pass_calls_libffi() {
    let root = repo_root();
    let pass = the_pass("smoke-noffi");
    let callers: Vec<&String> = pass
        .files
        .iter()
        .filter(|path| {
            let source = std::fs::read_to_string(root.join(path))
                .unwrap_or_else(|e| panic!("read {path}: {e}"));
            calls_libffi(&source)
        })
        .collect();
    assert!(
        callers.is_empty(),
        "the no-features pass runs files that call {LIBFFI_FORMS:?}, which that \
         build compiles out; add each to ELLE_SKIP_FFI in the Makefile: {callers:?}"
    );
}
