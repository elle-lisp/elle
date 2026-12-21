# The implementation suite

<!-- audited: 2026-12-20 -->

Elle programs that check this implementation: its gauges, its tiers, its crashes
and its mechanisms, each run on the rig.

A file here is an implementation test ([spec](../../docs/spec.md)). Its claim
holds for this implementation and may be false of another correct one: a region
count, a page claim, whether the JIT compiled a function, whether a release ran
twice. The Rust suite under [tests](../AGENTS.md) holds the rest of the
implementation suite, and a test that has to build its input beneath the
compiler — a call written as LIR or bytecode — belongs there.

## What a file here is

A file is a whole program that asserts with `(assert expr msg)`, the same as a
language test. What makes it an implementation test is what it reads or needs:

- a gauge — `arena/count`, `arena/region-count`, `arena/page-claims`,
  `fn/bytecode-size`;
- a tier — `jit?`, `jit/rejections`, `compile/run-on`, `vm/tier`,
  `(vm/config :jit)`;
- an artifact — `fn/disasm`, `fn/cfg`, `compile/dumps`;
- a mode — the JIT off or eager, the graft off, `--trace=guardfree`,
  `--trace=syncjit`;
- a mechanism as its subject — a calling convention, a tail move, an owned
  parameter, a region release — even where its assertions read values.

[docs/analysis/testing.md](../../docs/analysis/testing.md) is the decision
tree, and [tests/lang](../lang/overview.md) holds the other suite.

## The sidecar

A file that needs a mode names it in a TOML file beside it with the same stem:
[region-tail-move-toplevel-uaf.toml](region-tail-move-toplevel-uaf.toml) beside
[region-tail-move-toplevel-uaf.lisp](region-tail-move-toplevel-uaf.lisp). The rig reads it before it compiles the
file ([rig](../../rig/overview.md) owns the keys). A file with no sidecar runs
under the defaults of the build.

```toml
# A released page is unmapped, so a stale read faults at its deref.
trace = ["guardfree"]
```

The sidecar says what the file needs; the file's header comment says why.

## Keeping a call a call

A file whose subject is a call turns the graft off in its sidecar
([grafting a call](../../docs/impl/graft.md)). It never writes a callee the
graft declines, such as one with a `block` body or an unused `&opt`. Nor does
it reach its subject through a binding it never assigns. Each relies on a limit
of today's compiler, and the file passes and tests nothing once the limit
lifts.

With the graft off the fold still runs, and a definition takes its parameters'
types from the calls the unit makes. So a value that a branch or a callee
position must not reveal to the compiler comes through `opaque`
([value.lisp](opaque/value.lisp)). That macro answers its operand unless the
program has more than 100 arguments, so no compile can know the value or its
type. A ledger producer runs in process and takes no sidecar, so it hides its
callee the same way.

## Directories

The suite runs the files at the top of this directory. The directories under it
hold what those files read, and the suite runs none of them:

- [probe](probe) holds the oracle's rows, one module per shape family, which
  [oracle.lisp](oracle.lisp) includes.
- [tailexit](tailexit) holds the tail-exit ledgers, which
  [region-tail-frame-exit-uaf.lisp](region-tail-frame-exit-uaf.lisp)
  includes.
- [gauge](gauge) holds the window a leak gauge reads its delta over, and the
  check that bounds the delta, which each such file includes.
- [profiles](profiles) holds the rig profiles, each of which a pass applies to
  every file it runs.
- [opaque](opaque) holds `opaque`, the macro whose value no compile can know,
  which a file includes where a graft or a fold must not decide its subject.

## The dashboards

[oracle.lisp](oracle.lisp) measures the leak rate of each residual class, and
[plumb.lisp](plumb.lisp) measures the I/O leak rates.
[write-copies.lisp](write-copies.lisp) measures the bytes a write copies per
byte it sends, through the primitives and through each library that writes a
protocol. Each drives a shape under the ratchet's gauges and prints one
reading per subject, which the runner judges against the row its ledger under
`tests/ledger` holds for the run's build ([ratchet](../../docs/ratchet.md)).
[docs/impl/region/diagnostics.md](../../docs/impl/region/diagnostics.md) owns
the gauges they read.

## Running

`make smoke-impl` runs every file here as its own child of `elle-rig test
--isolate ''`, so each verdict lands in the session store, and each reading is
judged as the rig's build. The files [tests/ledger](../ledger) names are the exception:
`make smoke-producers` runs them in-process under `elle-rig test`
([test-runner](../../docs/test-runner.md)). [The rig](../../rig/overview.md)
names the targets that run the suite under a profile and on the other builds'
rigs. A file that reads a resource only one build has gates itself on the
others. A new file is picked up by being here, and owes the ledger a row for
its residue, and one for its charge when it has no sidecar
([test-cost](../../docs/test-cost.md)); there is nothing else to register.

One file at a time, `elle-rig tests/impl/NAME.lisp` runs it with its sidecar.
