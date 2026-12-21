// audited: 2026-12-20
//! The primitives module tree: every primitive table, the definition and
//! registration types, and the shared argument and access helpers.
//!
//! src/primitives/overview.md
#[macro_use]
pub mod arg;
#[macro_use]
pub mod def;
pub mod defmeta;
pub mod effect;

pub mod access;
pub mod allocator;
pub mod arena;
pub mod arithmetic;
pub mod array;
pub mod bitwise;
pub mod r#box;
pub mod bytes;
pub mod chan;
pub mod collection;

pub mod comparison;
pub mod compile;
pub mod concurrency;
pub mod config;
pub mod convert;
pub mod ctx;
pub mod debug;
pub mod disassembly;
pub mod display;
pub mod docs;
pub mod ffi;
pub mod fiber_introspect;
pub mod fibers;
pub mod fileio;
pub mod format;
pub mod formatspec;
pub mod image;
pub mod intrinsics;
pub mod introspection;
pub mod io;
pub mod json;
pub mod kwarg;
pub mod list;
pub mod loading;
pub mod logic;
pub mod lstruct;
pub mod math;
pub mod memory;
pub mod meta;
pub mod module_init;
pub mod modules;
pub mod net;
pub mod package;
pub mod parameters;
pub mod path;
pub mod ports;
pub mod posix;
pub mod read;
pub mod registration;
pub mod registry;
pub mod seq;
pub mod sets;
pub mod signature;
pub mod sort;
pub mod spec;
pub mod stream;
pub mod string;
pub mod structs;
pub mod subprocess;
pub mod time;
pub mod traitregistry;
pub mod traits;
pub mod types;
pub mod unix;
pub mod usage;
pub mod watch;
pub use def::{PrimitiveDef, PrimitiveMeta};
pub use docs::help_text;
pub use module_init::init_stdlib;
pub use registration::{build_primitive_meta, register_primitives};
pub use registry::{prim_def, prim_id_of, prim_table_snapshot};
