# WASM Backend

<!-- audited: 2026-12-01 -->

The WASM backend compiles Elle programs to WebAssembly and runs them under
Wasmtime, over the same front end the bytecode VM uses.

> **Feature-gated:** The WASM backend requires `--features wasm` at build
> time. It is disabled by default to reduce binary size. `make elle-wasm`
> builds it as binaries of their own ([bins](../../bins/overview.md)). A `wasm`
> build carries WebAssembly as its one optimizing tier: the JIT is off in it,
> and only such a build accepts `--wasm=` ([config.md](../config.md)).

It is an alternative to the bytecode VM, sharing that front end
(reader → expander → analyzer → HIR → LIR) and replacing everything below it.

## Quick start

```bash
# Full-module WASM backend
elle --wasm=full script.lisp

# With disk cache (amortizes Wasmtime compilation)
elle --wasm=full --cache=target/elle-wasm script.lisp

# Debug output (host call tracing)
elle --wasm=full --debug-wasm script.lisp

# Dump the generated WASM module
elle --wasm=full --wasm-dump script.lisp
# => writes /dev/shm/elle-wasm-dump.wasm (inspect with wasm-tools)

# Without stdlib (for testing the emitter in isolation)
elle --wasm=full --wasm-no-stdlib script.lisp

# Tiered mode: compile individual hot closures to WASM during VM execution
elle --wasm=11 script.lisp
```

## Architecture

```text
LIR → WasmEmitter → WASM module bytes → Wasmtime → execution
```

Two execution modes:

- **Full-module** (`--wasm=full`): compiles stdlib + user code as a
  single WASM module. Replaces the bytecode VM entirely. Supports
  closures, fibers, yield, tail calls, I/O, and the async scheduler.
  Missing: `eval` (dynamic compilation).

- **Tiered** (`--wasm=N`): compiles individual hot closures
  to WASM on demand during bytecode VM execution. Complements the VM
  rather than replacing it. A closure runs on the tier from its Nth call, so
  `--wasm=1` compiles it on the first. The tier counts the calls itself,
  because a `wasm` build has no JIT tier to share a count with. The tier
  holds no park, so it compiles only a function that cannot signal: no
  yield, no tail call, and nothing that can raise, since an error parks. The
  tier keys each compiled module, and each closure it refused, by the
  closure's bytecode address, so each entry pins that code region
  ([jit.md](jit.md)).

Code on either mode charges no fuel and reads no kill word
([runtime](../runtime.md)); a kill lands at the next charge site the VM runs.

### Pipeline (full-module)

```text
1. Inline the user source's includes and shape its top level (build_user_source)
2. Read the stdlib and the user source apart → expand → analyze → lower
   → LIR (compile_file_to_lir_with_prelude)
3. Collect nested closures from MakeClosure instructions
4. Emit each closure as a WASM function (emit_closure_function)
5. Emit entry function (emit_function)
6. Package into a WASM module with imports, table, memory
7. Compile via Wasmtime (cranelift) → native code
8. Instantiate and call __elle_entry
```

In step 1 the user code takes one of two shapes. A program that defines a
top-level name twice keeps its **definitions** at the file-letrec top level.
`build_scheduled_toplevel` wraps only runs of consecutive **expressions** in
`(ev/run (fn [] …))`. It keeps their order, so a spawn and its join stay in one
scheduler session. This is the source-level analogue of the VM's
`execute_scheduled`, which wraps the scheduler around already-top-level-analyzed
bytecode. It keeps the definitions under the file's rules rather than a function
body's ([bindings](../bindings.md)). Every other program is wrapped whole in one
`(ev/run (fn [] …))`, so a top-level `def`'s value runs in a closure rather than
in the entry function.

In step 2 the stdlib and the user source are two texts, and neither reads
under the other's epoch. The stdlib is written in the current epoch. A user
file may declare an older one whose lexicon differs: under epoch 20 a `;` is a
splice, where the stdlib's `;` starts a comment. So each text reads under the
lexicon its own declaration selects and migrates from its own epoch, and only
the forms join, the stdlib's first ([lexicon](lexicon.md)). Step 1 reads the
user source under its own lexicon too. Pinned by `wasm::tests::epoch`.

