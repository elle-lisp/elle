# wasm

<!-- audited: 2026-11-30 -->

The WASM backend's modules: LIR becomes a WebAssembly module, and Wasmtime runs it against host functions that own every heap value.

[The WASM backend](../../docs/impl/wasm.md) holds the design: the two modes,
the value representation, the host imports, the calling convention, the
suspension protocol, the capability gate and the caches. This file maps the
modules and holds what the emitter and the host keep between them.

| Module | Holds |
|--------|-------|
| [mod.rs](mod.rs) | `eval_wasm`, the full-module entry point |
| [emit.rs](emit.rs) | The emitter's state; `emit_module`, and `emit_single_closure` behind the tiered gate |
| [emit/abi.rs](emit/abi.rs) | The import indices, the reserved slots of linear memory, and the data-operation codes |
| [emit/functions.rs](emit/functions.rs) | The module sections, and the entry and closure function bodies |
| [instruction.rs](instruction.rs) | One LIR instruction to WASM instructions, split by concern beneath it |
| [controlflow.rs](controlflow.rs) | The dispatch loop, each case's instructions, and the terminators |
| [layout.rs](layout.rs) | The order of the dispatch loop's cases |
| [suspend.rs](suspend.rs) | Park sites, the park itself, spill and restore, and block splitting |
| [liveness.rs](liveness.rs) | The slots live at each park site |
| [regalloc.rs](regalloc.rs) | Virtual registers compacted onto WASM locals |
| [outcome.rs](outcome.rs) | `CallOutcome`: what a call reports back to emitted code |
| [handle.rs](handle.rs) | `HandleTable`: the heap values a module's handles name |
| [host.rs](host.rs) | `ElleHost`: the handle table, the env stack, the driven fibers and the parked frames |
| [host/frames.rs](host/frames.rs) | Each fiber's parked frames, front first |
| [host/io.rs](host/io.rs) | Top-level I/O with no scheduler to take it |
| [linker.rs](linker.rs) | The host functions the module imports, and the data-operation dispatch |
| [linker/bytecode.rs](linker/bytecode.rs) | A call to a closure the module never compiled, run and parked on the host VM |
| [resume.rs](resume.rs) | The resume chain, the re-drive of a child, and `fiber/propagate` |
| [store.rs](store.rs) | The Wasmtime engine and store, and each way a closure is called or resumed |
| [lazy.rs](lazy.rs) | `WasmTier`: the tiered mode's per-closure modules and their dispatch |
| [cache.rs](cache.rs) | The module cache and the per-build directories |
| [tests/](tests/mod.rs) | The unit tests, one file per subject |

## The emitted function

A register is two WASM locals, a tag and a payload: `tag_local` and
`pay_local` in [emit.rs](emit.rs) map it onto its pair. A function keeps a
value in one of three places:

| Place | Holds | Reached by |
|-------|-------|------------|
| The env, in linear memory | Captures, parameters, and locals a closure captures | `LoadCapture`, `StoreCapture` |
| Local slots, WASM locals | The other locals | `LoadLocal`, `StoreLocal`, through `local_slot_tag` and `local_slot_pay` |
| Registers, WASM locals | Intermediate values | `Reg(N)` |

The two banks of WASM locals do not overlap. An arithmetic operation on
operands the LIR does not prove to be integers tests each tag for
`TAG_FLOAT`, and takes an `f64` arm that promotes an integer operand. A
bitwise operation stays on `i64`.

The emitted bytes are a function of the source alone: the register allocator
frees slots in a fixed order. The module cache keys on a hash of those bytes.

## The host's memory

The low bytes of linear memory hold the signal word, the executing closure and
the args region, at the offsets [abi.rs](emit/abi.rs) names. The env stack
starts above the widest args region and the widest spill
(`emit::env_stack_base`). Each `call_wasm_closure` takes its env from
`ElleHost::env_stack_ptr`, and gives it back on return, so a nested call
cannot overwrite its caller's env. A resume grows the memory when a restored
env needs more pages.

## The tiered mode

`standalone_emittable` in [emit.rs](emit.rs) decides which closures the tiered
mode compiles, and says why it refuses the rest. A call from a tiered closure
to itself goes through the instance's own funcref table, with no new store
([lazy/linker.rs](lazy/linker.rs)). A call to another tiered closure builds a
store, so that call pays a store's setup.
