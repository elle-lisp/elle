# The test runner's heap gauges

<!-- audited: 2026-12-21 -->

What each file of an `elle test` run cost the runner's own heap, and the heaps its test code ran on.

The runner is the longest-running Elle program in this repository. The gauges
name the file that grew a heap, and by how much. [test-store](test-store.md) holds the rest of what a
run records.

## The gauges

A gauge is a primitive that answers one integer for the heap it runs on. Every
one is Immediate ([diagnostics](impl/region/diagnostics.md)), so a call
allocates nothing and cannot move the number it reports. The runner reads these,
in this order:

| Kind | Primitive |
|------|-----------|
| `objects` | `arena/count` |
| `regions` | `arena/region-count` |
| `pages` | `arena/page-claims` |
| `region-frees` | `arena/region-frees` |
| `page-frees` | `arena/page-frees` |
| `object-frees` | `arena/object-frees` |
| `one-page-frees` | `arena/one-page-frees` |
| `empty-frees` | `arena/empty-frees` |
| `one-object-frees` | `arena/one-object-frees` |
| `few-object-frees` | `arena/few-object-frees` |
| `many-object-frees` | `arena/many-object-frees` |
| `adopts` | `arena/adopts` |
| `adopts-into-empty` | `arena/adopts-into-empty` |
| `owned` | `arena/owned` |
| `owned-frees` | `arena/owned-frees` |
| `owned-free-pages` | `arena/owned-free-pages` |
| `owned-free-objects` | `arena/owned-free-objects` |
| `owned-one-page-frees` | `arena/owned-one-page-frees` |
| `rescues` | `arena/rescues` |
| `rescue-survivors` | `arena/rescue-survivors` |
| `extracts` | `arena/extracts` |
| `reparents` | `arena/reparents` |
| `detaches` | `arena/detaches` |
| `attaches` | `arena/attaches` |

The first three say how much a heap holds. The rest are the reclamation
counters, which say how its regions end; [diagnostics](impl/region/diagnostics.md)
defines each one. The runner keeps the list once, as `heap-gauges` in
[gauge.lisp](../src/test/gauge.lisp). The runner's own sampling and each
worker's readings both take that list, so a gauge added there arrives in every
row.

## The heaps

The runner reads the same gauges on two heaps, and on a worker's heap in two
windows. An `--isolate` child reports on a heap of its own. The `heap` column
of each `gauge` row says which one:

- `runner` — the runner's own heap. What reaches it is what the runner does per
  file: the compile, the syntax it holds, and the rows it writes.
- `test` — the heaps the test code runs on. Every worker thread has its own VM
  and its own heap, so the runner cannot read one from outside. Instead each
  worker reads every gauge around its run of the form, and hands the readings
  back with the form's result.
- `compile` — the heaps a multi-form file compiles on. The worker that runs
  the file compiles its syntax first ([test-runner](test-runner.md)), and
  reads every gauge around that compile alone. A worker that runs a thunk the
  runner compiled reads no `compile` window.
- `child` — the heap of an `--isolate` child. No gauge reads another process,
  so the runner records the reclamation counters the child prints at its exit
  (§ The child heap).

A store written before the `heap` column existed gains it by `ALTER TABLE`. Its
rows read NULL there, which means `runner`: every row it holds was the
runner's.

### The runner heap: one reading per file boundary

The runner takes a baseline before the first file, then one reading after each
file, and charges the difference to that file. One reading per boundary is what
makes the accounting close. The rows written for one file fall inside the next
file's window, so every object the runner allocates is charged to exactly one
file. Read back, the chain is exact: a file's `reading` plus the next file's
`delta` is the next file's `reading`.

### The test heap: a difference per run, summed per file

A worker's readings bracket one run of one form on one tier, and nothing else.
The worker's own start and its scheduler fall outside them.

A reading is a loop in Elle, and the loop allocates. Between two readings of one
gauge lie the rest of the first loop and the start of the second, which together
cost one whole reading. So the worker reads three times: twice in a row, then
the call, then once more. Every reading costs the same, so the first pair
measures that cost. The runner charges the run the second difference less the
first. The runner computes the differences, so after the call the worker only
reads.

The runner adds the charges of every run of a file's forms, on every tier. It
then writes one `test` row per gauge for the file, with the sum as `delta` and
NULL as `reading`. A worker heap lives for one run, so a reading of it has
nothing to chain to. A compile's readings take the same three steps, and the
runner sums them into one `compile` row per gauge for the file.

Some runs hand back no readings, and a file records only what came back:

- A run that misses its deadline hands back nothing. The runner abandons the
  worker, and its readings with it, the compile's included.
- A file run under `--isolate` records no `test` or `compile` row, because no
  worker runs it. It records `child` rows instead (§ The child heap).
- A file that fails to compile runs no form and records no `test` or
  `compile` row.

A file whose shared setup gates is measured like any other. Its setup runs
inside its whole-file form, under each JIT policy ([test-runner](test-runner.md)),
so the gate ends a run the worker's readings already bracket. The file records
a `skip` per policy, and its `test` and `compile` rows.

A form that cannot cross to a worker, or whose value cannot cross back, runs in
the runner's own process instead ([test-runner](test-runner.md)). A worker run
whose value could not come back hands back nothing. The run in the runner's
process still brackets the form alone, so its readings land in the `test` rows.
A script that runs there compiles there too, and that compile's readings land
in the `compile` rows. The runner's window for that file contains both.

So a file with no `test` rows was not measured, and a `test` row that reads 0
was measured and did not move.

### The child heap: the report a child prints at exit

