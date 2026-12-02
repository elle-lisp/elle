// audited: 2026-12-01
//! Tests for the lexicon seam: one text lexes as each epoch says, and text
//! only an older epoch reads names it.
//!
//! docs/impl/lexicon.md
//! docs/syntax.md

use super::*;

/// All tokens of `input` under `epoch`'s lexicon.
fn tokens_at(epoch: u64, input: &str) -> Vec<Token<'_>> {
    let mut lexer = Lexer::new(input).in_lexicon(Lexicon::for_epoch(epoch));
    let mut tokens = Vec::new();
    while let Some(t) = lexer.next_token().unwrap() {
        tokens.push(t);
    }
    tokens
}

/// The error lexing `input` under `epoch`'s lexicon stops at.
fn error_at(epoch: u64, input: &str) -> crate::error::LError {
    let mut lexer = Lexer::with_file(input, "t.lisp").in_lexicon(Lexicon::for_epoch(epoch));
    loop {
        match lexer.next_token() {
            Ok(Some(_)) => continue,
            Ok(None) => panic!("{input:?} lexed under epoch {epoch} without an error"),
            Err(e) => break e,
        }
    }
}

#[test]
fn epochs_20_and_22_read_one_text_as_two_programs() {
    // The silent divergence that makes the epoch declaration mandatory. A
    // lexer that hard-codes `;` as either one passes one half and fails the
    // other; equal streams would mean the seam carries nothing.
    let src = "[1 ;xs\n 2]";
    assert_eq!(
        tokens_at(20, src),
        vec![
            Token::LeftBracket,
            Token::Integer(1),
            Token::Splice,
            Token::Symbol("xs"),
            Token::Integer(2),
            Token::RightBracket,
        ]
    );
    assert_eq!(
        tokens_at(22, src),
        vec![
            Token::LeftBracket,
            Token::Integer(1),
            Token::Comment(";xs\n".to_string()),
            Token::Integer(2),
            Token::RightBracket,
        ]
    );
}

#[test]
fn epoch_21_comments_with_a_hash_and_epoch_22_with_a_semicolon() {
    assert_eq!(
        tokens_at(21, "# c\n42"),
        vec![Token::Comment("# c\n".to_string()), Token::Integer(42)]
    );
    assert_eq!(
        tokens_at(22, ";; c\n42"),
        vec![Token::Comment(";; c\n".to_string()), Token::Integer(42)]
    );
}

#[test]
fn a_run_of_semicolons_of_any_length_is_one_comment() {
    // The counter-factual: a lexer that read `;;` as the comment and a lone
    // `;` as something else would split the run, or refuse the odd lengths.
    for run in [";", ";;", ";;;", ";;;;;;;;"] {
        let src = format!("{run} c\n42");
        assert_eq!(
            tokens_at(22, &src),
            vec![Token::Comment(format!("{run} c\n")), Token::Integer(42)],
            "{run}"
        );
    }
}

#[test]
fn three_dots_that_start_a_token_splice_from_epoch_21() {
    for epoch in [21, 22] {
        assert_eq!(
            tokens_at(epoch, "(f ...xs ...(g))"),
            vec![
                Token::LeftParen,
                Token::Symbol("f"),
                Token::Splice,
                Token::Symbol("xs"),
                Token::Splice,
                Token::LeftParen,
                Token::Symbol("g"),
                Token::RightParen,
                Token::RightParen,
            ],
            "epoch {epoch}"
        );
    }
    // Before epoch 21 the same text is a symbol, which a rewrite refuses.
    assert_eq!(tokens_at(20, "...xs"), vec![Token::Symbol("...xs")]);
}

#[test]
fn three_dots_inside_a_symbol_are_part_of_it() {
    assert_eq!(tokens_at(22, "a...b"), vec![Token::Symbol("a...b")]);
    assert_eq!(tokens_at(22, "..x"), vec![Token::Symbol("..x")]);
}

#[test]
fn a_comma_before_the_splice_spelling_fuses_into_unquote_splicing() {
    assert_eq!(
        tokens_at(20, ",;x"),
        vec![Token::UnquoteSplicing, Token::Symbol("x")]
    );
    for epoch in [21, 22] {
        assert_eq!(
            tokens_at(epoch, ",...x"),
            vec![Token::UnquoteSplicing, Token::Symbol("x")],
            "epoch {epoch}"
        );
    }
    // Under epoch 22 the comma is a plain unquote, and `;` starts a comment.
    assert_eq!(
        tokens_at(22, ",;x"),
        vec![Token::Unquote, Token::Comment(";x".to_string())]
    );
}

#[test]
fn a_semicolon_under_epoch_21_is_an_error_that_names_epoch_20() {
    // `;` neither splices nor comments there. Falling through to the symbol
    // reader would yield an empty symbol without advancing, which loops
    // forever, so the refusal is explicit. Epoch 20 read the `;` as a splice.
    let err = error_at(21, "(f\n  ;xs)");
    let loc = err
        .location
        .as_ref()
        .map(|l| (l.file.as_str(), l.line, l.col));
    assert_eq!(loc, Some(("t.lisp", 2, 3)), "{err}");
    let message = err.message();
    assert!(message.contains("';'"), "{err}");
    assert!(message.contains("(elle/epoch 20)"), "{err}");
    assert!(message.contains("elle rewrite"), "{err}");
}

#[test]
fn a_hash_that_starts_a_token_under_epoch_22_is_an_error_that_names_epoch_21() {
    for src in ["#t", "(f #x)", "# a comment"] {
        let err = error_at(22, src).message();
        assert!(err.contains("'#'"), "{src}: {err}");
        assert!(err.contains("dispatch"), "{src}: {err}");
        assert!(err.contains("(elle/epoch 21)"), "{src}: {err}");
    }
}

#[test]
fn a_hash_inside_a_symbol_is_part_of_it() {
    assert_eq!(tokens_at(22, "a#b"), vec![Token::Symbol("a#b")]);
}

#[test]
fn a_hash_bang_at_the_first_byte_is_a_comment_under_every_epoch() {
    // A script's shebang line, which the operating system reads before Elle
    // does. The counter-factual refused its `#` under epoch 22, so `elle
    // rewrite` and `elle fmt` refused every current-epoch script.
    for epoch in 0..=CURRENT_EPOCH {
        assert_eq!(
            tokens_at(epoch, "#!/usr/bin/env elle\n42"),
            vec![
                Token::Comment("#!/usr/bin/env elle\n".to_string()),
                Token::Integer(42)
            ],
            "epoch {epoch}"
        );
    }
}

#[test]
fn a_hash_bang_past_the_first_byte_is_refused() {
    // The kernel reads `#!` at byte 0 alone, so a `#!` anywhere else is no
    // shebang, and `#` stays reserved there.
    for src in ["42\n#!x", " #!x", "(f #!x)"] {
        let err = error_at(22, src).message();
        assert!(err.contains("'#'"), "{src}: {err}");
    }
}
