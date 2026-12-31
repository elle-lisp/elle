// audited: 2026-12-30
//! Which `type-of` keywords a type may answer, and which ones a dispatch arm's pattern matches.
//!
//! docs/impl/graft.md

use crate::hir::pattern::{HirPattern, PatternLiteral};
use crate::hir::types::{TyId, TypeInterner};

/// The `type-of` keywords a known type answers, one bit each. A keyword the
/// lattice has no type for is never among them.
const KEYWORDS: [&str; 17] = [
    "integer", "float", "boolean", "nil", "string", "@string", "keyword", "symbol", "list",
    "bytes", "@bytes", "array", "@array", "struct", "@struct", "set", "@set",
];

fn keyword_bit(name: &str) -> u32 {
    let name = name.strip_prefix(':').unwrap_or(name);
    KEYWORDS
        .iter()
        .position(|k| *k == name)
        .map_or(0, |i| 1 << i)
}

/// The keywords `(type-of v)` may answer for a value of type `t`, when the
/// lattice pins them.
pub(super) fn keywords_of(t: TyId) -> Option<u32> {
    let names: &[&str] = match t {
        TypeInterner::INT => &["integer"],
        TypeInterner::FLOAT => &["float"],
        TypeInterner::NUMBER => &["integer", "float"],
        TypeInterner::BOOL => &["boolean"],
        TypeInterner::NIL => &["nil"],
        TypeInterner::STRING => &["string"],
        TypeInterner::MUTABLE_STRING => &["@string"],
        TypeInterner::KEYWORD => &["keyword"],
        TypeInterner::SYMBOL => &["symbol"],
        TypeInterner::EMPTY_LIST | TypeInterner::PAIR => &["list"],
        TypeInterner::BYTES => &["bytes"],
        TypeInterner::MUTABLE_BYTES => &["@bytes"],
        TypeInterner::ARRAY => &["array"],
        TypeInterner::MUTABLE_ARRAY => &["@array"],
        TypeInterner::STRUCT => &["struct"],
        TypeInterner::MUTABLE_STRUCT => &["@struct"],
        TypeInterner::SET => &["set"],
        TypeInterner::MUTABLE_SET => &["@set"],
        _ => return None,
    };
    Some(names.iter().fold(0, |acc, n| acc | keyword_bit(n)))
}

/// What a `type-of` arm's pattern matches.
pub(super) enum ArmKeywords {
    /// A keyword, or an `or` of keywords.
    Some(u32),
    /// `_`: every keyword.
    All,
    /// A variable, which binds the keyword, or a pattern nothing here reads.
    Other,
}

pub(super) fn arm_keywords(p: &HirPattern) -> ArmKeywords {
    fn keyword(p: &HirPattern) -> Option<u32> {
        match p {
            HirPattern::Literal(PatternLiteral::Keyword(k)) => Some(keyword_bit(k)),
            _ => None,
        }
    }
    match p {
        HirPattern::Wildcard => ArmKeywords::All,
        HirPattern::Or(alts) => alts
            .iter()
            .map(keyword)
            .try_fold(0, |acc, k| Some(acc | k?))
            .map_or(ArmKeywords::Other, ArmKeywords::Some),
        _ => keyword(p).map_or(ArmKeywords::Other, ArmKeywords::Some),
    }
}
