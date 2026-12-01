# CI and Triage

<!-- audited: 2026-11-30 -->

CI structure and failure diagnosis.

## CI structure

[pr.yml](../../.github/workflows/pr.yml) runs on every pull request. `QA` runs
on every pull request, beside every other job, and cancels the run when it
fails. `Detect Changes` reads the diff and sets `source`, which gates every job
but QA and two others. `Documentation Build` runs on a Markdown-only PR too, because a renamed
heading breaks the site generator. `Plugin Tests` reads `plugins`, which is also
set when the diff moves only the submodule pointer.

| Job | Runner | What | Proptest cases |
|-----|--------|------|----------------|
| Detect Changes | ubuntu | Sets `source` from the changed paths | — |
| QA | ubuntu | The prose checks, `cargo fmt`, the tree's ledgers and totals, the indexes, then clippy, the macOS cross-check, rustdoc, the Rust doctests | — |
| Documentation Build | ubuntu | `make docs` and the Elle doc site, minus the publish | — |
| Default Build Tests (elle) | ubuntu | `doctest` and `smoke-lang` on the default build | — |
| Default Build Tests (rig) | ubuntu | The producer pass, `smoke-impl` and `smoke-eager` on the default build's rig | — |
| Default Build Tests (charge) | ubuntu | `smoke-charge` on the default build's rig | — |
| No-JIT Build Tests | ubuntu | `smoke-nojit` — the language suite on the interpreter alone | — |
| Source Boot Tests | ubuntu | `smoke-source-boot` — bytecode parity between the two boots, then the language suite booted from source | — |
| Rust Tests | ubuntu | Integration tests, the rig's tests, then property tests, under the `ci` profile | 16 |
| Thread-Pool I/O Tests | ubuntu | `smoke-pool-producers`, `smoke-pool`, `smoke-pool-impl` — both suites on a build without `uring` and its rig | — |
| MLIR Tests | ubuntu | `smoke-mlir-producers`, `doctest`, `smoke-mlir`, `smoke-mlir-impl` — the language suite on the MLIR build, the implementation suite on its rig | — |
| WASM Build | ubuntu | `check-wasm` — the feature compiles, the tier boots | — |
| Plugin Tests | ubuntu | Builds the `plugins/` submodule, asserts its artifacts, runs its corpus | — |
| AArch64 Smoke (elle) | ubuntu-arm | As macOS Smoke (elle), without clippy | — |
| AArch64 Smoke (rig) | ubuntu-arm | As Default Build Tests (rig) | — |
| AArch64 Smoke (charge) | ubuntu-arm | As Default Build Tests (charge) | — |
| AArch64 Rust Tests | ubuntu-arm | As Rust Tests | 8 |
| AArch64 No-Features | ubuntu-arm | `smoke-noffi` — the language suite on a build with no features, under the default build's runner | — |
| Android Cross-Check | ubuntu | `cargo check` for `aarch64-linux-android` | — |
| macOS Smoke (elle) | macos | clippy, then each pass of `make smoke` that needs `elle` alone, one step each | — |
| macOS Smoke (rig) | macos | As Default Build Tests (rig) | — |
| macOS Smoke (charge) | macos | As Default Build Tests (charge), then `smoke-scrub` | — |
| macOS Rust Tests | macos | As Rust Tests | 8 |
| All Checks Passed | ubuntu | The one status check branch protection requires | — |

The merge queue runs QA, the ledgers and both suites on the merged result,
on the default build alone ([the merge queue](queue.md)). The weekly schedule
([weekly.yml](../../.github/workflows/weekly.yml)) runs the whole workspace
suite on beta and nightly at 128 cases. Every push to main and the weekly
schedule run the dependency audit ([advisories](advisories.md)), and every
push to main publishes the documentation site ([pages](pages.md)).

### QA starts with the matrix, and a failed QA cancels it

QA fails in minutes, and the suites and the Rust tests take up to an hour.
Every job starts with QA, and QA's last step cancels the run when an earlier
step fails. A change that fails QA holds the matrix's runners for QA's minutes,
not for the matrix's hour. A gate that held the matrix until QA passed would add
QA's length to every run that passes.

The cancel stops every job that has not finished, QA included, and each such
job reports `cancelled` rather than `failure`. So `All Checks Passed` fails
when a job it waits for failed or was cancelled. A job that a `source` gate
skipped reports `skipped`, and the gate passes it.