Compiling the stdlib into the module (step 2) makes stdlib callable from WASM at
**runtime** — but it does nothing for **compile time**. Macro expansion in
step 2 runs on the compile context's macro VM. A prelude or user macro's
transformer body may call a stdlib function while expanding: `assert`'s
transformer calls `pair?` to detect a comparison form. So `eval_wasm_raw`
also boots a host runtime with the stdlib registered in its compile context,
as the bytecode runtime boots: from the boot image when one hydrates, from
source otherwise ([boot.md](image/boot.md)). Without it, expansion fails with
`undefined variable: pair?` before any WASM is emitted.

The two mechanisms are independent: the compiled stdlib serves runtime calls,
and the host runtime's stdlib serves macro expansion. User references still
bind to the spliced letrec definitions (lexical scope shadows the registered
exports), so the emitted WASM calls the compiled stdlib.

A *compound* literal is built at emit time and baked into the const pool. Each
quoted **symbol** inside one (`(quote (= a 2))`, which `assert`'s comparison
branch emits) is interned into the driving instance's table, which records the
name the instance prints. Every path hands the emitter that table
(`WasmEmitter::symbols`): the full-module path its host runtime's, and the
tiered path the table of the VM that compiles the closure.

### Value representation

Elle values are 16 bytes: `(tag: u64, payload: u64)`. In WASM, each
value occupies two `i64` locals (tag + payload). Immediate values
(int, float, nil, bool) are constructed directly in WASM, and a symbol or
keyword constant loads from the const pool. Heap values (strings, arrays,
closures, etc.) live on the host behind opaque `u64` handles — the payload is
a handle index into the host's `HandleTable`.

### Host function interface

WASM code calls the host for operations that need Rust heap access:

| Import | Purpose |
|--------|---------|
| `call_primitive` | Imported and never called: `rt_call` reaches every primitive |
| `rt_call` | Call a closure, NativeFn, or parameter |
| `rt_load_const` | Load a heap constant from the pool |
| `rt_data_op` | Cons, car, cdr, array ops, lbox, struct ops |
| `rt_make_closure` | Build a closure value from captures + metadata |
| `rt_push_param` / `rt_pop_param` | Dynamic parameter binding |
| `rt_prepare_tail_call` | Resolve tail call target, build callee env |
| `rt_yield` | Save suspension frame for yield/yield-through |
| `rt_get_resume_value` | Load the resume value after suspension |
| `rt_load_saved_reg` | Restore a saved register during resume |
| `rt_emit` | The capability gate on a literal emit: the value and signal it parks on |

### Closure calling convention

Closure WASM type: `(env_ptr: i32, args_ptr: i32, nargs: i32, ctx: i32) -> (tag: i64, payload: i64, status: i64)`

- `env_ptr`: byte offset into linear memory where the closure's
  environment is laid out as `[captures][params][locals]`, each slot
  16 bytes (tag + payload).
- `ctx`: resume state (0 = initial call, >0 = resuming after yield).
- `status`: 0 = normal return, >0 = suspended (resume state ID).

A compiled function reports on **two channels, and both must be read**.
`status` says whether the function parked. The `SignalBits` it raised
go to `SIGNAL_SLOT`, the 8 bytes at the base of linear memory. A function
can park carrying `:io` or `:error` (`status > 0`, signal on the frame), halt
(`status = 0`, signal set), or return a value (both clear).

Tail calls use `return_call_indirect` (WASM tail-call proposal) via
`rt_prepare_tail_call`, which resolves the target and builds the
callee's env at the caller's env position.

### `rt_call` and the suspended flag

`rt_call` returns four words: `(tag: i64, payload: i64, signal: i64,
suspended: i64)`. `suspended` is the host's answer to "must my caller
park?", and the emitted code branches on it alone. Every signal but a halt
parks the caller, an error included.

Emitted code must not derive that answer from the signal word. The
callee's signal is its own vocabulary — `:io`, `:wait`, a user bit — and
which of those park is the interpreter's rule, not the emitter's.
`signals::dispatch::parks` owns it, and `rt_call` applies it once so the
tiers cannot disagree.

