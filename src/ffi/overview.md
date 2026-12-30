# ffi

<!-- audited: 2026-12-29 -->

The foreign function interface's internals: C type descriptors, marshalling both ways, libffi calls and callback trampolines.

[The FFI guide](../../docs/ffi.md) is the user's reference: the type keywords,
the conversions, NULL, the limits of a callback and the errors. This file
holds the internals. [mod.rs](mod.rs) names what the `ffi` cargo feature
gates, and [registry.rs](registry.rs) holds why a loaded library is never
`dlclose`d. The module runs no bytecode and registers no primitive:
[loading.rs](../primitives/loading.rs) and
[memory.rs](../primitives/memory.rs) do, over the helpers in
[primitives/ffi.rs](../primitives/ffi.rs).

| Type or function | Module | Purpose |
|------------------|--------|---------|
| `FFISubsystem` | [mod.rs](mod.rs) | One per VM: library ids to registry keys, live callbacks, the pending callback error |
| `TypeDesc`, `StructDesc` | [types.rs](types.rs) | A C type, its size and its alignment |
| `Signature` | [types.rs](types.rs) | Convention, return type, argument types, and the fixed count of a variadic function |
| `MarshalledArg` | [to_c.rs](to_c.rs) | The C storage of one argument, and whatever that storage points at |
| `write_value_to_buffer` | [to_c/buffer.rs](to_c/buffer.rs) | Write a value into C memory the caller owns |
| `write_scalar` | [scalar.rs](scalar.rs) | Write a number, boolean or pointer, checked against its type |
| `read_value_from_buffer` | [from_c.rs](from_c.rs) | Read C memory into a value born in the caller's region |
| `AlignedBuffer`, `to_libffi_type` | [marshal.rs](marshal.rs) | Zeroed aligned memory for a struct or array; the libffi type of a `TypeDesc` |
| `prepare_cif`, `ffi_call` | [call.rs](call.rs) | Build a libffi CIF from a `Signature`; call C through it |
| `create_callback`, `CallbackStore` | [callback.rs](callback.rs) | Wrap a closure as a C function pointer; hold it, keyed by that pointer |
| `load`, `symbol`, `run_teardowns` | [registry.rs](registry.rs) | The process-global library table and its explicit teardowns |

## A call

```text
ffi/native "libm.so.6"   →  registry::load  →  FFISubsystem mints a per-VM id
ffi/lookup lib "sqrt"    →  FFISubsystem::get_symbol  →  registry::symbol  →  a pointer
ffi/signature :double [:double]  →  HeapObject::FFISignature(Signature, CifCache)
ffi/call ptr sig 2.0     →  prim_ffi_call
   ├─ get_or_prepare_cif fills the signature's cache on first use
   ├─ ffi_call: MarshalledArg::new per argument, then cif.call
   ├─ the return value becomes a value; a struct or array reads through an AlignedBuffer
   └─ take_callback_error signals what a callback stashed during the call
```

## Invariants

1. **A `MarshalledArg` outlives its `Arg`.** `as_arg` borrows the storage,
   so `ffi_call` keeps the `marshalled` vector alive through `cif.call`.
2. **A C string lives as long as the storage that points at it.** A `:string`
   argument owns its `CString` in `ArgStorage::Str`, and a struct or array
   keeps each field's in its `owned` vector. Only `ffi_call` has a call to
   keep them through, so `ffi/write` and `create_callback` check
   `TypeDesc::holds_string` first.
3. **A callback runs under the VM that made it.** `CallbackData` captures the
   `*mut VM` at `create_callback`, and the trampoline has no other handle.
   That VM's `FFISubsystem` owns the callback, so the callback cannot outlive
   it.
4. **A callback holds its closure.** No region holds the callback store, so
   `create_callback` retains the closure's reclamation root, and
   `free_callback` releases it. A callback freed while its trampoline runs
   waits in the store until `prim_ffi_call` finds no C frame inside it, and
   `Runtime::teardown` frees whatever is left
   ([effects.md](../../docs/impl/region/effects.md)).
5. **A callback's error waits on its VM.** The trampoline zeroes the result,
   then calls `set_callback_error`; `prim_ffi_call` drains it after C returns.
6. **Each callback argument has a region of its own.** `convert_callback_arg`
   mints one per argument, and keeps it only when a heap value was born in
   it. The callee owns each argument, and the trampoline releases them when
   the callee never runs.
7. **A CIF is cached per signature value.** `get_or_prepare_cif` fills the
   `RefCell<Option<Box<Cif>>>` once, so two `ffi/signature` calls with the
   same types prepare two CIFs. The box keeps the heap object small
   ([values.md](../../docs/impl/values.md)).
8. **An unsigned 64-bit value keeps its bits.** [from_c.rs](from_c.rs) holds
   the convention that every write back to C completes.
