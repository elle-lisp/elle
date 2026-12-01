// audited: 2026-11-30
//! Tests for the rewrite into the splice and the comment of epoch 22, of a
//! file or of a document's fences.
//!
//! docs/epochs.md
//! docs/impl/lexicon.md

use super::*;

#[test]
fn a_file_at_epoch_20_takes_the_splice_and_the_comment_of_epoch_22() {
    assert_eq!(
        rewritten_from(20, "## doc\n(f ;xs) # why\n`(a ,;ys)\n"),
        ";; doc\n(f ...xs) ; why\n`(a ,...ys)\n"
    );
}

#[test]
fn a_file_at_epoch_21_takes_the_comment_of_epoch_22() {
    assert_eq!(
        rewritten_from(21, "# why\n(f ...xs)\n"),
        "; why\n(f ...xs)\n"
    );
}

#[test]
fn a_splice_that_touches_an_atom_is_set_apart_from_it() {
    // `a;b` is three tokens at epoch 20. Respelled in place it is `a...b`,
    // which epoch 22 reads as one symbol. After a delimiter, no space is
    // needed.
    assert_eq!(
        rewritten_from(20, "(f a;b 1;c :k;d)\n(g (h);xs [1];ys)\n"),
        "(f a ...b 1 ...c :k ...d)\n(g (h)...xs [1]...ys)\n"
    );
}

#[test]
fn a_symbol_that_starts_with_three_dots_stops_the_rewrite_at_its_position() {
    let err = rewrite_file("(elle/epoch 20)\n(def ...x 1)\n", "t.lisp").unwrap_err();
    assert!(err.contains("t.lisp:2:6"), "{err}");
}

/// The exit code of `elle rewrite ARGS FILE` over a file named `name` that
/// holds `text`, and the file's text after it.
fn rewrite_cli(args: &[&str], name: &str, text: &str) -> (i32, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    let mut argv: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    argv.push(path.to_string_lossy().into_owned());
    let code = run(&argv);
    (code, std::fs::read_to_string(&path).unwrap())
}

#[test]
fn from_reads_a_file_that_declares_no_epoch_as_that_epoch() {
    // The file still declares none afterwards, so it reads as the current
    // epoch, and the rewrite left current-epoch text in it.
    assert_eq!(
        rewrite_cli(&["--from", "20"], "t.lisp", "# why\n(f ;xs)\n"),
        (0, "; why\n(f ...xs)\n".to_string())
    );
}

#[test]
fn from_yields_to_the_epoch_a_file_declares() {
    assert_eq!(
        rewrite_cli(&["--from", "20"], "t.lisp", "(elle/epoch 21)\n# why\n"),
        (0, format!("(elle/epoch {CURRENT_EPOCH})\n; why\n"))
    );
}

#[test]
fn a_literate_document_has_only_its_fence_code_rewritten() {
    // The prose and the shell fence are not Elle, so their `;` and `#` stay.
    let doc = "# Title\n\nProse; with # marks.\n\n```lisp\n# why\n(f ;xs)\n```\n\n\
               ```sh\nls # list\n```\n";
    let want = "# Title\n\nProse; with # marks.\n\n```lisp\n; why\n(f ...xs)\n```\n\n\
                ```sh\nls # list\n```\n";
    assert_eq!(
        rewrite_cli(&["--from", "20"], "t.md", doc),
        (0, want.to_string())
    );
}

#[test]
fn a_literate_document_takes_its_tag_at_the_start_of_its_first_fence() {
    let want = format!("Intro.\n\n```lisp\n(elle/epoch {CURRENT_EPOCH})\n(f ...xs)\n```\n");
    for doc in [
        "Intro.\n\n```lisp\n(f ...xs)\n```\n",
        "Intro.\n\n```lisp\n(elle/epoch 20)\n(f ;xs)\n```\n",
    ] {
        assert_eq!(rewrite_cli(&[], "t.md", doc), (0, want.clone()), "{doc}");
    }
}

#[test]
fn a_literate_document_is_never_folded() {
    // A document is a program, and its last form may be a function it means
    // to build. The epoch 16 fold would read it as a module.
    let doc = "```lisp\n(elle/epoch 15)\n(def g 1)\n(fn [] g)\n```\n";
    assert_eq!(
        rewrite_cli(&[], "t.md", doc),
        (
            0,
            format!("```lisp\n(elle/epoch {CURRENT_EPOCH})\n(def g 1)\n(fn [] g)\n```\n")
        )
    );
}
