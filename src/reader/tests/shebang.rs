// audited: 2026-12-01
//! Tests for a source that opens with a shebang line: the lexer reads it as a
//! comment, so every span and line below it names the file as it stands.
//!
//! docs/syntax.md
//! docs/impl/reader.md

use super::*;

#[test]
fn a_shebang_does_not_hide_the_declaration_from_the_reader() {
    let src = format!("#!/usr/bin/env elle\n{}\n(def x 1)", too_new());
    let err = read_syntax_all(crate::syntax::thread_arena(), &src, "t.lisp").unwrap_err();
    assert!(err.message().contains("only supports up to"), "{err}");
}

#[test]
fn the_shebang_length_is_its_line_and_newline() {
    // The prescan skips this many bytes, and the rewriter writes an epoch tag
    // after them.
    assert_eq!(shebang_len("(def x 1)"), 0);
    assert_eq!(shebang_len("#!/usr/bin/env elle\n(def x 1)"), 20);
    // A shebang with no newline is the whole file.
    assert_eq!(shebang_len("#!/usr/bin/env elle"), 19);
}

#[test]
fn a_form_below_a_shebang_line_stands_where_the_file_holds_it() {
    // The counter-factual lexed the text after the shebang line from line 1
    // and byte 0, so this form read at 2:3, and its span began 20 bytes early.
    let src = "#!/usr/bin/env elle\n(def x 1)\n  (f x)";
    let forms = read_syntax_all(crate::syntax::thread_arena(), src, "t.lisp").unwrap();
    assert_eq!(forms.len(), 2);
    let span = forms[1].span;
    assert_eq!((span.line, span.col), (3, 3));
    assert_eq!(&src[span.start as usize..span.end as usize], "(f x)");
}

#[test]
fn read_str_names_the_line_below_a_shebang_line() {
    let mut heap = crate::value::fiberheap::FiberHeap::new();
    let mut symbols = SymbolTable::new();
    let err = read_str("#!/usr/bin/env elle\n(a", &mut heap, &mut symbols).unwrap_err();
    assert_eq!(err.location.as_ref().map(|l| l.line), Some(2), "{err}");
}

#[test]
fn a_declaration_below_a_shebang_line_is_found_at_its_bytes() {
    // The rewriter replaces the declaration by these offsets, so they must
    // index the file whole, under a lexicon that comments with `#` and under
    // one that does not.
    for epoch in [21, CURRENT_EPOCH] {
        let declaration = format!("(elle/epoch {epoch})");
        let source = format!("#!/usr/bin/env elle\n{declaration}\n(def x 1)");
        let info = crate::epoch::detect_epoch_in_source(&source, None)
            .unwrap()
            .unwrap();
        assert_eq!(&source[info.byte_start..info.byte_end], declaration);
    }
}
