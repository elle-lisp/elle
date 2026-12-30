# Tests

<!-- audited: 2026-12-29 -->

Where each kind of test lives, the helpers the Rust tests share, how to add one, and the command that runs each suite.

[The specification](../docs/spec.md) says which suite a test belongs in, and
[the testing strategy](../docs/analysis/testing.md) which kind of test to
write. [Testing](../docs/testing.md) says how the Elle suites and their runner
work.

| Suite | Location | Run with |
|-------|----------|----------|
| Language | [tests/lang](lang/overview.md) | `make smoke-lang` |
| Implementation, in Elle | [tests/impl](impl/overview.md) | `make smoke-impl` |
| Rust unit | inline `#[cfg(test)]`, and `unittests/` | `cargo test -p elle --lib` |
| Rust integration | [integration](integration/overview.md), and `tests/*.rs` | `cargo test --test '*'` |
| Rust property | [property](property/overview.md) | `cargo test --test lib property::` |

## Directory structure

```text
tests/
├── lib.rs              # The shared binary: includes unittests/, integration/, property/
├── common/             # Shared helpers (eval_source, setup, the Makefile and workflow readers)
├── fixtures/           # Static files the tests read
├── lang/               # The language suite: what every implementation must do
├── impl/               # The implementation suite's Elle half, run on the rig
├── runner/             # The `elle test` runner's own acceptance tests and fixtures
├── cli/                # Elle programs that start the `elle` binary: its flags, exits and subcommands
├── ledger/             # The ratchet's bounds: one data file per producer
├── ratchet/            # Producers that drive a tool outside Elle and read its counts
├── golden/             # The snapshots impl/escape-golden.lisp compares against
├── modules/            # Modules the integration tests import
├── property/           # Property-based tests (proptest)
├── proptest-regressions # The failing cases proptest replays first
├── integration/        # Full-pipeline and repository tests
├── unittests/          # Rust APIs tested directly
├── prose/              # The modules of prose.rs
├── io_copies/          # The measuring helper io_copies.rs uses
├── image_boot/         # The modules of image_boot.rs; so too region_process_teardown/, wasm_smoke/
└── *.rs                # One standalone binary each
```

Everything under [lib.rs](lib.rs) shares one binary and one process. A file
directly under `tests/` gets a binary of its own, which a test needs when its
subject is process-global: a counter, an rlimit, a signal disposition, a
re-exec, or a fault that would take every other test down with it.
[The testing strategy](../docs/analysis/testing.md) says when to reach for
one. [prose.rs](prose.rs) has a binary of its own for another reason: QA runs
it first, so it must not wait for the shared binary to compile
([CI](../docs/analysis/ci.md)).

## The categories

**The Elle suites.** A file in [tests/lang](lang/overview.md) answers "does
every correct Elle produce this?", and every build runs it with no flag. A
file in [tests/impl](impl/overview.md) answers "does this implementation
produce this, at this cost, under this mode?", and runs on the rig under the
mode its sidecar names. Each file is a program of `(assert COND "message")`
forms that exits non-zero on failure, and a program that must not compile is
checked through `compile/whole-module` under `protect`. Leave three things to
Rust: a test that needs a Rust type, one that builds its input below the
compiler as LIR or bytecode, and a property test.

**Property tests** ([tests/property](property/overview.md)) check what holds
across generated inputs: roundtrips, algebraic laws, type discrimination,
determinism, the soundness of signal inference, and a defect's regression
across an input range.

**Integration tests** ([tests/integration](integration/overview.md)) run
source through the whole pipeline, and check the repository itself: the
documents, the CI workflows and the passes the Makefile runs.

**The binary's tests** are Elle programs that start the `elle` binary and read
its exit code, its output, and the store `elle test` writes.
[tests/cli](cli/overview.md) holds the command line's, and
[tests/runner](runner/overview.md) the runner's.

**Unit tests** under `unittests/` call Rust APIs without the pipeline: `Value`
construction and equality, symbols, primitives through `call_primitive()`,
closures, and the debug renderings of bytecode and HIR. An inline
`#[cfg(test)]` module in `src/` tests private items in the file that holds
them, and needs no registration.

## Test helpers

[common/mod.rs](common/mod.rs) opens with the rule every eval helper follows,
and each helper carries its own docstring. The ones a new test reaches for
first:

