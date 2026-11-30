# subprocess

<!-- audited: 2026-11-30 -->

The primitives over this process and over a child: `sys/*`, and the `subprocess/*` surface over a `ProcessHandle`.

[Subprocesses](../../../docs/subprocess.md) holds what a caller sees: the key
set, the three answers of a kill, the options and the cost. This file holds
how the module keeps those promises.

| File | Role |
|------|------|
| [subprocess.rs](../subprocess.rs) | The module root: the `sys/*` primitives and the primitive table for every file below |
| [exec.rs](exec.rs) | `subprocess/exec`: the options it parses, and the sequences its arguments may be |
| [handle.rs](handle.rs) | The boundary check, the key set and its reader, and the primitives that take a subprocess |
| [tests.rs](tests.rs) | A kill against a recorded status, and the one refusal every primitive gives |

The type is `ProcessHandle` in
[process.rs](../../io/request/process.rs), beside the exit record it carries.
`spawn_to_subprocess` in [spawn.rs](../../io/request/spawn.rs) builds the
value when the spawn completes.

## One boundary

`extract_subprocess` is the only way from an argument to a `ProcessHandle`.
It answers the handle, or refuses with one message that names the primitive,
such as `subprocess/wait: expected a subprocess, got struct`. A primitive
added here calls it, never `as_external` itself, and repeats no check after
it.

## One key set

`KEYS` declares the key set, and `read` answers each key. `get` in
[getop.rs](../access/getop.rs), and `keys`, `values` and `has?` in
[lstruct.rs](../lstruct.rs), dispatch to these two, so no other file carries
the set. The order of `KEYS` is the order `keys` answers.

## Signals

`subprocess/exec` and `subprocess/wait` declare `Signal::subprocess()`:
`SIG_IO`, `SIG_ERROR` and `SIG_EXEC`. `SIG_IO` routes the request to the
scheduler, and `SIG_EXEC` selects no backend of its own. A fiber mask catches
the request on either bit, so `|:exec|` catches it as `|:io|` does. The other
`subprocess/` primitives answer at once and declare at most `SIG_ERROR`.

## Region effects

`subprocess/exec` declares `Opaque`. It copies every argument into the
`SpawnRequest` and stores none, and the completion builds the value it
answers. `subprocess_exec_declares_opaque_no_arg_clique` pins it.
`subprocess/rusage` declares `Fresh`, and the other primitives here answer an
immediate and declare `Immediate`.

`spawn_to_subprocess` builds the handle and its three ports at one
`Birthplace`, so they share a region and the handle holds the ports without
a count. `get` therefore reads a port out of a subprocess as it reads a field
out of a struct ([region effects](../../../docs/impl/region/effects.md)).
