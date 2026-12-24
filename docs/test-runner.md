# Agent-First Test Runner

<!-- audited: 2026-12-24 -->

How a run executes: each file compiled, isolated, gated, run on every tier its
build carries, and recorded honestly.

Why the runner exists and how to drive it is [test-cli](test-cli.md); where
a run is stored and what each row says is [test-store](test-store.md). The
implementation is [src/test](../src/test).

## Mechanism: the file is the unit, *compiled* — not eval'd

The runner **compiles each test file the way every real Elle program is
compiled** — Source → Reader → … → Bytecode → VM, with whole-module analysis
(binding resolution, capture analysis, signal inference across the file). It does
**not** `read-all` + `eval` form-by-form. `eval` is the REPL path (per-form
analysis, run at runtime); testing through it would exercise a path real code
never takes while *failing to exercise the file-compilation path we most need to
protect*.

A `.md` path is a literate document. The runner compiles the code in its
`lisp` fences and none of its prose, as `elle FILE.md` runs it.

With **one form per file** ([test-corpus](test-corpus.md)), `file == test == unit`, so
per-form granularity and file-path fidelity coincide for free: compile the file,
run it, record one result per tier. Isolation is inherent — separate files,
separate module compilations, fresh scope each — and there is no cross-file
shared environment to manage; shared setup lives in imported modules, exactly as
in real code.

### Multi-form files: wrapped as one whole-file form

A file that still holds several top-level forms (most of `tests/lang/*.lisp`, or
a multi-form `-e`) is compiled as **one module** — preserving whole-module
analysis and the file-compilation path — and **wrapped into a single whole-file
thunk**: the file's forms become the body of one `(fn () form1 form2 … formN)`,
which the runner runs as a single atomic test under each JIT policy
(§ Tiers). This is
`compile/whole-module SOURCE NAME`. A file or `-e` snippet of one form (the
durable corpus shape, [test-corpus](test-corpus.md)) runs the same way, unless the
compiler proves that the form cannot suspend.

**Why one form, not per-form.** A legacy file is an *imperative script*: it
allocates, mutates, reads back, and frees, with `def`/`var` and side-effecting
bare expressions interleaved in an order the program depends on. Running it as
one thunk runs every form **in source order, once per policy, in isolation** —
byte-for-byte what a direct `elle FILE` run does (which is what those files
were written and verified against).

The per-form **fault barrier** (below) hoists every `def`/`var` to run
*eagerly* ahead of the bare-expression test forms. For an ordered script that
**reorders** the program: a `(def v (read p))` runs before the `(write p …)` that
a later bare expression performs, so `v` captures pre-write garbage. The file
passes when run directly, so one thunk runs it as written.

**Atomicity is the trade.** As one form a legacy file is atomic: the **first**
failing `assert` aborts the rest, exactly as a direct run does — there is no
per-form non-abort isolation within a legacy file. A **compile** error still
fails the whole module.

#### One form: a thunk on each tier, or a script

The signal the compiler infers for a form ([test-store](test-store.md)) decides
how a file or an `-e` snippet of one form runs:

| The signal | How the form runs |
|---|---|
| no bit but `error` and `ambient` | as a thunk on each tier, and the runner compares the values (§ Tiers) |
| any other bit, or no answer from the analysis | as a script, like a multi-form file |

`compile/run-on` hosts no scheduler, so a form that can suspend has no other
path to the JIT. Every I/O call suspends, and so does an `import`. A module
that a form imports must also share the scheduler the form runs under, so the
worker compiles a script against its own standard library.

#### The per-form barrier

`compile/barrier-module SOURCE NAME` is the per-form mode, used only for a form
that runs on each tier. It runs the real file front-end (read → epoch extract/migrate
→ file-scope macro-expansion), then, on the **expanded** top-level forms (so
binding macros like `defn` have already become `def`), applies a transform handed
to `analyze_file_letrec`:

- `def`/`var` forms are left **unchanged** and evaluated eagerly in source order;
- each **test (expression) form** `E` becomes a 0-arg thunk `(fn () E)` pushed
  onto an accumulator the module returns.

`compile/whole-module` shares that front end and the same `[index thunk]` output
shape, but its transform wraps **all** forms (def/var and expressions alike) into
the body of one thunk at index 0 — so the runner's execution path composes
unchanged; there is just one entry instead of N.

The catch-and-continue boundary lives **outside** the tiered closure: a worker
fiber and `protect` around the call. A whole-file thunk does not go through
`compile/run-on`; it runs under each JIT policy instead (§ Tiers).

