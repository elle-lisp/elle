# Symbols and keywords — identity is the name hash

<!-- audited: 2026-11-30 -->

A `SymbolId` is the 64-bit FNV-1a hash of the symbol's name. Nothing mints it
and no table owns it: the same name yields the same id in every symbol table,
every thread, every process, and every build.

```rust
pub struct SymbolId(pub u64);
SymbolId::of("map") == SymbolId::of("map")   // always, everywhere
```

A keyword's payload is the same hash of the same name, through the same
function ([namehash.rs](../../src/namehash.rs)), so `TAG_SYMBOL` and `TAG_KEYWORD` carry the same
kind of payload: a name hash, not an index. The tag alone separates the two
vocabularies; `map` and `:map` are different values with equal payloads.

## What the property buys

A symbol value is portable. It survives a copy to another thread, a write to a
file, and a hydration into a fresh process, because its bytes mean the same
thing on both sides.

Sorted containers get the property for free. An immutable struct and an
immutable set are sorted arrays, and `TableKey`/`Value` order symbols by raw
id. Hash order is the same in every process, so a sorted container built in
one is correct in all. The order is hash order,
not alphabetical: sorting by name would cost a memo lookup on every
comparison, and every struct probe is a binary search over those comparisons.
Build and probe share the comparator, so the containers stay correct; the
order is deterministic but carries no lexicographic meaning, and no part of the
language promises one.

[foundations.md](image/foundations.md) owns the argument for why the image work
needs this property.

## The display memo

Identity needs no table. Display does, because a hash cannot be printed as a
name — and display is what a symbol table is for.

`SymbolTable` is that table: one hash → spelling map per instance, serving
both vocabularies. A symbol and a keyword with the same spelling share one
entry — the map's domain is spellings, not values, and the tag that separates
`map` from `:map` lives in the `Value`, not in the memo. It takes no lock,
because it is not shared, and it is dropped with the instance that owns it, so
no name outlives the run that learned it.

- `intern(&mut self, name)` hashes, records the spelling, and returns the
  `SymbolId`.
- `name(&self, id)` returns the recorded spelling, or `None`.
- `keyword(&mut self, name)` and `keyword_name(&self, hash)` are the keyword
  entry points onto the same map, keyed by the raw hash (a keyword payload is
  not a `SymbolId`).
- `SymbolId::of(name)` / `keyword_hash(name)` hash without recording, and need
  no table at all. Both are `const fn`, so a well-known id can be a constant.

A memo learns a name where names already travel:

| Site | What arrives |
|------|--------------|
| the reader, the expander and the analyzer | every identifier and keyword in the source text, every keyword `read` converts to a value, and every keyword in a tree the expander is handed or an include reads, learned in one walk as the tree enters |
| the qualified-symbol desugaring | each key a qualified symbol names: `a:b` becomes `(get a :b)`, whose keyword no source token spells |
| primitive registration | the name and every alias of each primitive, and the struct keys of a plugin's exports |
| primitives | every keyword a native mints through its `NativeCtx`, including the kind of an error it raises, and every symbol a native builds from a string, such as `gensym` |
| the plugin ABI | through the call ctx, every keyword a plugin mints with `make_keyword`, every struct key `make_struct` names, and the kind `make_error` gives an error |
| `make_external` | the type name a plugin wraps an external in; the string lives in the plugin's `.so`, so no vocabulary entry can carry it |
| the signal registry | every signal name read back out of the process-global registry — by `(signals)`, `fiber/caps`, a compile query's `:bits` set, or a capability denial |
| a parcel's attach | the parcel's name list — the spelling of every symbol and keyword the value holds, a code payload's own names included ([region/template.md](region/template.md)), resolved through the sender's memo and the vocabulary — replayed into the receiver's memo ([the parcel](send/parcel.md)) |
| hydration and the boot image | the image's name table, recorded as the image is built, a code payload's own names included, and replayed into the hydrating instance |
| `ConstTemplate` decode | symbols and keywords encoded by name in the constant pool |

The signal registry is a read site, not a mint site. It holds spellings a
program coined at run time — `(signal :my-sig)` allocates a bit — in a
process-global table. An instance that reads a name back may never have met
the spelling, and a worker thread met none of them.

Because a name is recorded only where it travels, a memo answers for the names
its instance has actually met. That is the whole contract: a value whose name
was never recorded is still a perfectly good value, and still compares
correctly. It just has no name to print.

## A spelling the runtime itself mints

