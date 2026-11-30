# Syntax — a region-native immutable tree

<!-- audited: 2026-11-30 -->

The pre-analysis tree the reader produces, the expander rewrites, and the
analyzer consumes. Every node, every child slice, and every string payload
lives in region pages. A node is plain old data: `Copy`, 64 bytes, with no
`Box`, no `Vec`, no `Rc`, and no `Drop`.

[foundations.md](image/foundations.md) owns the argument for why the image work
needs this property. This document owns the model.

## The node

```rust
#[repr(C)]
pub struct Syntax {
    pub kind: SyntaxKind,        // 24 bytes: a tag byte + one 16-byte payload
    scopes: RegionSlice<ScopeId>,// 16 bytes
    pub span: Span,              // 20 bytes: four u32 offsets + a FileId
    pub scope_exempt: bool,
    pad: [u8; 3],                // written zero
}
```

A node is copied whole into its arena's pages, so it is `repr(C)` and exactly
its fields. A named pad is written zero where a node is built
([generations.md](region/generations.md)). The kind is `repr(C, u8)`: its tag is byte 0 and a payload
sits at its own alignment after it. A variant shorter than 16 bytes leaves
payload bytes unwritten, so `SyntaxArena::nodes` zeroes every byte outside the
tag and the payload as it copies a node in. A node in a region page therefore
has every byte written, whatever the stack held where it was built.

`SyntaxKind` is `Copy`. Every payload is a region handle, never an owned
allocation:

| Variant group | Payload | Derefs to |
|---------------|---------|-----------|
| `Symbol`, `Keyword`, `String`, `StringMut` | `RegionStr` | `&str` |
| `List`, `Array`, `ArrayMut`, `Struct`, `StructMut`, `Set`, `SetMut`, `Bytes`, `BytesMut` | `RegionSlice<Syntax>` | `&[Syntax]` |
| `Quote`, `Quasiquote`, `Unquote`, `UnquoteSplicing`, `Splice`, `SyntaxLiteral` | `SynRef` | `&Syntax` |
| `Nil`, `Bool`, `Int`, `Float` | immediate | — |

Every payload dereferences to an ordinary Rust view, so a reader of the tree
matches and walks it without knowing about regions: `SyntaxKind::List(items)`
indexes, iterates, and slices as `&[Syntax]`, and `as_symbol()` answers
`Option<&str>`.

Children are stored **by value, inline** in one slice, not as a slice of
pointers. A list of *n* elements is one allocation of *n* nodes; walking it
touches contiguous bytes.

### One node per quoting form

A tree holds a quoting form as a node, never as a list. A list of two
elements whose head is the symbol `quote`, `quasiquote`, `unquote` or
`unquote-splicing` builds a `Quote`, `Quasiquote`, `Unquote` or
`UnquoteSplicing` node instead. [The reader](reader.md), `Syntax::from_value`
and `syntax/rebuild` all build a list through that one rule, so a tree from
text, from a value or from a transformer's walk holds the node, and no
consumer checks for the list. A value has no node, so every conversion to
data writes the node as the list again, headed by the symbol
`SyntaxKind::quoting_name` answers: `syntax/->datum`, `syntax/e` and a quote's
constant alike.

The node's span covers the list the text wrote, and the formatter prints a
node in the spelling its source text holds.

A quasiquote lowers each template symbol to a `SyntaxLiteral`, which keeps its
scopes, only while the expander compiles a transformer or a `begin-for-syntax`
body. Everywhere else it quotes the symbol, because the value it builds is
data ([macros.md](../macros.md)).

### Why a name and not a hash

A symbol node carries its spelling as a region string, not a `SymbolId`.
Identity would be cheaper as a hash, but three consumers need the spelling
where no `SymbolTable` is in scope. The formatter reproduces source text, the
reader's error messages name the token, and the epoch rewriter matches and
emits names. The node is 64 bytes either way, because the largest payload is
the 16-byte `RegionSlice`, which a hash cannot shrink. So the spelling is free.