Testing a bit instead costs correctness twice over. A suspending signal
need not carry any particular bit, and `fiber/emit` of a bare `|:io|` does
not. So a bit test misses the park, captures no continuation frame, and drops
the code after the suspend; the fiber then returns its resume value.
And a host that answers "suspended" by OR-ing a bit back onto the signal
puts that bit where programs can see it: `fiber/bits` reports
`|:io :yield|` where the VM reports `|:io|`. Pinned by
[wasm-suspend-not-by-bit.lisp](../../tests/impl/wasm-suspend-not-by-bit.lisp).

`(yield v)` and `(error …)` both compile to an `Emit` terminator, both
route through `rt_yield`, and both park, because an error unwinds nothing
([unwind.md](region/unwind.md)). `handle_wasm_result` reads the signal off
the frame `rt_yield` pushed. An error nothing catches reaches the root
driver, which drops the parked chain and reports the error.

No host call path sees an `Emit`, so the terminator calls `rt_emit` before it
parks. Where the driven fiber withholds a bit the emit names, `rt_emit`
answers the denial payload and the blocked bits, and the frame parks on those
([emit.md](../signals/emit.md)). `rt_yield` cannot ask the question itself,
because every park site calls it, and a frame that parks behind a callee's
denial carries that denial's withheld bits.

### Callee dispatch spectrum

`rt_call` and `rt_prepare_tail_call` resolve the target value and dispatch
on its runtime type, mirroring the interpreter's `call_inner` /
`tail_call_inner` so every callee shape behaves identically across tiers:

- **Compiled closure** (`wasm_func_idx` set) — the common case; run in the
  module's function table (or a pre-compiled per-closure `Module`).
- **NativeFn** / **parameter** — dispatched host-side directly.
- **Bytecode closure** (`wasm_func_idx == None`) — [core.lisp](../../src/core.lisp), the prelude,
  and any closure the module never compiled run via the host VM
  (`run_bytecode_closure`); only stdlib is compiled into the full module.
- **Callable collection** — a struct/array/set/string/bytes applied as a
  function (`(struct :k)`, `(arr i)`, `(set x)`) indexes the collection via
  the shared `call_collection` path (`run_collection_call`). The async
  scheduler's request dispatch relies on this: `handle-wait` reads
  `(request :op)` / `(request :fiber)` off a struct request.

The last two are the host-VM fallbacks: without them a call reaching a
bytecode closure or a collection-as-function raises a `cannot call …` type
error that terminates the compiled entry. Pinned by
[wasm-bytecode-closure-call.lisp](../../tests/lang/wasm-bytecode-closure-call.lisp)
and [wasm-collection-call.lisp](../../tests/lang/wasm-collection-call.lisp).

### The capability gate on a native call

Every host path that reaches a native tests the calling fiber's withheld set
first. `ElleHost::capability_denial` asks `VM::capability_blocked`
([signal.rs](../../src/vm/signal.rs)) what that fiber may not spend, and a
non-empty answer denies the call instead of running it.

Four host paths reach a native, and all four ask: `rt_call`,
`rt_prepare_tail_call`, the `call_primitive` import, and the tiered linker's own
`rt_call`. This tier never installs the fiber it drives as `vm.fiber`, so the
host reads the driven fiber's withheld set off its own stack of driven fibers
(`DrivenFiber`, [host.rs](../../src/wasm/host.rs)), and reads `vm.fiber` only
for top-level code. It builds the denial through the shared
`VM::build_denial_payload`.

The native's `NativeCtx` carries that same set, so a fiber the native creates and
a thread it spawns inherit the driven fiber's denials, not the top-level fiber's.
A resume adds the resumer's set to the fiber it drives, as `with_child_fiber`
does on the VM. [capabilities.md](../signals/capabilities.md) states both rules.

