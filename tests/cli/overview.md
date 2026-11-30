# The command line's tests

<!-- audited: 2026-11-29 -->

Elle programs that run the `elle` binary as a subprocess and assert on what each start prints, exits with, and leaves behind.

A flag, an exit code, the help text, a subcommand, or anything `main` decides
before a program runs is a property of the binary, so a test of it starts the
binary rather than calling the library. Such a test belongs here, in Elle. So
does a test of a repository tool or script that starts the binary, such as the
commit hook, the bytecode parity check, or [the landing
tool](../../tools/land/overview.md). Write it in Rust only when it needs a Rust
type ([testing](../../docs/analysis/testing.md)). A test that starts `elle
test` belongs to [the runner's tests](../runner/overview.md) instead.

The landing tool's tests land pull requests from a scratch clone onto a bare
origin, through a stand-in GitHub client that answers from a state file. Each
scenario makes its own origin and clone, so no scenario sees another's
branches.

Each file opens with a call-out that names its subject. The implementation
suite runs every `.lisp` file at the top of this directory on the rig (`make
smoke-impl`), so a new file joins the pass with no list to edit. It owes the
ledger a row for its residue ([test-cost](../../docs/test-cost.md)). Each file
spawns the `elle` beside the executable that runs it, so a rig tests the
`elle` of its own build. The commit hook's tests put that binary first on
`PATH`, because the hook runs the `elle` it finds there.

Each file splices the runner's [harness](../runner/lib/harness.lisp) with
`include-file` ([include](../../docs/include.md)). It starts the binary with an
argv, an environment, a working directory and a standard input, and answers
the exit code and both streams. A start that may never end names a deadline,
and the harness kills it there and answers a nil exit code. Every scenario writes under one scratch
directory, so a run leaves nothing behind.

Run one file by hand on the release rig:

```sh
./target/release/elle-rig tests/cli/argv.lisp
```
