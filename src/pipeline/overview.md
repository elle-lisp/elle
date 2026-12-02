# Pipeline

<!-- audited: 2026-12-01 -->

The compilation entry points, from source text to bytecode, LIR, HIR or a value, and the compile context they share.

## Responsibility

- Run the stages in order for each entry point: read, strip declarations,
  migrate, expand, analyze, regularize, infer regions, lower, emit, and run
  when the entry point asks.
- Own `CompileCtx`, the compile context of one instance.
- Boot the compile context: compile [core.lisp](../core.lisp) and load
  [prelude.lisp](../prelude.lisp), or install both from a boot image
  ([booting from an image](../../docs/impl/image/boot.md)).

Does NOT:
- Read source (that's `reader`)
- Expand macros (that's `syntax`)
- Resolve bindings or transform HIR (that's `hir`)
- Lower HIR or emit bytecode (that's `lir`)
- Execute bytecode (that's `vm`)

[The HIR overview](../hir/overview.md) owns the passes `regularize` runs, the
shape of a file's letrec, and how primitives are bound.
[docs/pipeline.md](../../docs/pipeline.md) owns why each entry point expands
on the VM it does, the REPL layer, and how a unit's signals settle.
[Grafting a call](../../docs/impl/graft.md) owns the graft and the fold.

## Files

| File | Holds |
|------|-------|
| [mod.rs](mod.rs) | `AnalyzeResult`, `refuse_collected`, and the re-exports |
| [compile.rs](compile.rs) | The bytecode and FHIR entry points, and the lowering they share |
| [compile/frontend.rs](compile/frontend.rs) | The file front end: source text or forms to regularized HIR |
| [compile/lir.rs](compile/lir.rs) | `compile_file_to_lir` and `compile_file_to_lir_with_prelude`: a file to frozen LIR |
| [compile/include.rs](compile/include.rs) | `include-file`: the join of its path, the chain of files being included, and `splice_includes` |
| [compile/transforms.rs](compile/transforms.rs) | The two test-runner transforms, and the entry points over them |
| [analyze.rs](analyze.rs) | `analyze` and `analyze_file` |
| [eval.rs](eval.rs) | `eval`, `eval_all`, `eval_file` and `eval_syntax` |
| [cache.rs](cache.rs) | `CompileCtx` |
| [cache/boot.rs](cache/boot.rs) | `CompileCtx::from_boot_image`: a compile context out of a hydrated boot image |
| [cache/register.rs](cache/register.rs) | What a host, a REPL line and the standard library register into a `CompileCtx` |
| [cache/repl.rs](cache/repl.rs) | The REPL layer: the macros and definitions earlier REPL lines made |
| [bootstrap.rs](bootstrap.rs) | The core.lisp compile, `install_core_exports`, and `BootExports` |
| [sources.rs](sources.rs) | The three boot sources, embedded at build time |
| [directives.rs](directives.rs) | The `elle/version` and `elle/migration` declarations ([versioning](../../docs/versioning.md)) |

## Interface

Unless the table says otherwise, an entry point takes
`(source, symbols, cctx, source_name)` and returns `LResult<_>`. A compile
that fails answers its first error with the error's kind and location
([errors](../error/overview.md)). A run that fails answers an
`ExecutionError` that holds the VM's report. The
`analyze` and `eval` families also take the caller's `vm`, between `symbols`
and `cctx`. `analyze`, `analyze_file` and `eval` expand on that VM, and refuse
one whose heap is not the compile context's
([docs/pipeline.md](../../docs/pipeline.md)). `eval_file` and `eval_all` only
run the bytecode on it.

| Function | Answers | Purpose |
|----------|---------|---------|
| `compile` | `CodeUnit` | One form: read, expand, analyze, regularize, lower, emit |
| `compile_file` | `CodeUnit` | A file as one letrec, through the file front end. Sets the entry's signal |
| `compile_file_repl` | `(CodeUnit, Expander)` | `compile_file` over the REPL layer, and the expander, so the REPL keeps the macros a line defines |
| `compile_file_to_lir` | `FrozenModule` | A file to frozen LIR, for the dumps and `compile/lir` |
| `compile_file_to_lir_with_prelude(prelude, …)` | `FrozenModule` | A `Prelude`'s forms, then the file's, to frozen LIR as one letrec, for the WASM backend. Each text reads under its own lexicon and migrates from its own epoch |
| `compile_file_to_fhir` | `(Hir, BindingArena)` | A file to regularized HIR, for `--dump=fhir` |
| `compile_barrier_module` | `CodeUnit` | The test runner's per-form mode: the `def` and `var` forms run as the module runs, and each expression becomes an indexed thunk ([the test runner](../../docs/test-runner.md)) |
| `compile_whole_module` | `CodeUnit` | The test runner's whole-file mode: one thunk runs every form in source order |
| `compile_whole_module_forms(syntaxes, …)` | `CodeUnit` | `compile_whole_module` over forms that another VM read |
| `splice_includes(source, source_name, cctx)` | `String` | The source text with each top-level `include-file` inlined, for the WASM backend |
| `analyze` | `AnalyzeResult` | One form to HIR, with tail calls marked. No regularize, no bytecode |
| `analyze_file` | `AnalyzeResult` | A file as one letrec to HIR, with tail calls marked. No regularize, no bytecode |
| `eval` | `Value` | One form, compiled and run on the caller's VM |
| `eval_file` | `Value` | `compile_file`, then `vm.execute` |
| `eval_all` | `Value` | `compile_file`, then `vm.execute_scheduled`, which runs the program inside `ev/run` as the binary does |
| `eval_syntax(syntax, expander, symbols, vm)` | `Value` | Compile and run a macro transformer or a `begin-for-syntax` value, with the caller's expander |
| `install_core_exports(exports_val, symbols, meta, expander)` | — | Put core.lisp's exports into the expander's `core_env` and into the compile metadata. Both boots end here |

| Type | Purpose |
|------|---------|
| `CodeUnit` | The entry's code object, and one counted reference to the code region every payload of the unit lives in ([template.md](../../docs/impl/region/template.md)) |
| `AnalyzeResult` | `hir`, its `arena`, the non-fatal `errors` the analyzer collected, and five facts the HIR does not keep: `lambda_decls`, each lambda's declared ceiling and the bits its body raises by itself, `top_direct`, the bits the code outside every lambda raises by itself, `fixed`, the signal of each binding the analysis started with, `written`, the nodes built for the symbols the source spells, and `expansion`, the findings the expander raised. A signal solver reads the first three ([the solver](../../docs/impl/solver.md)), `compile/analyze` reads `fixed` and `written`, and `lint::lint_analysis` reads `expansion` |
| `CompileCtx` | The compile context of one instance ([cache.rs](cache.rs)) |
| `Layer` | Which layer a compile sees: `Instance`, or `Repl`, which adds the REPL layer |
| `BootExports` | The core and stdlib export structs a boot leaves, which a boot image carries as its roots |
| `Prelude` | A text that compiles ahead of a file, and its name: the WASM backend's stdlib |
| `directives::SemverMeta` | The version and the migration majors that `extract_semver_directives` removed from a file |
| `sources::{CORE, PRELUDE, STDLIB}` | [core.lisp](../core.lisp), [prelude.lisp](../prelude.lisp) and [stdlib.lisp](../stdlib.lisp), as text |

### The compile context

`CompileCtx` holds the macro VM, the expander, the compile metadata, the REPL
layer, the capabilities the fiber a compile runs for withholds, the boot
exports, and the graft policy. Its methods fall into six groups:

- **Build**: `new`, `new_with_heap` (the macro VM shares the instance heap),
  `for_vm` (the macro VM shares the given VM's heap), and `from_boot_image`
  (crate-internal). Each takes the instance's symbol table, and the boot
  records in it every name that core.lisp and the prelude spell.
- **Configure**: `set_graft` sets whether the units compiled from then on
  graft their calls, and the crate-internal `graft` reads it. The owning
  `Runtime` calls `set_graft` after its boot, so the boot's own units always
  graft ([grafting a call](../../docs/impl/graft.md)). A test outside the
  crate calls it to keep a call a call. `on_behalf_of` runs a compile with
  the capabilities a fiber withholds, and `withheld` reads them. The
  crate-internal `set_unicode_generation` selects the Unicode generation
  before any compile runs, and `unicode_generation` reads it.
- **Expand**: `with_macro_expansion` runs a closure on the macro VM, and
  `expander_and_meta` answers the clones alone. Both take the unit's syntax
  arena and its tag, and hand out clones of the expander and the compile
  metadata, the expander begun on the unit. `with_macro_expansion` also takes
  the `Layer`. `expander_and_meta` also takes the VM the clones will expand
  on, and refuses one whose heap is not the context's.
- **Register**: `register_host_binding` and `register_primitive` reach every
  compile in the instance. `register_stdlib_exports` installs the standard
  library's exports. `register_repl_binding` and `register_repl_macros` reach
  later REPL lines alone. The crate-internal `set_stdlib_exports` records the
  stdlib export struct, which a boot image carries as a root.
- **Look up**: `lookup_stdlib_value`, `global_function_ids`, `meta`,
  `primitive_meta`, `core_env`, `heap_ptr`, and the crate-internal `macros`
  and `boot_exports`.
- **Tear down**: `release` drops the references the cached macro transformers
  hold, the REPL layer's among them.

## Data flow

This is the path of `compile_file`. The test-runner modes and
`compile_file_to_fhir` share it through the file front end.

```text
source text
    │  read_syntax_all_for (only the fenced code of a .md file)
    │  check_lexicon_agreement
    │  UnitTag::of: the unit's tag, from its name and its forms as read
    ▼
top-level forms
    │  extract_epoch, extract_semver_directives, migrate_forms
    ▼
current-epoch forms
    │  with_macro_expansion: stamp the file scope unless the name starts
    │  with <, then expand, splicing each include where it stands
    ▼
expanded forms
    │  the test-runner transform, in those two modes only
    │  classify_form: Def, Var, Signal or Expr
    ▼
Analyzer: bind_primitives, core_env, analyze_file
    │  the first collected error ends the compile, as that LError
    ▼
HIR: one Letrec
    │  hir::regularize, in this order:
    │    prune dead (type-of x) arms
    │    close every lambda into its fragment
    │    map fusion
    │    the graft
    │    dead-binding elimination
    │    tail marking
    │    functionalization
    │    the hoist of constants
    │    the scrutinee binding
    │    the ANF lift
    │    type inference, the fold, and the operand proofs
    ▼
regularized HIR + TypeInfo ─────► compile_file_to_fhir stops here
    │  analyze_regions_with
    ▼
Lowerer ─► FrozenModule, built in a working region the lowerer frees
    │
    ▼
Emitter ─► CodeUnit: each payload written into the unit's code region,
           with the entry signal
    │
    ▼
eval_file and eval_all run it on the caller's VM
```

[regularize.rs](../hir/regularize.rs) says why the passes run in that order.
The other entry points leave this path:

- `compile_file_to_lir` repeats the front end in
  [compile/lir.rs](compile/lir.rs). It stamps no file scope, and stops at LIR.
  `compile_file_to_lir_with_prelude` reads, checks, strips and migrates its
  prelude apart, as it does the file, and joins the forms after. The unit's
  tag comes from the file's forms alone.
- `analyze_file` reads with `read_syntax_all`, strips the declarations,
  migrates and expands. It checks no lexicon, stamps no file scope, and binds no
  `core_env`. It then analyzes the letrec and marks tail calls.
- `compile`, `analyze` and `eval` read one form with `read_syntax`, and skip
  the declarations and the epoch migration.
- `eval` and `eval_syntax` regularize the one form, as `compile` does, and
  lower it with its types.
- The core.lisp bootstrap expands with a bare expander that has no prelude
  macros, then regularizes, lowers and runs the result. Any failure there
  panics.

## Invariants

1. **Each instance owns one compile context, passed as a parameter.** The
   `RuntimeCore` owns it beside the VM and the symbol table. Two instances on
   one thread see neither the other's stdlib exports nor its REPL
   definitions. The context boots against the instance's table, so the table
   spells each macro the boot defines, and the macro displays by name.

2. **A call expands with clones.** `with_macro_expansion` and
   `expander_and_meta` clone the expander and the compile metadata, so a
   nested compile during expansion does not alias the compile context. The
   clone has begun the unit the compile expands. A macro that one compile
   defines reaches a later compile only through `register_repl_macros`, and
   only a REPL line, compiled through `compile_file_repl`, sees it.

3. **A unit reads and expands in its own syntax arena.** Each entry point
   except `eval_syntax` mints the arena and frees it on return, and nothing in
   the result points into it ([the syntax tree](../../docs/impl/syntax.md)).
   `eval_syntax` expands in the arena of the expander that calls it.

4. **Every name in the compile metadata is bound before analysis.** Each entry
   point calls `bind_primitives` with its compile metadata. For a user compile
   that holds the primitives, the core.lisp and stdlib exports, and the host
   bindings, and for a REPL line the REPL definitions too. `eval_syntax` binds
   the macro-body metadata instead, which holds the primitives and the stdlib
   exports.

5. **A file is one letrec.** Every file entry point classifies the expanded
   forms and analyzes them with `Analyzer::analyze_file`.

6. **Version and migration declarations leave before epoch migration.**
   `extract_semver_directives` validates and removes them, so an epoch rewrite
   never reaches inside one.

7. **Every lowering path regularizes.** The
   `TypeInfo` that `regularize` answers goes to the lowerer, which marks the
   operations whose operands inference proved integers.

8. **A compile never compiles another file.** The analyzer reads nothing from
   the file an `import` names. The loader compiles that file when the import
   runs ([modules](../../docs/modules.md)).

9. **A compile refuses an analysis that collected an error.** The analyzer
   collects an error it can recover from and goes on, leaving a poison node
   where the error stood ([the analyzer](../hir/analyze/overview.md)). Every
   entry point that lowers hands the collected errors to `refuse_collected`,
   which answers the first one with its kind and its location. Without it, the
   lowerer meets the poison node and reports an internal error that names no
   source. `analyze` and `analyze_file` answer the errors in `AnalyzeResult`
   instead.
