// audited: 2026-12-01
//! What one test proves: a predicate, a zero comparison, `not`, or a `(type-of x)` dispatch answering booleans.
//!
//! docs/impl/typeinfer/facts.md
//! docs/intrinsics.md

use super::compose::Scoped;
use super::sides::Sides;
use super::*;
use crate::value::SymbolId;

/// The `Var`/`DerefCell{Var}` binding an expression reads, unwrapping the
/// ANF `(let [t EXPR] t)` naming if present.
fn subject(h: &Hir) -> Option<Binding> {
    var_of(unwrap_anf_let(h))
}

/// The type a 1-arg intrinsic predicate proves for its subject when truthy.
///
/// Only predicates whose truth pins a single lattice point appear. `%string?`,
/// `%bytes?`, `%array?`, `%struct?` and `%set?` accept both mutabilities, and
/// the lattice has no type for the pair, so they narrow nothing.
pub(in crate::hir::typeinfer) fn intrinsic_predicate_type(op: IntrinsicOp) -> Option<TyId> {
    match op {
        IntrinsicOp::IsInt => Some(TypeInterner::INT),
        IntrinsicOp::IsFloat => Some(TypeInterner::FLOAT),
        IntrinsicOp::IsKeyword => Some(TypeInterner::KEYWORD),
        IntrinsicOp::IsSymbol => Some(TypeInterner::SYMBOL),
        IntrinsicOp::IsBool => Some(TypeInterner::BOOL),
        IntrinsicOp::IsNil => Some(TypeInterner::NIL),
        IntrinsicOp::IsEmpty => Some(TypeInterner::EMPTY_LIST),
        IntrinsicOp::IsPair => Some(TypeInterner::PAIR),
        _ => None,
    }
}

/// The type a *stdlib-named* predicate call proves when truthy. Recognition is
/// by callee name, and a caller asks first that the callee is the binding the
/// runtime supplies (`BindingInner::is_supplied`).
pub(in crate::hir::typeinfer) fn named_predicate_type(sym: SymbolId) -> Option<TyId> {
    // Const patterns, not `symbols.name(sym)`: the question is identity, and
    // `SymbolId::of` is a `const fn` over the name's hash, so these compile to
    // integer compares against constants with no table in scope
    // (docs/impl/symbol.md). Several of these predicates are stdlib functions,
    // in no primitive table, so nothing built at compile time could hand back
    // their spelling.
    const INT_P: SymbolId = SymbolId::of("int?");
    const INTEGER_P: SymbolId = SymbolId::of("integer?");
    const FLOAT_P: SymbolId = SymbolId::of("float?");
    const NUMBER_P: SymbolId = SymbolId::of("number?");
    const KEYWORD_P: SymbolId = SymbolId::of("keyword?");
    const SYMBOL_P: SymbolId = SymbolId::of("symbol?");
    const BOOL_P: SymbolId = SymbolId::of("bool?");
    const BOOLEAN_P: SymbolId = SymbolId::of("boolean?");
    const NIL_P: SymbolId = SymbolId::of("nil?");
    const PAIR_P: SymbolId = SymbolId::of("pair?");
    match sym {
        INT_P | INTEGER_P => Some(TypeInterner::INT),
        FLOAT_P => Some(TypeInterner::FLOAT),
        NUMBER_P => Some(TypeInterner::NUMBER),
        KEYWORD_P => Some(TypeInterner::KEYWORD),
        SYMBOL_P => Some(TypeInterner::SYMBOL),
        BOOL_P | BOOLEAN_P => Some(TypeInterner::BOOL),
        NIL_P => Some(TypeInterner::NIL),
        PAIR_P => Some(TypeInterner::PAIR),
        _ => None,
    }
}

/// Is this expression a literal zero (the value the div-family opcodes are
/// not total for)?
fn literal_zero(h: &Hir) -> bool {
    match &unwrap_anf_let(h).kind {
        HirKind::Int(n) => *n == 0,
        HirKind::Float(f) => *f == 0.0,
        _ => false,
    }
}

/// For a 2-arg comparison against a literal zero, the compared binding.
fn zero_comparison_subject<'h>(mut args: impl Iterator<Item = &'h Hir>) -> Option<Binding> {
    let (a, b) = (args.next()?, args.next()?);
    if args.next().is_some() {
        None
    } else if literal_zero(b) {
        subject(a)
    } else if literal_zero(a) {
        subject(b)
    } else {
        None
    }
}

/// A truthy `x` proves the type `ty` of what `arg` reads.
fn proves_type(ty: Option<TyId>, arg: &Hir) -> Sides {
    match (ty, subject(arg)) {
        (Some(ty), Some(b)) => Sides::when_true(Fact::TypeIs(b, ty)),
        _ => Sides::none(),
    }
}

