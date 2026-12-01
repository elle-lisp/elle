// audited: 2026-11-30
//! Tests for the lexicon's respelling of a token: the text each token takes under another epoch's rules.
//!
//! docs/impl/lexicon.md

use super::*;
use crate::reader::Lexer;

/// `target`'s spelling of the one token in `lexeme`, lexed under `from`.
///
/// The token comes from lexing the text, so the two cannot disagree the way
/// a hand-built pair could.
fn respelled(from: Lexicon, lexeme: &str, target: Lexicon) -> Result<Option<String>, String> {
    let token = Lexer::new(lexeme)
        .in_lexicon(from)
        .next_token()
        .unwrap()
        .unwrap();
    from.respell(&token, lexeme, &target)
}

/// The current lexicon's spelling of the one token in `lexeme`, lexed under
/// `from`.
fn into_current(from: Lexicon, lexeme: &str) -> Result<Option<String>, String> {
    respelled(from, lexeme, Lexicon::current())
}

/// `lexeme`, lexed under `from`'s lexicon, respelled into `to`'s.
fn across(from: u64, lexeme: &str, to: u64) -> Result<Option<String>, String> {
    respelled(Lexicon::for_epoch(from), lexeme, Lexicon::for_epoch(to))
}

#[test]
fn a_comment_keeps_its_spelling_when_the_introducer_is_unchanged() {
    assert_eq!(across(20, "# c\n", 21).unwrap(), None);
}

#[test]
fn a_comment_takes_the_introducer_of_the_target_lexicon() {
    // Only the introducer moves; the rest of the line is the author's text.
    assert_eq!(across(21, "# c\n", 22).unwrap(), Some("; c\n".to_string()));
}

#[test]
fn a_comment_takes_the_target_introducer_for_its_whole_leading_run() {
    // `##` is one introducer run. Respelling its first byte alone gives
    // `;#`, which no Lisp writes.
    assert_eq!(
        across(20, "## doc # aside\n", 22).unwrap(),
        Some(";; doc # aside\n".to_string())
    );
}

#[test]
fn a_semicolon_splice_becomes_three_dots() {
    for to in [21, 22] {
        assert_eq!(across(20, ";", to).unwrap(), Some("...".to_string()));
        assert_eq!(across(20, ",;", to).unwrap(), Some(",...".to_string()));
    }
    // Epochs 21 and 22 spell the splice alike.
    assert_eq!(across(21, "...", 22).unwrap(), None);
    assert_eq!(across(21, ",...", 22).unwrap(), None);
}

#[test]
fn a_symbol_that_starts_with_three_dots_has_no_spelling_from_epoch_21() {
    // Epoch 21 reads `...xs` as a splice. Leaving the bytes in place would
    // keep a file that parses and means something else.
    let err = across(20, "...xs", 22).unwrap_err();
    assert!(err.contains("...xs"), "{err}");
    // A symbol with the dots inside it lexes as one symbol under both.
    assert_eq!(across(20, "a...b", 22).unwrap(), None);
}

/// The newest lexicon that drops the backslash of an unknown escape.
fn epoch_12() -> Lexicon {
    Lexicon::for_epoch(12)
}

/// The string the literal `lexeme` reads as under `lexicon`.
fn read_as(lexeme: &str, lexicon: Lexicon) -> String {
    match Lexer::new(lexeme).in_lexicon(lexicon).next_token() {
        Ok(Some(Token::String(s))) => s,
        other => panic!("{lexeme} lexed as {other:?}"),
    }
}

#[test]
fn a_string_whose_escapes_read_alike_keeps_its_spelling() {
    // The five shared escapes mean the same thing under every lexicon, so a
    // string written with only those needs no edit.
    assert_eq!(into_current(epoch_12(), r#""a\n\t\r\\\"b""#).unwrap(), None);
    assert_eq!(into_current(Lexicon::current(), r#""\x41""#).unwrap(), None);
}

#[test]
fn an_escape_whose_meaning_moved_becomes_the_text_epoch_12_read() {
    let cases = [
        (r#""\x41""#, r#""x41""#),
        (r#""\0""#, r#""0""#),
        (r#""\u{e9}""#, r#""u{e9}""#),
        (r#""\q""#, r#""q""#),
        (r#""\é""#, r#""é""#),
        (r#""\x80""#, r#""x80""#),
    ];
    for (old, new) in cases {
        assert_eq!(
            into_current(epoch_12(), old).unwrap(),
            Some(new.to_string()),
            "{old}"
        );
        // The new spelling must read, under the current rules, as the string
        // the old one read under epoch 12. Comparing text alone would pass a
        // respelling that reads as something else.
        assert_eq!(
            read_as(new, Lexicon::current()),
            read_as(old, epoch_12()),
            "{old}"
        );
    }
}

#[test]
fn a_respelled_string_keeps_its_shared_escapes_as_written() {
    // Only the escape whose meaning moved changes. The author's `\"` and `\n`
    // stay as written.
    assert_eq!(
        into_current(epoch_12(), r#""\"\x41\"\n""#).unwrap(),
        Some(r#""\"x41\"\n""#.to_string())
    );
}

#[test]
fn an_escaped_line_break_becomes_the_newline_escape() {
    // Epoch 12 reads a backslash before a line break as the line break, and
    // the current lexicon refuses that escape. `\n` spells the same string.
    let old = "\"a\\\nb\"";
    assert_eq!(
        into_current(epoch_12(), old).unwrap(),
        Some(r#""a\nb""#.to_string())
    );
    assert_eq!(
        read_as(r#""a\nb""#, Lexicon::current()),
        read_as(old, epoch_12())
    );
}
