# Adding a New Lint Rule

<!-- audited: 2026-12-01 -->

Linting operates on HIR trees. Rules live in [src/lint/rules.rs](../../src/lint/rules.rs); the
tree walker lives in [src/hir/lint.rs](../../src/hir/lint.rs).

### Files to modify (in order)

1. **[src/lint/diagnostics.rs](../../src/lint/diagnostics.rs)** — Claim a code: add a `LintCode` const and
   list it in `WARNINGS`, or in `HINTS` for a hint.

2. **[src/lint/rules.rs](../../src/lint/rules.rs)** — Implement the rule function.

3. **[src/hir/lint.rs](../../src/hir/lint.rs)** — Call the rule from the appropriate `HirKind`
   arm in `HirLinter::check()`.

4. **This file** — Add the code to the table below.

### Step by step

**Step 1: [src/lint/diagnostics.rs](../../src/lint/diagnostics.rs)** — Claim a code. The const binds the
code to the rule name, and `WARNINGS` is what the table below is checked
against:

```rust
pub const MY_RULE: LintCode = LintCode::new("W007", "my-rule-name");

pub const WARNINGS: &[LintCode] = &[
    ARITY_MISMATCH,
    MUTABLE_BINDING_NEVER_ASSIGNED,
    UNUSED_BINDING,
    NON_TAIL_SELF_RECURSION,
    ARGUMENT_PLACED_TWICE,
    MY_RULE,
];
```

**Step 2: [src/lint/rules.rs](../../src/lint/rules.rs)** — Write the rule. Rules take context and
push `Diagnostic`s:

```rust
use super::diagnostics::{Diagnostic, MY_RULE};
use crate::reader::SourceLoc;

pub(crate) fn check_my_rule(
    context_data: &str,
    location: &Option<SourceLoc>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if /* violation detected */ {
        let mut diag = Diagnostic::warn(
            MY_RULE,
            "description of the issue",
            location.clone(),
        );
        diag.suggestions.push("how to fix it".to_string());
        diagnostics.push(diag);
    }
}
```

**Step 3: [src/hir/lint.rs](../../src/hir/lint.rs)** — Call the rule from the tree walker. A rule
about a binding goes in `check_binding_site`, which `Let`, `Letrec`, and
`Define` all route through; a rule about any other form goes in that form's
`HirKind` arm in `check()`:

```rust
fn check_binding_site(
    &mut self,
    binding: crate::hir::Binding,
    init: &Hir,
    loc: &Option<SourceLoc>,
    symbols: &SymbolTable,
    arena: &BindingArena,
) {
    // Call your rule here:
    if let Some(sym_name) = symbols.name(arena.get(binding).name) {
        rules::check_my_rule(sym_name, loc, &mut self.diagnostics);
    }
    // ...existing rules and the descent into `init`
}
```

Loop, match, and pattern bindings never reach `check_binding_site`, so a
rule placed there does not see them.

### Key types

| Type | Location | Purpose |
|------|----------|---------|
| `Diagnostic` | [src/lint/diagnostics.rs](../../src/lint/diagnostics.rs) | Finding with severity, code, message, location |
| `LintCode` | [src/lint/diagnostics.rs](../../src/lint/diagnostics.rs) | A code and the rule name it travels with |
| `Severity` | [src/lint/diagnostics.rs](../../src/lint/diagnostics.rs) | `Info`, `Warning`, `Error` |
| `HirLinter` | [src/hir/lint.rs](../../src/hir/lint.rs) | Tree walker that calls rules |
| `Linter` | [src/lint/cli.rs](../../src/lint/cli.rs) | CLI wrapper that runs `HirLinter` |

### Diagnostic codes

The linter raises these warnings:

| Code | Rule | Fires on |
|------|------|----------|
| `W002` | `arity-mismatch` | A call to a built-in with the wrong argument count. |
| `W003` | `mutable-binding-never-assigned` | A `var`/`@` binding that no `assign` targets. |
| `W004` | `unused-binding` | A `def`/`let`/`letrec` binding with zero uses, counting every copy a macro made of one name. |
| `W005` | `non-tail-self-recursion` | A function whose self-call is not in tail position. |
| `W006` | `argument-placed-twice` | A compound macro argument that one expansion holds at two positions outside a quote. |

`W006` is the one warning the expander raises. Only the expander sees a macro's
arguments beside the syntax the macro returns, and the HIR keeps neither
([macros.md](../macros.md)).