The denial travels back as the call's own signal, classified by the same
`parks` rule as any other — never by a test on the denied bits. Where
the fiber then comes to rest is its own mask's answer: `:paused` holding the
payload where the mask names the denied bit, propagating to the resumer where it
does not. The handle table that `value_to_wasm` inserts the payload into is what
keeps the payload alive, which is this tier's escape route for any value a call
hands back. A fiber therefore reads the same `{:error :capability-denied …}`
struct whichever tier ran its body. Pinned by
[caps-wasm-host.lisp](../../tests/lang/caps-wasm-host.lisp) and
`wasm::tests::caps`.

### Suspension and resume

A function that may signal parks at every place a signal can leave it: each
`Emit`, each call, and each instruction that may raise (`Op::may_raise`).
An error parks like a yield, so a call to a callee that only raises is a park
site too.

1. The emitter splits each block after every park site, and gives each site a
   resume state ID and a resume entry. A resume entry is a case of the
   dispatch loop that delivers the restart value into the site's result.
2. On a park, the site spills the registers and local slots live after it
   to `ARGS_BASE`, and `rt_yield` saves them as a `WasmSuspensionFrame` on
   the host. The env stack begins above the widest such spill, as it does
   above the widest call's args.
3. On resume, the `ctx` parameter is non-zero. The resume prologue restores
   every saved slot once, then selects the state's case through the dispatch
   loop.
4. When a callee or a host operation parks, its caller's frame is saved too,
   forming a chain. `drive_resume_chain`
   ([resume.rs](../../src/wasm/resume.rs)) walks the chain.

The dispatch loop orders its cases so that each resume entry sits between the
block that ends at its site and the block after it
([layout.rs](../../src/wasm/layout.rs)). A forward edge is a plain `br`, and
only a branch back goes round the loop, because Wasmtime merges every value
the loop carries once for each edge into the loop header.

A resume entry still costs Wasmtime one merge per value live across its site.
A module with a park site at every call therefore compiles several times
slower than one that parks only at suspending calls. A function with hundreds
of calls and hundreds of values live across them spills past the WASM
per-function size limit, and the module fails to parse.

### Cross-thread spawn (dual-compiled bytecode)

`sys/spawn`/`sys/spawn-vm` deep-copy a closure to a fresh OS-thread **bytecode**
VM and run it there — WASM functions are not callable off the main store. So the
full-module emitter *dual-compiles*: alongside the WASM body it emits ordinary
bytecode for every closure (`emit_module_with_lambdas`), writing each closure's
payload into a code unit of the module's own. The host holds that unit and the
closures' headers as `closure_bytecodes`. When `rt_make_closure` builds a WASM
closure value it builds the code object from that payload, so a spawned worker
can run `template.code()` on the VM.

The code half travels whole, through `PayloadParts::wasm_closure`
([region/template.md](region/template.md)). Every field of it earns the trip.
The child table is the loudest: a closure's bytecode `MakeClosure` instructions
index it, so a code object built without it leaves the table empty and the
worker panics on its first `MakeClosure` ([closure.rs](../../src/vm/closure.rs)).
The two release tables are the quietest, and are what an abandoned frame on that
worker walks. Pinned by `wasm::tests::closure`.

### Register allocation

LIR uses SSA-style virtual registers (unlimited). The register
allocator ([regalloc.rs](../../src/wasm/regalloc.rs)) compacts them:

- Cross-block registers get dedicated WASM locals.
- Within-block registers share locals from a pool (greedy linear scan).

A WASM function declares every local up front, so the compacted count is what
the module pays. `--debug-wasm` prints each closure's `virtual regs → slots`;
over a stdlib module the widest functions come out around a third of their
virtual-register count.

## Performance

Every `--wasm=full` run prints its own `[wasm]` line — the LIR, emission,
wasmtime-compile and execute times of that program, and the size of the module.
Read the run rather than a number written down here: the tier is not on any
production workload, so a figure in this document ages with nothing to fail.

### What's fast

- Integer and float arithmetic (inline WASM i64/f64 ops)
- Comparisons and boolean logic (inline tag checks)
- Local variable access (WASM locals, no memory traffic)
- Tail calls (WASM `return_call_indirect`, no stack growth)
- Repeated runs with `--cache`, which skips the wasmtime compile

