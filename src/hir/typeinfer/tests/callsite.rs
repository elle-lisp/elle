// audited: 2026-12-01
//! What a call proves about its callee's parameters when operands and
//! parameters do not line up, and when the program rebinds a name.
//!
//! src/hir/overview.md
//! docs/impl/typeinfer.md
//!
//! Under each wrong reading below, a case proves a type no value has. The fold
//! deletes code on these types, so each wrong answer would pick a branch the
//! program does not take.

use super::compile_booted;

fn rejected(src: &str) -> String {
    compile_booted(src)
        .err()
        .unwrap_or_else(|| panic!("{src} must be rejected"))
}

fn compiles(src: &str) {
    compile_booted(src).unwrap_or_else(|e| panic!("{src} must compile: {e}"));
}

/// The counter-factual: the join read the operand in the rest parameter's
/// position, so `more` took the type of the `2` inside the list.
#[test]
fn a_rest_parameter_is_the_list_of_the_extra_operands() {
    let err = rejected("(defn f [a & more] (%bit-and more 1)) (f 1 2)");
    assert!(err.contains("%bit-and"), "{err}");
}

/// A call that gives an `&opt` parameter no operand binds it to nil. The
/// counter-factual: the join skipped the missing operand, so the one call that
/// passed an int proved `b` for both.
#[test]
fn a_missing_optional_operand_contributes_nil() {
    compiles("(defn f [a &opt b] (%bit-and b 1)) (f 1 2)");
    let err = rejected("(defn f [a &opt b] (%bit-and b 1)) (f 1 2) (f 1)");
    assert!(err.contains("%bit-and"), "{err}");
}

/// The splice spreads two values, so the `2` written after it lands in no
/// parameter at all. The counter-factual: the join read operands by their
/// written position, so `b` took the `2` and the string reached `%bit-and`.
#[test]
fn an_operand_at_or_after_a_splice_proves_nothing() {
    compiles("(defn f [a b] (%bit-and a 1)) (f 1 ...[2])");
    let err = rejected("(defn f [a b] (%bit-and b 1)) (f ...[1 \"s\"] 2)");
    assert!(err.contains("%bit-and"), "{err}");
}

/// A parameter named `length` holds the function the caller passed. The
/// counter-factual: the result rule matched the primitive table by name, so
/// the call was typed an int.
///
/// The trap: a direct call of `h` grafts its body with the operand in place of
/// `length`, so the call is typed by that lambda and the name rule never runs.
/// The value use keeps `h` a call.
#[test]
fn a_parameter_named_like_a_primitive_is_an_unknown_function() {
    let err = rejected(
        "(defn h [length s] (%bit-and (length s) 1)) \
         (def f h) (f (fn [s] \"x\") \"abc\")",
    );
    assert!(err.contains("%bit-and"), "{err}");
}

/// The same for a stdlib wrapper's name: a parameter named `+` holds the
/// function the caller passed, which answers a string. The counter-factual
/// typed the call a number, so `%lt` compared a string with an int.
#[test]
fn a_parameter_named_like_a_stdlib_wrapper_is_an_unknown_function() {
    let err = rejected("(defn k [+] (%lt (+ 1 2) 5)) (def f k) (f (fn [a b] \"zz\"))");
    assert!(err.contains("%lt"), "{err}");
}

/// A call whose callee reads a 1-slot container calls through a binding of its
/// own, `(let [g f] (g a))` (docs/impl/region/reads.md). The counter-factual:
/// the binding's init read as a value use of `f`, so no call proved `n`.
#[test]
fn a_call_through_a_bound_callee_proves_its_parameters() {
    compiles("(letrec [@f (fn (n) (if (%eq n 0) 0 (f (%sub n 1))))] (f 3))");
}

/// The control: `f` handed back as a value has callers no site shows, so the
/// calls through its bound callee prove nothing about `n`.
#[test]
fn a_bound_callee_used_as_a_value_proves_nothing() {
    let err = rejected("(letrec [@f (fn (n) (if (%eq n 0) 0 (f (%sub n 1))))] (f 3) f)");
    assert!(err.contains("%sub"), "{err}");
}

/// A parameter named `number?` holds the predicate the caller passed, which
/// here answers true for a string. The counter-factual: guard recognition
/// matched the predicate by name, so the guard proved `x` a number.
#[test]
fn a_parameter_named_like_a_predicate_proves_nothing() {
    let err = rejected(
        "(defn h [number? x] (when (%not (number? x)) (error :x)) (%add x 1)) \
         (def f h) (f (fn [x] true) \"s\")",
    );
    assert!(err.contains("%add"), "{err}");
}

/// A parameter named `type-of` holds the function the caller passed, which
/// answers `:integer` for a string. The counter-factual: arm narrowing knew
/// the scrutinee by its callee's name, so the arm proved `x` an int and
/// `%add` ran on the string (#1275).
#[test]
fn a_parameter_named_type_of_narrows_no_match_arm() {
    let err = rejected(
        "(defn f [type-of x] (match (type-of x) :integer (%add x 1) _ :other)) \
         (def g f) (g (fn [v] :integer) \"s\")",
    );
    assert!(err.contains("%add"), "{err}");
}

/// The same parameter in a condition, where a `type-of` match that answers
/// booleans proves its truthy side's type. The counter-factual: the guard knew
/// the match by its callee's name, so the condition proved `x` an int.
#[test]
fn a_parameter_named_type_of_proves_no_condition_fact() {
    let err = rejected(
        "(defn f [type-of x] (if (match (type-of x) :integer true _ false) (%add x 1) :x)) \
         (def g f) (g (fn [v] :integer) \"s\")",
    );
    assert!(err.contains("%add"), "{err}");
}

/// `(type-of ...x)` answers the type of `x`'s first element. The counter-factual:
/// narrowing read the spliced operand as `x`, so the `:integer` arm proved the
/// array an int.
#[test]
fn a_spliced_type_of_operand_proves_nothing() {
    let err = rejected(
        "(defn f [x] (match (type-of ...x) :integer (%add x 1) _ :other)) (def g f) (g [1])",
    );
    assert!(err.contains("%add"), "{err}");
}

/// A parameter named `zero?` holds the function the caller passed, which here
/// answers false for 0. The counter-factual: the guard knew `zero?` by its
/// name, so the falsy side proved `x` nonzero and `%div` divided by 0 (#1665).
#[test]
fn a_parameter_named_zero_p_proves_no_divisor() {
    let err = rejected(
        "(defn h [zero? x] (when (%not (%int? x)) (error :x)) (if (zero? x) 0 (%div 10 x))) \
         (def g h) (g (fn [v] false) 0)",
    );
    assert!(err.contains("%div"), "{err}");
}

/// The same for a parameter named `=` compared with a literal zero.
#[test]
fn a_parameter_named_eq_proves_no_divisor() {
    let err = rejected(
        "(defn h [= x] (when (%not (%int? x)) (error :x)) (if (= x 0) 0 (%div 10 x))) \
         (def g h) (g (fn [a b] false) 0)",
    );
    assert!(err.contains("%div"), "{err}");
}

/// `(int? ...x)` tests `x`'s first element. The counter-factual: the guard read
/// the spliced operand as `x`, so the condition proved the array an int.
#[test]
fn a_spliced_predicate_operand_proves_nothing() {
    let err = rejected("(defn f [x] (if (int? ...x) (%add x 1) 0)) (def g f) (g [1])");
    assert!(err.contains("%add"), "{err}");
}
