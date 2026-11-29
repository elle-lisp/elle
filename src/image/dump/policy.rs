// audited: 2026-11-29
//! The message policy: which of four configurations a seal runs under.
//!
//! docs/impl/send.md
//! docs/impl/send/walk.md

/// A column of the policy table (docs/impl/send.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// The boot image's strict policy.
    Boot,
    /// An environment dump, with `&allow-mutable` or without.
    Environment { allow_mutable: bool },
    /// A move to another store of this process.
    Move,
    /// Bytes for another process.
    Bytes,
}
