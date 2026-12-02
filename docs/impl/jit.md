# JIT

<!-- audited: 2026-12-02 -->

The JIT compiles hot functions from LIR to native code using Cranelift.

## Architecture

```text
LIR → FunctionTranslator → Cranelift IR → Native code → JitCode
```

## Memory flags on emitted loads

Every load the translator emits reads memory the runtime owns and has already
validated: an argument array, a closure environment, a spill slot. Such an
access is aligned and cannot trap, which Cranelift spells
`MemFlagsData::trusted()`.

Cranelift keeps the flag data in a table on the function
(`func.dfg.mem_flags`) and puts a `MemFlags` handle — an index into that table
— on the instruction. `InstBuilder::load` interns for its caller, so the
translator passes `MemFlagsData` by value and holds no handle of its own. That
is worth keeping. A handle means "trusted" only inside the function whose
table minted it. Cached across functions, it would index a table where the
same slot holds different flags, or nothing at all.

`load_value_slot` ([translate.rs](../../src/jit/translate.rs)) is where the JIT
names those flags for a `Value`.
It emits both halves of a `Value` — tag at `+0`, payload at `+8` — so the
16-byte stride is written once, from `size_of`/`offset_of` rather than as a
literal. The fuel charge ([fuel.rs](../../src/jit/translate/fuel.rs)) names
them for the other words compiled code reads: the fiber's budget and the
kill word ([jit-fuel.md](jit-fuel.md)).

## Stores into stack slots

The JIT hands the runtime a pointer to consecutive `Value`s in a stack slot in
several places. The slot holds the arguments of a call or a tail call, the
elements of an array, or the captures of a closure. It also holds the members
of a region group, the pairs of a parameter frame, or the locals and operands a
suspend saves. Each writes a
`Value` as two words into a slot it sized itself.

`store_value_slot` ([translate.rs](../../src/jit/translate.rs)) is the one site
that writes such a `Value`. It takes the slot, the `Value`'s index, and the two
halves, and places the tag and the payload from `size_of` and `offset_of` on
`Value`, as `load_value_slot` does for a read.

Cranelift has no `stack_store` instruction. The builder method that keeps the
name takes the pointer type, emits a `stack_addr`, and stores through that
address with the flag `notrap` and no `aligned`. The JIT passes `I64` as the
pointer type, as it does for every `stack_addr`. It declares its slots with
one-byte alignment, so it cannot claim more. The `JitCtx` slot in the
prologue uses the same method directly.

## Sealing blocks

Cranelift builds SSA form from the translator's variables. A read in a block
that is not yet sealed, and so may still gain a predecessor, adds a block
parameter, which the seal removes again when every predecessor agrees on the
value. Each spill reads the locals live at its site
([jit-closure.md](jit-closure.md)), so a function sealed only at its end pays
time and memory for its blocks times those locals.

The translator seals an LIR block once every block that jumps to it has been
translated ([seal.rs](../../src/jit/compiler/seal.rs)). A read in a block that
only forward jumps reach then adds no parameter. The loop header is sealed
last, because every self tail call jumps to it.

## Arithmetic: the tag-check diamond, and skipping it

A binary operation, a comparison and a negation each compile to a diamond
([fastpath.rs](../../src/jit/fastpath.rs)). It tests both tags for `TAG_INT`,
runs the native integer instruction or a call to the runtime helper, and merges
on a two-parameter block. Division and remainder add a second test for a zero
divisor.

An instruction carrying `OperandProof::Int` skips the tag test and the helper
call, leaving the integer instruction inline with no branch and no merge
([lir.md](lir.md) has where the proof comes from). Division keeps its zero test:
Cranelift's `sdiv` traps rather than returning a value, and the proof speaks only
about the operands' type.

Nothing else changes. The elided path is the one the tag test would have chosen,
because the operands are integers.

An Eq or Ne whose operand is a keyword constant compares tag and payload inline.
The lowerer marks such a comparison `OperandProof::Keyword` ([lir.md](lir.md)).
A keyword equals only a value with its own tag and payload
([eq.rs](../../src/value/repr/eq.rs)), so the two words decide `=` and
`elle_jit_eq` never runs. A `match` on `type-of` tests each keyword arm this
way.

