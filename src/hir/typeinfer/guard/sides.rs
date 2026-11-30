// audited: 2026-11-29
//! The fact sets of one condition, one per truth value, and what two arms of a branch prove in common.
//!
//! docs/impl/typeinfer/facts.md

use super::*;

/// What holds when a condition takes one truth value: the facts, or `None`
/// when no path through the condition gives that value.
pub(super) type Side = Option<Vec<Fact>>;

/// What a condition proves for a truthy result and for a falsy one.
pub(super) struct Sides {
    pub(super) truthy: Side,
    pub(super) falsy: Side,
}

impl Sides {
    /// A condition that proves nothing for either value.
    pub(super) fn none() -> Self {
        Sides {
            truthy: Some(Vec::new()),
            falsy: Some(Vec::new()),
        }
    }

    /// A form that gives no value: every path through it signals or leaves.
    pub(super) fn never() -> Self {
        Sides {
            truthy: None,
            falsy: None,
        }
    }

    /// A value whose truth is fixed: a literal, or the value `and` and `or`
    /// give back from an operand already tested.
    pub(super) fn constant(truthy: bool) -> Self {
        let (yes, no) = (Some(Vec::new()), None);
        if truthy {
            Sides {
                truthy: yes,
                falsy: no,
            }
        } else {
            Sides {
                truthy: no,
                falsy: yes,
            }
        }
    }

    /// One fact for a truthy result, and none for a falsy one.
    pub(super) fn when_true(fact: Fact) -> Self {
        Sides {
            truthy: Some(vec![fact]),
            falsy: Some(Vec::new()),
        }
    }

    /// One fact for a falsy result, and none for a truthy one.
    pub(super) fn when_false(fact: Fact) -> Self {
        Sides::when_true(fact).negate()
    }

    pub(super) fn negate(self) -> Self {
        Sides {
            truthy: self.falsy,
            falsy: self.truthy,
        }
    }
}

impl Guards<'_> {
    /// The facts every live side proves, or `None` when no side is live.
    pub(super) fn either(&self, sides: [Side; 2]) -> Side {
        let mut live = sides.into_iter().flatten();
        let first = live.next()?;
        Some(live.fold(first, |a, b| self.common(&a, &b)))
    }

    /// The facts both `a` and `b` prove. A type each proves of one binding
    /// joins, and a nonzero fact holds where both hold it.
    fn common(&self, a: &[Fact], b: &[Fact]) -> Vec<Fact> {
        let mut out: Vec<Fact> = Vec::new();
        for fact in a {
            if out.iter().any(|kept| kept.same_kind(fact)) {
                continue;
            }
            match *fact {
                Fact::TypeIs(x, _) => {
                    let (Some(ta), Some(tb)) = (self.type_in(a, x), self.type_in(b, x)) else {
                        continue;
                    };
                    let ty = self.interner.join(ta, tb);
                    if ty != TypeInterner::TOP && ty != TypeInterner::BOTTOM {
                        out.push(Fact::TypeIs(x, ty));
                    }
                }
                Fact::Nonzero(_) if b.contains(fact) => out.push(*fact),
                Fact::Nonzero(_) => {}
            }
        }
        out
    }

    /// The type `facts` prove of `b`: the meet of every type fact about it.
    fn type_in(&self, facts: &[Fact], b: Binding) -> Option<TyId> {
        facts
            .iter()
            .filter_map(|f| match f {
                Fact::TypeIs(x, ty) if *x == b => Some(*ty),
                _ => None,
            })
            .reduce(|s, t| self.interner.meet(s, t))
    }
}
