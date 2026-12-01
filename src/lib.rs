// audited: 2026-12-01
//! The Elle library: the compiler pipeline, the VM and its runtime, and the entry points an embedder or a binary drives.
//!
//! docs/embedding.md
//!
//! ## Quick Start
//!
//! The recommended embedding entry point is [`Runtime`](runtime::Runtime). It
//! installs the contexts, registers primitives and loads the stdlib, and on
//! drop it runs the RC-driven process-teardown sweep
//! (docs/impl/region/rules.md). `elle foo.lisp` and the REPL use the same
//! lifecycle through [`program`].
//!
//! ```
//! use elle::pipeline::eval;
//! use elle::runtime::Runtime;
//!
//! let mut rt = Runtime::new();
//! // The instance's three disjoint capabilities: the VM, the symbol table, and
//! // its own compile state. Two `Runtime`s on one thread are isolated — each
//! // names its own here.
//! let (vm, symbols, cctx) = rt.parts();
//! let result = eval("(+ 1 2 3)", symbols, vm, cctx, "<example>").unwrap();
//! // `rt` dropping here tears the runtime down by RC; only the native-fn
//! // primitives (immediates, no region) persist. `rt.teardown()` runs it
//! // explicitly and returns the observable region census.
//! ```
//!
//! The lower-level pieces remain available for embedders that manage the VM,
//! symbol table, and compile context themselves (no automatic teardown). They
//! compile core.lisp, prelude.lisp and stdlib.lisp from source; only a
//! [`Runtime`](runtime::Runtime) boots from the boot image
//! (docs/impl/image/boot.md).
//!
//! ```
//! use elle::{eval, init_stdlib, register_primitives, SymbolTable, VM};
//! use elle::pipeline::CompileCtx;
//!
//! // `eval` expands on the VM it is given, and a compile context refuses a VM
//! // on another heap (docs/pipeline.md), so the VM shares the context's heap.
//! // The context's boot records each name it defines in `symbols`, so a
//! // prelude macro displays by name.
//! let mut symbols = SymbolTable::new();
//! let mut cctx = CompileCtx::new(&mut symbols);
//! let mut vm = VM::new_with_heap(cctx.heap_ptr());
//! register_primitives(&mut vm, &mut symbols);
//! // Compile-time state and the symbol table are explicit per-instance
//! // capabilities. Point the VM at both (so runtime `eval`/`import` and value
//! // name-resolution resolve against THIS instance) and thread them through
//! // every pipeline call.
//! vm.set_compile_ctx(&mut cctx as *mut CompileCtx);
//! vm.set_symbols(&mut symbols as *mut SymbolTable);
//! init_stdlib(&mut vm, &mut symbols, &mut cctx);
//!
//! let code = "(+ 1 2 3)";
//! let result = eval(code, &mut symbols, &mut vm, &mut cctx, "<example>").unwrap();
//! ```
//!
//! ## Architecture
//!
//! Source → Reader → Syntax → Expander → Analyzer → HIR → Lowerer → LIR →
//! Emitter → Bytecode → VM. The VM is stack-based for operands and
//! register-addressed for locals; the JIT, MLIR and WebAssembly tiers compile
//! from the LIR (src/overview.md).

#![allow(clippy::result_large_err)]

// No custom global allocator outside the unit-test build, which counts
// through `testalloc`. Arena pages use mmap directly (bypassing the global
// allocator entirely), and the remaining allocations (tracking vecs, mutable
// collections, Rc boxes) are moderate-throughput enough that the system
// allocator is sufficient.

/// The elle version. Single source of truth: `[package] version` in the root
/// `Cargo.toml`. Every user-visible version string (REPL banner, `--help`
/// header, LSP `serverInfo`, the `(elle/version)` primitive) must derive from
/// this constant so a release bumps exactly one line.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The user-facing banner line derived from [`VERSION`].
pub const BANNER: &str = concat!("Elle v", env!("CARGO_PKG_VERSION"));

#[macro_use]
pub mod trace;
pub mod arithmetic;
pub mod compiler;
pub mod config;
pub mod dump;
pub mod epoch;
pub mod error;
pub mod ffi;
pub mod formatter;
pub mod hir;
pub mod image;
pub mod io;
#[cfg(feature = "jit")]
pub mod jit;
pub mod lint;
pub mod lir;
pub mod lsp;
#[cfg(feature = "mlir")]
pub mod mlir;
pub mod namehash;
pub mod path;
pub mod pipeline;
pub mod plugin;
#[allow(improper_ctypes_definitions)]
pub mod plugin_api;
pub mod port;
pub mod program;
// `#[macro_use]`: the `type-error` macros of `primitives::arg` also serve the
// VM opcode handlers, and `vm` is declared after this.
#[macro_use]
pub mod primitives;
pub mod reader;
pub mod repl;
pub mod rewrite;
pub mod runtime;
#[cfg(test)]
pub(crate) mod scratch;
pub mod segment;
pub mod signals;
pub mod symbol;
pub mod symbols;
pub mod syntax;
#[cfg(test)]
mod testalloc;
pub mod value;
pub mod vm;
#[cfg(feature = "wasm")]
pub mod wasm;

pub use compiler::Bytecode;
pub use error::SourceLoc;
pub use lint::{
    cli::{LintConfig, Linter, OutputFormat},
    diagnostics::{Diagnostic, Severity},
};
pub use pipeline::{
    analyze, analyze_file, compile, compile_file, eval, eval_all, eval_file, AnalyzeResult,
};
pub use primitives::{init_stdlib, register_primitives};
pub use reader::{read_str, Lexer, Reader};
pub use symbol::SymbolTable;
pub use symbols::{SymbolDef, SymbolIndex, SymbolKind};
pub use value::CodeUnit;
pub use value::Value;
pub use vm::VM;
