// audited: 2026-12-30
//! Tests for the epoch 18 rule: a function that reads a later def is refused, in text and tree alike, and a macro call is not read.
//!
//! docs/epochs/bodies.md
//! docs/bindings.md
//!
//! Each case runs the rule twice, over source text and over the syntax tree.
//! The rule changes no form. A body it refuses leaves the text with no change
//! at all, and a body that stays changes in its epoch tag alone.

use super::*;

/// What `elle rewrite` answers for `body`, written at epoch 17.
fn rewritten(body: &str) -> Rewritten {
    rewrite_file_with_notes(&format!("(elle/epoch 17)\n{body}\n"), "<test>").unwrap()
}

/// The notes `elle rewrite` makes over `body`, which it leaves as written, old
/// tag included.
fn notes_left(body: &str) -> Vec<String> {
    let rewritten = rewritten(body);
    assert_eq!(rewritten.change, None, "a file with a note does not change");
    rewritten.notes
}

/// Whether a note names a read of `name` at `line` and `col` of `body`.
fn noted(notes: &[String], name: &str, line: usize, col: usize) -> bool {
    // The file holds the epoch tag above the body.
    let at = format!("{}:{col}: ", line + 1);
    let read = format!("'{name}' is read before its def");
    notes
        .iter()
        .any(|n| n.starts_with(&at) && n.contains(&read))
}

/// The rule refuses `body`, written at epoch 17, at its forward read of
/// `name` at `line` and `col` of `body`. `elle rewrite` names the read, and
/// the tree migration refuses it there.
fn refused(body: &str, name: &str, line: usize, col: usize) {
    let notes = notes_left(body);
    assert!(
        noted(&notes, name, line, col),
        "a note names the read at {line}:{col}: {notes:?}"
    );
    let err = migrated_from(17, body).unwrap_err();
    let read = format!("'{name}' is read before its def");
    assert!(err.contains(&read), "the compiler names the read: {err}");
    assert!(
        err.contains(&format!("<test>:{line}:{col}")),
        "the compiler names where the read stands: {err}"
    );
}

/// The rule sees no forward read in `body`, written at epoch 17, so it stays
/// as written through both, with no note.
fn stays(body: &str) {
    let rewritten = rewritten(body);
    assert!(rewritten.notes.is_empty(), "no note for {body}");
    let (text, _) = rewritten.change.expect("the epoch tag changes");
    assert_eq!(
        text,
        format!("(elle/epoch {CURRENT_EPOCH})\n{body}\n"),
        "the text rewrite"
    );
    assert_eq!(
        migrated_from(17, body).unwrap(),
        migrated_from(CURRENT_EPOCH, body).unwrap(),
        "the tree migration"
    );
}

// --- a forward read, refused ---

#[test]
fn a_function_that_reads_a_later_def_is_refused() {
    // The counter-factual moved `g` above `f`.
    refused("(def f (fn [] (g))) (def g (fn [] 1)) (f)", "g", 1, 16);
}

#[test]
fn functions_that_call_each_other_are_refused() {
    // The counter-factual bound the two in one letrec.
    refused(
        "(def ev? (fn [n] (od? n))) (def od? (fn [n] (ev? n))) (ev? 1)",
        "od?",
        1,
        19,
    );
}

#[test]
fn a_read_past_code_that_runs_is_refused() {
    refused("(def f (fn [] n)) (println 1) (def n 1) (f)", "n", 1, 15);
}

#[test]
fn a_read_through_special_forms_is_seen() {
    refused(
        "(def f (let [k 1] (fn [] (if k n 0)))) (def n 1) (f)",
        "n",
        1,
        32,
    );
    refused("(fn [] (def f (fn [] n)) (def n 1) (f))", "n", 1, 22);
    refused("(def f (fn [] (assign n 2))) (def @n 1) (f)", "n", 1, 23);
}

#[test]
fn a_begin_directly_in_a_body_passes_its_def_to_the_body() {
    // The counter-factual spliced the begin and moved `g`.
    refused(
        "(def f (fn [] (g))) (begin (def g (fn [] 1))) (f)",
        "g",
        1,
        16,
    );
}

#[test]
fn a_call_of_a_def_reads_its_operands() {
    let body = "(def f (fn [] (h (g)))) (def h (fn [x] x)) (def g (fn [] 1)) (f)";
    refused(body, "h", 1, 16);
    assert!(noted(&notes_left(body), "g", 1, 19));
}