The prose checks run first inside QA. [prose.rs](../../tests/prose.rs) holds
every stamped file to the parts of [the policy](../../DOCUMENTATION.md) a
machine can decide, so an over-long call-out fails in minutes rather than
inside the Rust Tests jobs. The checks have a binary of their own, so QA does
not wait for the shared test binary to compile. `make prose` runs them, and
`make qa` runs `make prose` before anything else.

Three producers read the tree and not the build:
[agents.lisp](../../tests/ratchet/agents.lisp) counts the hand-written indexes,
[citations.lisp](../../tests/ratchet/citations.lisp) the section citations in
source, and [size.lisp](../../tests/ratchet/size.lisp) prices each file over
its cap. A change to any file can move each reading, and a build cannot. So QA
builds the release rig and runs `make tree-producers`, which judges each
against their ledgers before any suite starts, and no build's producer pass
runs them again. That step records a run, so QA uploads its store. The index
check runs [the generator](../../tools/agents/overview.md) on the same rig, so it
follows that step.

Then `make rise` reads the tree's totals against the pull request's base
([the ratchet](../ratchet.md)). The checkout holds the merge commit alone, so
the job fetches the base commit first. The merge queue's `make qa` reads them
against the merge group's base the same way.

QA runs on every pull request, with no `source` gate. A Markdown-only change
can break a call-out or a link, and those are what the prose checks read.
[qa_gate.rs](../../tests/integration/qa_gate.rs) is the standing check that QA
runs always, that no job but the gate waits for it, and that a failed QA
cancels the run. [workflows.rs](../../tests/integration/workflows.rs) is the
standing check that the gate fails on a cancelled job.

### Each build is an implementation

The corpus jobs differ in the build they make, not in flags they pass. A build
carries one optimizing tier and one I/O backend ([config](../config.md)), and
every build runs the language suite with no flag ([spec](../spec.md)). So the
job list above is the implementation matrix. It holds the default build, a
build with no JIT, a thread-pool build, an MLIR build, a build with no
features, and the default build on AArch64 and macOS. A language test that
passes on one and fails on another has found a defect in the build that fails.

The build with no features cannot host the runner: the runner's store reaches
SQLite and zstd through FFI. So `smoke-noffi` runs `elle test` on the default
build and each file's child on the no-features binary, `ELLE_NOFFI`, through
`--host`. Each child is still the build under test, run with no flag, and
`AArch64 No-Features` builds both binaries.

The implementation suite runs where the default build runs. Each platform's rig
job builds the rig beside `elle`, and a platform's Smoke jobs together run every
suite pass of `make smoke`. `Thread-Pool I/O Tests` runs the
implementation suite on the pool build's rig too, because some resources of this
implementation exist only on the pool. A file that counts worker threads reads
zero on io_uring and gates itself there. `MLIR Tests` runs it on the MLIR
build's rig, the one rig that carries the MLIR tier.
[workflows.rs](../../tests/integration/workflows.rs) is the standing check that
every implementation keeps its job.

### Why a platform's tests run in parallel jobs

The corpus and the Rust suite share no work. The corpus drives the release
binary through `elle test`; the Rust suite builds separate test binaries under
the `ci` profile. A job that runs both pays the sum of two builds and two runs
in series.

So each platform splits them: a Smoke job for the corpus, a Rust Tests job for
`cargo test`. The two jobs run at the same time, and the platform costs the
slower of the pair instead of the sum. The split spends runner minutes to cut
the wall clock, which is the trade the merge gate cares about.

The corpus splits again into three jobs. `doctest`, `smoke-lang`, `embedding`
and `semver-check` need `elle` alone, so the `elle` job builds no rig. Every
other pass runs on the rig. `smoke-charge` is the longest pass on every
runner, so it takes a job of its own, and the rig job runs the rest. On macOS
the charge job runs `smoke-scrub` too, so the two macOS jobs on the rig take
about the same time. Each job builds `elle` for itself, because every rig
target names it as a prerequisite.

A platform's Smoke jobs run each pass `SMOKE_PASSES` names once, as a step of
its own, and not `make smoke` itself. They run no `make qa`: the `QA` job runs
it once for every platform.

### One step, one pass

A make target runs at most one `elle test` pass, and a job runs each such
target as a step of its own. So a step's time is one pass's time, a red step
names the pass that failed, and a pass's log starts where its step starts.

A pass deals its files into batches and runs them side by side, and each batch
prints its own summary. Each pass is a target of its own, and
[the rig](../../rig/overview.md) names the ones that run on a rig.

[Testing](../testing.md) describes what each batch prints, and the job uploads
what it records.