/// A truthy or a falsy result, as `truthy` says, proves the binding `b` nonzero.
fn proves_nonzero(b: Option<Binding>, truthy: bool) -> Sides {
    match (b, truthy) {
        (Some(b), true) => Sides::when_true(Fact::Nonzero(b)),
        (Some(b), false) => Sides::when_false(Fact::Nonzero(b)),
        (None, _) => Sides::none(),
    }
}

impl Guards<'_> {
    /// What one test proves: an intrinsic or a call to a predicate, `not` or a
    /// zero comparison, or a `(type-of x)` dispatch. Anything else proves
    /// nothing.
    pub(super) fn leaf<'h>(&self, cond: &'h Hir, env: &mut Vec<Scoped<'h>>) -> Sides {
        match &cond.kind {
            HirKind::Match { value, arms } => typeof_match_facts(value, arms, self.arena),
            HirKind::Intrinsic { op, args } => match op {
                IntrinsicOp::Not if args.len() == 1 => self.facts_in(&args[0], env).negate(),
                // (%eq x 0): falsy ⇒ x ≠ 0. (%ne x 0): truthy ⇒ x ≠ 0.
                IntrinsicOp::Eq => proves_nonzero(zero_comparison_subject(args.iter()), false),
                IntrinsicOp::Ne => proves_nonzero(zero_comparison_subject(args.iter()), true),
                // (%gt x 0) truthy ⇒ x > 0 ⇒ nonzero; (%le x 0) falsy ⇒ x > 0.
                IntrinsicOp::Gt if args.len() == 2 && literal_zero(&args[1]) => {
                    proves_nonzero(subject(&args[0]), true)
                }
                IntrinsicOp::Le if args.len() == 2 && literal_zero(&args[1]) => {
                    proves_nonzero(subject(&args[0]), false)
                }
                _ if args.len() == 1 => proves_type(intrinsic_predicate_type(*op), &args[0]),
                _ => Sides::none(),
            },
            HirKind::Call { func, args, .. } => {
                let Some(callee) = unwrap_callee_binding(func) else {
                    return Sides::none();
                };
                const NOT: SymbolId = SymbolId::of("not");
                const ZERO_P: SymbolId = SymbolId::of("zero?");
                const EQ: SymbolId = SymbolId::of("=");
                let inner = self.arena.get(callee);
                // A name proves a fact only as the binding the runtime
                // supplies, never as a parameter that shares it. A spliced
                // operand hands the callee an element, not the binding.
                if !inner.is_supplied() || args.iter().any(|a| a.spliced) {
                    return Sides::none();
                }
                match (inner.name, args.len()) {
                    (NOT, 1) => self.facts_in(&args[0].expr, env).negate(),
                    (ZERO_P, 1) => proves_nonzero(subject(&args[0].expr), false),
                    (EQ, 2) => {
                        proves_nonzero(zero_comparison_subject(args.iter().map(|a| &a.expr)), false)
                    }
                    (name, 1) => proves_type(named_predicate_type(name), &args[0].expr),
                    _ => Sides::none(),
                }
            }
            _ => Sides::none(),
        }
    }
}

/// What a `(match (type-of x) …)` whose arms answer `true` or `false` proves
/// when truthy: that `x` has one of the types whose arms answer `true`. That
/// set is a fact only when the lattice holds it exactly — `:integer` and
/// `:float` join to Number, while `:string` and `:@string` join to Top, which
/// proves nothing. An arm the grafted `number?` or `integer?` brings is this
/// shape.
fn typeof_match_facts(
    value: &Hir,
    arms: &[(crate::hir::pattern::HirPattern, Option<Hir>, Hir)],
    arena: &BindingArena,
) -> Sides {
    use crate::hir::pattern::HirPattern;
    let Some(subject) = typeof_call_subject(unwrap_anf_let(value), arena) else {
        return Sides::none();
    };
    let mut when_true: Vec<TyId> = Vec::new();
    for (pat, guard, body) in arms {
        let HirKind::Bool(answer) = body.kind else {
            return Sides::none();
        };
        if guard.is_some() {
            return Sides::none();
        }
        let alternatives: &[HirPattern] = match pat {
            HirPattern::Wildcard if answer => return Sides::none(),
            // Nothing after a wildcard can run.
            HirPattern::Wildcard => break,
            HirPattern::Or(alts) => alts,
            other => std::slice::from_ref(other),
        };
        for alt in alternatives {
            match (pattern_type_keyword(alt), answer) {
                (Some(ty), true) => when_true.push(ty),
                (Some(_), false) => {}
                // A keyword the lattice has no type for answers true, so the
                // truthy side is not a type.
                (None, true) => return Sides::none(),
                (None, false) if matches!(alt, HirPattern::Literal(_)) => {}
                (None, false) => return Sides::none(),
            }
        }
    }
    when_true.sort_by_key(|t| t.0);
    when_true.dedup();
    let proven = match when_true.as_slice() {
        [t] => *t,
        [TypeInterner::INT, TypeInterner::FLOAT] => TypeInterner::NUMBER,
        _ => return Sides::none(),
    };
    Sides::when_true(Fact::TypeIs(subject, proven))
}
