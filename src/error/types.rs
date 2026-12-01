// audited: 2026-12-01
//! The `LError` wrapper, the `StackFrame` the VM builds, and the core constructors.
//!
//! src/error/overview.md
//!
//! The bulk lives in submodules re-exported here, so every
//! `crate::error::types::<Item>` path resolves:
//! - `kind`: the `ErrorKind` enum.
//! - `display`: `description`, source-context formatting, `Display`/`Error`, conversions.
//! - `builders`: the per-category `LError::*` constructors.

use crate::reader::SourceLoc;

mod builders;
mod display;
mod kind;

pub use kind::ErrorKind;

/// One frame of a runtime error's stack, which the VM writes into the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFrame {
    pub function_name: Option<String>,
    pub location: Option<SourceLoc>,
}

/// Unified error type for Elle
#[derive(Debug, Clone, PartialEq)]
pub struct LError {
    pub kind: ErrorKind,
    pub location: Option<SourceLoc>,
}

/// Result type alias
pub type LResult<T> = Result<T, LError>;

impl LError {
    /// Create a new error with just a kind
    pub fn new(kind: ErrorKind) -> Self {
        LError {
            kind,
            location: None,
        }
    }

    /// Add location information
    pub fn with_location(mut self, loc: SourceLoc) -> Self {
        self.location = Some(loc);
        self
    }
}