A job runs its build's producer pass right after the build, before every other
pass. The pass is short, and a stale ledger row fails it as
surely as a broken file fails a suite. `SMOKE_PASSES` names it first, so
`make smoke` keeps that order.

[ci_steps.rs](../../tests/integration/ci_steps.rs) is the standing check that
no step runs a target of more than one pass and that the producer pass leads,
and [suites.rs](../../tests/integration/suites.rs) that every suite target runs
exactly one.

Each job caches under its own key — set explicitly with
`Swatinem/rust-cache`'s `shared-key` where a job wants a stable one, and taken
from the per-job default otherwise. The pair builds different profiles, so one
shared key would make the two jobs overwrite each other's cache on alternating
runs.

### What each job builds

Every job that drives the Makefile builds `--release` and runs its binaries
from `target/release`, on every platform: `elle` and `elle-rig`, or a variant's
own ([bins](../../bins/overview.md)). The Makefile picks that under
`ifdef GITHUB_ACTIONS`, which is set on all GitHub runners, so the macOS and
AArch64 Smoke jobs are release runs exactly as the x86_64 ones are.

The Rust Tests jobs build the `ci` profile on every platform, and `make test`
builds it too. The profile is the dev profile with the workspace crates at
`opt-level = 2`. Most of the Rust suite's time goes to the `elle` processes its
tests start, and each one at `opt-level = 0` runs about ten times slower. The
profile keeps debug assertions, so the region checks still run. Each test
runtime and each process it starts reads its boot image from the warm cache
under the runner's `HOME` ([config](../config.md)).

A release `make elle` embeds a boot image in the binaries it builds, so every
corpus job's `elle` and `elle-rig` hydrate it at every start that does not
pass `--boot-image=off` ([blob.md](../impl/image/blob.md)).

Eight jobs change the release profile they build. The `Default Build Tests`
jobs, the `macOS Smoke` jobs, `Source Boot Tests` and `Thread-Pool I/O Tests`
set `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS`, which is what compiles the region
checks in. Those checks are
`#[cfg(debug_assertions)]`, so a corpus job without the flag drives the whole
corpus blind to every one of them.

`Thread-Pool I/O Tests` also builds without the `uring` feature. That binary
runs every I/O operation on the thread pool, the backend every non-Linux build
runs, so a pool-only defect fails on a Linux runner before it reaches the Mac.

The rule is a Linux job with the flag on each I/O backend. `Thread-Pool I/O
Tests` covers the pool and the `Default Build Tests` jobs cover io_uring, so
finding a region defect never depends on the macOS runner. That runner is the
slowest box in the workflow, and its failures read as flaky timeouts.
[workflows.rs](../../tests/integration/workflows.rs) is the standing check that
both backends keep a job.

`macOS Smoke (charge)` runs the rig's scrub profile beside the flag, because the panic
that reads a scrubbed page needs both
([diagnostics](../impl/region/diagnostics.md)). Its binary is a release build
that also runs the debug-only checks, on the smallest runner in the workflow.
Read a macOS corpus timing against that, not against a Linux one.

### Every job that runs the command line's tests installs rustfmt and clippy

The command line's tests run the real pre-commit hook in a scratch repository
([tests/cli](../../tests/cli/overview.md)). On a staged `.rs` file the hook
calls `rustfmt`, then `cargo clippy`. So every job that runs `make smoke-impl`
names both in its toolchain step's `components`.

A toolchain the runner image does not carry arrives in rustup's minimal
profile, which holds neither tool. Stable jobs find both tools in the image,
and naming them takes that dependency away.

[toolchains.rs](../../tests/integration/toolchains.rs) is the standing check
that every such job, in every workflow, names both.

### The cross-checks mirror a local target

Two jobs compile for a platform no runner in the workflow executes. `QA` runs
clippy over `x86_64-apple-darwin`, and `Android Cross-Check` runs `cargo check`
over `aarch64-linux-android`. Neither step codegens or links, so neither needs
an SDK or an NDK — only the target's std.

`make crosscheck` runs both, and that is what the target is for. A `cfg` arm no
local command compiles has a runner for its first reader, and the report
arrives after the push rather than before it.

[crosscheck.rs](../../tests/integration/crosscheck.rs) is the standing check
that every target a job cross-compiles is a target `make crosscheck` compiles
too.

### Runner capacity

The suites run in `$(JOBS)` batches side by side. On CI the
Makefile reads that count from the runner — `nproc`, or `getconf
_NPROCESSORS_ONLN` where `nproc` is absent, which is every macOS runner. It does
not write a number down.

GitHub does not give every runner the same machine, and it re-sizes them
without notice. A constant chosen for one runner over-subscribes another.

