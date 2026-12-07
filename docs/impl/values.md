# Values

<!-- audited: 2026-12-07 -->

Every Elle value is a 16-byte tagged union: an 8-byte tag and an 8-byte
payload.

## Layout

```text
struct Value {
    tag: u64,      # type discriminant
    payload: u64,  # type-specific data
}
```

## Immediates

Immediates store their data directly in the payload — no heap allocation.

```text
Tag                 Payload
──────────────────────────────────────
TAG_INT (0)         i64 value
TAG_FLOAT (1)       f64 bits
TAG_NIL (2)         unused
TAG_TRUE (3)        unused
TAG_FALSE (4)       unused
TAG_EMPTY_LIST (5)  unused
TAG_SYMBOL (6)      SymbolId — the name's FNV-1a hash (impl/symbol.md)
TAG_KEYWORD (7)     keyword hash (keyword_hash — the name hash)
TAG_UNDEFINED (8)   unused (compiler sentinel; never user-visible)
TAG_CPOINTER (9)    raw C pointer address
TAG_NATIVE_FN (10)  prim_id (index into the primitive registry)
```

A **native-fn is an immediate**: its tag is below `TAG_HEAP_START`, and its
payload is a `prim_id`. That is a dense `u32` index minted by `prim_id_of(def)`
against the process-global
[primitive registry](../../src/primitives/registry.rs), seeded from
`ALL_TABLES` plus the ffi tables. `prim_def(id)` is the inverse, resolving a
native-fn back to its `&'static PrimitiveDef`. Every native call resolves its
def through `prim_def`, so `prim_def` takes no lock and never waits for a
thread inside `prim_id_of`. Only `prim_id_of` locks, to find a def or to append
one. A native-fn allocates nothing and belongs to no region
(it is not heap, so `region_of` is `None`), and two native-fns are equal iff
their `prim_id`s match. Because the identity is a position-stable index rather
than a pointer, the immediate crosses to another thread unchanged, and every
thread reads one registry. `prim_table_snapshot()` materializes an indexable
table that agrees with these payloads, for the WASM host's dispatch.

## Heap types

Heap types store a raw pointer to a `HeapObject` in the payload. The
`HeapObject` lives in a region page of the instance's `FiberHeap`, whose
backing is a `RegionStore`. `Value` is `Copy` — it is just a tag + pointer, not
a reference-counted handle.

```text
Tag                   HeapObject variant
──────────────────────────────────────────────────────────
TAG_STRING_MUT (11)   LStringMut { data: ByteStore, traits }
TAG_ARRAY (12)        LArray { elements: RegionSlice<Value>, traits }
TAG_ARRAY_MUT (13)    LArrayMut { data: ArrayStore, traits }
TAG_STRUCT (14)       LStruct { data: RegionSlice<(TableKey, Value)>, traits }
TAG_STRUCT_MUT (15)   LStructMut { data: StructStore, traits }
TAG_CONS (16)         Pair { first: Value, rest: Value, traits }
TAG_CLOSURE (17)      Closure { closure: Closure, traits }
TAG_BYTES (18)        LBytes { data: RegionSlice<u8>, traits }
TAG_BYTES_MUT (19)    LBytesMut { data: ByteStore, traits }
TAG_SET (20)          LSet { data: RegionSlice<Value>, traits }
TAG_SET_MUT (21)      LSetMut { data: SetStore, traits }
TAG_LBOX (22)         LBox { cell: CellStore, traits }
TAG_FIBER (23)        Fiber { handle: FiberHandle, traits }
TAG_SYNTAX (24)       Syntax { syntax: Syntax, traits }
TAG_STRING (26)       LString { s: RegionSlice<u8>, traits }
TAG_FFI_SIG (27)      FFISignature(Signature, CifCache)
TAG_FFI_TYPE (28)     FFIType(TypeDesc)
TAG_LIB_HANDLE (29)   LibHandle(u32)
TAG_MANAGED_PTR (30)  ManagedPointer { addr, traits }
TAG_EXTERNAL (31)     External { obj: ExternalObject, traits }
TAG_PARAMETER (32)    Parameter { id: u32, default: Value, traits }
TAG_THREAD (33)       ThreadHandle { handle, traits }
TAG_CAPTURE_CELL (34) CaptureCell { cell: CellStore, origin, traits }
TAG_CLOSURE_TEMPLATE (35) ClosureTemplate(ClosureTemplate)  # never user-visible
TAG_MACRO (36)        Macro { name, params, template, transformer, traits }
```

The tag numbers are not contiguous and are not in HeapObject declaration order:
`TAG_NATIVE_FN` sits at 10, just below `TAG_HEAP_START` = 11, and `TAG_STRING`
at 26. They are a numbering apart from `HeapTag`'s, and every use names them
rather than their values. `Float` (the heap-NaN variant) has no live tag: all floats are immediate
(`TAG_FLOAT`), and `HeapObject::Float` is never allocated. See
[heap.rs](../../src/value/heap.rs) for the authoritative list.