### What's slow

- Every closure call crosses the host boundary twice, through `rt_call` and a
  wasmtime trampoline, where the bytecode VM dispatches directly
- Every heap data operation (cons, car, cdr, array-ref, lbox) is a
  host call via `rt_data_op`
- A cold wasmtime compile of the stdlib module, which is megabytes of WASM

### Improvement path

1. **Inline closure calls**: emit `call_indirect` for calls to
   closures in the same module, preparing the env in WASM instead of
   crossing to the host. Requires tracking known closure targets at
   the LIR or emitter level.

2. **Inline data operations**: tag checks are already inline. Next:
   LBox load/store via a linear-memory side table, then cons cell
   caching for list traversal.

3. **Separate stdlib compilation**: compile stdlib as a separate WASM
   module, cached independently. Link user code against it.

### The Cranelift underneath

Wasmtime compiles through the same Cranelift the JIT uses. A debug build
compiles it optimized, and its version moves with the JIT's
([cranelift.md](cranelift.md)).

## Full-module coverage and its two teardown/lowering invariants

`make smoke-wasm` runs both suites on a `wasm` build, `elle-wasm` and its rig
`elle-rig-wasm` ([bins](../../bins/overview.md)). It runs the language suite
through `elle test` on `elle-wasm` ([testing](../testing.md)). It runs the
implementation suite on the rig under each file's sidecar
([rig](../../rig/overview.md)), which is where the tiered backend's files run.
Each forces its closures onto the tier with `compile/run-on :wasm`, and skips
itself on a build without the backend. It then runs both suites on the rig
under the profile [wasm-full.toml](../../tests/impl/profiles/wasm-full.toml),
less the files the Makefile's `WASM_SKIP` names: dynamic compilation (`eval`)
is not a WASM backend feature.

The full-module tier, and only this tier, must uphold two invariants. Each is
invisible on the VM/JIT path, and each is pinned by a specific suite file that
one of those passes runs.

- **every io-backend strands to the heap's teardown.** Every region instruction
  is a structural no-op on this tier: its emitter lowers each to nothing
  ([dispatch.rs](../../src/wasm/instruction/dispatch.rs)). So a scheduler I/O
  backend is never reclaimed during execution. That backend is a heap
  `ExternalObject` (`Value::external("io-backend", …)`). Its pending table
  holds the operands of every operation submitted and not yet reaped at exit,
  such as a POSIX signal waiter or a spawned-process waiter. Where the VM strands one
  backend, this tier strands every one.

  What handles them is not this tier's. `FiberHeap::quiesce_io_backends`
  drains each before the region sweep, on every tier, because the VM reaches
  the same state whenever a program ends without dropping its backend
  ([an operation in flight](io/inflight.md)). This tier shows it on the widest
  range of programs, so it is the coverage that pins it. Canonical
  reference: [posix.lisp](../../tests/lang/posix.lisp).

- **a fn-local reassigned mutable binding's slot is never value-route decref'd +
  nil-stamped.** `allocate_slot` gives such a binding its own never-reused stack
  slot, holding a live value for the binding's whole scope. The region analysis
  can still keep a spurious assign-value region for an immediate-valued counter
  (`(assign ii (%add ii 1))`) whose `decref_point` lands inside the loop. The
  lowerer's value-route release would nil-stamp that slot before the increment
  reads it. The emitter's inline `BinOp Add` would then read `Nil` as 0, and
  the counter would stick so the loop never terminates.

  `emit_decrefs_for` refuses the value route for any slot in
  `reassigned_local_slots` (fed from `RegionInfo::reassigned_local_bindings`):
  an over-keep, never a mid-scope nil-stamp. The VM/JIT (bytecode-derived LIR)
  never take this lowering. The branch-result-loop nil-stamp guard is
  untouched, because the suppression keys on the slot's binding, not the
  branch-union region
  ([region-branch-result-loop-uaf.lisp](../../tests/impl/region-branch-result-loop-uaf.lisp)
  stays green). Canonical reference:
  [region-capture-cell-loop-uaf.lisp](../../tests/impl/region-capture-cell-loop-uaf.lisp).

