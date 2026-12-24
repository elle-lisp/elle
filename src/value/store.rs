// audited: 2026-12-24
//! The mutable stores: each mutable container's contents, read through a guard and written by the funnels.
//!
//! docs/impl/mutable.md
//! docs/impl/region/rules.md
//! docs/impl/graphemes.md
//!
//! A store's read is public and a store's write is visible only inside
//! `value/`. The funnels in `value/arena/mutate.rs` call the writes, each
//! beside the region tracking its store needs, and `value/build/mutable.rs`
//! calls the constructors. A write that overlaps a live read guard panics with
//! "already borrowed". The `@array`, `@string` and `@bytes` stores are one
//! extent type, generic over what it holds. The `@set` and `@struct` stores
//! keep their entries in a B-tree whose nodes lie in one such extent. A box's
//! or capture cell's store is its one value, inline in the shell. A string's
//! shell, mutable or not, also holds its grapheme cache.

mod array;
mod bytes;
mod cell;
mod extent;
mod graphemes;
mod set;
mod structs;
mod tree;

pub use array::{ArrayRead, ArrayStore};
pub use bytes::{ByteRead, ByteStore};
pub use cell::CellStore;
pub use extent::{Extent, ExtentRead};
pub use graphemes::GraphemeCache;
pub use set::{SetRead, SetStore};
pub use structs::{StructRead, StructStore};
pub(in crate::value) use tree::Put;
