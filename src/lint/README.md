# Lint

<!-- audited: 2026-12-01 -->

The linter's diagnostic type, its codes, its rules, and the `elle lint`
command.

[The cookbook](../../docs/cookbook/lint-rules.md) owns the table of codes, how
a lint run proceeds, and how to add a rule. [The HIR linter](../hir/lint.rs)
walks the tree and calls each rule.

## The rules

A rule reads facts analysis already holds and pushes a `Diagnostic`, raised
through `Diagnostic::warn` or `Diagnostic::hint` with its `LintCode`, so a code
and its rule name cannot drift apart.

| Rule function | Code |
|---------------|------|
| `check_call_arity` | `W002` |
| `check_mutable_never_assigned` | `W003` |
| `check_unused_binding` | `W004` |
| `check_non_tail_self_recursion` | `W005` |
| `check_fiber_body` | `I001`, `I002` |
| `check_argument_placed_twice` | `W006` |

`W003`, `W004` and `W005` share one exemption through `reportable_name`: a
synthetic binding, a primitive's binding, a binding a macro template
introduced, or a name that starts with `_`.

The expander calls `check_argument_placed_twice` on each expansion, and the
`HirLinter` calls the others ([macros.md](../../docs/macros.md)). Each copy of
an argument a macro places twice raises the same finding of every other rule
at the same place, and the linter keeps one diagnostic for each rule, message
and location.

A macro may also place one name the caller wrote at two binding positions, as
`if-let` binds each name around its then form and again around its else form.
Each copy is a binding of its own, and each records the span of the name it
binds. `W004` reads the copies of one name as one binding: a read of any copy
is a read of the name, so it reports only a name that no copy reads.

## The command

`elle lint PATH…` analyzes each file on a fresh `Runtime` and prints every
diagnostic at or above `--level`: `error`, `warning` or `info`. The default is
`LintConfig::default()`'s, `info`, and `--help` prints it from there.

A file argument is linted whatever its name. A directory argument lints every
`.lisp` file below it, in sorted path order, and skips a subdirectory whose
name starts with `.`. The linter reads s-expressions only, so `.lisp` is the
one extension it takes from a directory. The arguments are linted in the order
given, so two runs over the same tree print the same output.

`--format text`, the default, prints each diagnostic as a line, the message
under it, and the suggestions under that, and prints nothing when it has no
diagnostic to show:

```text
src/a.lisp:4:2 error: undefined-variable
  message: undefined variable: g
```

The path is the one the command was given or found in a directory, never the
location's own file. `--format json` prints one object whose `diagnostics`
array holds each diagnostic with its `file`, `severity`, `code`, `rule`,
`message`, `line`, `column` and `suggestions`.

The exit status counts only the diagnostics at or above `--level`. The command
exits 1 on an error diagnostic, 2 on warnings alone, and 0 otherwise. It also
exits 1, with the reason on stderr, when:

- no path is given;
- a path names nothing;
- a file cannot be read, or a directory cannot be listed;
- an option is unknown, or `--format` or `--level` has no value or an unknown
  one.