**Boundaries (intentional).** A path the runner cannot read, and a file or `-e`
form that does not parse or compile, each become one **file-level** failure,
and the run goes on to the next path. Under `compile/whole-module` a runtime fault is the
file's single result (atomic). Under the per-form `compile/barrier-module`, a
`def` *initializer* that raises aborts the eager setup and is recorded as a single
**file-level** failure; test-form runtime failures are caught per form.

### Identity and names

Each form (a single-form file's one form, or a multi-form file as one
whole-file form) is referenced by its file and index, and deduped across runs by
a hash of its **syntax**. The human label is scavenged from the form's syntax —
the message string of its first `assert`, falling back to leading symbols — so
the author writes nothing. If a form holds several `assert`s, the first to fail
aborts that form, attributed precisely because the caught `:failed-assertion`
signal carries the message and span.

### Isolation: tests run in worker threads

Test code is **untrusted** — it can corrupt VM state, loop forever, or exhaust
resources. So the runner **executes each test in a worker thread with its own VM
context**, joined for its result: a fault is caught in the worker (under
`protect`) and marshalled back as a structured value, and the runner survives.
The runner compiles a form that runs on each tier, and a script's worker
compiles the script. Every such worker holds the standard library, so an `eval`
inside a form resolves the names a direct run resolves. The main thread is the
sole SQLite writer. A *hung* test is bounded by the per-test timeout:
`os/join` takes a deadline, and a form that misses it is recorded `timeout`
instead of wedging the run. The deadline is a property of the path the form came
from, not of the run — a path the caller named wide takes the wider budget, and
every other path takes `--timeout` ([test-cli](test-cli.md)).

**Unsendable values fall back to in-process.** A worker receives a copy of the
test thunk across `os/spawn`, and hands the form's value back the same way
through `os/join` ([sending a region](impl/send.md)). A value that *cannot* be
copied — an FFI handle (a `db:open` connection), a compiler artifact from
`compile/*`, a fiber, an open file/socket port — makes either crossing refuse.
The spawn raises a `:send-error` when the thunk captures one. The join raises a
`:thread-error` whose `:cause` is `:unsendable` when the form's value is one
([threads](threads.md)). The runner reads the error and the cause, never the
message. Rather than record a spurious
fail, the runner detects that error and **re-runs the same form in-process** in
the main VM (still under `protect` and `compile/run-on TIER`, with
`*stdout*`/`*stderr*` rebound for capture). The trade is deliberate: an in-process form gets **no fault isolation
and no timeout** (a crash or hang there takes the runner with it), but these
forms are *exactly* the ones a worker cannot host — running them unisolated
beats not running them. Sendable forms keep the isolated, timeout-bounded
worker path; only the unsendable ones degrade.

### Isolation: a file can have its own process

A worker thread isolates a fault and shares the process. That is enough for a
form that raises, and not enough for a file whose fault ends the process:
`--trace=guardfree` reports a use-after-free as a SIGSEGV, which would take the
runner down along with every result it had not written yet. It is also not the
shape a user runs: a program that starts, runs and exits is the only one that
covers program teardown.

`--isolate FLAGS` runs each selected path as its own child, one process per
path, and records it on the `process` tier. The child's command line is
`elle --jit-verify=on --dump=stats FLAGS PATH`, with the run's `--seed=N` and
the file's `--check-cases=PATH` before FLAGS when it has them
([test cases](test-cases.md)). FLAGS comes after the verifier flag, so it may
override it ([verifier](impl/verifier.md)). The stats flag makes the child print its teardown residue and its reclamation counters, which
the runner records ([test-cost](test-cost.md), [test-gauges](test-gauges.md)).
The flag string is split on spaces and may be empty. The child is the runner's own executable, so
`elle-rig test --isolate ''` runs each path as `elle-rig PATH`, which reads the
path's sidecar ([rig](../rig/overview.md)). The implementation suite runs this
way ([testing](testing.md)). `--host PROGRAM` names another program for each
child, and a run with it has no build ([ratchet](ratchet.md)).

A file with a sidecar runs only as a child. Under `elle-rig test` without
`--isolate`, the runner refuses each such file, since a worker shares the
runner's process and cannot run under the sidecar. The run would otherwise
run the file under the build's defaults and could record a vacuous pass. The
refusal is one file-level `fail` whose reason names the sidecar and
`--isolate`, and nothing of the file runs. `elle test` reads no sidecar, so it
refuses none.

