// audited: 2026-11-28
//! Array patterns whose lengths overlap: the order of their cases, a rest row under a wider case, and a folded nested rest.
//!
//! docs/match.md
//!
//! A switch tests its cases in order and takes the first that passes, so the
//! cases for one kind of array must not overlap. Each exact length an arm names
//! is a case, tested first. Each count of elements a rest pattern names is a
//! case for an array at least that long, tested longest first. An array takes
//! the case of its own length, or else the longest rest case it fits, and every
//! row that fits that array joins the case.

use super::redundancy::{children, with_child};
use super::*;

/// A row's columns under one case, and the binding its rest makes there.
type Columns = (Vec<HirPattern>, Option<(Binding, AccessPath)>);

/// The element columns an array case opens, and whether a rest column follows.
fn width(ctor: &Constructor) -> Option<(usize, bool)> {
    match ctor {
        Constructor::Array(n) | Constructor::ArrayMut(n) => Some((*n, false)),
        Constructor::ArrayRest(n) | Constructor::ArrayMutRest(n) => Some((*n, true)),
        _ => None,
    }
}

/// Whether a rest pattern's constructor `pat` fits the array case `target`:
/// a case of its kind with at least as many elements as the pattern names.
pub(super) fn rest_fits(pat: &Constructor, target: &Constructor) -> bool {
    match (pat, target) {
        (Constructor::ArrayRest(k), Constructor::Array(n) | Constructor::ArrayRest(n))
        | (Constructor::ArrayMutRest(k), Constructor::ArrayMut(n) | Constructor::ArrayMutRest(n)) => {
            k <= n
        }
        _ => false,
    }
}

/// Put a column's cases in the order a switch tests them: every other
/// constructor as it came, then each exact length, then the rest cases from
/// the longest down.
pub(super) fn order_cases(ctors: &mut [Constructor]) {
    ctors.sort_by_key(|c| match c {
        Constructor::Array(_) | Constructor::ArrayMut(_) => (1, 0),
        Constructor::ArrayRest(n) | Constructor::ArrayMutRest(n) => (2, usize::MAX - n),
        _ => (0, 0),
    });
}

/// The columns `pat` takes under the case `ctor`, with the binding its rest
/// makes where the case is wider than the elements `pat` names, or `None`
/// where `pat` cannot match there.
///
/// Under a wider case, the rest of `pat` holds the case's later elements, so
/// those columns are wildcards and a rest name binds the slice from the
/// elements `pat` names. A rest of any other pattern matches no array, once
/// [`flatten`] has folded each array pattern of the parent's kind.
pub(super) fn sub_patterns_at(
    pat: &HirPattern,
    ctor: &Constructor,
    col_access: &AccessPath,
) -> Option<Columns> {
    let (elements, rest) = match pat {
        HirPattern::Tuple {
            elements,
            rest: Some(rest),
        }
        | HirPattern::Array {
            elements,
            rest: Some(rest),
        } => (elements, rest),
        _ => return Some((extract_sub_patterns(pat, ctor), None)),
    };
    let (n, rest_column) = width(ctor).expect("a rest pattern fits an array case alone");
    if rest_column && n == elements.len() {
        return Some((extract_sub_patterns(pat, ctor), None));
    }
    let binding = match **rest {
        HirPattern::Wildcard => None,
        HirPattern::Var(b) => {
            let kind = pat.array_mutability().expect("an array pattern");
            let slice = AccessPath::Slice(Box::new(col_access.clone()), elements.len(), kind);
            Some((b, slice))
        }
        _ => return None,
    };
    let mut sub = elements.clone();
    sub.resize(n + usize::from(rest_column), HirPattern::Wildcard);
    Some((sub, binding))
}

/// `pat` with each array rest that is an array pattern of its parent's kind
/// folded into the parent, so `[a & [b & r]]` reads as `[a b & r]`. A rest
/// that is an or-pattern spreads over its parent, so each alternative folds.
pub(super) fn flatten(pat: &HirPattern) -> HirPattern {
    let pat = match pat {
        HirPattern::Or(alts) => return or_of(alts.iter().map(flatten)),
        _ => children(pat)
            .iter()
            .enumerate()
            .fold(pat.clone(), |p, (i, child)| {
                with_child(&p, i, flatten(child))
            }),
    };
    match pat {
        HirPattern::Tuple {
            elements,
            rest: Some(rest),
        } => fold(elements, *rest, Mutability::Immutable),
        HirPattern::Array {
            elements,
            rest: Some(rest),
        } => fold(elements, *rest, Mutability::Mutable),
        other => other,
    }
}

/// An array pattern of `kind` with `elements` and then `rest`, whose children
/// are already flat.
fn fold(elements: Vec<HirPattern>, rest: HirPattern, kind: Mutability) -> HirPattern {
    let array = |elements, rest| match kind {
        Mutability::Immutable => HirPattern::Tuple { elements, rest },
        Mutability::Mutable => HirPattern::Array { elements, rest },
    };
    match (rest, kind) {
        (HirPattern::Or(alts), _) => or_of(
            alts.into_iter()
                .map(|alt| fold(elements.clone(), alt, kind)),
        ),
        (
            HirPattern::Tuple {
                elements: more,
                rest,
            },
            Mutability::Immutable,
        )
        | (
            HirPattern::Array {
                elements: more,
                rest,
            },
            Mutability::Mutable,
        ) => array([elements, more].concat(), rest),
        (rest, _) => array(elements, Some(Box::new(rest))),
    }
}

/// An or-pattern of `alts`, each nested or-pattern spread into it.
fn or_of(alts: impl Iterator<Item = HirPattern>) -> HirPattern {
    HirPattern::Or(alts.flat_map(|alt| expand_or_pattern(&alt)).collect())
}
