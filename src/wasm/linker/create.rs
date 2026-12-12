// audited: 2026-12-07
//! Builds the Wasmtime linker: each submodule registers one family of `elle::rt_*` host functions.
//!
//! docs/impl/wasm.md

use super::*;

// Re-export the `Value` that `linker.rs` imports, so the `closure` submodule
// can reach it as `super::Value` and `linker.rs` keeps consuming its own import
// (otherwise it would read as unused).
pub(super) use super::Value;

// Host-function registrations are split by concern; each submodule's `register`
// installs one cohesive family of `elle::rt_*` imports. `create_linker` calls
// them in a fixed order — the registration order itself is behavior-preserving
// (Wasmtime resolves imports by name), but keeping it stable keeps diffs and
// debugging predictable.
mod call;
mod closure;
mod fiber;
mod params;
mod tailcall;

/// Register host functions and return a Linker.
pub fn create_linker(engine: &Engine) -> Result<Linker<ElleHost>> {
    let mut linker = Linker::new(engine);

    call::register(&mut linker)?;
    closure::register(&mut linker)?;
    params::register(&mut linker)?;
    tailcall::register(&mut linker)?;
    fiber::register(&mut linker)?;

    Ok(linker)
}