## Function selection

Functions become JIT candidates based on a hotness threshold, ten calls by
default, which `--jit=N` and `(vm/config-set :jit N)` change. The VM
increments a counter on each call; when it crosses the threshold, the function
is compiled.

**A call is counted by whichever tier makes it, in tail position or out of
it.** The interpreter counts a non-tail call once in `call_inner`, before it
asks the MLIR tier or the JIT, and a tail call in `tail_call_inner`. Compiled
code counts a non-tail call in `elle_jit_call`, on the arm that finds no
compiled code for the callee, and a tail call in `jit_tail_call_inner`. The
last three count through `VM::profile_jit_candidate`, and all four submit a
hot function through `VM::jit_candidate`.

Counting the interpreter's calls alone stops promotion one level below whatever
has already compiled. A compiled caller no longer reaches its callees through
the interpreter, so a callee called from nowhere else never becomes hot. The
worker's latency masks that, because the caller keeps running interpreted while
Cranelift works. `--trace=syncjit` installs on the first call and leaves no such
window, so it is where the two policies are held to the same answer
([jit-compiled-caller-promotes-callee.lisp](../../tests/impl/jit-compiled-caller-promotes-callee.lisp)).

A function reached only in tail position therefore becomes hot and compiles
([jit-tail-promotes-callee.lisp](../../tests/impl/jit-tail-promotes-callee.lisp)),
and its next tail call runs the compiled code. A compiled tail call to the
executing closure is a jump, and counts nothing.

## The background worker

Each VM compiles on an `elle-jit` thread of its own, which starts with the VM's
first submission ([worker.rs](../../src/jit/worker.rs)). The interpreter keeps
running a hot function while Cranelift compiles it, and the next call takes the
code from the cache.

**A task owns a copy of its function.** The function's LIR lives in its code
payload, in region pages that belong to the VM's heap
([lir.md](lir.md)), and a region belongs to one store. So
`prepare_task` copies the payload's view into a `LirOwned`, and the task the
worker receives is plain data — `Send` by its type, and valid whatever happens
to the payload's region afterwards.

**The queue ends with its VM.** When a VM drops its worker, the thread discards
every task still queued and exits when the compile in progress returns. Only
the VM that submitted a task can install its result, so a task that outlives
that VM produces code that nothing calls.

A process that runs many short VMs is where this matters. `elle test` starts a
VM for each form and runs each whole file with the JIT eager, so every function
the file calls goes into the queue. If the queue ran to its end, those threads
would keep compiling for VMs that are gone, and take the processor from the
forms still running.

The compile in progress stops as well. The translator reads the drop before
each LIR block, and the compile reads it again before Cranelift's backend
starts, so the thread exits with no result. A drop that lands inside the
backend waits for it, because the backend cannot be interrupted. The drop does
not join the thread, so a VM that ends waits for neither.

**Each VM counts the compiles it takes**, with their wall and CPU time, read on
the thread that ran each, and counts apart the ones that produced no code. The
worker's compiles count, and so do those `compile/run-on :jit` and
`--trace=syncjit` run on the VM's thread. A worker's compile counts when the VM
takes its result, so one the queue abandons counts nowhere. The rig's
`jit/stats` reads the counts ([rig](../../rig/overview.md)).

## How a call leaves compiled code

Every call a compiled function makes goes through a runtime dispatch helper:
`elle_jit_call` for a non-tail call, `elle_jit_tail_call` for a tail call. The
helper resolves the callee and looks it up in `jit_cache`, so a compiled caller
reaches a compiled callee without building an interpreter frame.

A call to the executing closure can skip the helper. A non-tail one whose
arguments are immediates calls the function's own code
([jit-selfcall.md](jit-selfcall.md)). A tail call binds its arguments to the
parameters and jumps to the loop header, so self-recursion in tail position is
a native loop. The loop applies where the call passes one argument per
parameter, a rest parameter counted once, and a call with any other count
leaves through the helper. Each trip starts as a fresh activation does. The
loop binds the arguments with the prologue's own binding, so a celled parameter
takes a fresh cell and a rest parameter a fresh list. The list owes what any
tail callee's list owes ([relocate.md](region/relocate.md)). The loop header
sets every local to nil, or to a fresh cell where the local needs one
([rules.md](region/rules.md)).

