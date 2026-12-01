# Elle Quickstart

<!-- audited: 2026-12-01 -->

Elle is a Lisp with lexical scope, closures, and a signal system.

## Critical gotchas

Read these first — they cause the most bugs.

- **`nil` ≠ `()`** — `nil` is falsy; `()` is the empty list and is
  truthy. Use `empty?` to check end-of-list, not `nil?`.
  See [docs/empty-list.md](docs/empty-list.md) for why.
- **`...` is splice; `#` is reserved** — `...[1 2 3]` spreads into the
  surrounding form, and `;` starts a comment.
- **`assign` mutates; `set` creates a set** — `(assign x 10)` changes
  `x`; `(set x 10)` creates the set `|x 10|`.
- **Only `nil` and `false` are falsy** — `0`, `""`, and `()` are truthy.
- **Bare = immutable; `@` = mutable** — `[1 2]` is immutable, `@[1 2]`
  is mutable.
- **`let` is sequential** (Clojure-style) — bindings are flat pairs
  `[a 1 b 2]`; each binding sees all previous ones. `let*` is an alias.
- **A name exists from its `def` onward** — a function cannot call one
  defined after it, in a file or a body. Bind functions that call each other
  in one `letrec`. See [docs/bindings.md](docs/bindings.md).

## Running

```bash
elle script.lisp          # run a file
elle script.md            # run literate markdown
echo '(+ 1 2)' | elle     # one-liner
elle                       # REPL
```

The two test suites take about 30 minutes on a release build. Give `make
smoke` the release binaries; the debug default takes hours:

```bash
make smoke ELLE=./target/release/elle ELLE_RIG=./target/release/elle-rig CARGO_PROFILE=--release
```

## Language topics

| File | Content |
|------|---------|
| [syntax](docs/syntax.md) | Literals, comments, splice, quoting, collection literals |
| [types](docs/types.md) | Type predicates, conversions, truthiness, equality |
| [bindings](docs/bindings.md) | def, let, letrec, assign, `@` mutability, scope rules |
| [destructuring](docs/destructuring.md) | List, array, struct patterns |
| [destructuring-advanced](docs/destructuring-advanced.md) | Rest, wildcard, nested, match integration |
| [functions](docs/functions.md) | fn, defn, closures, higher-order, sorting |
| [named-args](docs/named-args.md) | &named, &keys, &opt, default |
| [arrays](docs/arrays.md) | Array/\@array: get, put, push, pop, concat |
| [structs](docs/structs.md) | Struct/\@struct: get, put, merge, accessor syntax |
| [sets](docs/sets.md) | Set literals, union, intersection, difference |
| [strings](docs/strings.md) | String ops (string/ prefix), graphemes |
| [bytes](docs/bytes.md) | Binary data, hex encoding |
| [control](docs/control.md) | if, cond, case, when, unless, begin, block, break |
| [loops](docs/loops.md) | while, forever, each, repeat |
| [match](docs/match.md) | Pattern matching with guards |
| [errors](docs/errors.md) | error, try/catch, protect, defer, with |
| [signals](docs/signals/index.md) | Signal system, `silent!`, `bound`, `squelch` |
| [fibers](docs/signals/fibers.md) | Fiber basics, signal masks, status |
| [concurrency](docs/concurrency.md) | ev/spawn, ev/join, ev/race, ev/scope, processes |
| [threads](docs/threads.md) | OS threads, channels |
| [fiber primitives](docs/signals/primitives.md) | fiber/new with \|:yield\| mask, fiber/resume, generators |
| [parameters](docs/parameters.md) | Dynamic parameters, parameterize |
| [macros](docs/macros.md) | defmacro, hygiene |
| [syntax objects](docs/macros/syntax.md) | What a macro receives, the `syntax/` operations |
| [syntax-case](docs/macros/syntax-case.md) | Matching a syntax object against patterns |
| [modules](docs/modules.md) | import, closure-as-module pattern |
| [traits](docs/traits.md) | with-traits, trait dispatch |
| [portrait](docs/analysis/portrait.md) | Semantic analysis and portraits |
| [io](docs/io.md) | Ports, file I/O |
| [subprocess](docs/subprocess.md) | Spawning children, their streams, wait and kill |
| [posix-signals](docs/posix-signals.md) | POSIX signals: `os/sig-send`, `os/sig-watch`, etc. |
| [ffi](docs/ffi.md) | C interop, libloading, callbacks |
| [epochs](docs/epochs.md) | Epoch migration system |

## Runtime and internals

| File | Content |
|------|---------|
| [runtime](docs/runtime.md) | Runtime signals, fuel budgets |
| [scheduler](docs/scheduler.md) | Async scheduler, io_uring |
| [debugger](docs/debugger.md) | Design, not yet built: breakpoints, stepping, frame inspection, record/replay |
| [embedding](docs/embedding.md) | Using Elle as a library |
| [regions](docs/regions.md) | Region-based memory: per-region reference counting, the ownership forest, merging |
| [processes](docs/processes.md) | Erlang-style processes: mailboxes, links, monitors |
| [process scheduler](docs/process-scheduler.md) | Sub-fibers, forwarded I/O and nested schedulers inside processes |
| [behaviors](docs/behaviors.md) | GenServer, Actor, Task, EventManager |
| [supervisor](docs/supervisor.md) | Supervisors: child specs, restart strategies, supervised subprocesses |

## Implementation

| File | Content |
|------|---------|
| [reader](docs/impl/reader.md) | Lexer, parser, source locations |
| [hir](docs/impl/hir.md) | Binding resolution, signal inference |
| [lir](docs/impl/lir.md) | SSA form, virtual registers |
| [bytecode](docs/impl/bytecode.md) | Instruction set, encoding |
| [vm](docs/impl/vm.md) | Stack machine, dispatch |
| [jit](docs/impl/jit.md) | Cranelift JIT compilation |
| [wasm](docs/impl/wasm.md) | WebAssembly backend (Wasmtime) |
| [mlir](docs/impl/mlir.md) | MLIR/LLVM CPU tier-2 backend |
| [spirv](docs/impl/spirv.md) | SPIR-V emission for GPU compute |
| [gpu](docs/impl/gpu.md) | End-to-end GPU compute (Vulkan) |
| [values](docs/impl/values.md) | Value representation, tagged union |
| [symbol](docs/impl/symbol.md) | Symbol and keyword identity: name hash, per-instance display memo, ordering |
| [syntax](docs/impl/syntax.md) | The syntax tree: region-native nodes, arenas, packed spans |
| [image](docs/impl/image.md) | Image persistence design: boot image, environment save/load |
| [fleet](docs/impl/fleet.md) | Distributed runtime design: content-addressed tasks over environment images |

## Reference

| File | Content |
|------|---------|
| [plugins](docs/plugins.md) | Rust plugins and `std/` modules |
| [stdlib](docs/stdlib.md) | Standard library and prelude |
| [intrinsics](docs/intrinsics.md) | %-intrinsics (silent bytecode ops) |
| [testing](docs/analysis/testing.md) | Which suite a test belongs in, and which kind of test |
| [debugging](docs/analysis/debugging.md) | Debugging and introspection |
| [cookbook](docs/cookbook/index.md) | Recipes for cross-cutting changes |
