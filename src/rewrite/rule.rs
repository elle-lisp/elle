// audited: 2026-11-30
//! The rewrite rule trait, and the data-driven rename rule that `elle rewrite` builds from an epoch's renames.
//!
//! docs/epochs.md

use super::edit::Edit;
use crate::reader::{Token, TokenWithLoc};
use std::collections::HashMap;

/// A rewrite rule that examines a token and optionally produces an edit.
pub(crate) trait RewriteRule {
    /// Human-readable rule name.
    #[allow(dead_code)]
    fn name(&self) -> &str;

    /// Examine a token and optionally produce a source edit.
    fn apply(&self, token: &TokenWithLoc) -> Option<Edit>;
}

/// Rename symbols by exact match. Data-driven from a HashMap.
pub(crate) struct RenameSymbol {
    #[allow(dead_code)]
    rule_name: String,
    renames: HashMap<String, String>,
}

impl RenameSymbol {
    pub fn new(name: impl Into<String>, renames: HashMap<String, String>) -> Self {
        RenameSymbol {
            rule_name: name.into(),
            renames,
        }
    }
}

impl RewriteRule for RenameSymbol {
    fn name(&self) -> &str {
        &self.rule_name
    }

    fn apply(&self, token: &TokenWithLoc) -> Option<Edit> {
        if let Token::Symbol(name) = &token.token {
            if let Some(new_name) = self.renames.get(*name) {
                let end = token.byte_offset + token.len;
                return Some(Edit::replace(token.byte_offset, end, new_name));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
