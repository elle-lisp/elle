// audited: 2026-12-30
//! The table rules of one epoch range, collected for the walk that migrates a syntax tree.
//!
//! docs/epochs.md

use crate::epoch::rules::{
    collapsed_renames, flatten_clause_rules_in_range, flatten_rules_in_range,
    millis_rules_in_range, removals_in_range, replace_rules_in_range, unwrap_rules_in_range,
    TimeArg,
};
use std::collections::HashMap;

/// Every rule the walk applies, collected for one epoch range.
///
/// The tables travel together through the whole recursion, and several of them
/// are `HashMap<&str, &str>`. Passed positionally, they could be swapped
/// at a call site with no compile error, and a rename table read as removals
/// would reject every migrated symbol. Naming the fields removes that. Build
/// one with [`Rules::for_range`]; the tests build partial sets field by field
/// from [`Rules::none`].
#[derive(Default)]
pub(in crate::epoch) struct Rules<'a> {
    pub renames: HashMap<&'a str, &'a str>,
    pub removals: HashMap<&'a str, &'a str>,
    pub replaces: Vec<(&'a str, usize, &'a str)>,
    pub unwraps: HashMap<&'a str, &'a str>,
    pub flattens: Vec<&'a str>,
    pub flatten_clauses: Vec<(&'a str, usize)>,
    pub millis: HashMap<&'a str, TimeArg>,
}

impl Rules<'static> {
    /// The rules that apply when crossing from `from_epoch` to `to_epoch`.
    pub(super) fn for_range(from_epoch: u64, to_epoch: u64) -> Self {
        Rules {
            renames: collapsed_renames(from_epoch, to_epoch),
            removals: removals_in_range(from_epoch, to_epoch),
            replaces: replace_rules_in_range(from_epoch, to_epoch),
            unwraps: unwrap_rules_in_range(from_epoch, to_epoch),
            flattens: flatten_rules_in_range(from_epoch, to_epoch),
            flatten_clauses: flatten_clause_rules_in_range(from_epoch, to_epoch),
            millis: millis_rules_in_range(from_epoch, to_epoch),
        }
    }
}

impl Rules<'_> {
    /// No rules at all — the walk rewrites nothing.
    ///
    /// `doc` joins `test` in the gate because a doc build does not set `test`,
    /// so rustdoc would not see the item the `Rules` docs link to. CI runs
    /// rustdoc with `-D warnings`, which turns that dangling link into an error.
    #[cfg(any(test, doc))]
    pub(super) fn none() -> Self {
        Rules::default()
    }

    /// True when no rule of any kind applies, so the walk can be skipped.
    pub(super) fn is_empty(&self) -> bool {
        self.renames.is_empty()
            && self.removals.is_empty()
            && self.replaces.is_empty()
            && self.unwraps.is_empty()
            && self.flattens.is_empty()
            && self.flatten_clauses.is_empty()
            && self.millis.is_empty()
    }
}
