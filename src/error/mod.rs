// audited: 2026-12-01
//! The crate's one error type, the source locations it carries, and the map from bytecode offset to location.
//!
//! src/error/overview.md

pub mod formatting;
mod types;

// Re-export core types
pub use crate::reader::SourceLoc;
pub use types::{ErrorKind, LError, LResult, StackFrame};

/// Mapping from bytecode instruction index to source location
pub type LocationMap = rustc_hash::FxHashMap<usize, SourceLoc>;

#[cfg(test)]
mod tests;
