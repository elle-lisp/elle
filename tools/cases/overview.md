# The case runner

<!-- audited: 2026-12-02 -->

Runs a leek test file case by case: each assertion prints PASS or FAIL, and a time limit stops a run that loops.

A test file stops at its first failed assertion, so one run of it shows one
failed case. A fault planted in [leek](../../src/leek/overview.md) has to fail
each case that its test's header names. This tool shows every case of one run.

| File | What it holds |
|------|---------------|
| [cases.lisp](cases.lisp) | The child that runs a test file, and the answer of a run |
| [child.lisp](child.lisp) | The program the child runs: the test file and its helper modules, read as syntax |
| [main.lisp](main.lisp) | The program `make leek-cases` runs |

[cases.lisp](../../tests/lang/cases.lisp) holds the tests.

## Running

```sh
make leek-cases FILE=tests/lang/leek-kinds.lisp
make leek-cases FILE=tests/lang/leek-kinds.lisp LIMIT=10
```

The target builds the release `elle`, and runs [main.lisp](main.lisp) on it
with the file and the limit. `LIMIT` is the number of seconds a run may take,
and it is 60 where the command names none. A run that names no file prints the
usage on its standard error, and exits 2.

## What it prints

| Line | For an assertion whose condition |
|------|----------------------------------|
| `PASS message` | is neither nil nor false |
| `FAIL message` | is nil or false, or raises an error |

The lines stand in the order the file runs its assertions, among the lines the
file prints itself. The tool exits 0 where the file runs to its end and every
case passes, and 1 otherwise.

## The child

The tool runs the test file in a child: the `elle` that runs the tool, on
[child.lisp](child.lisp). The child joins no text and writes no file. It reads
the test file with `compile/read-forms`, under the epoch the file declares. It
compiles the forms with `compile/whole-module-syntax` under the file's path,
so an import resolves from the file's directory, and an error names the
file's own line.

Before it compiles them, the child rewrites each `(assert c m)` in the forms
as a form that prints the case's line and raises nothing. A quoted form stays
data.

## Helper modules

A test file imports its helpers as modules ([modules](../../docs/modules.md)).
The child answers each import through a loader of its own. A module under the
test file's directory, or under the directory of leek's helpers, loads from
its syntax. The child reads that syntax under the module's own epoch and
rewrites its assertions as above. So an assertion inside a helper prints a
line too. Any other import loads as `import/load` loads it.

A file that `include-file` splices in compiles as written, so its assertions
raise.

The child wraps the value of leek's helpers module,
[helpers.lisp](../../tests/lang/leek/helpers.lisp), so that each call of it
answers these stand-ins:

| Name | Its stand-in |
|------|--------------|
| `leek` | answers `{:result [:raised e] :verdicts [] :err e}` where leek raises the error `e` |
| `refusal-of` | answers the `:err` of the answer its thunk gives, or `{:error :none}` |

So a leek error fails each case that reads its run, and the cases after it
still run. The helpers' own functions, such as `stop-of`, call leek itself.

## What ends a run early

A form outside an assertion that raises an error ends the child. The tool then
prints the child's standard error after the cases.

A planted fault can make leek loop in host code, where `:fuel` counts nothing.
The tool kills a child that runs past the limit. It prints the cases the child
finished, and names the limit on its standard error.
