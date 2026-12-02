# MLIR Backend

<!-- audited: 2026-12-02 -->

A tier-2 path that compiles a hot numeric function through MLIR and LLVM, in place of the Cranelift JIT.

> **Feature-gated:** The MLIR backend requires `--features mlir` at build
> time and a working LLVM 22 + MLIR install (the `melior` crate links to
> them). It is disabled by default. If your MLIR install lives outside the
> system prefix, set `MLIR_SYS_220_PREFIX` to its root in the `[env]` table
> of `~/.cargo/config.toml`. That file is per-user, so the repository
> carries no machine-specific paths.

The backend takes the frozen LIR of a hot, **GPU-eligible** function, read
through a `LirView` ([lir.md](lir.md)). It lowers it through the MLIR `arith`
/ `func` / `cf` / `memref` dialects, converts to the LLVM dialect, and compiles
it with the MLIR `ExecutionEngine`. The result is a native function pointer
called from the VM with C calling convention.

An `mlir` build carries this tier in place of the Cranelift JIT
([config](../config.md)), beside the bytecode VM, which runs what the tier
refuses. The same eligibility predicate also drives SPIR-V emission
for GPU dispatch (see [impl/spirv.md](spirv.md) and
[impl/gpu.md](gpu.md)).

## Pipeline

```text
LirView → lower_to_module → MLIR (arith/func/cf/memref)
        → PassManager(create_to_llvm) → LLVM dialect
        → ExecutionEngine::new           → native code
        → invoke_packed                  → i64 result
```

The eligibility check (`LirView::is_gpu_eligible`) is layered:

1. **Signal** — only `errors`-or-silent functions; no yield, I/O, FFI,
   or polymorphic.
2. **Structural** — `Arity::Exact(N)`, no mutable cells
   (`capture_params_mask == 0`, `capture_locals_mask == 0`).
   Immutable captures are allowed — they become extra parameters in
   the MLIR signature.
3. **Instruction whitelist** — every instruction and terminator must
   be GPU-safe (constants, `ValueConst` with numeric/bool/nil values,
   arithmetic, comparison, local slots, parameter/capture loads,
   `Jump` / `Branch` / `Return`).

A second, stricter predicate `is_mlir_cpu_eligible` additionally
checks that the returned register is reachable from numeric
operations only — nil constants are rejected because `i64(0)` can't
be distinguished from the integer `0` at rebox time. Bool/compare
returns are fine: the caller checks `ScalarType::Bool` and reboxes
with `Value::bool(result != 0)`. CPU dispatch uses the strict
predicate; GPU dispatch (where the caller reads i64s out of a buffer)
uses the looser one.

## Value model

MLIR sees a flat scalar world: every Elle value enters as `i64`.
Float parameters are bitcast i64→f64 at function entry; float
returns are bitcast f64→i64 before `func.return`. A `ScalarType`
tag (`Int`, `Float`, or `Bool`) tracks each SSA value's type for
dispatch between integer and float MLIR ops, and for reboxing
the result.

| Elle constant | MLIR encoding | ScalarType |
|---------------|---------------|------------|
| `Int(n)`      | `arith.constant n : i64` | Int |
| `Bool(b)`     | `0` or `1` | Bool |
| `Nil`         | `0` | Int |
| `Float(f)`    | `f.to_bits() as i64` | Float |
| Compare result | `arith.cmpi` → `arith.extui` to i64 | Bool |

Bool and Int are both i64 at the MLIR level; the distinction only
matters for reboxing (`Value::bool` vs `Value::int`) and for the
slot conflict check (Bool vs Int don't conflict; Float vs non-Float
do).

Local slots use `memref.alloca` of `memref<i64>` allocated in the
entry block — that handles cross-block phi-style patterns
(`StoreLocal` in one block, `LoadLocal` in another) without needing
to lower SSA φ nodes by hand. Within a block, LIR `Reg`s map directly
to MLIR `Value`s.

Comparisons emit `arith.cmpi` (returns `i1`) immediately followed by
`arith.extui` to `i64`. Branches compare the cond reg to `0` with
`cmpi ne` rather than truncating to `i1` — `trunci` would take the
low bit and read `2`, for example, as false.

## VM integration

`VM::try_mlir_call` ([mlir_entry.rs](../../src/vm/mlir_entry.rs)) is
consulted on every non-tail call the interpreter makes to a closure with LIR.
It:

1. Skips non-`is_gpu_candidate` closures (cheap field check).
2. Returns the cached engine result if available.
3. Returns early if the closure is in the rejection set.
4. Reads the count `call_inner` took of this call, and proceeds only once it
   reaches the MLIR threshold in the VM's runtime configuration. `call_inner`
   counts a call once, before it asks either compiled tier, so the count
   grows whether or not the JIT is on.