A child is one process and leaves one exit status, so an isolated run has no
per-tier rows and no differential: the child runs on whatever its program and
flags select. The language suite therefore runs in-process, where the runner
controls the tier (§ Tiers).

The child's exit status is the whole verdict, because it is the whole account a
process leaves behind:

| The child | Status | Reason |
|---|---|---|
| exited 0 | `pass` | none |
| exited N | `fail` | `exit N` |
| died on a signal | `fail` | `killed by SIGSEGV (signal 11)` |
| outlived the budget | `timeout` | the budget that ran out |
| printed `SKIP (gated)` and exited 0 | `skip` | the reason the gate gave |

A signalled child is one `fail` row, and the run goes on to the next path. That
is the point of the path: a guardfree SIGSEGV kills one child and lands as a
recorded failure rather than ending the run.

`subprocess/wait` answers a signalled child with its signal number negated
([subprocess](subprocess.md)), so the sign separates an exit code from a
signal. `os/sig-name` names it, answering over the fault set as well: a child
dies on SIGSEGV, SIGABRT and SIGBUS, and the table `subprocess/kill` resolves
against refuses all three, because they are not signals a program sends
([posix-signals](posix-signals.md)).

`--timeout MS` bounds a child exactly as it bounds a worker. Two fibers drain
the child's stdout and stderr while a third waits for it, so a chatty child
cannot fill a pipe buffer and read as a hang. A child over its budget is killed
with SIGKILL, and what it printed before the kill is kept — the bargain a
timed-out worker's partial capture already makes. Both streams become `stdout`
and `stderr` assets in the CAS whatever the status.

A gated child exits 0, so its exit status alone would read as a vacuous pass —
the coverage-hiding failure the loud gate exists to prevent. The binary prints
`SKIP (gated): REASON` on that path ([program.rs](../src/program.rs)), and the
runner reads that line, so a self-gated file under `--isolate` is counted the
way it is counted everywhere else. The rig prints the same line, because it
runs a file through the same library path.

## Gating: a test declares where it applies

Dependency-specific tests gate themselves rather than living in a `Makefile`
grep. The mechanism is a prelude macro, `(gate! COND REASON BODY…)`: it runs
`BODY` when `COND` is truthy, and otherwise raises
`{:error :gated :reason REASON}`.

```lisp
(assert (= 3 (gate! true "never gated" (+ 1 2))) "an open gate runs its body")
(let [[ok? err] (protect (gate! false "needs a GPU" :unreachable))]
  (assert (not ok?) "a shut gate raises")
  (assert (= err {:error :gated :reason "needs a GPU"}) "and names its reason"))
```

`COND` is evaluated at run time: a library that loads, a service that answers,
a device that exists. The runner catches `:gated` and records
`status=skip, reason=REASON`. A direct `elle FILE` run prints
`SKIP (gated): REASON` and exits 0, and `--isolate` reads that line back.
Compile-time elision is not built: no silent `when!` exists, and a gate always
compiles its body. A language test never gates on a tier: every build runs it,
and it must pass on every one ([spec](spec.md)).

**Gating shared setup gates the whole file.** A file with shared setup holds
several forms, so it runs as one whole-file thunk (§ Multi-form files), and its
`def`/`var` forms run inside that thunk in source order. When an optional
dependency is acquired there (an FFI module-load that `dlopen`s `libzmq.so`, a
connection opened at top level), a `:gated` raised there ends the thunk. The
runner records the whole-file form (`form_index = 0`) as `status=skip,
reason=REASON` under each JIT policy, counted in `n_skip`; the exit is
unaffected, because a skip is not a failure. A genuine setup error (a real
exception, a syntax error in an imported library) remains a **fail**. So a file
whose shared dependency is absent self-skips *with a reason*; a file whose setup
is *broken* still fails loudly.
Idiomatically the dependency is acquired through a gate at its import site —
attempt the load and re-raise a missing-library `:ffi-error` as `:gated` —
never `(sys/exit 0)`, which under the runner would terminate the whole
process mid-run and silently drop every later form.

**Why loud matters for tests.** A silently elided test looks like a form that
ran zero assertions: a vacuous pass. The `:gated` error makes the skip
*visible, reasoned, and counted* in the DB, so dropped coverage is never
invisible.

`elle test` needs no skip list. The no-features build's pass in the `Makefile`
still carries `ELLE_SKIP_FFI`, for the files that call an `ffi/` primitive the
build does not compile.