## Testing

CI gates on `make check-wasm` only: the feature compiles, the full-module tier
boots one module, and the `[wasm]` marker proves the tier engaged. The suite
passes below do not gate CI while the tier carries no production workloads.

```bash
# Build gate: feature compiles, tier boots (the CI gate)
make check-wasm

# Both suites on a wasm build: the language suite on elle-wasm, the
# implementation suite on its rig, then both suites under the wasm-full profile
make smoke-wasm

# Individual tests
elle-wasm --wasm=full tests/lang/arithmetic.lisp
elle-rig-wasm --profile tests/impl/profiles/wasm-full.toml tests/impl/region-capture-cell-loop-uaf.lisp

# Tiered backend test, on the wasm build's rig
elle-rig-wasm tests/impl/wasm-tier.lisp

# Rust-side WASM tests — the feature is off by default, so name it
cargo test -p elle --lib --features wasm wasm::
```

## The module cache is a cache

`--cache=path` stores each compiled module as a serialized wasmtime artifact
named for a hash of the WASM bytes it was compiled from. Those bytes are the
only thing the name captures, and they are not the whole of what the artifact
depends on. `Module::deserialize` accepts an artifact only from the wasmtime
that wrote it, and refuses one written by any other version.

So a read that yields no usable module is a MISS, not an error. The compiler
falls back to compiling the WASM fresh and overwrites the entry, which repairs
the cache in place. The same fallback covers every other reason the bytes on
disk may be unusable — a truncated write, a file another tool put there, a
host whose CPU features no longer match.

The alternative is to fail the run, and it fails it for good: nothing in the
program deletes the entry, so every later run reads the same unusable bytes
and stops the same way. An upgrade would strand every user holding a warm
cache until they cleared it by hand, and the error naming a wasmtime version
gives no hint that a directory is what needs deleting. A cache that cannot
miss is not a cache.
`wasm::tests::cache::cache_entry_that_cannot_be_deserialized_recompiles` pins
the fallback on both cached paths.

## The caches hold one build's entries

Three caches live beneath the `--cache=` directory: the compiled modules, and
the wasmtime compile cache of each engine, the full-module one in
`incremental` and the tiered one in `tiered`. All three sit in `wasm/<build>/`,
where `<build>` hashes the executable's length and modification time, the
identity the warm cache keys on ([boot.md](image/boot.md)). A binary that
cannot read its own identity caches nothing, and precompiles no closure.

The first time a process opens its build's directory, it removes every other
directory beside it. So a rebuild leaves the last build's entries behind
rather than every build's, which is what keeps the directory bounded. Within
one build the entries still grow with each distinct program it compiles.

Two wasm builds that run side by side, such as `elle-wasm` and
`elle-rig-wasm`, evict each other at each start. The evicted build reads
misses and fails its writes, and the cache ignores both.

## CLI flags

| Flag | Effect |
|------|--------|
| `--wasm=full` | Full-module WASM backend |
| `--wasm=N` | Tiered WASM compilation, each closure from its Nth call |
| `--cache=path` | Disk cache for compiled WASM modules |
| `--debug-wasm` | Print host call traces to stderr |
| `--wasm-dump` | Write WASM bytes to `/dev/shm/elle-wasm-dump.wasm` |
| `--wasm-lir` | Print LIR before WASM emission |
| `--wasm-no-stdlib` | Skip stdlib (for emitter testing) |
| `--wasm-no-sparse-spill` | Spill every register at a suspend point, not the live ones |

---

## See also

- [the module map](../../src/wasm/overview.md) — which file each part of the
  backend lives in
- [impl/lir.md](lir.md) — LIR that the WASM emitter consumes
- [impl/vm.md](vm.md) — bytecode VM (full-module WASM replaces it; tiered complements it)
- [impl/jit.md](jit.md) — Cranelift JIT alternative
- [impl/mlir.md](mlir.md) — MLIR/LLVM tier-2 backend
- [impl/gpu.md](gpu.md) — GPU compute via SPIR-V + Vulkan
