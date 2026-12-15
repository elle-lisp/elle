// audited: 2026-12-12
//! The rest of a long immutable string points into its source, one whole grapheme in; an @string's is a copy.
//!
//! docs/impl/values.md
//! docs/strings.md

use super::*;
use crate::primitives::ctx::with_test_ctx;

/// Where an immutable string's payload lies.
fn str_ptr(v: &Value) -> *const u8 {
    v.with_string(|s| s.as_ptr()).expect("an immutable string")
}

/// The trap: a rest that copies answers the right graphemes at the wrong
/// address, so the content assertion alone proves nothing. The address is the
/// claim, and a copy makes a walk by `rest` cost the square of the length.
#[test]
fn the_rest_of_an_immutable_string_points_into_its_source() {
    with_test_ctx(|ctx| {
        let src = ctx.string("h\u{e9}llo, world");
        let once = seq_rest(&src, ctx).expect("a rest");
        assert_eq!(
            once.with_string(str::to_string).unwrap(),
            "\u{e9}llo, world"
        );
        assert_eq!(
            str_ptr(&once),
            unsafe { str_ptr(&src).add(1) },
            "the rest must start at the second grapheme's first byte"
        );
        let twice = seq_rest(&once, ctx).expect("a rest of a rest");
        assert_eq!(twice.with_string(str::to_string).unwrap(), "llo, world");
        assert_eq!(
            str_ptr(&twice),
            unsafe { str_ptr(&src).add(3) },
            "a rest of a rest must lie in the first source, not in a copy"
        );
    });
}

/// The rest skips one whole cluster: a modifier sequence, a flag pair, a CRLF
/// and a decomposed mark each span several code points. Each text runs on past
/// the cluster, so its rest is too long to live inline and is a view.
#[test]
fn the_rest_of_a_string_starts_after_a_whole_cluster() {
    with_test_ctx(|ctx| {
        for (head, tail, skip) in [
            ("\u{1F44B}\u{1F3FD}b", "b", 8),
            (
                "\u{1F1FA}\u{1F1F8}\u{1F1EB}\u{1F1F7}",
                "\u{1F1EB}\u{1F1F7}",
                8,
            ),
            ("\r\nx", "x", 2),
            ("e\u{301}x", "x", 3),
        ] {
            let (text, rest) = (format!("{head} and more"), format!("{tail} and more"));
            let src = ctx.string(&text);
            let v = seq_rest(&src, ctx).expect("a rest");
            assert_eq!(v.with_string(str::to_string).unwrap(), rest, "{:?}", text);
            assert_eq!(
                str_ptr(&v),
                unsafe { str_ptr(&src).add(skip) },
                "the rest of {:?} must start {} bytes in",
                text,
                skip
            );
        }
    });
}

/// An empty string and a one-grapheme string each have an empty rest.
#[test]
fn the_rest_of_a_short_string_is_empty() {
    with_test_ctx(|ctx| {
        for text in ["", "\u{1F44B}\u{1F3FD}"] {
            let v = seq_rest(&ctx.string(text), ctx).expect("a rest");
            assert_eq!(v.with_string(str::to_string).unwrap(), "", "{:?}", text);
        }
    });
}

/// A mutable value's store moves its bytes when it grows, so a view into it
/// would dangle on the first push. The rest copies.
#[test]
fn the_rest_of_an_at_string_is_a_copy() {
    with_test_ctx(|ctx| {
        let src = ctx.string_mut("h\u{e9}llo".to_string());
        let v = seq_rest(&src, ctx).expect("a rest");
        let src_ptr = src.string_mut_read().unwrap().as_ptr();
        let v_bytes = v
            .string_mut_read()
            .expect("the rest of an @string is an @string");
        assert_eq!(&v_bytes[..], "\u{e9}llo".as_bytes());
        assert_ne!(
            v_bytes.as_ptr(),
            unsafe { src_ptr.add(1) },
            "the rest of an @string must own its bytes"
        );
    });
}