## Tiers are intrinsic and exhaustive — never a dial

Tier coverage is a *correctness* dimension, not a feature selector. **If we
expose `--tiers vm,jit,…` as a knob, agents will turn it down**: run `--tiers
vm`, see green, and declare victory while the JIT is broken. So there is no tier
dial. Every selected form runs under every tier the build carries. The only way
a form opts out of a tier is the loud gate `gate!` (§ Gating), recorded as
`status=skip` with a reason.

Cross-tier disagreement is its own status. When a form produces different values
across tiers, the runner records `status=diverge`. Differential testing lives in
the same path and the same database, never in a separate harness
([differential](impl/differential.md)).

- *Tier set.* The runner attempts every candidate tier (`:bytecode`, `:jit`,
  `:wasm`, `:mlir-cpu`), and a build carries only the tiers its features compile
  in. A tier whose feature is absent answers `compile/run-on` with
  `:tier-rejected` and reason `:feature-disabled`. That tier is **dropped from
  the run entirely**, with no row, because a feature the binary lacks is not a
  coverage gap of this build. The runner probes the tier set once at startup and
  records it in `run.tiers`.
- *Ineligible is not failed.* A tier that is present but **cannot run a
  particular form** answers `:tier-rejected` with reason `:ineligible`. The
  runner records a `skip` on that tier, with the rejection message as the
  reason: visible and counted, never a silent drop and never a `fail`.
- *Per-tier rows stay per-tier.* Each form and tier gets its own row at its own
  status, with `tier` one of `vm`, `jit`, `wasm` and `mlir-cpu` (`:bytecode` is
  recorded as `vm`).
- *One synthetic diverge row.* Divergence is judged over the tiers that
  **returned a value**. If two of those values do not agree, the runner
  appends one row with `tier='*'`, `status='diverge'`, and a `reason` that
  renders each tier's value (`vm=… jit=…`). The per-tier rows are left
  untouched. A divergence counts in `run.n_diverge` and makes the run's gate
  exit non-zero.
- *What agrees.* Two values agree when `=` holds between them. Each tier
  builds its own closures, fibers and other values of a reference type
  ([types](types.md)), so two such values agree when `type-of` names one type
  for both. Two arrays, two lists or two structs agree when they hold the same
  count or the same keys, and each pair of elements agrees. Every other value
  agrees by `=` alone.

**A whole-file script runs under each JIT policy.** A multi-form file runs as a
scheduled script (§ Multi-form files), which `compile/run-on` cannot host. So
the runner varies the JIT policy the file runs under: `:off`, recorded `vm`, and
`:eager`, which compiles every function on its first call, recorded `jit`. The
`:eager` run happens only when the build carries the JIT. The worker sets the
policy with `(vm/config-set :jit POLICY)` before it runs the file. Its VM is
fresh, so the policy ends with the worker. A script's values are not compared,
because its pids and timestamps differ from run to run by design. A script
therefore disagrees across policies only by failing under one of them.

**Only the runner sets a JIT policy.** `vm/config-set :jit` takes `:off` and
`:eager` in a process that runs `elle test`, and refuses them everywhere else
([config](config.md)). A user build has no tier dial; the runner has one because
the differential is its job. The rig sets a tier per file through its sidecar
([rig](../rig/overview.md)).

**Where the differential runs.** Each build's language pass is one `elle test`
over the language suite, in-process, so every language file meets every tier
its build carries ([testing](testing.md)). The implementation suite runs each
file as its own child on the rig, under the file's sidecar, except the
producers, the files `tests/ledger` names ([ratchet](ratchet.md)). They run
in-process under `elle-rig test`, in a pass of their own, so each producer's
readings come from both JIT policies. The rest of the suite stays isolated for
three reasons. `--trace=guardfree` reports a use-after-free as a SIGSEGV that
would end the runner. A sidecar configures a process, and a worker shares the
runner's. And only a process of its own covers program teardown. A directed
tier-parity test, one that pins a specific tier pair on a specific construct,
is an implementation test. It lives in `tests/impl/` and calls `compile/run-on`
itself ([differential](impl/differential.md)).

### Concurrent runs wait, they do not collide

One path per user means every checkout shares the index, which is the point —
`--summary` and `--query` read one accumulated history, so a run must never be
pointed at a private database. Two runs therefore write to the same file.