The memo answers for names that arrive at run time. The Rust runtime also
coins keywords of its own — every struct key a primitive returns, every type
name, every status, every error kind, every `--trace` and `--dump` keyword —
and each of those spellings is fixed when the binary is built. `VOCABULARY` in
[vocabulary.rs](../../src/value/keyword/vocabulary.rs) is that list,
and `resolve_keyword_name` reads it after the memo. A vocabulary spelling
needs no instance, so it survives a display path that threads no memo at all.

The two halves divide by where the spelling comes from:

| Origin of the spelling | Where it lives |
|------------------------|----------------|
| a Rust string literal, or a `&'static str` an accessor returns | `VOCABULARY` |
| source text, a string conversion, a plugin, a peer instance, an image, a run-time registry | the memo |

A build-fixed spelling in neither is a defect with no compile error behind it.
The keyword is a perfectly good value and still compares correctly; it just
prints as `#<keyword:hash>`. JSON has no such spelling to write, so
`json/serialize` and `json/pretty` raise `serde-error` on any struct that
carries such a key.

Three standing checks keep the list complete, because the constructor cannot —
`Value::keyword` takes a `&str` and records nothing, by design:

- `keyword::vocab(name)` is a `const fn` that returns its argument and asserts
  the vocabulary carries it. Called from a `const` block, the assertion runs
  when the crate is compiled, so a spelling it cannot find is a build error at
  the line that wrote it. `rich_error!` puts every field name through it.
  `rich_error!(ctx, "parse-error", msg, input = …)` writes the keyword `:input`
  through `stringify!`, where the spelling reaches the constructor as a token
  rather than as a string and no scan of the source can find it.
- `vocabulary_covers_literal_mint_sites` scans `src/` for every form that
  hands a literal to a keyword constructor, and fails on a spelling the
  vocabulary lacks. The literal may follow a line break, where `rustfmt`
  splits a long call. The forms:
  - `Value::keyword("…")` and `TableKey::keyword("…")`
  - `kw("…")`, the struct-key helper of the compile and file primitives and
    of the reader's syntax builder
  - `ctx.error("…")`, `birth.error("…")` and
    `Completion::failed(id, birth, "…")`, whose kind becomes the `:error`
    field's keyword
  - `set_error("…")`, `escaping_error("…")` and `error_extra("…")`, the VM's
    error constructors, and the kind of `rich_error!(scope, "…", …)`. The VM
    builds an error through an `Alloc`, which holds no memo, so only the
    vocabulary can spell the kind of an error the VM raises.
  - `ctx.external("…")`, whose type name becomes the keyword `type-of`
    returns
  - `Syntax::keyword(arena, "…")`, a keyword a desugaring writes into the
    tree, which no source token backs and so no reader learns
- `vocabulary_covers_accessor_mint_sites` enumerates the closed tables whose
  `&'static str` accessors feed those same constructors — the signal
  registry's built-ins, `sigmap`'s POSIX signals, the JIT/WASM/MLIR policy
  keywords, the VM's tier names, `FiberStatus`, `WatchEventKind`, and the
  `--trace` and `--dump` keyword tables — and asserts each spelling
  resolves. A scan cannot see these: the literal sits in a `match` arm or a
  table, not in the call.

Adding a spelling to one of those tables therefore fails
`vocabulary_covers_accessor_mint_sites` until it is added to `VOCABULARY` too.
What the three miss is a spelling that reaches the constructor through a local:
`let kind = match … ; Value::keyword(kind)`. Those are pinned by
[keyword-spelling.lisp](../../tests/lang/keyword-spelling.lisp), with the type
names of three wrapped values: a compile handle and a channel's two ends.

## Reading a name, and not reading one

Identity questions never touch the memo. Asking whether a binding is `count` is
`bi.name == SymbolId::of("count")` — one integer compare against a constant,
with no table in scope and no allocation. Every such site in the compiler is
written that way; a lookup that returns a `&str` only to compare it against a
literal is the shape to avoid.

Display threads the memo explicitly. `Value::display_with(Option<&SymbolTable>)`
and `Value::debug_with` carry it into the formatter; the bare `Display` and
`Debug` impls cannot, because `fmt` takes only `&self` and a formatter. A symbol
formatted without a memo renders `#<symbol:hash>`; a keyword renders its
vocabulary spelling if it has one, else `#<keyword:hash>`. With a memo they
render the bare name and `:name`
respectively (`map`, not `'map` — the quote is reader syntax for `quote`, not
part of the printed form).

The unresolved forms are deliberately not keyword or symbol spellings: any
rendering that parses as a literal (`:0xcbf2…`, `:unknown`) denotes a real
value — the wrong one. `#<…>` is the codebase's marker for an object the
printer cannot render faithfully, and here it doubles as a canary. Every
spelling reaches a learning site or the vocabulary, so an unresolved form in
output points at a missed one, or at a formatter that threads no memo.

