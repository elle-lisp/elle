# syntax

<!-- audited: 2026-12-01 -->

The syntax tree the reader builds, the expander rewrites and the analyzer reads: region data, with spans and hygiene scopes.

A `Syntax` node keeps what a runtime `Value` does not: a source span on every
node, and a scope set on every identifier. The module defines the tree and its
spans, and holds the expander. It parses nothing, which is the reader's work,
and resolves no binding, which is the analyzer's.
[The syntax tree](../../docs/impl/syntax.md) owns the model: which arena a
node belongs to, why a scope walk copies, how a span packs, and when a write
in place is legal.

| Type | Purpose |
|------|---------|
| `Syntax` | A node: kind, span and scopes. `Copy` data in a region |
| `SyntaxKind` | The node variants, such as `Int`, `Symbol`, `List`, `Quote`, `Set` and `SetMut` |
| `SynRef` | A pointer to one node, the payload of the kinds with one child |
| `Syntax::view` | One level of a node as data, each child wrapped as the caller asks: what `syntax/e` answers and `match` reads ([view.rs](view.rs)) |
| `SyntaxKind::quoting_name` | The symbol that heads the list a quoting form becomes as data ([convert.rs](convert.rs)) |
| `Span` | A source range with line and column, over an interned `FileId` |
| `ScopeId` | A hygiene scope: the tag of the unit that minted it, the intro bit, and a count within the unit |
| `UnitTag` | The tag of a unit of expansion: a hash of its source name and its forms as read ([unit.rs](unit.rs)) |
| `SyntaxArena` | Where a node is born: a heap, and a region on it |
| `SyntaxHeap` | An arena and the heap under it, for a caller with no runtime |

## The tree is region data

Nodes, child slices and string payloads live in region pages, and a node is
`Copy` data with no `Drop`. So every constructor names a `SyntaxArena`, as in
`Syntax::list(arena, &items, span)`. `Syntax::new(kind, span)` takes none,
because the payload inside `kind` was built through one already. A payload
dereferences to what a reader expects: `&str` for a name, `&[Syntax]` for
children, `&Syntax` for a wrapped form.

`SyntaxKind::children` and `SyntaxKind::rebuild` take a compound apart and put
an equivalent one back together. Every recursive pass goes through the pair,
so a walk states its own logic and not a match over every kind.

## Expansion

[The expander](expand/overview.md) rewrites macro calls until no macro heads a
form. It is built over the heap of the VM its transformers run on, and the
pipeline calls `Expander::expand`. A macro comes from a `defmacro` form, or
from `Expander::define_macro`, which builds the macro value in a region of
its own ([the macro value](../../docs/macros/values.md)):

```rust
let mut expander = Expander::on_vm(&mut vm);
// `params` is the syntax tree of `(test & body)`, and `template` the body's.
expander.define_macro(&mut symbols, "my-when", MacroParams::new(params), template);
let expanded = expander.expand(syntax, &mut symbols, &mut vm)?;
```

[Macros](../../docs/macros.md) owns the hygiene model and its examples.

## Invariants

1. Only the hygiene flip removes a scope. `add_scope` never removes one, and
   the flip of an expansion's intro scope removes it from the nodes that came
   from the arguments. Both tree walks skip a node with `scope_exempt`, which
   `syntax/<-datum` sets so the node resolves at the call site.
2. A set literal passes through expansion as a `Set` or `SetMut` node. The
   analyzer turns it into a call of `set` or `@set` over its elements, and
   refuses a splice inside it.
3. A `|` inside a list always starts a set literal. An or-pattern is written
   `(or pat1 pat2 ...)`, which the match analyzer recognizes, and the reader
   builds no marker node for it.
4. A subtree is shared, so a scope walk copies. Handing a subtree to two
   holders costs nothing, and a scope written through one of them would show
   in the other. `stamp_scope` and `flip_scope_recursive` build a new tree in
   the working arena, and a write in place is legal only on a tree one holder
   owns, through `Syntax::children_mut`.
