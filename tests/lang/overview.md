# The language suite

<!-- audited: 2026-12-02 -->

One self-contained Elle program per subject, each asserting what the language
promises and exiting non-zero when an assertion fails.

A file here is a language test ([spec](../../docs/spec.md)). Its
claim holds for every correct implementation of Elle, whatever its tiers,
footprint or optimizations. Every build that CI makes runs every file here and
must pass it.

## What a file here is

A file is a whole program. It asserts with `(assert expr msg)`, which signals
`:failed-assertion` and exits 1, so a file that runs to the end has passed. It
depends on no other test file.

When several files of one subject share helpers, the helpers live in a
directory named for the subject. The suite runs only the files directly under
`tests/lang`, so a helper never runs as a test, and `elle tests/lang/NAME.lisp`
still runs a file on its own.

Leek's helpers are modules that each file imports
([modules](../../docs/modules.md)), so each helper reads under its own epoch.
[leek/helpers.lisp](leek/helpers.lisp) is one. The other subjects' files
splice their helpers in with `include-file`, as
[gun/check.lisp](gun/check.lisp) is spliced. Write a new subject's helpers as
modules, and keep `include-file` for macros ([include](../../docs/include.md)).

Name the file for its subject, and keep one subject per file. The directory is
its own index: `ls tests/lang` names every subject the language suite covers.

A file asserts values, errors, signals, fiber states, and whether a program
compiles. It does not call an implementation extension
([spec](../../docs/spec.md)):

- no gauge — `arena/*`, `fn/bytecode-size`, `arena/page-claims`;
- no tier — `jit?`, `jit/rejections`, `compile/run-on`, `vm/tier`,
  `(vm/config :jit)`, `backend?`;
- no artifact — `fn/disasm`, `fn/cfg`, `compile/dumps`;
- no mode — a file here has no sidecar, and the suite passes it no flag.

A test that needs any of these is an implementation test, and it belongs in
[tests/impl](../impl/overview.md).
[docs/analysis/testing.md](../../docs/analysis/testing.md) is the decision
tree.

## Shape

```lisp
(elle/epoch 22)
; audited: 2026-12-02
; What this file pins, and the trap or counter-factual behind it.

(assert (= (+ 1 2) 3) "addition")
(assert (not (< 5 3)) "not less than")
```

Open every file with `(elle/epoch N)` for the current epoch — `CURRENT_EPOCH`
in [src/epoch/rules.rs](../../src/epoch/rules.rs).

## Running

`make smoke-lang` runs every file through `elle test` and records each verdict
in the session store
([docs/testing.md](../../docs/testing.md)). A new file is picked up by being
here, and owes the ledger a row for its residue and one for its charge
([test-cost](../../docs/test-cost.md)); there is nothing else to register.

One file at a time, `elle tests/lang/NAME.lisp` runs it as a plain program.

## Invariants

1. **A file runs on its own.** It asserts directly, and takes in nothing but
   its subject's helpers.
2. **Exit 0 is pass, 1 is fail.**
3. **A file is deterministic.** Its verdict does not depend on how fast the
   machine runs or how its threads are scheduled. A clock it reads bounds a
   wait from below, and never times an exact duration.
4. **A file tests what the language does**, never how this implementation does
   it. The same file must pass on every build.