The linter also gives these hints, at severity `info`. A hint says what a
program does that a reader may not see at once; nothing in it is a fault.
A rule raises one with `Diagnostic::hint`, as a warning rule uses
`Diagnostic::warn`:

| Code | Rule | Fires on |
|------|------|----------|
| `I001` | `denied-fiber-call` | A literal `fiber/new` body that may raise a bit its literal `:deny` set withholds. |
| `I002` | `fiber-signal-passes` | A literal `fiber/new` body that may raise a bit its literal mask does not name. |

Both read the body's inferred signal against the call's literal mask and
`:deny` set ([capabilities](../signals/capabilities.md)). A body that is not a
function literal, and a mask or `:deny` set computed at run time, give neither:

```lisp
(defn codes [src]
  (seq->set (map (fn [d] (get d :code))
                 (compile/diagnostics (compile/analyze src)))))

(def sandbox
  "(fiber/new (fn [] (path/cwd)) |:error| :deny |:fs|)")
(assert (= |"I001" "I002"| (codes sandbox))
        ":fs is denied, and the mask does not catch its denial")
(assert (empty? (codes "(fiber/new (fn [] (path/cwd)) |:fs :error|)"))
        "a mask that names every bit the body raises gives no hint")
(assert (empty? (codes "(fn [body] (fiber/new body |:error| :deny |:fs|))"))
        "a body the compiler cannot see gives no hint")
```

`diagnostics::WARNINGS` and `diagnostics::HINTS` ([src/lint/diagnostics.rs](../../src/lint/diagnostics.rs))
are the sources of these two tables, and a test in
[src/lint/diagnostics/tests.rs](../../src/lint/diagnostics/tests.rs) compares each with its table. A rule that
lands without its row here fails that test.

`W004` reads the def-use chains [src/hir/defuse.rs](../../src/hir/defuse.rs) builds, and the
span of the name each binding records (`BindingInner::site`). `W005` reads the
`is_tail` flag [src/hir/tailcall.rs](../../src/hir/tailcall.rs) sets. Neither rule tracks its own
state.

These are the analysis failures, which are not rules — no linter pass raises
them:

| Code | Rule | Fires on |
|------|------|----------|
| `E000` | `analysis-error` | Any analysis failure with no code of its own. |
| `E001` | `undefined-variable` | A name nothing in scope binds. |
| `E002` | `signal-mismatch` | A call whose signal the context does not allow. |
| `E003` | `unterminated-form` | A form the reader reached end of input inside. |
| `E004` | `compile-error` | A failure raised by a compiler pass. |
| `E005` | `syntax-error` | Source the reader could not parse. |
| `E006` | `misplaced-def` | A `def` or `var` that does not stand directly in a body. |
| `E007` | `read-before-initialization` | A direct read of a binding whose initializer is still running. |
| `E008` | `mixed-mutability` | A `def` of a name that another `def` in its scope binds with the other mutability. |

`LintCode::for_error_kind` ([src/lint/diagnostics.rs](../../src/lint/diagnostics.rs)) maps an `ErrorKind` to
one of these, and the lint CLI, `compile/diagnostics`, and the LSP all read it
— so one failure reports one code whichever surface a consumer asks. The same
test holds this table and `diagnostics::ERRORS` in step.

`W001` is unclaimed and no rule raises it, so the table has no row for it.
Use `W007+` for new warnings, `E009+` for a new error, and `I003+` for a new
hint.

### How linting runs

1. `Linter::lint_str()` (in [src/lint/cli.rs](../../src/lint/cli.rs)) calls `analyze_file()` to
   get the file's HIR and the errors the analysis collected. Each error becomes
   a diagnostic under the code `LintCode::for_error_kind` gives it.
2. It calls `lint::lint_analysis` ([src/lint/mod.rs](../../src/lint/mod.rs)), which creates a
   `HirLinter` and calls `hir_linter.lint(&analysis.hir, symbols, &analysis.arena)`.
3. `HirLinter::check()` recursively walks the HIR tree, calling rule
   functions that push `Diagnostic`s.
4. The LSP ([src/lsp/state.rs](../../src/lsp/state.rs)) calls the same `lint_analysis` for
   real-time diagnostics.

The expander's `W006` findings travel with the analysis, and `lint_analysis`
reports them beside the `HirLinter`'s.

---

## See also

- [Cookbook index](index.md)
