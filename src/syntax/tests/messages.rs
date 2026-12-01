// audited: 2026-12-01
//! The wording of a refused conversion between syntax and data, as `read`, `syntax/e` and the datum primitives raise it.
//!
//! docs/syntax.md
//! src/error/overview.md
//!
//! The language suite asserts only the kind of each error. What the error
//! says is this implementation's, so it is pinned here. Counter-factual: the
//! conversion's `LError` carries a location, and a message built from its
//! `Display` holds `  at <file:line:col>` and a newline.

/// The `:message` of the error `source` raises when it runs. Panics if it
/// does not raise.
fn raised(source: &str) -> String {
    let mut rt = crate::runtime::Runtime::new();
    let (vm, symbols, cctx) = rt.parts();
    let caught = format!("(try {source} (catch e e:message))");
    let message = crate::pipeline::eval_all(&caught, symbols, vm, cctx, "<messages>")
        .unwrap_or_else(|e| panic!("{source} raised no error a try catches: {e}"));
    message
        .with_string(|s| s.to_string())
        .unwrap_or_else(|| panic!("{source} ran to completion"))
}

/// A syntax object of a struct literal whose key is a float, which no struct
/// holds.
const FLOAT_KEY: &str = "(first (compile/read-forms \"{1.5 2}\" \"<k>\"))";

/// What each conversion says of the float key, after its primitive's name.
const KEY_REFUSAL: &str = "a struct key must be an immutable value other than a float, got float";

#[test]
fn read_names_itself_and_the_key_it_refuses() {
    assert_eq!(raised("(read \"{1.5 2}\")"), format!("read: {KEY_REFUSAL}"));
    assert_eq!(
        raised("(read-all \"{1.5 2}\")"),
        format!("read-all: {KEY_REFUSAL}")
    );
}

#[test]
fn syntax_to_datum_names_itself_and_the_key_it_refuses() {
    assert_eq!(
        raised(&format!("(syntax/->datum {FLOAT_KEY})")),
        format!("syntax/->datum: {KEY_REFUSAL}")
    );
}

#[test]
fn syntax_e_names_itself_and_the_key_it_refuses() {
    assert_eq!(
        raised(&format!("(syntax/e {FLOAT_KEY})")),
        format!("syntax/e: {KEY_REFUSAL}")
    );
}

#[test]
fn syntax_from_datum_names_itself_and_what_it_cannot_convert() {
    let message = raised("(syntax/<-datum nil (fn [] 1))");
    assert!(
        message.starts_with("syntax/<-datum: Cannot convert ") && !message.contains('\n'),
        "{message:?}"
    );
}