They must queue, not fail. `lib/sqlite.lisp` opens every connection in WAL
journal mode with a busy timeout, so a writer that finds the database busy waits
for it instead of raising `sqlite-error: database is locked`. Without the wait,
the losing run dies partway through and reports `DID NOT COMPLETE — killed after
recording results for N of 25 selected files`, whose partial tally reads green
at a glance.

The timeout bounds the wait. A run blocked longer than 30 seconds still raises,
because at that point the holder is wedged rather than slow.

### Assets live in a filesystem CAS, not in the database

Storing artifact bytes as SQLite BLOBs is what makes the file balloon. Instead,
artifacts go to a content-addressed store on disk — `<db-dir>/cas/<hash>`
(compressed) — and the database stores only the hash, size, and codec. Dedup is
automatic (identical artifacts across runs are one file), the database stays
small and fast to query, and a huge artifact is just a file, not a row.

**`--trace` is the exception to "capture everything."** Trace output is too large
to retain for every form, so the design captures it **only for forms that
fail**, written to the CAS (compressed) and referenced by hash — bounded to
exactly the cases where you'd want it, never inlined. The smaller `--dump`
artifacts go to the CAS for every form, not as BLOBs. Neither is captured today
(§ CAS asset capture).

#### CAS asset capture

> **Status: `--dump` capture is OMITTED in the runner.** Three dumps, `lir`,
> `defuse` and `regions`, differ between two compiles of one source: the LIR
> names the runtime region each literal is materialized into, and each compile
> mints new ones. So the dumps would not CAS-dedup, and `capture-dumps` is a
> no-op: no `compile/dumps` call, no dump `asset` rows, no CAS dump files.
> stdout/stderr capture (below) rides the per-form execution, not the dump
> compile.

The store lives in [src/test](../src/test), and it reads one compiler entry
point:

- **In-process dumps.** The primitive `(compile/dumps SRC NAME)` compiles a
  module **once** through the real file front-end and returns a struct
  `{:ast … :fhir … :defuse … :regions … :hir … :lir … :cfg … :dfa … :jit …
  :escape …}` of the rendered artifacts as strings — the same renderings
  `elle --dump=KIND` prints, but returned in-process instead of printed-and-exit.
  It compiles the *unmodified* source (not the barrier-transformed module), so
  the dumps reflect the file as it really compiles. Stages that error or yield
  nothing are omitted.
- **The CAS.** `cas-put` content-addresses each artifact with the builtin `hash`
  (the same hash the runner uses for form identity), zstd-compresses the bytes
  (`std/compress`), and writes them to `<db-dir>/cas/<hash>` via a binary
  port — skipping the write when the file already exists (automatic dedup across
  forms and runs). It returns `[hash size codec]`; `size` is the
  *uncompressed* length and `codec` is `"zstd"`, both recorded in the `asset`
  row. The address is over the uncompressed content, so the codec can change
  without moving the artifact.

**Boundaries (intentional).** Dumps are **module-level** (one compile per
file) and attached to every result of that file — for the durable
one-form-per-file corpus that is exact; for a legacy multi-form file each form's
result points at the whole module's artifacts. `--trace` capture, the `stats`
and `git`/SPIR-V dump kinds, and a cross-machine content hash are **deferred**:
the builtin `hash` is 64-bit and only build-stable, which is all a disposable
local cache needs. Upgrading the address to a real digest is a one-function
swap in `cas-put` once a sha256 primitive is in the core binary (the
`elle-hash` plugin is not loaded by default).