Identity comparisons are short-string compares against a literal —
`is_symbol("def")` — which is what the analyzer's hot paths ask for.

## Where a node lives

Nodes are region data, so every constructor names a region. `SyntaxArena` is
that name: a `Copy` handle over a heap and a region on it.

```rust
let node = Syntax::list(&arena, &items, span);
```

An instance has two syntax regions, and a node belongs to exactly one:

- The **working** arena is one transient region per compilation unit, minted
  by `pipeline::compile`'s `with_syntax_arena` and freed when the unit's
  bytecode is built. The parsed tree, every intermediate expansion, and the
  expanded tree live here.
- The **template** arena is one region per instance, registered as a process
  root by `CompileCtx` and released at teardown. Macro templates live here,
  because `MacroDef` outlives the compilation unit that defined it.

One rule keeps every pointer valid: **a node may point into its own arena or
into the template arena, and nowhere else.** The template arena is a process
root, so it outlives every working arena on the instance. The reverse edge
never exists, because `handle_defmacro` copies a template out of the working
arena as it registers the macro.

A caller with no runtime builds a `SyntaxHeap`, which owns a bare `FiberHeap`
and one region on it, and hands out an arena. `elle fmt`, the pre-VM
`unicode!` scan and the epoch rewriter's template parse are such callers.

### A syntax `Value` owns its tree

`HeapObject::Syntax` holds its node inline, and `value::build::syntax`
**copies** the tree into the value's own region as it builds the object. The
copy makes the object self-contained. There is no cross-region edge to record
and nothing to keep alive but the value's own region, and the page bytes are
the whole object, which is what an image needs to dump it.

This is the rule `RegionSlice`'s module docs state for every slice-backed
clone — copy the payload into the clone's own region — applied to syntax.
Every builder of a syntax object obeys it: `value::build::syntax`,
`with-traits`, and `ConstTemplate::SyntaxSymbol`'s materializer.
`value::build::syntax_resident` builds no copy, because its node is a child of
a syntax object that the same region already holds. The object is
self-contained all the same. `match` reads a syntax object through such a view
(`Syntax::view`), which wraps each child with no copy.
`Syntax::from_value` copies the other way, out of the value's region into the
working arena, which is why a macro transformer's entire output survives the
reclaim of its allocation scope.

## Mutation, sharing, and the stamped copy

The tree is immutable data shared by pointer. `Syntax` is `Copy`, so passing a
subtree, storing it in two places, or handing a macro template to a hundred
call sites costs 64 bytes and no walk.

Two operations do change a tree, and both take an arena because both build a
new one:

- `stamp_scope` adds a scope to every non-exempt node.
- `flip_scope_recursive` flips one scope on every non-exempt node — the
  hygiene operation applied to a transformer's result.

Neither enters a quote at template level zero, because its contents are data.
Inside a quasiquote a quote is part of the template, and a hole inside it is
code that must resolve, so both walks enter it there. Each quasiquote raises
the walk's level by one, and each unquote lowers it by one.

Both copy: a shared subtree must not see a scope its other holders did not ask
for. [measurements.md](image/measurements.md) item 5 measures the copy at
37 ns per node, which is the budget the whole design was checked against.

In-place mutation stays legal on a **uniquely owned** working tree, through
`Syntax::children_mut`. The expander uses it where it has just built the
subtree and no other holder exists. The discipline is the caller's: the
accessor names it, and `a_stamped_copy_does_not_disturb_its_source` pins the
case that gets it wrong.

## Scopes

`scopes` is a `RegionSlice<ScopeId>` with no inline capacity: `add_scope`
allocates a slice one longer and writes the new set. Measured scope sets are
tiny: every one of the ~430,000 scope operations in a stdlib expansion ended
with three scopes or fewer. Regrowing on each add costs 8 ns per visit, so the
growth is not on any path that matters.