5. Runs `is_mlir_cpu_eligible` (full instruction walk).
6. Compiles via `MlirCache::compile`, caches the engine under the closure's
   bytecode with a pin on its code region, and invokes.

**Captures** are extracted from `closure.env[0..num_captures]`,
validated as numeric (int or float), unboxed to i64, and prepended
to the argument array. A `capture_types: u64` bitmask tracks which
captures are float.

**Arguments** are unboxed to i64: integers pass through directly;
floats are bitcast f64→i64 by the caller. A `param_types: u64`
bitmask (bit i = 1 means param i is float) is passed to
`lower_to_module`, which inserts `arith.bitcast(i64→f64)` at
function entry for float params.

The MLIR function signature is `[captures..., params...]`, all i64.
Both bitmasks are part of the cache key, an `MlirSig` beside the bytecode
address, so the same closure called with `(f 1)` vs `(f 1.0)` gets separate
compiled code. The two masks travel as one named pair, so a call site cannot
swap them. Non-numeric args or captures fall through to bytecode.

The result is reboxed based on the compiled function's return type:
- `ScalarType::Int` → `Value::int(result)`
- `ScalarType::Float` → `Value::float(f64::from_bits(result))`
- `ScalarType::Bool` → `Value::bool(result != 0)`

A compile failure joins the rejection set, so later calls do not retry it,
and the call runs in the interpreter. A failure while the compiled code
runs raises a structured `mlir-error`. Compiled code charges no fuel and reads
no kill word ([runtime](../runtime.md)): a budget never pauses it, and a kill
lands at the VM's next charge site after the call returns.

## MlirCache

`MlirCache` owns:

- A single `melior::Context` with all dialects registered (~4ms to
  create — done once). The SPIR-V compile borrows it too, and its bytes go
  to the VM's SPIR-V cache ([impl/spirv.md](spirv.md)).
- `engines` — the compiled functions, keyed by bytecode address and
  `MlirSig`. Each entry holds the engine, the function name, the return type,
  and a `CodePin`.
- `rejections` — the same keys for compiles that failed, each with a
  `CodePin`.

Both tables key by bytecode address, so each entry pins the code region its
key's payload lives in, as the JIT cache does ([jit.md](jit.md)). Without the
pin, a freed code region lets another function land at the same address, and
the cache would run the old function's engine on the new function's
arguments. An entry takes its key from its pin and never takes one beside it.
`VM::clear_code_pins` empties both tables before teardown releases the process
roots, and keeps the context.

The cache counts its compiles, and counts apart the ones that produced no
engine. The rig's `mlir/stats` reads the counts ([rig](../../rig/overview.md)).

The cache lives on the VM and is `unsafe impl Send + Sync` because
the VM is single-threaded; the engine and context are never accessed
concurrently.

## Files

| File | Content |
|------|---------|
| [src/mlir/mod.rs](../../src/mlir/mod.rs) | Module entry |
| [src/mlir/lower.rs](../../src/mlir/lower.rs) | LIR → MLIR (arith/func/cf/memref) |
| [src/mlir/execute.rs](../../src/mlir/execute.rs) | One-shot compile + invoke (`mlir_call`) |
| [src/mlir/cache.rs](../../src/mlir/cache.rs) | `MlirCache`: shared context + engine cache |
| [src/mlir/spirv.rs](../../src/mlir/spirv.rs) | LIR → SPIR-V (see [impl/spirv.md](spirv.md)) |
| [src/vm/mlir_entry.rs](../../src/vm/mlir_entry.rs) | `VM::try_mlir_call` dispatch |
| [src/lir/code/gpu.rs](../../src/lir/code/gpu.rs) | `is_gpu_eligible` / `is_mlir_cpu_eligible` over a `LirView` |

## Primitives

| Name | Signal | Purpose |
|------|--------|---------|
| `fn/gpu-eligible?` | errors | True if the closure passes `is_gpu_eligible` |
| `mlir/compile-spirv` | query+errors | Compile a closure to SPIR-V bytes (see [impl/spirv.md](spirv.md)) |
| `git` / `fn/git?` / `disgit` | query+errors | Cache SPIR-V bytes in the VM, by closure and workgroup size (see [impl/spirv.md](spirv.md)) |

## See also

- [impl/lir.md](lir.md) — the IR being lowered
- [impl/jit.md](jit.md) — the Cranelift JIT, the tier an `mlir` build replaces
- [impl/spirv.md](spirv.md) — the GPU lowering path that shares the eligibility check
- [impl/gpu.md](gpu.md) — end-to-end GPU compute via MLIR + SPIR-V + Vulkan
- [impl/differential.md](differential.md) — cross-tier agreement via `compile/run-on` and the runner's diverge status