`VM::show_value` is the one render of a value for a message a person reads. It
threads the owning instance's memo, and every such message goes through it.
The messages are the uncaught-error report, the "Cannot call" type error on
each of the four call paths, the WASM tier's report, and the `debug/print` and
`trace` prints. A site
that formats a `Value` with a bare `{}` or `{:?}` instead threads no memo, so
the author reads a hash where their own name should be.

Because the unresolved form is a canary, one test answers for the whole class
rather than for each render. `unresolved_names_reach_no_user_facing_surface`
runs a program across every output surface and fails if either stream carries
`#<symbol:` or `#<keyword:` at all. A render added later that forgets the memo
fails there without anybody naming it.

## Collisions are fatal

Two different names that hash alike would make two names one name, silently and
everywhere at once. So every learning site is also the collision check:
recording a hash the memo already maps to a different name panics. Nothing
recovers — a collision is a property of the program's vocabulary, not of one
execution, so retrying or falling back would only move the corruption.

Checking at the learning site rather than in one process-wide table is what
extends the check past this process. A name arriving from a dump or from another
build is checked against the receiving instance's names as it lands, which is
the moment it would first confuse a reader.

The payload is a full `u64` — the tag lives in the `Value`'s separate tag word,
so all 64 bits carry discrimination. For a program with 10,000 distinct names
the birthday bound puts the collision probability near 3 in 10^12. That bound
covers every name. The names the build fixes are checked rather than
estimated. `static_vocabulary_is_collision_free` records all of them into one
memo, whose guard panics on a collision: each primitive's name and aliases, the
keyword vocabulary, and each symbol and keyword that core, prelude and stdlib
spell.

`SymbolId::SYNTHETIC` (`u64::MAX`) marks a compiler-generated binding with no
source-level name — a phi temporary, a desugaring's scratch variable. It is
reserved: `intern` panics if a real name hashes onto it, so the sentinel can
never be mistaken for a symbol somebody wrote.

Because the memo is one map, the collision check spans both vocabularies: a
keyword spelling colliding with a symbol spelling is caught by the same guard,
at whichever learning site meets the second spelling first.

## Keywords in the plugin ABI

A stable-ABI plugin mints a keyword through `make_keyword`, which — like every
other constructor in the ABI — takes the per-call `CallCtx`. The ctx carries
the owning instance's memo, so a plugin keyword is learned by the instance the
call belongs to, and `keyword_name`/`as_keyword_name` read back through the
same ctx. `intern_keyword` is a pure hash: it records nothing and needs no
ctx. `Value::keyword(&str)` in the host is equally pure — construction is
identity only, and naming happens at the learning sites above.

`make_error` learns its kind the same way. The kind becomes the keyword of the
error's `:error` field, and a plugin's kind, such as the regex plugin's
`regex-error`, is in no vocabulary.

`make_external` is a learning site for the same reason, one step removed. The
type name a plugin wraps its handle in is not a keyword when it is handed
over, but `(type-of …)` mints one from it, and the string lives in the
plugin's `.so`. A host external's name is a literal the vocabulary scan finds,
and a plugin's is not. So the ctx records it where the external is built, and
`type-of` needs no memo of its own. `type-of` reads the keyword of a built-in
type from a table that the build fills, one entry per tag, and hashes only an
external object's type name.

## Where the id appears

| Site | Form |
|------|------|
| `Value` | `Value::symbol(SymbolId)`, `as_symbol() -> Option<SymbolId>`; `Value::keyword(&str)`, `keyword_hash() -> Option<u64>` |
| Struct and set keys | `TableKey::Symbol(SymbolId)` and `TableKey::Keyword(u64)`, ordered by hash |
| HIR bindings | `BindingInner::name`, `SymbolId::SYNTHETIC` for temporaries |
| Body fragments | each binding's `BindingInner::name` and each global's `SymbolId`, inside the `bincode` bytes a code payload carries |
| LIR | `ConstRef::Symbol(SymbolId)`, `ConstRef::Keyword(u64)`, and the cell name of `MakeCaptureCell` |
| Bytecode | the cell name `MakeCapture` carries as a raw `u64` operand; every other symbol reaches bytecode as a constant-pool `Value` (a `u16` pool index) or inside a `ConstTemplate`, which encodes symbols by name |

`Value::symbol` takes a `SymbolId`, not a bare `u64`, because a keyword hash is
also a `u64`: the newtype is what stops `Value::symbol(keyword_hash(s))` from
compiling.