A `ScopeId` is 64 bits: the tag of the unit that minted it in the high half,
then the intro bit, then a count that starts at zero in each unit. A unit's tag
is the 64-bit FNV-1a hash of its source name and of the forms it expands, as
read, folded to 32 bits. The hash reads each node's kind, atoms and spellings,
and no span. So a unit mints the same ids in every process, and two units mint
different ones. That matters where their trees meet, as a macro an earlier
`eval` defined meets the code a later one expands.

A macro's transformer compiles once, in the first unit that expands the macro,
and every later expansion calls the cached closure. So the transformer's
compile is a unit of its own, tagged by the macro's name and its `fn` form.
Otherwise the ids a unit mints would depend on which transformers the process
had already compiled.

Tag zero names no unit. It holds the primitive scope every prelude form
carries, and the intro scope the analyzer stamps on a form it builds itself; a
unit whose hash folds to zero takes tag one. An image records no scope
watermark, because an instance mints ids only under the tags of the units it
expands ([image/format.md](image/format.md)). `gensym` names its symbols after
the same tag while an expansion runs ([macros.md](../macros.md)).

## Span

`Span` is `Copy` POD: `start`, `end`, `line`, `col` as `u32`, and a `FileId`.

The file name is an index into a process-wide interner (`syntax::files`), not
a `String`. A span rides inside every syntax node and every HIR and LIR node,
so an owned name would be one Rust-heap allocation per source location, cloned
on every merge. `FileId::NONE` is the absent file, so the `Option` is out of
the representation but not out of the API — `Span::file()` answers
`Option<&'static str>`.

`Span` crosses process boundaries — inside a body fragment's bytes, and inside
an image's page bytes — and a `FileId` means nothing on the other side of
either. So an id is never the thing that travels: serde
writes the *name* and re-interns it, and an image carries its file table and
rewrites each span's id as it hydrates
([image/format.md](image/format.md) owns that path).

## Crossing a thread

A region belongs to one `RegionStore`, so a tree cannot cross a thread as
pointers. `send` carries a `SendSyntax` mirror instead. The sender owns the
strings and children on the way out, and the receiver rebuilds them in its own
arena on the way in, the same trade a string makes. Every kind crosses,
`SyntaxLiteral` included.

## Where a lambda's source location lives

`ClosureTemplate.origin` is an `Option<Span>` — 20 bytes of POD, read by
`(meta/origin f)` for a file, a line, and a column. A closure template holds no
syntax tree: nothing has ever read one off it, and a retained tree would pin a
compile-time arena for the life of every compiled closure.

## Pinned by

| File | Pins |
|------|------|
| [region.rs](../../src/syntax/tests/region.rs) | The node is `Copy` POD at 64 bytes and exactly its fields. One set of nodes copies into an arena as one set of bytes, whatever the stack held. Children and name bytes resolve to the arena's region, and payloads deref to `&str`, `&[Syntax]` and `&Syntax`. A copy into another arena shares nothing, a stamped copy does not disturb its source, scope sets grow without loss, and a syntax `Value` owns its tree |
| [units.rs](../../src/syntax/tests/units.rs) | One unit mints the same scope ids in two instances and in two evals, whether or not its macros' transformers have compiled. A unit's tag ignores spans, two units with different forms or names take different tags, and an id keeps its tag, its intro bit and its count apart |
| [span/tests.rs](../../src/syntax/span/tests.rs) | `Span` is 20-byte `Copy` POD, its file name interns, and serde carries the name rather than the id |
| [files/tests.rs](../../src/syntax/files/tests.rs) | Interning is idempotent, and the empty name is the absent name |
| [send/tests/mirror.rs](../../src/value/send/tests/mirror.rs) | A tree round-trips through the mirror with spans and scopes intact, `SyntaxLiteral` included |
| [syntax_regions.rs](../../tests/integration/syntax_regions.rs) | A compiled unit's syntax arena is released with the unit; leaving it live would leak one region per compile. A macro template outlives the unit that defined it, and a `SyntaxHeap` reads and reclaims with no runtime in reach |
