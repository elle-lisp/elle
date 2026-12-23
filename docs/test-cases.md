# Stored check cases

<!-- audited: 2026-12-13 -->

How `elle test` keeps the failing cases std/check reports, hands each file its own before it runs, and lets a case go.

[Stored cases](stdlib/check/store.md) says what `check:assert` does with the
cases it is handed, and when it reports one. This document says what the
runner does with them. The table records what one box found, so a file can
fail on a box whose store holds a case for it and pass on a box whose store
holds none.

## The table

```sql
CREATE TABLE check_case (              -- one failing case std/check reported
  id INTEGER PRIMARY KEY,
  file TEXT,                           -- the file whose result reported it, as the command line gave it
  origin TEXT,                         -- the property's key, file:line:col
  choices TEXT,                        -- the shrunk case's choices, as a JSON array
  found_run INT REFERENCES run(id),    -- the run that first reported it
  seen_run INT REFERENCES run(id),     -- the last run that reported it
  retired_run INT REFERENCES run(id)); -- the run that let it go; NULL while it is live
```

## Recording a case

The runner reads every `check-case` line out of each result's stdout, on every
tier and from every child, as it reads each `measure` line
([ratchet](ratchet.md)). A line whose file, origin and choices match a live row
sets that row's `seen_run` to the run. Any other line adds a live row, whose
`found_run` and `seen_run` are the run.

## Handing a file its cases

Before it runs a file, the runner reads the file's live rows. When there are
any, it renders them as the text `(vm/config :check-cases)` holds, and sets that
text on its own VM while the file runs. Each worker the runner spawns for the
file inherits it ([threads](threads.md)). An `--isolate` child is a process of
its own, so the runner writes the text to a file in its scratch directory,
passes `--check-cases=PATH` to the child, and deletes the file after the child
ends. A file with no live row runs with no text.

## Letting a case go

After a file that was handed cases, the runner asks whether every result of
the file in the run passed. When every result passed, each row the file was
handed and the run did not report again leaves the store, and its
`retired_run` takes the run. Such a case passed its replay, or no property
claims its key any longer, as when the property moved to another line. A file
that failed keeps every row, since a property after the failure may never have
run.

`--import` copies no row of this table, since a case belongs to the box that
found it. `--reset` removes it with the rest of the store
([test-store](test-store.md)).

```sql
-- The live cases of one file.
SELECT origin, choices FROM check_case WHERE file = ? AND retired_run IS NULL;
```
