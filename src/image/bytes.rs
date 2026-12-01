// audited: 2026-11-30
//! The bytes transport: a value's image as bytes under the bytes column, and bytes hydrated into a value.
//!
//! docs/impl/send/bytes.md
//! docs/impl/image/hydration.md

use crate::symbol::SymbolTable;
use crate::value::fiberheap::FiberHeap;
use crate::value::Value;

use super::{dump, Hydrated, ImageError, ImageSource, Policy};

/// The image of `root`'s graph under the bytes column: a data image whose
/// static-region watermark is zero. Two encodings of one graph are
/// byte-identical.
pub fn encode(
    heap: &mut FiberHeap,
    symbols: &SymbolTable,
    root: Value,
) -> Result<Vec<u8>, ImageError> {
    dump::image(heap, symbols, root, Policy::Bytes, 0)
}

/// Hydrate `bytes` into `heap` through an anonymous file, and answer the root
/// with its region at one reference, the caller's. A refusal leaves no region
/// behind.
pub fn decode(
    heap: &mut FiberHeap,
    symbols: &mut SymbolTable,
    bytes: &[u8],
) -> Result<Hydrated, ImageError> {
    super::hydrate(heap, symbols, &ImageSource::from_bytes(bytes)?)
}

impl ImageError {
    /// The keyword a refusal's `:cause` names it by, which a program reads in
    /// place of the message. An encode names a value its column refuses
    /// `unsendable`, and every other refusal by its kind.
    pub fn cause(&self, encoding: bool) -> &'static str {
        match self {
            ImageError::Unsupported(_) if encoding => "unsendable",
            ImageError::Unsupported(_) => "unsupported",
            ImageError::Io(_) => "io",
            ImageError::Fingerprint { .. } => "fingerprint",
            ImageError::Unaligned { .. } => "unaligned",
            ImageError::Sources { .. } => "sources",
            ImageError::Corrupt(_) => "corrupt",
        }
    }
}