- `eval_source(input, |result| …)` evaluates in a fresh `Runtime` with
  primitives, stdlib and the scheduler. It hands the result to the closure
  while the heap is alive, so return owned data from the closure, never the
  `Value`.
- `eval_source_bare` does the same without stdlib. Prelude macros still work.
- `eval_reuse` and `eval_reuse_bare` keep one runtime per thread and reset its
  fiber between calls. A property test uses these.
- `setup()` answers a `Runtime` with primitives and stdlib, and `rt.parts()`
  takes its disjoint borrows.
- `eval_in(&mut rt, input, |result| …)` is `eval_source` in a `Runtime` the
  test booted itself.
- `ScratchDir::new(tag)` makes a unique directory under the platform temp
  root, and removes it when it drops.
- `make_var`, `make_dry_run`, `passes` and `workflow_jobs` read what the
  Makefile, a suite target and the workflows say ([repo.rs](common/repo.rs),
  [passes.rs](common/passes.rs), [workflows.rs](common/workflows.rs)).

[strategies.rs](property/strategies.rs) holds the shared proptest strategies,
such as `arb_immediate` and `arb_value`, and a property file adds strategies
for its own domain.

## Scratch files

A test that needs the filesystem derives its paths from the platform temp root
and deletes everything it creates, on the failure path where it can. Never
hardcode `/tmp`, which is shared, small, and not where `TMPDIR` points, and
never reuse a fixed filename, because concurrent runs collide.
`integration::scratch::no_hardcoded_tmp_paths` fails on `/tmp` in any `.rs`
or `.lisp` file in the tree.

- An Elle test wraps its body in `(with-temp-dir dir ...)`, which binds a
  fresh directory and removes the tree afterwards, even when the body errors.
- A Rust test uses `ScratchDir`, or a path under `std::env::temp_dir()` made
  unique with `std::process::id()`, and removes it before it returns.

## Adding a test

A file under `unittests/`, `integration/` or `property/` is not compiled until
that directory's `mod.rs` names it, and an unregistered file reports success
having run nothing:

```rust
mod myfeature {
    include!("myfeature.rs");
}
```

The `include!()` shape lets [lib.rs](lib.rs) pull each directory in as one
crate. Name a file in lowercase words joined by underscores, and a test
function for the claim its body proves.

A property test sets its case count with
`#![proptest_config(crate::common::proptest_cases(N))]`. Proptest reads
`PROPTEST_CASES` itself and puts it over every `N`, which is how CI and a
quick local run pick their own count; no helper here reads it. Pick `N` by the
cost of one case:

| Cost per case | Cases | Example |
|---------------|-------|---------|
| Cheap: no eval, pure Rust | 1000 | Value encoding roundtrips, signal combine laws |
| Medium: one eval | 200 | Arithmetic properties, reader roundtrips |
| Expensive: several evals or recursion | 10 to 50 | A defect's regression, determinism, whole programs |

## Running tests

| Command | Runtime | What it does |
|---------|---------|-------------|
| `cargo test -p elle --lib` | ~1.5 min | The inline unit tests |
| `cargo test --test lib integration::NAME` | seconds to minutes | One integration file |
| `make prose` | seconds once built | The prose checks over every stamped file, the first step of QA |
| `cargo test --test '*'` | ~10 min | Every integration test and standalone binary |
| `make smoke` | ~30 min, release | `make qa`, then both Elle suites, the doctests, the embedding demo, and the surface gate |
| `make test` | smoke + ~5 min | What the PR gate runs, locally |
| `cargo test --workspace` | ~30 min | Everything: ask before running it |

Pass the release binaries to anything that runs the Elle suites, because the
debug default takes hours: `make smoke ELLE=./target/release/elle
ELLE_RIG=./target/release/elle-rig CARGO_PROFILE=--release`. One file runs as
`elle tests/lang/NAME.lisp`, or as `elle-rig tests/impl/NAME.lisp` with its
sidecar. [CONTRIBUTING.md](../CONTRIBUTING.md) holds the policy around the
table.

## Fixtures

`tests/fixtures/` holds static files the tests read. `naming-good.lisp` and
`naming-bad.lisp` feed the linter's tests, `gated-toplevel.lisp` the gate at
the top of a file, and `land/gh.lisp` stands in for the GitHub client the land
tool's tests drive.
