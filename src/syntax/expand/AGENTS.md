# syntax/expand

<!-- audited: 2026-11-28 -->

Hygienic macro expansion: macro definition, macro calls, quasiquote, and introspection.

## Responsibility

- Expand macros with hygiene (scope sets prevent accidental capture)
- Handle `defmacro` definitions
- Expand `syntax-case` into pattern-matching code
- Expand quasiquote to runtime list construction
- Provide `macro?` and `expand-macro` introspection
- Handle `begin-for-syntax` compile-time definitions
- Splice `include-file` into the form that holds it
  ([docs/include.md](../../../docs/include.md))
- Load the standard prelude macros

Does NOT:
- Parse source (that's `reader`)
- Resolve bindings (that's `hir/analyze`)
- Generate code (that's `lir`)
- Execute code (that's `vm`)

## Key types

| Type | Purpose |
|------|---------|
| `Expander` | Main struct that expands macros |
| `MacroDef` | Macro definition: name, parameters, template, transformer cell ([macrodef.rs](macrodef.rs)) |
| `MacroParams` | The required, `&opt` and `&` rest parameter names, each set by a builder step of its own |
| `TransformerCell` | The compiled transformer of one definition, shared by every clone of it |

## Data flow

```
Syntax (from reader)
    │
    ▼
Expander
    ├─► load prelude macros (when, unless, try, protect, defer, with, etc.)
    ├─► check for macro calls
    ├─► compile the transformer once per definition via pipeline::eval_syntax()
    ├─► call the transformer on the arguments via VM::call_transformer()
    ├─► count each compound argument's copies in the result Value (W006)
    ├─► convert result Value back to Syntax via from_value()
    ├─► flip the expansion's intro scope on the result
    ├─► handle macro? (check registry, return true/false literal)
    ├─► handle expand-macro (expand quoted form, wrap in quote)
    ├─► splice an include: the file's forms, with the include's scopes, in its place
    └─► recurse on result (with depth limit of 200)
    │
    ▼
Syntax (expanded)
```

## Hygiene via scope sets

Each macro expansion creates a fresh `ScopeId`. Identifiers introduced by the macro carry this scope. Identifiers from the call site don't. The Analyzer uses scope-set subset matching to prevent accidental capture:

```lisp
(defmacro swap (a b)
  `(let [tmp ,a] (assign ,a ,b) (assign ,b tmp)))

(let [@tmp 10 @x 1 @y 2]
  (swap x y)
  tmp)  # still 10, not affected by the macro's tmp
```

The macro's `tmp` has the expansion scope. The outer `tmp` has the call-site scope. They don't match, so no capture.

## Macro argument wrapping

A call passes each argument to the transformer closure as a syntax object, an atom included, so every argument keeps its span and scope set across the call ([docs/macros/syntax.md](../../../docs/macros/syntax.md)). `from_value()` unwraps the syntax objects in the result back to `Syntax`, with their scopes.

## Quasiquote expansion

Quasiquote is expanded to code that constructs the result at runtime:

- `'x` → `(quote x)` (not expanded)
- `` `sym `` → a `SyntaxLiteral` node, which carries the template symbol with its scopes, while the expander compiles a transformer or a `begin-for-syntax` body; `(quote sym)` everywhere else
- `` `42 `` → `(quote 42)`: an atom is quoted
- `` `{:a ,x} `` → the code of `` `(struct :a ,x) ``: a struct, set or bytes template is the template of its call, as a quoted one is ([docs/syntax.md](../../../docs/syntax.md))
- `` `,x `` → `x` (unquote — evaluate)
- `` `(a ,;xs) `` → `(list a ;xs)`: the call's splice spreads a list, an array or an `@array`. In a transformer or `begin-for-syntax` body the spread value is `(let [spread xs] (if (%eq (type-of spread) :syntax) (syntax/children spread) spread))`, so a syntax argument spreads its children
- `` `[a ,b] `` → `(array a b)`, and `` `@[a ,b] `` → `(@array a b)`, with a splice for each `,;`
- Nested quasiquotes increase depth; nested unquotes decrease depth, and an inner level stays a `quasiquote`, `unquote` or `unquote-splicing` form in the value
- `` `'(a ,x) `` → `(list 'quote (list 'a x))`: a quote keeps the depth, so the holes inside it evaluate

The reader and `from_value` build a quoting node for its list spelling as well
([docs/impl/syntax.md](../../../docs/impl/syntax.md)), so every arm here
matches a node, never a list.

`quasiquote_to_code()` does the conversion, in [quasiquote.rs](quasiquote.rs).

## Introspection

Two compile-time introspection forms:

- **`(macro? name)`** — Check if `name` is a registered macro. Returns a literal `true` or `false` (not evaluated at runtime).
- **`(expand-macro form)`** — Expand a quoted form using the current macro registry. Returns the expanded form wrapped in `quote`. Any other argument is an error that names `expand-macro`.

Both are handled by the Expander during expansion, not as runtime primitives.

## Expander dispatch

Special forms recognized before macro calls:

- **`defmacro` / `define-macro`** — Define a macro. Stored in the macro registry.
- **`macro?`** — Check if a name is a registered macro. Returns a literal boolean.
- **`expand-macro`** — Expand a quoted form. Returns the expanded form wrapped in quote.
- **`begin-for-syntax`** — Compile-time definitions. Evaluates `(def <symbol> <expr>)` forms via `eval_syntax` and stores the resulting values in `Expander.compile_time_env`. Returns nil. Processed in [compiletime.rs](compiletime.rs). Only plain-symbol `def` forms are supported; all others are rejected at expansion time.
- **`syntax-case`** — Pattern matching on syntax objects. Recognized before macro calls. Generates a chain of `let`/`if` forms using the syntax predicates. The scrutinee is bound to a gensym at the outermost level. No `eval_syntax` calls — pure code generation. Implemented in [syntaxcase.rs](syntaxcase.rs).
- **`match`** — Expand the value, each guard and each body, and leave each pattern as written, so a list pattern headed by a macro's name binds that name ([docs/match.md](../../../docs/match.md)). Implemented in [matching.rs](matching.rs).
- **`include-file`** — Read the file the form names, and splice its forms into the sequence that holds the include, each form stamped with the scopes of the include's head. A macro whose expansion is an include splices where the call stood. A position that holds one form, such as the root of `expand`, takes the forms inside a `begin`. The chain of files being included is what the cycle check reads.

## Expander struct

The `Expander` maintains:

- `macros: HashMap<String, MacroDef>` — Registered macro definitions
- `compile_time_env: HashMap<String, Value>` — Values defined in `begin-for-syntax` blocks. Always starts empty: the custom `Clone` impl resets it, and so does `begin_unit`. Visible to macro bodies compiled via `eval_syntax` through `Analyzer::bind_compile_time_env`.
- `core_env: HashMap<String, Value>` — core.lisp's exports, which macro bodies resolve. A clone keeps it.
- `eval_meta: Rc<PrimitiveMeta>` — The primitives and stdlib exports that macro bodies compile against.
- `unit: Unit` — The unit under expansion: its tag, the count of scopes it has minted, and the count of names `gensym` has answered. `begin_unit` sets the tag and starts both counts at zero. A transformer call and a `begin-for-syntax` body lend the tag and the gensym count to the VM, where `gensym` reads them while the expansion runs. A transformer's compile runs in a unit of its own, and the caller's unit resumes after it ([docs/impl/syntax.md](../../../docs/impl/syntax.md))
- `includes` — The chain of files being included, which the cycle check reads. `begin_unit` empties it.
- `expansion_depth: usize` — Current recursion depth (bounded at 200)
- `findings` — The `W006` warnings the expansions found, which `take_findings` hands over. A clone starts with none. `check_argument_placed_twice` ([placed.rs](../../lint/rules/placed.rs)) counts an argument's copies by the identity of the value the transformer received, because a form one macro builds for another carries the outer call's span

## Prelude macros

[src/prelude.lisp](../../prelude.lisp) defines the everyday forms as ordinary macros, and [docs/macros.md](../../../docs/macros.md) lists them. `Expander::load_prelude()` ([prelude.rs](prelude.rs)) loads them before user code expands.

## Syntax objects in the Value system

`SyntaxKind::SyntaxLiteral(SynRef)` is an internal-only variant that carries a hygiene-bearing template symbol as plain compile-time data. Quasiquote creates it in a transformer or `begin-for-syntax` body, so a template symbol's scope set survives the Value round-trip during macro expansion; the Analyzer materializes it as an ordinary allocation per execution via `ConstTemplate::SyntaxSymbol`.

## Arenas

The expander holds two. `arena` is the working arena of the unit under expansion, which the pipeline sets per unit. `templates` is the instance's process-root arena, where `handle_defmacro` copies a macro template so it outlives the unit that defined it. `map_scope_recursive` COPIES, because subtrees are shared by pointer: a walk that wrote through the source would stamp trees the caller still holds. [The syntax tree](../../../docs/impl/syntax.md) owns where a node lives.

## Hygiene escape hatch: `syntax/<-datum`

`(syntax/<-datum context datum)` creates a syntax object with the context's scope set and `scope_exempt: true`. Neither the intro-scope stamp on the arguments nor the flip on the result touches it, so the datum resolves at the call site. Used for anaphoric macros:

```lisp
(defmacro aif (test then else)
  `(let [,(syntax/<-datum test 'it) ,test]
     (if ,(syntax/<-datum test 'it) ,then ,else)))
```

`(syntax/->datum stx)` strips scope information, returning the plain value.

## Invariants

1. **Scope walks skip exempt nodes.** `add_scope_recursive()` stamps a scope on a tree. `flip_scope_recursive()` adds the intro scope where a node lacks it and removes it where a node has it. Both skip a node with `scope_exempt: true`, which `syntax/<-datum` sets. Two identifiers match only if their scope sets are compatible.

2. **Quote forms are not expanded.** `'x` and `(quote x)` both remain `Quote(Symbol("x"))`. The analyzer handles quote specially.

3. **Quasiquote/unquote must be expanded.** If analysis sees raw `Quasiquote`, `Unquote`, or `UnquoteSplicing`, expansion failed.

4. **Macro arity is checked.** Wrong argument count → error, not silent misbehavior.

5. **macro? and expand-macro are compile-time.** Both are handled by the Expander during expansion, not as runtime primitives. `macro?` checks the macro registry and returns a literal `true` or `false`. `expand-macro` expands a quoted form and wraps the result in quote.

6. **Macro bodies are VM-evaluated.** The first expansion of a definition compiles `(fn (params...) template)` via `pipeline::eval_syntax()`. Every expansion calls that closure on the VM, and `from_value()` converts the result back to Syntax.

7. **A transformer cell owns its transformer's region.**
    A definition's `TransformerCell` holds the compiled closure after the first
    expansion, with one reference to the region it lives in and the heap it
    was compiled on. Every clone of the definition shares the cell, so the
    first compile that expands the macro fills it and every later compile
    reuses it. The last clone to drop releases the reference on that heap.
    A definition that a redefinition replaces therefore frees its transformer
    when it drops, and so does one that only a per-compile clone or the VM's
    `eval` expander held. Teardown empties the instance's cells
    (`release_cached_transformers`) and drops the `eval` expanders before the
    sweep, so no transformer is left as residue.

    An expansion fills the cell of the definition it looked up. A `defmacro`
    of the same name that runs while the transformer compiles defines a new
    macro, with an empty cell of its own.

8. **Qualified symbols pass through expansion unchanged.** `module:name` is recognized by the lexer as a single token. The Expander does not transform it. The Analyzer desugars it to nested `get` calls.

9. **Expansion depth is bounded.** Max 200 levels to prevent infinite expansion. If exceeded, compilation fails with "macro expansion depth exceeded" error.

10. **`compile_time_env` belongs to one unit.** A clone starts with it empty, and `begin_unit` empties it. So a compile-time definition reaches no other compile: not one that clones the instance's expander, and not a later datum the VM's cached `eval` expander begins. See the manual `Clone` impl and `begin_unit` in [mod.rs](mod.rs).

11. **`syntax-case` is pure code generation, not expansion-time evaluation.** The scrutinee expression is not evaluated at expansion time (it may be a macro parameter with no value). Instead, `syntax-case` generates a chain of `let`/`if` forms that perform pattern matching at runtime using the syntax predicates. The generated code runs when the macro transformer closure executes inside the VM.

## When to modify

- **Adding a new prelude macro**: Add to [prelude.lisp](../../prelude.lisp), not here
- **Changing macro expansion algorithm**: Update `expand_into()` in [mod.rs](mod.rs)
- **Changing quasiquote semantics**: Update [quasiquote.rs](quasiquote.rs)
- **Adding introspection forms**: Update [introspection.rs](introspection.rs)

## Common pitfalls

- **Breaking hygiene**: When creating synthetic identifiers, make sure that they carry the correct scope set
- **Forgetting to expand recursively**: After macro expansion, the result must be recursively expanded (with depth limit)
- **Not preserving scope sets**: An argument crosses the transformer call as a syntax object, which must keep its scope set through the Value round-trip
- **Conflating `quote` and `SyntaxLiteral`**: a template atom is quoted; a template symbol in a transformer body is a `SyntaxLiteral`, which keeps its scopes