#[test]
fn a_var_that_binds_a_pattern_defines_each_name() {
    // The counter-factual read no name such a var binds, so the compiler
    // reported an undefined variable rather than the forward read.
    refused("(def f (fn [] a)) (var [a b] [1 2]) (f)", "a", 1, 15);
}

#[test]
fn a_note_below_a_shebang_line_names_the_line_the_file_holds() {
    // The shebang line, the tag, then the body, so the read of `g` stands at
    // 3:16 of the file.
    let source =
        "#!/usr/bin/env elle\n(elle/epoch 17)\n(def f (fn [] (g))) (def g (fn [] 1)) (f)\n";
    let notes = rewrite_file_with_notes(source, "<test>").unwrap().notes;
    assert!(notes.iter().any(|n| n.starts_with("3:16: ")), "{notes:?}");
}

// The counter-factual took the notes from the rewritten text, where each
// earlier edit has moved what follows it.
#[test]
fn a_note_names_the_place_in_the_file_as_written() {
    // The rename to syntax/->datum lengthens the line before the read.
    refused(
        "(def f (fn [] [syntax->datum g])) (def g 1) (f)",
        "g",
        1,
        30,
    );

    // The fold moves each form below the head of the last function.
    let module = "(elle/epoch 15)\n(def f (fn [] (g)))\n(def g (fn [] 1))\n(fn []\n  {:f f})\n";
    let rewritten = rewrite_file_with_notes(module, "<test>").unwrap();
    assert_eq!(rewritten.change, None);
    assert!(
        matches!(&rewritten.notes[..], [note] if note.starts_with("2:16: ")),
        "{:?}",
        rewritten.notes
    );
}

// The counter-factual made no edit to such a file, so it answered no note.
#[test]
fn a_file_read_from_an_epoch_it_does_not_declare_is_refused_too() {
    let source = "(def f (fn [] (g)))\n(def g (fn [] 1))\n(f)\n";
    let rewritten = rewrite_file_from(source, "<test>", Some(17)).unwrap();
    assert_eq!(rewritten.change, None);
    assert!(
        matches!(&rewritten.notes[..], [note] if note.starts_with("1:16: ")),
        "{:?}",
        rewritten.notes
    );
}

#[test]
fn every_forward_read_is_named() {
    let notes = notes_left("(def f (fn [] [g h])) (println 1) (def g 1) (def h 2) 3");
    assert_eq!(notes.len(), 2, "{notes:?}");
}

// --- a read that is not forward ---

#[test]
fn a_read_after_the_def_stays() {
    stays("(def g (fn [] 1)) (def f (fn [] (g)))");
    stays("(def f (fn [n] (f n)))");
}

#[test]
fn a_name_the_function_binds_again_is_not_a_forward_read() {
    stays("(def f (fn [g] (g))) (def g (fn [] 1))");
    stays("(def f (fn [] (let [g 1] g))) (def g 2)");
    stays("(def f (fn [] (def g 1) g)) (def g 2)");
}

#[test]
fn a_quoted_name_is_not_a_read() {
    stays("(def f (fn [] 'g)) (def g 1)");
}

#[test]
fn a_direct_read_before_the_def_is_not_a_forward_read() {
    // It found the binding outside the body before epoch 18, and still does.
    stays("(def f (fn [] (def a b) (def b 1) a))");
}

// --- a read the rule does not see ---

#[test]
fn the_rule_reads_no_part_of_a_macro_call() {
    // The counter-factual read the operands of `with-temp-dir` as forms, so
    // the read of `called` found the def after `f`, and the rule refused it.
    stays(
        "(def g (fn []
           (defn f []
             (with-temp-dir dir
               (def called 1)
               (fn [] called)))
           (println \"running\")
           (def [a called] [1 2])
           called))
         (println (g))",
    );
}

#[test]
fn a_prelude_macro_and_a_user_macro_are_read_alike() {
    // The counter-factual read `defn` as a def, moved `g` above `f`, and read
    // `each` as a body.
    stays("(defn f [] (g)) (defn g [] 1) (f)");
    stays("(def f (fn [] (each x [1] (g x)))) (def g (fn [x] x)) (f)");
    // The long form of the unquote-splicing reads alike at epoch 17 and now.
    stays("(defmacro my [& b] `(begin (unquote-splicing b))) (def f (fn [] (my g))) (def g 1) (f)");
}

#[test]
fn a_call_of_a_name_the_body_does_not_define_is_not_read() {
    // `map` may be a macro for all the rule can tell before expansion.
    stays("(def f (fn [] (map (fn [x] (g x)) [1]))) (def g (fn [x] x)) (f)");
}
