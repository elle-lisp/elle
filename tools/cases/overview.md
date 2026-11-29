# The case runner

<!-- audited: 2026-11-29 -->

Runs a leek test file case by case: each assertion prints PASS or FAIL, and a time limit stops a run that loops.

A test file stops at its first failed assertion, so one run of it shows one
failed case. A fault planted in [leek](../../src/leek/overview.md) has to fail
each case that its test's header names. This tool shows every case of one run.

| File | What it holds |
|------|---------------|
| [cases.lisp](cases.lisp) | The copy of a test file, the child that runs it, and the answer of a run |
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

## The copy

The tool runs a copy of the file in a child: the `elle` that runs the tool.
The child reads the copy from its standard input, so the tool writes no file.
The copy differs from the file in four ways:

| The file has | The copy has |
|--------------|--------------|
| `(assert c m)` | a form that prints the case's line, and raises nothing |
| `(include-file "p")` | the text of the file that `p` names, changed as this table says |
| `(import "./p")` or `(import "../p")` | an import of that file by its absolute path |
| an include of leek's helpers | the stand-ins below, after the helpers |

An include and a relative import each name a path from the directory of the
file that holds them, and the copy has no directory.

| Name | Its stand-in |
|------|--------------|
| `leek` | answers `{:result [:raised e] :verdicts [] :err e}` where leek raises the error `e` |
| `refusal-of` | answers the `:err` of the answer its thunk gives, or `{:error :none}` |

So a leek error fails each case that reads its run, and the cases after it
still run.

## What ends a run early

A form outside an assertion that raises an error ends the child. The tool then
prints the child's standard error after the cases.

A planted fault can make leek loop in host code, where `:fuel` counts nothing.
The tool kills a child that runs past the limit. It prints the cases the child
finished, and names the limit on its standard error.