Over-subscription does not fail the corpus, it stretches it. Every file still
passes its assertions, and the ones nearest the per-file budget get killed on
the way out. That failure is a `timeout` row that names the budget, which
reads as a flaky runner rather than as a job count that never fit. `JOBS`
remains an override for a job that needs a different number.

Outside CI the default stays the constant 16. A development box is not sized by
the runner, and its owner can pass `JOBS=`.

No workflow sets `RUST_TEST_THREADS`, for the same reason. The test harness
then runs one test per processor the runner reports.

[capacity.rs](../../tests/integration/capacity.rs) is the standing check that
the CI count still tracks the runner, and that no workflow sets a test thread
count.

### Corpus batch size

The suite targets deal each suite into batches of `CORPUS_BATCH` files, one
`elle test` process per batch, and run `$(JOBS)` batches side by side. A
language pass runs its files inside the runner process, so there a batch bounds
the heap one runner holds. An implementation pass runs each file as its own
child, so there a batch bounds only how many files one runner records.

The batch is 25 files on every runner, so one job's batches compare with
another's. Pass `CORPUS_BATCH=` to override it for one run.

### The plugins submodule

`Plugin Tests` compiles every plugin in the `plugins/` submodule, and every job
that runs the language suite builds the plugins that suite loads first.
[The plugins submodule in CI](plugins.md) holds the argument for both.

### The source-boot job

Every other corpus job boots from an image: the blob, or the warm cache on a
build that carries none. The source boot is what writes the blob, and no other
job runs a suite on it or compares its bytecode with an image boot's. So
`Source Boot Tests` runs `make smoke-source-boot`
([boot.md](../impl/image/boot.md) owns the gate). It sets
`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS` for the reason the two backend jobs
do: the region checks are compiled out of a release build without the flag.

### A corpus job's results leave the runner

A job that runs `elle test` records every form's verdict in a session DB, with
stdout, stderr and the rest of each result's assets in the CAS beside it
([test-store](../test-store.md)). The runner exists so that a failure is a
query rather than a log. On a runner you cannot reach, that holds only once
the store is uploaded.

So each job that records runs points `ELLE_STATE` at a directory in the
workspace, and uploads the session DB and the CAS beside it as an artifact,
pass or fail, under a retention window. The scratch directory stays behind: a
worker's redirect files are disposable, and the two the artifact carries are
what `--import` reads. The state directory is named rather than left to
default because the default sits under `HOME`, which moves with the runner
image. A fresh runner has no history to accumulate, so nothing is lost by
moving it.

Read one back by merging it into local history:

```bash
gh run download <run-id> --name <artifact> --dir far
elle test --import far/elle-tests.db
elle test --query "SELECT f.file, r.tier, r.reason FROM result r
  JOIN form f ON f.hash = r.form_hash
  WHERE r.run_id = (SELECT max(id) FROM run) AND r.status = 'fail'"
```

The imported run keeps the commit, the worktree, the host and the build it ran
under, so it answers beside every local run rather than in a database of its
own. [run_artifacts.rs](../../tests/integration/run_artifacts.rs) is the
standing check that every job recording a run uploads its store.

### Adding a job

`All Checks Passed` is the only status check branch protection requires
([BRANCH_PROTECTION.md](../../.github/BRANCH_PROTECTION.md)). A new job that
is missing from that job's `needs` list runs, reports, and cannot block a
merge. Add the job to `needs`. The gate's one check step reads the result of
every job in `needs`, so the new job needs no step of its own there. Leave `qa`
out of the new job's own `needs`: the job starts with QA, and a failed QA
cancels it. [workflows.rs](../../tests/integration/workflows.rs) fails when the
job is missing from `needs`, and
[qa_gate.rs](../../tests/integration/qa_gate.rs) when the job waits for QA.


## Failure triage


