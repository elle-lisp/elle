# Shared test helpers

<!-- audited: 2026-12-29 -->

One copy of each helper the Rust tests share, so that no test file keeps a
variant of its own.

The helpers fall into these kinds:

- an eval over a fresh `Runtime`, with or without the standard library,
  scheduled or not
- an eval over a cached `RuntimeCore`, for property tests
- the proptest configuration, whose case count `PROPTEST_CASES` overrides
- a scratch directory that is removed when it drops, and the fixture files
  written into one
- the readers of the Makefile, the two Elle suites, the suite passes a target
  runs, the CI workflow files, and the documents `make doctest` runs

The test harness runs the tests, each test file defines its own cases, and
[tests/fixtures](../fixtures) holds the static files the tests read.

## Where a test runtime boots from

A test binary carries no embedded boot image, so its runtimes hydrate from a
warm cache ([booting from an image](../../docs/impl/image/boot.md)). A cache
directory holds one image. In the process-wide directory, each child `elle` a
test starts evicts the test binary's image. A process that has declared a
signal cannot store another, so every later boot in it compiles the standard
library.

So [boot.rs](boot.rs) gives each test binary a directory of its own under
cargo's `target/tmp`. The first helper to boot stores the image there, before
any helper runs a program. `setup`, `eval_source`, `eval_source_unscheduled` and
`eval_reuse` all boot from it. `Runtime::new()` reads the process-wide
directory, so call `setup()` in a test unless the constructor is its subject.

## Where a helper is described

Each helper carries its own docstring, and each file opens with what it holds.
[mod.rs](mod.rs) also holds the rule every one-shot eval follows: inspect a
result inside the closure the eval hands it to, while its heap is alive. It
re-exports every reader but those of [documents.rs](documents.rs).
[The tests guide](../overview.md) names the helpers a new test reaches for first.