### Heap allocation

`HeapObject` is a `repr(u64)` enum, so every object starts with a word that
holds its `HeapTag`, and each variant's discriminant is that tag. Every variant
occupies the size of the largest, and the largest is `Syntax`, a node and its
`traits`. A bigger payload goes behind a `Box`, as `FFISignature`'s libffi CIF
does, so that one rare type does not set the size of every object. Each
`HeapObject` lives in a region page of the instance's `FiberHeap`
(backed by a `RegionStore`), which every fiber of the instance shares.

The pages store `HeapObject` shells. Some variants contain inner Rust heap
data: a fiber's handle, an external's payload, an FFI signature's CIF. Every
mutable store lies in region pages ([store.rs](../../src/value/store.rs)). The
`needs_drop()` function
([dropsafety.rs](../../src/value/fiberheap/dropsafety.rs)) sorts each `HeapTag`
into a region's destructor list or its reference list, and it answers true for
some variants that own nothing, such as `LString`. The free scans both lists for
cross-region references, then drops each object on the destructor list
(freeing inner data) before the pages are released.

This structure means:
- **Allocation is O(1)** — bump a byte offset within the current region page
- **Pointer stability** — a `Value`'s payload pointer never moves while its
  region is live; pages sit at fixed addresses
- **Batch deallocation** — a region's free runs all its destructors, then
  releases its pages
- **Region reclamation** — a region is a set of pages with a reference count
  minted per allocation. `DecrefRegion` decrements that RC, and when it hits 0
  the region's pages are freed and the contained destructors run (see
  [regions.md](../regions.md)). This is RC-driven, not tied to any lexical
  scope.

### Immutable types use RegionSlice

Immutable collections (arrays, strings, bytes, sets, structs) store their data
inline in their region's pages via `RegionSlice<T>` — a `(ptr, len)` view into
region-owned bytes, usually adjacent to the containing `HeapObject` header. This
avoids inner `Vec` or `Box<str>` allocations for the common case. A mutable
type keeps its contents in a store that grows, which a region slice cannot. The
store of an `@string`, `@bytes` or `@array` is an extent of the container's
region. An `@set` and a `@struct` each keep a B-tree whose nodes lie in one
such extent. A box or a capture cell holds its one value inside its shell
([mutable stores in region pages](mutable.md)).

A `slice` of an immutable string or bytes, the `rest` of an immutable string,
and a `string` built over immutable bytes, are each a **view**: a header in the
call's own region whose `RegionSlice` points into the source's pages. The alloc-time scan
([introspect.rs](../../src/value/fiberheap/regionpool/introspect.rs)) treats
the backing of a string or bytes that lies in another region as a cross-region
reference, exactly as it treats a shared closure env. So the view's region
holds the source's region, and the free-time cascade releases it. `slice` and
`string` declare `Fresh` with `embeds: &[0]`, so the ownership forest sees the
containment ([effects](region/effects.md)). `rest` declares `Opaque`, and the
region walk records its result as a read out of its argument, so the ownership
cut never claims the source while the view may name it. The payload copies that
remain are the ones a backing in another region cannot serve. `with-traits`
clones into its own region, the dumper's walk copies the bytes for an image and
a parcel alike, and a slice or a rest of a mutable value copies because a write
can shift or move its store.

### Trait tables

Every user-facing heap variant (21 types) carries a `traits: Value` field
initialized to `NIL`. The five infrastructure variants (`Float`, `LibHandle`,
`FFISignature`, `FFIType`, `ClosureTemplate`) do not. `with-traits` accepts only
a struct (`LStruct` or `LStructMut`) as the table to store here. The field is
invisible to equality, ordering, and hashing.

## Reading a tag

Only [the repr module](../../src/value/repr/mod.rs) reads or builds the bits of
a tag that says whether a value is mutable or on the heap, so a change to that
encoding changes one module. The `tag` field and `TAG_HEAP_START` are private
to it. So are the tags of a string, array, struct, bytes and set, and of their
mutable twins. The compiler refuses a use anywhere else, so code elsewhere asks:

| Question | Ask |
|---|---|
| Is it on the heap? | `Value::is_heap` |
| Which type is it? | a predicate, such as `Value::is_string`, or `Kind::of` |
| Which tag does a heap object stamp? | `HeapObject::value_tag` |
| Which compare does emitted code make? | a `TagTest` |
| How does a value cross unread? | `Value::to_bits` and `Value::from_bits` |

A `TagTest` is a short list of `(mask, bits)` pairs, and a tag passes when
`tag & mask == bits` for any pair. The JIT and the WASM emitter compile those
pairs, and the Rust predicates evaluate the same constants, so a compiled
test and an interpreted one cannot disagree. A value that crosses into
compiled code, linear memory or an image travels as its two words, and the
side that reads it asks the questions above. Any other tag names one value,
stays public, and a test compares it exactly.

## Struct keys