- **stdout/stderr (implemented).** Captured per result. Two facts shaped
  the mechanism: an `os/spawn` worker gets a fresh VM and a copy of the *whole*
  closure graph, and it has **no scheduler** — so it can do no async
  I/O (a stream write, even `port/open`, yields into the void). Both are solved
  without any per-spawn `init_stdlib`: the worker closure references stdlib's
  `ev/run`, so the copy carries `ev/run`'s entire closure graph. Parameters
  that cross (below) are what buy that: `*stdout*`, `*stderr*`, and everything
  `ev/run` closes over cross the boundary. The
  worker runs the call under that `ev/run` (a real scheduler), with
  `*stdout*`/`*stderr*` rebound by `parameterize` to temp files; it slurps and
  deletes them and marshals `[result stdout stderr]` back through `os/join`.
  Non-empty output becomes `stdout`/`stderr` assets on the result.

  **A form that never returns keeps its output too.** The worker slurps and
  marshals its temp files only when the call comes back, and a form killed by
  the join deadline never gets there — so the runner reads the partial files
  itself and attaches them to the `timeout` result. This is the case where the
  capture matters most: `timeout … join: deadline exceeded` says only that a
  form ran out of budget, while its output says which call it was in when the
  budget ran out. Reading the partial files also deletes them, so an abandoned
  worker leaves nothing behind in the temp root.

  The timeout's `reason` carries that last line, so the problem list reads:

  ```
  timeout  tests/lang/port-write-timeout.lisp  [vm]  join: deadline exceeded ·
      last output:     · 1: write it with :timeout 500
  ```

  A terminal-only reader — a CI log, which is the one place a wedge on a
  machine you do not have is visible — then names the call without a query. The
  whole output stays in the assets for the reader that can query.
  [timeout-capture.lisp](../tests/runner/timeout-capture.lisp) pins the asset,
  the reason, and the cleanup.

  **Parameters cross to the worker.** A test thunk that calls `println`
  closes over the `*stdout*` **parameter**. A parameter crosses with its global
  id, since resolution is by id, and the worker builds its own standard stream
  where the default held one ([sending a region](impl/send.md)). A file or
  socket port does not cross. This is a snapshot-send, consistent with the
  per-fiber parameter snapshot.

### `assert` is a macro that carries its predicate

`assert` is a macro in [prelude.lisp](../src/prelude.lisp). On failure it raises
`:failed-assertion` with the message, the predicate's unevaluated `:syntax` and
its falsy `:value`. When the predicate is a comparison (`=`, `not=`, `<`, `>`,
`<=`, `>=`), it also records the left operand as `:actual` and the right as
`:expected`:

```lisp
(def answer 11)
(let [[ok? err] (protect (assert (= answer 10) "answer invalid"))]
  (assert (not ok?))
  (assert (= (get err :error) :failed-assertion))
  (assert (= (get err :message) "answer invalid"))
  (assert (= (get err :syntax) '(= answer 10)) "the predicate, as data")
  (assert (= (get err :actual) 11) "the left operand's value")
  (assert (= (get err :expected) 10) "the right operand's value"))
```

The runner records `:syntax` in the result row and `:message` as the form's
derived label — exact, structured, with no re-evaluation. `:actual` and
`:expected` come from the payload too, so the runner re-runs nothing. No
`%assert` intrinsic exists, so every assert runs; none is elided.

### Run honesty: a killed run must read as killed

A run that dies mid-flight — the OOM killer is the canonical case: the whole
corpus in one process can exceed the machine, and SIGKILL leaves no chance to
write anything at death — must never be readable as green-so-far. The DB records
enough at each boundary that truncation is self-evident:

- **At insert:** `n_selected` (how many files/`-e` forms the run planned) is
  written with the row.
- **Per result:** rows land incrementally (autocommit), so everything up to the
  kill survives.
- **Per file:** the run's wall time and its process's cost
  ([test-cost](test-cost.md)), so a killed run keeps its last file's reading.
- **At completion only:** the `n_*` tallies are aggregated, and `finished_at`
  is stamped, in the same statement. A run row with `finished_at IS NULL` has therefore not reached its end: its
  stored counters read zero because they were never written, not because
  nothing failed.

  `finished_at IS NULL` means "did not finish", which covers *died* and *still
  running* alike. One session DB serves every checkout on the machine, and two
  runs may share it at once, so the row alone cannot say which.
- **At insert, too:** the runner's `host` and `pid`. A view that finds a row
  with no `finished_at` asks whether that process is still alive. The row is
  *still running* when its host is this host and `ps` still shows an `elle`
  under its pid. Any other row was killed. A row imported from another box is
  never running here.

The views refuse to launder a killed run: `--summary` and the post-run summary
compute their tallies **live** from `result` (never from the stored counters)
and label a killed run loudly — `DID NOT COMPLETE — killed after recording
results for N of M selected files`. The next `elle test` invocation prints the
same warning about its predecessor, so a killed `make smoke` is diagnosed by the
very next run instead of reading as an all-pass mystery.

A run still in flight is labelled as that: `--summary` reads `STILL RUNNING
(pid P) — results for N of M selected files so far`, and the next invocation
says nothing about it. The batches of one suite pass share the store, so every
batch but the first starts beside a live sibling, and a line about each one is
noise in every CI log. The kill warning names the worktree of the run it
describes, and both summaries name the run's commit, so a tally read from a log
says which code it describes.
Pinned by [truncation.lisp](../tests/runner/truncation.lisp) and
[run-identity.lisp](../tests/runner/run-identity.lisp).