| Failure | Symptom | Likely cause | Fix |
|---------|---------|--------------|-----|
| **Documentation site** | `Documentation Build` fails on `./target/release/elle demos/docgen/generate.lisp` | Using `nil?` to check end-of-list. Lists terminate with `EMPTY_LIST`, not `NIL`. | Use `empty?` for list termination checks. Check [generate.lisp](../../demos/docgen/generate.lisp) and [lib](../../demos/docgen/lib). |
| **Language suite fails** | A corpus job fails `smoke-lang` | A language test answers differently on that build. | Run `./target/release/elle tests/lang/failing.lisp` on the same build. Check the assertion message; a file that passes on one build and fails on another has found a defect in the build that fails. |
| **Implementation suite fails** | `Default Build Tests (rig)` fails `smoke-impl` or `smoke-eager` | An implementation test on the rig, or a suite file under the eager profile. | Run `./target/release/elle-rig tests/impl/failing.lisp`; the file's sidecar sets its mode. For a profile failure, pass the same `--profile`. |
| **The embedded blob fails** | A corpus job fails on `make elle` after the second build | The second build's dump differs from the blob it carries, so the two builds compiled the library differently. Or a start did not map the blob from its own executable. | Run `make elle CARGO_PROFILE=--release` locally. A dump difference keeps both files to `cmp`. Otherwise read the `--trace=boot` lines it prints: `blob-copy` names a blob the start could not find in its own file. |
| **Boot from source fails** | `Source Boot Tests` fails and every other corpus job passes | A corpus file compiles to other bytecode under the two boots, or answers differently under a source boot. Or the warm cache no longer hydrates, or the binary ignores `--boot-image=off`. | Run `make smoke-source-boot` locally. A parity failure names the files that differ and keeps both dumps of each under `target/bytecode-parity`; diff a pair. A boot proof that fails prints the start's `--trace=boot` lines. Otherwise run the failing file with `--boot-image=off`. |
| **Property tests fail** | `Rust Tests` fails with a shrunk counterexample | The shrunk output shows the *minimal* failing input. | Reproduce with the exact shrunk values as a unit test. Check the files under `tests/proptest-regressions/`. |
| **Integration tests fail** | `Rust Tests` fails | Tests use `eval_source()` which runs the full pipeline. | Read the assertion. Check whether the test expects `.unwrap()` (success) or `.is_err()` (error). |
| **Prose** | `QA` fails on `make prose` | A stamped file breaks a rule a machine can check: a call-out over 140 characters, a broken link, a bare filename, or banned wording. | Run `make prose` and repair the file the message names ([DOCUMENTATION.md](../../DOCUMENTATION.md)). |
| **The tree's ledgers** | `QA` fails `make tree-producers` on a row of [size.lisp](../../tests/ratchet/size.lisp), [agents.lisp](../../tests/ratchet/agents.lisp) or [citations.lisp](../../tests/ratchet/citations.lisp) | A file grew past its bucket or shrank under it, a change converted a directory's index or added a row to a hand-written one, or a source cited a section. Cite the file alone. | Shed the growth or split the file ([DOCUMENTATION.md](../../DOCUMENTATION.md)). Move a new index row to a leaf document ([the generated index](../../tools/agents/overview.md)). Re-pin a stale row with `elle-rig test --repin` and the producer's path, and delete a missing one. |
| **The tree's totals** | `QA` fails `make rise` | A total rose over the base: a file lost its stamp or took a deviation, or a size row arrived or rose ([the ratchet](../ratchet.md)). | Stamp the file or repair the deviation. Cut tokens elsewhere until the excess is back at the base's. |
| **Clippy** | `QA` fails on the clippy step | Any Rust warning. CI runs with `-D warnings`. | Run `cargo clippy --workspace --all-targets -- -D warnings` locally. |
| **Formatting** | `QA` fails on `cargo fmt --check` | Unformatted Rust code. | Run `cargo fmt`. |
| **Rustdoc** | `QA` fails on the `cargo doc` step | Broken intra-doc links or malformed doc comments. CI documents private items, so a link into a `pub(crate)` item counts. A `#[cfg(test)]` item is absent from a doc build — gate it `#[cfg(any(test, doc))]` if the docs link to it. | Run `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items` locally. |
| **macOS cross-check** | `qa` job fails on `Cross-check macOS`, or `macOS Smoke (elle)` fails on `Run clippy` | A binding or method used only by the io_uring backend reads as dead code on the thread-pool platform. The Linux clippy gate compiles only the `cfg(target_os = "linux")` arms and cannot see it. | Run `make crosscheck` locally. Gate the binding with `#[cfg(target_os = "linux")]`, or narrow the allow with `#[cfg_attr(not(target_os = "linux"), allow(dead_code))]`. |
| **Android cross-check** | `android` job fails on `Cross-check Android` | A `not(target_os = "linux")` arm that assumed the other side was a desktop unix. Android is neither: `target_os` is `"android"`, so it takes the else-arm, and its libc is missing what a BSD or macOS arm reaches for. | Run `make crosscheck` locally — it covers both cross-targets. Split the arm by the call the platform has (`any(target_os = "linux", target_os = "android")`), not by the name. |


---

## See also

- [Analysis index](index.md)