A call that offers its callee a reference passes the helper one more word: the
argument positions it offers. The helper writes back the positions it settled,
and the compiled frame selects the value each such slot takes before its
signal check, so a park spills the selected slot
([handoff.md](region/handoff.md)).

No compiled function calls another function directly. Each compile owns its
own Cranelift module, so a peer is not a function that module can name. The
helper is also what supplies the callee's environment, checks its arity,
counts call depth, and carries the tail-call, yield and error protocol back to
the caller.

**A tail callee with compiled code runs compiled, from the trampoline.** Each
tier's tail resolver, `tail_call_inner` and `jit_tail_call_inner`, builds a
pending tail call, and the trampoline that owns the activation runs its callee
in place of the body. Where the cache holds the callee's code and the native
stack has room, the pending call carries that code and the arguments instead
of an environment, and the trampoline calls the code. A compiled callee that
tail-calls again returns the sentinel to the same trampoline, so mutual tail
recursion between compiled functions stays flat.

**A compiled call nests on the native stack until the stack runs low.**
`elle_jit_call` enters a compiled callee as a native call, so a compiled
recursion grows the thread's stack. When less than 512 KiB of that stack
remains, the helper runs the callee in the interpreter instead. The
interpreter keeps every deeper call on fiber frames and enters no compiled
code while the stack stays low ([vm.md](vm.md)). A recursion 100,000 deep
therefore completes with the JIT eager, as a rig sidecar sets it, with the
frames past the watermark interpreted.

## Rejection tracking

Not all functions can be JIT-compiled. The JIT rejects functions that:

- Use features not yet implemented in the translator
- Collect struct or named varargs
- Fail Cranelift verification, where the [verifier](verifier.md) runs

**Negative-cache invariant.** A function whose compilation is rejected is
recorded in `jit_rejections` and **never re-submitted**: every subsequent
call falls through to the interpreter directly. The rejection is keyed by the
function's bytecode pointer (see "Cache identity" for why that key is sound),
so a re-submission could only reproduce the identical rejection.

With the JIT eager every call is hot, so without the negative cache each call
to an un-jit'able function would submit it again, and a hot loop would keep the
worker compiling that one function. The `jit/rejections` report exposes a
per-function `:attempts` count: how many of that function's compiles came back
rejected. The negative cache holds `attempts == 1` no matter how many times the
function is called. The count lives on the rejection's own entry, which pins
its code region, so no count outlives that pin and none passes to a later
function at the same address.

**Every failed compile is recorded**, whichever kind it is, so the negative
cache covers all of them. A refusal the translator plans for,
`UnsupportedInstruction`, is recorded and says nothing further. A Cranelift
failure or an invalid-LIR result is a defect in the compiler, so it is recorded
and also printed on stderr, once. Every path
that takes a result classifies it through `VM::record_jit_failure`: the
background poll, the diagnostic drain, and the synchronous compile that
`--trace=syncjit` runs.

## Cache identity

`jit_cache`, `jit_pending`, and `jit_rejections` key entries by the raw
address of a code object's bytecode (`bytecode().as_ptr()`). A raw address
identifies a function only while that allocation is alive. Bytecode lives in a
code object's payload, in its compile unit's code region, which frees when the
unit and the last header built from it are gone
([region/template.md](region/template.md)). So a dropped compile unit frees its
payload pages, and a later unit can land a NEW function's bytecode at a reused
address. A cache entry that outlived its code object would then serve the old
function's code to the new function, which answers wrong values and corrupts
no memory.

The invariant that makes the address key sound: **every entry pins the region
its code object's payload lives in**, from submission until the entry is
removed. The pin is a `CodePin`: one counted reference to that region, taken
when the pin is made and released when it drops. So the region cannot free,
the address cannot be reused, and no hit needs a check of its content. A header
hydrated from an image is pinned the same way; its payload lives in the
hydrated region. The pin travels: recorded in `jit_pending` at submit, moved
into `jit_cache` (or `jit_rejections`) when the result installs. Cached and
rejected functions' payloads therefore stay resident for the VM's lifetime, as
their native code does.

