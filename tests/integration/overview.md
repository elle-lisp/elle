# tests/integration

<!-- audited: 2026-12-29 -->

The Rust tests that run Elle source through the whole pipeline, and the tests that check the repository itself.

A test here evaluates source through the reader, the expander, the analyzer,
the lowerer, the emitter and the VM, and checks the result. A module alone
belongs in a unit test, an invariant over random input in a property test, and
an Elle program in [the language suite](../lang/overview.md) or
[the implementation suite](../impl/overview.md). A test of `elle test` is an
Elle program in [the runner's tests](../runner/overview.md).
[The tests guide](../overview.md) holds the shared helpers, the registration
rule and the commands that run this directory.

## Finding a test

[mod.rs](mod.rs) registers every file that runs, and each file opens with a
call-out saying what it covers. Read the two together; this file keeps no
third list. Two groups check the repository rather than the language, which
their names do not say:

| Group | Files |
|-------|-------|
| The documents and their policy | [audit.rs](audit.rs), [audit_report.rs](audit_report.rs), [audit_counts.rs](audit_counts.rs), [audit_policy.rs](audit_policy.rs), [audit_sources.rs](audit_sources.rs), [paths.rs](paths.rs), [bytecode_doc.rs](bytecode_doc.rs), [db_flag_doc.rs](db_flag_doc.rs), [doctest.rs](doctest.rs), [doctest_scope.rs](doctest_scope.rs), [rustsource.rs](rustsource.rs), [joined_comments.rs](joined_comments.rs) |
| CI and the suites | [workflows.rs](workflows.rs), [merge_queue.rs](merge_queue.rs), [pages.rs](pages.rs), [ci_steps.rs](ci_steps.rs), [smoke_jobs.rs](smoke_jobs.rs), [qa_gate.rs](qa_gate.rs), [crosscheck.rs](crosscheck.rs), [change_filter.rs](change_filter.rs), [run_artifacts.rs](run_artifacts.rs), [suites.rs](suites.rs), [variants.rs](variants.rs), [noffi.rs](noffi.rs), [bins.rs](bins.rs), [deps.rs](deps.rs), [toolchains.rs](toolchains.rs), [corpus_targets.rs](corpus_targets.rs), [plugins.rs](plugins.rs), [suite_plugins.rs](suite_plugins.rs), [capacity.rs](capacity.rs), [ci_profile.rs](ci_profile.rs), [profiles.rs](profiles.rs), [ledgers.rs](ledgers.rs), [blob_build.rs](blob_build.rs) |

The prose checks belong to the first group, in a binary of their own at
[prose.rs](../prose.rs). [allocator.rs](allocator.rs) sits here unregistered
and does not compile, and the comment at the foot of [mod.rs](mod.rs) says
why.

## Patterns

`eval_source` hands the result to a closure while the runtime's heap is alive,
because a heap value dangles once the runtime is gone. An error test checks the
message, since `is_err()` alone passes when the run fails for a reason the test
never meant to cover:

```rust
use crate::common::eval_source;

#[test]
fn an_unbound_name_says_so() {
    eval_source("(undefined-function)", |result| {
        assert!(result.unwrap_err().contains("undefined"));
    });
}
```

`setup()` answers a `Runtime`, and `parts()` takes its three disjoint borrows:

```rust
let mut rt = crate::common::setup();
let (vm, symbols, cctx) = rt.parts();
let result = elle::pipeline::eval("(+ 1 2)", symbols, vm, cctx, "<test>");
```

A flag, an exit code, or anything else `main` decides needs the binary. A test
of one is an Elle program in [tests/cli](../cli/overview.md). Spawn the binary
from Rust only when the assertion needs a Rust type, by the path Cargo
supplies: `std::process::Command::new(env!("CARGO_BIN_EXE_elle"))`.

## Invariants

1. A test is independent. It builds a fresh runtime with `eval_source`, or
   uses a cached one whose fiber resets between cases with `eval_reuse`.
2. A test is deterministic. A test that reads a clock asserts a bound the code
   guarantees, such as a sleep or a budget that must elapse, and never an exact
   duration.
3. A test never frees a port to bind it again, because another process can take
   it first. The Elle program binds port 0, and reports the address that
   `port/path` answers to a listener the test holds open.

## Pitfalls

- `eval_source` builds a fresh runtime per call, which is slow in a property
  test. Use `eval_reuse` or `eval_reuse_bare` there.
- A boot that finds no boot image compiles the standard library, and a loaded
  runner can take over ten seconds for it. Boot with `setup()` before you start
  a thread that waits for the program, then run the source with `eval_in`.
  A thread that waits for a child `elle` allows for the child's boot.
- The JIT compiles on the `elle-jit` thread, so `(jit? f)` after a hot loop
  races it. `--trace=syncjit` compiles on the VM thread.
- A file that [mod.rs](mod.rs) does not name never runs, and looks like a pass.
- A test name is a sentence that names the claim its body proves. The older
  `test_` prefix survives in about one test in five, and says nothing.