A struct key is a `TableKey` ([types.rs](../../src/value/types.rs)). Every variant is `Copy`,
and no variant owns a Rust-heap allocation: a key's payload is either an
immediate or a `Value` that points into a region. The entries of an immutable
struct are therefore page bytes, which is what lets an image dump a struct as
body data (see [image/foundations.md](image/foundations.md)).

### A key is borrowed to probe and interned to store

`TableKey::from_value` builds a **probe** key. It aliases the value it reads
and allocates nothing, so `(get s "name")` costs no allocation.

`TableKey::intern_into` builds a **stored** key. It copies a string or array
payload into the destination region, so a struct's entries and the bytes of
its keys share one region. Storing a probe key instead would leave the struct
pointing into whatever region the caller's key came from. The struct would
pin that region for its whole life, and a chain of `put`s would pin one
region per link.

The split reproduces what the owned representation did. A string key used to
copy its bytes, and `intern_into` copies them too. A `Heap` key — a pair, a
set, a struct, a fiber, a closure — used to alias its value, and it still
aliases. Interning one would break the identity that a fiber or closure key
depends on.

Every store site interns: the constructors in
[build.rs](../../src/value/build.rs), the `@struct` store funnel in
[mutate.rs](../../src/value/arena/mutate.rs), `with-traits`, and the trait-table
root builder. A key already resident in the
destination region is left alone, and a rebind interns nothing — the store
keeps the key it already holds.

### A key compares as the value it holds

`TableKey` compares, equates and hashes exactly as `Value` does on the value
the key holds. A struct therefore keeps its keys in the one order of all
values ([types.md](../types.md)), the order a set and `sort` use. A string
key and an array key keep variants of their own because `intern_into` copies
their payload, and a `Heap` key does not.

`Value` encodes the key equivalence four times: `PartialEq`, `Hash` and `Ord`
on `Value`, and `TableKey`'s delegation to them. All four ignore mutability,
so a value and its mutable twin are one key, one hash and one place in the
order.

### A key's region is counted like a value's

`TableKey::for_each_heap_value` enumerates the `Value`s a key holds. Two
ledgers walk it: the alloc-time scan (`find_object_cross_refs`) for a struct
born with its keys, and the `@struct` store funnels
([mutate.rs](../../src/value/arena/mutate.rs)) for a key put or deleted later. Both count a key's heap value on one rule —
**only when it resolves to a region other than the container's**. On that
rule a key's region is increfed and its edge recorded exactly as a struct
value's is, and the free-time cascade releases both.

An interned key resolves to the container's own region, so it is a self-edge
that neither ledger counts, and a key costs nothing to hold. A `Heap` key is
not interned, stays a real cross-region reference, and both ledgers count it.

The rule has to be the same on both sides, because the remove half cannot
tell how the key it removes arrived. Count a self-edge in the put funnel
alone, and the container's region holds a reference to itself that the free
cascade never releases, because the cascade filters `own_id`. Every `put` of
a string or array key then leaks the whole region unless a later `del`
cancels it. Count one in the remove funnel alone and `del` decrefs a
reference the constructor never took, which frees the container under its
own reader.

### A key crosses inside its struct

A struct's keys cross a thread or a process inside its region's pages. The
dumper's walk copies each key as it copies a value
([the walk](send/walk.md)), so no key form of its own crosses.

## Closures

A `Closure` stores three `Copy` fields:
- A `TemplateRef` naming its code object
- Captured values (`RegionSlice<Value>`)
- A per-instance squelch mask

Everything a definition shares between its instances lives in the code
object's payload: bytecode, constants, arity, docstring, signal profile and
source locations. The payload is written once per lambda into its compile
unit's code region ([region/template.md](region/template.md) owns that split).

## Arity

```text
Exact(n)       exactly n arguments
AtLeast(n)     n or more (variadic with &)
Range(n, m)    n required, up to m (with &opt)
```

## Equality

`=` performs structural equality. It crosses mutability boundaries
(an array and an @array with the same contents are equal). Closures
compare by reference identity; native-fns by `prim_id`.

## Hashing

`hash` is deterministic. Two values that are the same key hash identically,
across mutability boundaries too (`hash [1 2]` = `hash @[1 2]`). A set
hashes by its members, as an `@set` does.

The hash reads a value breadth first: the value, then each value it holds,
then each value those hold. A struct gives each key and then its value, and
a list pair its first and then its rest. The hash reads at most 1,024
values, and counts a string or a byte sequence as one.

A value that holds itself unfolds into an endless tree. The order meets such
a value again partway down and calls the pair equal there, so two values it
calls equal unfold into the same tree. The hash reads the same first 1,024
values of that tree for both, so a cycle needs no guard. A cycle guard would
mark a value at a different depth on each side of an equal pair.

## Files

[The value module's overview](../../src/value/overview.md) maps each source.

---

## See also

- [impl/vm.md](vm.md) — VM that operates on Values
- [types.md](../types.md) — user-facing type system
- [regions.md](../regions.md) — region-based memory: per-region RC, `IncrefRegion`/`DecrefRegion`, merging
