# syntax/expand

<!-- audited: 2026-12-30 -->

The expander: it turns each macro call into the form its transformer returns, with hygienic scopes, and lowers quasiquote to code.

[Macros](../../../docs/macros.md) holds macros as a program writes them: hygiene,
`syntax/<-datum`, `macro?`, `expand-macro`, `begin-for-syntax` and how a
form's head finds its macro. This file holds how the expander delivers them.

The expander expands macros with hygiene, registers `defmacro`, lowers
quasiquote, answers `macro?` and `expand-macro`, evaluates `begin-for-syntax`,
splices `include-file` ([include](../../../docs/include.md)) and loads the
prelude. It parses nothing, which is the reader's work. It resolves no
binding, which is `hir/analyze`'s, and it generates no code.

## A macro call

1. `(defmacro name (params) body)` builds a macro value
   ([the macro value](../../../docs/macros/values.md)), enters it in the
   table, and expands to nil.
2. The first expansion compiles `(fn params body)` through
   `pipeline::eval_syntax`, in a unit of its own, and fills the macro's
   transformer slot.
3. Every expansion checks the argument count against the compiled
   transformer's arity, then mints an intro scope and stamps it on each
   argument, which crosses as a syntax object
   ([syntax objects](../../../docs/macros/syntax.md)).
4. `VM::call_transformer` runs the closure in a closed allocation scope
   ([macro scope](../../../docs/impl/region/macroscope.md)).
   `check_argument_placed_twice` counts each argument's copies in the result
   (W006), and `Syntax::from_value` copies the result to owned `Syntax`.
5. The expander flips the intro scope on the result, and expands it again, at
   most 200 levels deep.

## Dispatch

`expand_into` in [mod.rs](mod.rs) recognizes these heads before it looks up a
macro:

| Head | Handled in | What happens |
|------|------------|--------------|
| `defmacro`, `define-macro` | [define.rs](define.rs) | Registers the definition, its parameter list as written, and refuses `&keys` and `&named` |
| `macro?`, `expand-macro` | [introspection.rs](introspection.rs) | Answers a literal boolean, or the quoted expansion |
| `begin-for-syntax` | [compiletime.rs](compiletime.rs) | Evaluates each `(def symbol expr)` into `compile_time_env`, and refuses any other form |
| `match` | [matching.rs](matching.rs) | Expands the value, each guard and each body, and leaves each pattern as written ([match](../../../docs/match.md)) |
| `let`, `letrec`, `def`, `var`, `fn` | [matching.rs](matching.rs) | Expands each value and the body, and leaves each binding pattern and parameter list ([destructuring](../../../docs/destructuring.md)) |
| `include-file` | [include.rs](include.rs) | Splices the file's forms where the include stood, each stamped with the scopes of the include's head |

A position that holds one form, such as the root of `expand`, takes an
include's forms inside a `begin`. A literal's elements expand in
[collections.rs](collections.rs), and `@"..."` becomes `(%thaw "...")`.

## The expander's state

| Field | Holds |
|-------|-------|
| `macros` | The macro values, by the `SymbolId` of each name |
| `compile_time_env` | The `begin-for-syntax` values, which `Analyzer::bind_compile_time_env` shows to a macro body |
| `core_env` | core.lisp's exports, which a macro body resolves |
| `eval_meta` | The primitives and stdlib exports a macro body compiles against |
| `unit` | The unit under expansion: its tag, its scope count and its `gensym` count ([syntax](../../../docs/impl/syntax.md)) |
| `includes` | The chain of files being included, which the cycle check reads |
| `in_transformer` | Whether the code being compiled runs at expansion and builds code |
| `findings` | The W006 warnings, which `take_findings` hands over |
| `macro_calls` | The macro each expanded call named, by the call's span, which `take_macro_calls` hands to the analyzer |

Every node a template builds carries the span of the call. So the analyzer finds
the macro the author wrote from the span of any form of its expansion. A macro
that expands to another macro's call shares its span, and the outer call keeps
the entry. A datum that `eval` compiles has no spans, so its calls leave none.

