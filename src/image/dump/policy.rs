// audited: 2026-11-29
//! The message policy: four columns, the row of the policy table each value falls in, and the verdict a column gives a row.
//!
//! docs/impl/send.md
//! docs/impl/send/walk.md
//! docs/impl/image/sealing.md
//!
//! An arm of the walk asks for its row's verdict and never names a policy, so
//! a new column is a new arm of `verdict` alone. The two checks of what only
//! this process can read live here too, because a column decides whether
//! either runs.

use std::fmt;

use crate::value::Value;

use super::ImageError;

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

impl fmt::Display for Policy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Policy::Boot => "boot",
            Policy::Environment { .. } => "environment",
            Policy::Move => "move",
            Policy::Bytes => "bytes",
        })
    }
}

/// A row of the policy table. Immutable data, syntax, parameters, closures
/// and their code are body in every column, so no arm asks about them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    /// A mutable store.
    Mutable,
    /// A capture cell of a binding no code assigns.
    SettledCell,
    /// Any other capture cell.
    Cell,
    /// A traits slot that names a default traitset.
    DefaultTraits,
    /// A standard-stream port that is a parameter's default.
    StdioDefault,
    /// A standard-stream port anywhere else.
    Stdio,
    /// A channel half, or an FFI type descriptor.
    ChannelOrType,
    /// A declared signal bit, or a native-fn outside the canonical tables.
    ProcessLocal,
    /// A closure a WASM module built.
    Wasm,
    /// A set or struct whose order reads an address.
    AddressOrder,
    /// A fiber, a thread handle, a file or socket port, an FFI handle or
    /// signature, a managed pointer, or any other external.
    Resource,
}

/// What a column does with a row (docs/impl/send.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    /// Copy it into the sealed region.
    Body,
    /// Copy a cell's content, with no cell between.
    Snap,
    /// Leave the slot to the receiving instance, which answers it itself.
    Rebuild,
    /// Carry the Rust-side object in a slot the sender reserves.
    Carry,
    /// Sort the copy again, because its members have new addresses.
    Sort,
    /// Fail the seal, naming the value and the policy.
    Refuse,
}

impl Policy {
    /// The verdict this column gives `class`: one cell of the policy table.
    pub(super) fn verdict(self, class: Class) -> Verdict {
        use Policy::{Boot, Bytes, Environment, Move};
        use Verdict::{Body, Carry, Rebuild, Refuse, Snap, Sort};
        match class {
            Class::Mutable | Class::Cell => match self {
                Boot
                | Environment {
                    allow_mutable: false,
                } => Refuse,
                Environment {
                    allow_mutable: true,
                }
                | Move
                | Bytes => Body,
            },
            Class::SettledCell => match self {
                Boot | Environment { .. } => Snap,
                Move | Bytes => Body,
            },
            Class::DefaultTraits => Rebuild,
            Class::StdioDefault => match self {
                Move => Carry,
                Boot | Environment { .. } | Bytes => Rebuild,
            },
            Class::Stdio | Class::ChannelOrType => match self {
                Move => Carry,
                Boot | Environment { .. } | Bytes => Refuse,
            },
            Class::ProcessLocal | Class::Wasm => match self {
                Move => Body,
                Boot | Environment { .. } | Bytes => Refuse,
            },
            Class::AddressOrder => match self {
                Boot | Environment { .. } => Body,
                Move => Sort,
                Bytes => Refuse,
            },
            Class::Resource => Refuse,
        }
    }

    /// The refusal of `what`, a value of `class`, under this column. An
    /// environment without its opt-in names the opt-in that would admit it.
    pub(super) fn refused(self, class: Class, what: impl fmt::Display) -> ImageError {
        let opt_in = Policy::Environment {
            allow_mutable: true,
        };
        let closed = matches!(
            self,
            Policy::Environment {
                allow_mutable: false
            }
        );
        let hint = if closed && opt_in.verdict(class) == Verdict::Body {
            "; deep-freeze it, or opt in with &allow-mutable"
        } else {
            ""
        };
        ImageError::Unsupported(format!("under the {self} policy, {what}{hint}"))
    }

    /// The refusal of a value this column carries, which no seal records
    /// until a parcel holds the carried object (docs/impl/send/parcel.md).
    pub(super) fn uncarried(self, what: impl fmt::Display) -> ImageError {
        ImageError::Unsupported(format!(
            "under the {self} policy, {what} is carried, and this seal records no carried value"
        ))
    }
}

/// The lowest bit a user declaration is handed. Below it are the built-ins and
/// the VM's own, which every process registers alike
/// (docs/signals/protocol.md).
const FIRST_USER_SIGNAL_BIT: u32 = 32;

/// Refuse a mask that names a signal this process declared, naming it.
///
/// Such a bit means whatever the registry handed out here, and no image
/// carries a signal table (docs/impl/image/sealing.md). The test is against
/// what the registry actually handed out rather than against the whole user
/// range. Signal inference sets high bits to mean "this may signal anything",
/// and those mean the same in the instance that hydrates them as in the one
/// that dumped them. A declared bit does not. `what` names the value the mask
/// is on, so a refusal points at the closure rather than at a number.
pub(super) fn portable_signals(
    bits: crate::value::fiber::SignalBits,
    what: &str,
) -> Result<(), ImageError> {
    let named = crate::signals::registry::with_registry(|registry| {
        registry
            .entries()
            .iter()
            .find(|e| e.bit_position >= FIRST_USER_SIGNAL_BIT && bits.has_bit(e.bit_position))
            .map(|e| e.name.clone())
    });
    match named {
        None => Ok(()),
        Some(signal) => Err(ImageError::Unsupported(format!(
            "{what} names the declared signal :{signal}, whose bit is this \
             process's own and no image carries a signal table"
        ))),
    }
}

/// The canonical name a native-fn crosses as, or a refusal naming the def.
///
/// A `prim_id` is an index into this process's registry, so only a name the
/// canonical tables carry can be resolved again elsewhere
/// (docs/impl/image/format.md).
pub(super) fn primitive_name(v: Value) -> Result<&'static str, ImageError> {
    let def = v
        .as_native_def()
        .ok_or_else(|| ImageError::Unsupported("a native-fn payload names no primitive".into()))?;
    match crate::primitives::registration::def_by_name(def.name) {
        Some(canonical) if std::ptr::eq(canonical, def) => Ok(def.name),
        _ => Err(ImageError::Unsupported(format!(
            "native-fn {} is outside the canonical primitive tables, so no name carries it",
            def.name
        ))),
    }
}