The runner starts every child with `--dump=stats` ([test-runner](test-runner.md)),
so the child prints one `[stats] reclaim NAME=N` line per reclamation counter
at its exit ([diagnostics](impl/region/diagnostics.md)). The runner writes one
`child` row for each line whose name is a gauge, with N as `delta` and NULL as
`reading`. The report prints after everything the program printed, so when a
name appears on two lines, the runner takes the last.

Each count is the child's total over its whole life: its boot and its stdlib
load, its program, and the teardown sweep that ends it. The report holds
21 of the gauges and no `objects`, `regions` or `pages` line, so a `child` row
of those three kinds never exists. The regions the teardown left alive are a
`result` column ([test-cost](test-cost.md)).

A child that prints no report records no `child` row: one that was killed, or
a `--host` program that prints none. The report prints from an exit handler,
so a child that ends in `os/exit` still records its rows.

## A file's charge, for the ratchet

`elle test --charge PATHS` runs each path in-process twice. It reads the
runner heap around the second run alone, from the moment that run starts until
its results are recorded. Each file then has one reading for the producer
`elle test`, with the path as the subject: the `objects` the run left live
([ratchet](ratchet.md)). The `gauge` rows still chain over both runs.

The window opens and closes on one call to `arena/count`, which allocates
nothing. No table holds either reading, so the window holds no cost of its own,
and a run that leaves nothing live reads 0. A table of every gauge at each end
would charge each file what the tables hold, and that charge would grow with
every gauge the list gains.

The second run is the reading because a window over a file's first run holds
work that is not the file's own, and its size follows what ran before:

- A cache the runtime fills on first use is charged to the first file that
  needs it. The first file of a batch pays 23 objects more than a later run of
  itself, and a file run after another that needed the same entry pays 2
  objects and a region less.
- A window that opens at the previous boundary holds the gauge rows written
  for the previous file.
- A store that already holds a file's output skips the CAS write a fresh store
  makes, and CI starts every job with a fresh store.

The second run starts after its own first run filled the caches and the CAS,
and its window opens after every earlier recording. Over the whole pass, run in
two batchings of different order and size, every file's objects read the same.
A cost the file pays once per runtime, such as a cache entry keyed by the
file, falls in the first run, so the reading does not show it.

The live regions and the page claims are not readings yet. The second run's
window holds runner work whose size follows the files that ran before, or the
text the test printed. Two batchings of different order and size move many
files by a region or by pages, and a repeat of one batching moves a few. The
form's own execution moves neither in any file. Three parts of the
runner's own work did:

- Compiling a file in the runner's VM can mint a region and claim pages on
  every second compile of it, and the files compiled before it decide which
  compile the second run is. That moved a file by a region and by one to four
  pages.
- A form's profile names every user signal registered in the process when the
  form's inferred signal holds every bit. The registry is the process's, and a
  test's worker registers into it too ([threads](threads.md)). So a file pays 4
  pages for each signal that an earlier file declared.
- A test that prints different text on each run makes its second run write
  that output to the CAS. The write claimed about 400 pages, which a run that
  repeats its first run's output does not.

The readings are recorded against the last result of the file's second run.
The file's `objects` row, when the run read none, is `missing`. Its `residue`
row belongs to the isolated pass ([test-cost](test-cost.md)), and a charge
owes none. `--charge` refuses
`--isolate`, whose child would leave the runner nothing but the spawn to
charge, and `-e`, whose form has no file to name.

A file whose second run skipped on every tier gated itself out, and has no
charge. It records no reading, and its row is left alone rather than
`missing`, as a producer's rows are when the producer gates itself out
([ratchet](ratchet.md)). What a gated run leaves live follows what the box
has installed rather than the file: [zmq.lisp](../tests/lang/zmq.lisp) leaves 3 objects fewer where
libzmq is absent than where its tests run. A file that ran on any tier is
charged.

`make smoke-charge` runs `--charge` on the rig, in a pass of its own, over the
language suite and the implementation files with no sidecar. A file with a
sidecar needs a mode that an in-process run cannot give it. The pass leaves
out the producers, which have their own pass, and two files whose claim needs
a process of its own. [config.lisp](../tests/impl/config.lisp) asserts that a
program cannot change the JIT policy the in-process runner sets.
[compress-frees.lisp](../tests/impl/compress-frees.lisp) reads the resident
set of its process, and in-process that is the runner's, which the runner's
own work moves.

## Why a table of its own

A delta belongs to a file rather than to a result. A `result` column
would copy one runner number onto every row of the file, and a test-heap sum
covers every tier of every form at once. A `measurement` row is the wrong home
too: it carries a reading and the verdict it earned, and a chained delta
follows what ran before the file, so no row could judge it. A file's charge is
the reading that can be judged.

## Reading the gauges

No summary prints a gauge ([testing](testing.md)). Which file, on which
commit, in which run, on which heap is a query over `gauge`:

```sql
-- Which files cost the runner the most heap, across every run recorded.
SELECT file, sum(delta) AS regions FROM gauge
WHERE kind = 'regions' AND coalesce(heap, 'runner') = 'runner'
GROUP BY file ORDER BY regions DESC LIMIT 10;

-- Where the test code's adoptions ended, file by file, in the latest run.
SELECT file,
       sum(CASE WHEN kind = 'adopts' THEN delta END) AS adopts,
       sum(CASE WHEN kind = 'owned-frees' THEN delta END) AS owned_frees,
       sum(CASE WHEN kind = 'rescues' THEN delta END) AS rescues
FROM gauge WHERE heap = 'test' AND run_id = (SELECT max(id) FROM run)
GROUP BY file ORDER BY adopts DESC;
```