**An entry lives until `clear_code_pins`**, which teardown runs before it
releases the process roots, and a test runs between programs. No compiled code
runs then. An install over a key that holds code keeps that code and drops the
new, which a forced compile racing the worker produces. So a call reads its code
through a `CachedCode`, the entry's address copied, and takes no count: a
counted handle costs two locked instructions per compiled call.

Three more caches key by the same address and pin the same way. The VM's
SPIR-V cache, which `git` and `mlir/compile-spirv` fill, holds a kernel per
workgroup size under each key ([spirv.md](spirv.md)). The MLIR tier's engines
and rejections add the capture and parameter type masks ([mlir.md](mlir.md)).
The tiered WASM backend's compiled modules and the closures it refused key by
the address alone ([wasm.md](wasm.md)). Teardown clears all three with the
JIT's.

**The call counts take no pin.** `closure_call_counts` keys by the same
address, but every function a counting tier calls gets a count, so a pin per
count would hold every unit the VM ever ran until the VM ends. A count records
instead the code region its function's payload lives in, and that region's
generation when the count began ([region/generations.md](region/generations.md)).
Freeing a region moves its generation, so a count whose generation has moved
belongs to a freed function. It reads as zero, and the next call to whatever
function lands at that address starts a fresh count. The check costs one
indexed read of a counter beside the hash lookup the count already pays. Dead
counts would otherwise pile up in a program that compiles in a loop, so the
table drops them each time it doubles in size.

Pinning tests: [jit_entry/tests.rs](../../src/vm/jit_entry/tests.rs).

## How a signal leaves compiled code

Compiled code has no resume point of its own. An `Emit` spills the frame's
live locals and its operands and calls `elle_jit_yield`. That helper installs
the signal in `fiber.signal` and parks the frame as a bytecode frame at the
emit's resume ip, where the interpreter runs the continuation when the fiber
resumes. An error
emit parks the same way, because an error unwinds nothing
([unwind.md](region/unwind.md)).

The function returns `YIELD_SENTINEL` either way, so the sentinel alone does
not say which signal left it. A reader of the sentinel reads the signal first,
and treats a halt as the end of the fiber: `run_jit`, and the
`compile/run-on :jit` entry ([differential.md](differential.md)).

A call whose callee suspended or raised is the other way out, and so is an
instruction that raised. The check after it finds the signal and calls
`elle_jit_yield_through_call`, which parks this frame at the site's resume ip
behind whatever frames the callee parked. A tail call parks the same way at the
ip past the tail call, where the interpreter's fall-through block starts, so
the resume runs the releases the frame still owed ([park.md](region/park.md)).
In every function that may signal, LIR emission records a resume ip and the
operand stack there for each emit, each call, each tail call and each
instruction that may raise. These two helpers read them.

The frame that raised parks first, and records its raise site in the delivery
ledger as the interpreter's parker does ([vm.md](vm.md)). The site is `Emit`
for an emit, `NoResult` for an instruction that produces no value, and `Call`
for the rest.

## Configuration

[config.md](../config.md) owns the builds, the JIT threshold, `--jit=`, and the
policy the binary starts from. The JIT is the optimizing tier of the default
build; a build with the `mlir` or `wasm` feature carries that tier instead and
runs no JIT. `--jit=off` turns the JIT off and `--jit=0` makes it eager. The rig
does both through a sidecar or a profile ([rig](../../rig/overview.md)), and
`elle test` runs each whole file with the JIT off and eager
([test-runner.md](../test-runner.md)).

## Files

[The JIT module](../../src/jit/overview.md) maps every file under `src/jit/`.

## See also

- [impl/jit-closure.md](jit-closure.md) — how compiled code builds a closure
- [impl/jit-map.md](jit-map.md) — the table that names a compiled function by its entry address
- [impl/bytecode.md](bytecode.md) — the instruction set the interpreter runs
- [impl/gpu.md](gpu.md) — GPU compute via SPIR-V + Vulkan