`Clone` resets `compile_time_env`, `includes`, `in_transformer`, `findings` and
`macro_calls`, and `begin_unit` empties the first two and the last. A
transformer's compile keeps a table of its own. So a compile-time
definition reaches no other compile, neither one that clones the instance's
expander nor a later datum the VM's cached `eval` expander begins. A
transformer call and a `begin-for-syntax` body lend the unit's tag and
`gensym` count to the VM while they run.

## Quasiquote

`quasiquote_to_code` in [quasiquote.rs](quasiquote.rs) turns a template into
the code that builds its value:

| Template | Code |
|----------|------|
| `` `,x `` | `x` |
| `` `(a ,...xs) `` | `(list a ...xs)`, and `[...]` and `@[...]` call `array` and `@array` |
| `` `42 `` | `(quote 42)` |
| `` `sym `` | A `SyntaxLiteral` while `in_transformer`, which keeps the symbol's scopes; `(quote sym)` elsewhere |
| `` `{:a ,x} `` | The code of `` `(struct :a ,x) ``: a struct, set or bytes template is the template of its call ([syntax](../../../docs/syntax.md)) |
| `` `'(a ,x) `` | `(list 'quote (list 'a x))`: a quote keeps the level |
| A nested quasiquote | One level deeper, and it stays a `quasiquote` form in the value |

While `in_transformer`, a splice's value is
`(let [spread xs] (if (%eq (type-of spread) :syntax) (syntax/children spread) spread))`,
so a syntax argument spreads its children. The reader and `from_value` build a
quoting node for the list spelling too, so every arm matches a node, never a
list. The analyzer materializes a `SyntaxLiteral` as one allocation per
execution, through `ConstTemplate::SyntaxSymbol`.

## Arenas

The expander holds one, `arena`: the working arena of the unit under
expansion, which the pipeline sets per unit. A bare expander starts on the
heap's root region, so a test that sets no arena allocates somewhere live.
`handle_defmacro` builds each macro in a region of its own, so the macro
outlives the unit that made it ([the macro value](../../../docs/macros/values.md)).
`map_scope_recursive` in [scope.rs](scope.rs) copies every node it touches,
because subtrees are shared by pointer: a walk that wrote through the source
would stamp trees the caller still holds.

## Invariants

1. Both scope walks skip a node with `scope_exempt`, which `syntax/<-datum`
   sets. `add_scope_recursive` stamps a scope, and `flip_scope_recursive` adds
   the intro scope where a node lacks it and removes it where a node has it.
2. A quote outside every template is not expanded, and the walks do not
   descend into it.
3. No `Quasiquote`, `Unquote` or `UnquoteSplicing` node leaves the expander.
   One that reaches the analyzer is an expansion that failed.
4. A wrong argument count is an error that names the macro.
5. A macro's transformer slot holds the compiled closure. Every clone of the
   expander shares the macro value, so the first compile to expand the macro
   fills the slot and every later compile reuses it. `MacroDef` is a counted
   handle on the macro's region. Teardown drops every handle the instance, its
   REPL layer and its `eval` expanders hold before the sweep
   (`CompileCtx::release`), so no macro and no transformer is left as residue.
6. An expansion fills the slot of the macro it looked up. A `defmacro` of the
   same name that runs while the transformer compiles builds a new macro with
   an empty slot.
7. The expander leaves a qualified symbol, `module:name`, as the lexer read
   it, and the analyzer turns it into nested `get` calls.
8. A macro cannot return an improper list, because `from_value` reads proper
   lists alone.

## Where a change goes

- A new prelude macro goes in [prelude.lisp](../../prelude.lisp), which
  [prelude.rs](prelude.rs) loads in a unit of its own under
  `ScopeId::PRIMITIVE`.
- A synthetic identifier needs the scope set of the place it stands for, or
  it breaks hygiene.
- A result expands again after the call, so a change to the call path keeps
  that recursion and its depth bound.
