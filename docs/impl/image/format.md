# The image file

<!-- audited: 2026-12-07 -->

The byte layout of an image, and the fingerprint that decides whether this
binary may map it.

[image.md](../image.md) owns the design this format serves. The dumper writes
these sections and the hydrator reads them; both are in `src/image`.

## Sections

One image is one file, or one blob embedded in a larger one:

| Section | Content |
|---------|---------|
| header | magic, format version, fingerprint, section offsets, page count |
| pages | the dumped region's pages, largest first: body bytes per page at base-page-aligned file offsets, so the section is mappable. Descending size order makes the packed layout self-aligning: every earlier page's size is a multiple of every later page's, so each page's offset — in the file and in the mapped interval — is a multiple of its own size, satisfying the masked-header walk with no padding |
| page table | (size, object cursor, data cursor) per page, in placement order — rebuilds each page's cursors |
| relocations | pointer stream: (slot offset, target offset); primitive stream: (slot offset, name index); file stream: (slot offset, file index); reconstruction stream: (slot offset, constructor tag). Offsets are region-relative bytes: the hydrated region is one contiguous interval, so `base + offset` names any slot or target in O(1) and the (page, offset) pair collapses |
| object index | (offset, tag) per heap object, sorted — rebuilds `dtors`/`ref_objs` and drives the verifier |
| primitive table | the names the body's native-fn slots hold, one length-prefixed string each, sorted by name — the primitive stream indexes it |
| name table | the spellings of the symbols and keywords the body names, a code payload's own names included, one length-prefixed string each, sorted by name |
| file table | the source-file names the body's spans point at, one length-prefixed string each, sorted by name — the file stream indexes it |
| signal table | not written yet: a dump refuses a declared signal instead ([sealing.md](sealing.md)) |
| watermarks | dump-time counters, carried in the header block: parameter id and static-region mint today, next signal bit with the milestone that needs it |
| manifest | the bindings an image installs. It is body data, not a section: an export struct names each binding with a keyword key and each value answers its own signal, arity and doc ([boot.md](boot.md) owns the boot configuration's root struct). Dependency fingerprints are header fields, and an image with an empty dependency list records none |

## The pages section starts at a base-page boundary

`mmap` accepts only a file offset that is a multiple of the OS page size. That
size is a property of the running machine rather than of the format: Linux on
x86-64 reports 4 KiB, macOS on arm64 reports 16 KiB. The header block is
therefore padded with zeros up to the first base-page boundary at or after it,
and the pages section begins there. Pinning the section to a fixed 4 KiB start
instead would map on a 4 KiB machine and fail every page with `EINVAL` on a
16 KiB one. The header block is the only part of the file read with `read`
rather than mapped, so it is the only part whose offset is free.

## An image starts at a base-page boundary of its container

An image does not have to begin at byte zero of the descriptor that carries
it: the release build embeds one in the executable, and a fleet member may
park several in one file. Every page's file offset is then the image's own
offset plus a multiple of the base page, so `mmap` accepts the sum only when
the image's offset is itself a multiple of the base page.

The hydrator therefore refuses a misaligned offset before it maps anything,
naming the offset and the page size. The refusal is a build error rather than
a corrupt file: whoever placed the image chose the offset, and the same
descriptor is legal once the image moves to a boundary. An embedded blob meets
the rule by construction — [blob.md](blob.md) pins its alignment to the
largest base page any supported host reports.

## Relocation slots

A pointer slot is any 8-byte field holding an absolute address: a heap-tagged
`Value`'s payload, a `RegionSlice`'s ptr. A primitive slot is the payload word
of a `Value` with `TAG_NATIVE_FN`, which the primitive stream names.
Symbol and keyword payloads are stable hashes and need no
relocation. The dumper emits each entry as it copies the object. It knows every
variant's layout, so there is no post-hoc discovery. Targets are
region-relative offsets, so hydration rewrites each slot in O(1) with no
address search.

A function's LIR costs slots per function, never per instruction. A record
names its operands by index into its own function's tables, so only the body's
top-level slices are pointers. That is one slot per non-empty slice, plus one
per file spelling and one per heap value its `ValueConst` instructions load. The pages
that hold the records carry no slot at all, so they stay clean in a mapping.

**Static region slots** baked into bytecode operands are opaque per-function
keys, so a hydrated function keeps the slots it was compiled with, and no slot
is relocated. The counter that mints them still moves at hydration, for the
reason § "The watermarks bound what a fresh instance may mint" gives.

## The name table carries spellings, not hashes

A symbol's payload is the hash of its name, so identity travels in the body and
needs no table at all. Display does not travel: a hydrating instance holds none
of the dump's spellings, and a value whose spelling it never met prints as
`#<symbol:hash>`. The name table is what closes that gap, for both vocabularies
at once ([symbol.md](../symbol.md) owns the memo it replays into).

The dumper records a spelling wherever its copy meets a name: a symbol or
keyword value, a struct key, and each name a code payload holds outside its
value slots ([region/template.md](../region/template.md) lists those).

An entry is a spelling: a byte length, the bytes, and zero padding out to the
next multiple of eight. No hash appears. The hydrator hashes each spelling with
the function the payloads already carry, so a name and the id it names cannot
disagree. Nothing derives a pointer from this section either, so its own bounds
are the whole check it needs. The entries are sorted by name, so one graph and
one set of spellings always produce one table.

The replay is a learning site, and the collision guard runs there: a spelling
whose hash the instance already maps to a different spelling panics. Checking
at the point a name lands is what extends the guard across builds, since the
two spellings meet in the receiving memo and nowhere else.

A spelling the dumping instance never learned is simply absent. The value still
hydrates, still compares equal, and still has no name to print — the memo's
standing contract, not an image rule.

## A span names its file by name, not by id

A syntax node carries a `Span`, and so does a code payload — its `origin`, the
lambda's defining span ([region/template.md](../region/template.md)). A span
carries a `FileId`: a dense index into a process-wide interner
([syntax.md](../syntax.md) owns the model). The index is an accident of which
files this process read and in what order, so it means nothing in another
process. It is the one process-local id the foundations left in the body.

So a file travels the way a primitive does: by name. The file table holds the
spellings the body's spans point at, sorted, and the file stream names each
span's `file` field with the index of its spelling. Hydration interns each
name in its own process and writes the live id into every listed slot. A slot
is four bytes, not eight, because a `FileId` is a `u32`; the verifier bounds
it and checks its alignment like any other slot.

The cost is frames. Every node of a tree read from a real file carries a file
id, so the file stream dirties every frame those nodes sit in. An atom node
with no pointers would otherwise have stayed clean. A payload pays one
slot for its whole code object, because one origin is all it holds. Leaving
the ids alone would be wrong rather than cheap: the span would name whatever
file the hydrating process happens to have interned at that index, and print
it in an error message.

## A primitive travels by name, for the same reason

A native-fn is the immediate `Value{TAG_NATIVE_FN, prim_id}`, and that id is a
dense index into the process's primitive registry. The canonical tables seed it
in source order, and every other def — a trait-method handler, an FFI callback
— is appended in the order the process first asks for it. So the id is worth
even less across processes than a file id is, and it travels the same way.

The primitive table holds the spellings the body's native-fn slots name,
sorted; the primitive stream names each slot with the index of its spelling.
Hydration resolves each name against its own registry and writes the live id
into the payload word. The dumper zeroes that word first, so the artifact never
records which ids the dumping process happened to hand out, and two builds that
number their primitives differently write one file.

A name the canonical tables do not carry fails the dump, naming the primitive
([sealing.md](sealing.md) argues why nothing is lost).

## A reconstruction entry rewrites a whole `Value`

An entry is a slot offset and a constructor tag. A pointer relocation's target
lies inside the image, so it rewrites one payload word and leaves the tag the
canonical bytes already carry. A reconstructed value comes from the hydrating
instance instead, and neither of its words is known at dump time — so the entry
rewrites both, and the dumper leaves the slot zero.

A tag is a kind in its high word and that kind's argument in the low one, so a
constructor added later needs no re-encoding. These kinds ship. The default
traitset names the heap tag whose table to look up. An instance whose trait
tables are not built refuses the load by name, rather than writing nil into a
traits slot and leaving a value that answers no protocol. The standard-stream
port names which stream, and the hydrating instance opens a fresh one. That
second constructor allocates, so its value lands in a companion region and the
edge into that region is counted like any other.

## The watermarks bound what a fresh instance may mint

Process-local counters reach the body. One mints parameter ids from zero, and
another mints static region slots, the region operands the lowerer writes into
bytecode.

A parameter is compared by id and nothing else. An instance minting from its
own start would therefore hand out an id the body already uses, and a new
parameter would share `*stdin*`'s id. The header records one past the highest
parameter id the body carries. A body that carries no parameter records zero.

A hygiene scope needs no watermark. Its id names the unit that minted it
([syntax.md](../syntax.md)), so an instance mints an id the body carries only
by expanding that same unit.

A static slot collides harmlessly, because a slot is a key within one function.
Its watermark exists for parity: an image boot must emit the bytecode a source
boot emits ([boot.md](boot.md)). A source boot compiles user code with the
counter where the boot's own compiles left it, so a boot image records that
mark rather than the highest slot its body holds. The mark is never lower, so
it also clears every slot in the body. It is taken once, when the boot ends, so
two dumps of one boot state write one file whatever compiles between them. An
image of any other graph records zero, because no compile waits to start from
its counter.

Hydration raises the process's parameter counter and static-region counter to
their watermarks.

## Fingerprint: regenerate, never migrate

`HeapObject` is `repr(u64)`: an object's first word is its `HeapTag`, and
each variant's fields follow in declaration order. A build's features cannot
move the tag, which a `repr(Rust)` enum lets rustc hide in a niche of its
largest variant. The field types, `TableKey` and the syntax node are still
`repr(Rust)`, and opcode discriminants are source-order-dependent. An image is
therefore valid only for a binary whose layout agrees with the dumper's. The
fingerprint records the format version,
the rustc version and target, the OS base page size, `size_of`/`align_of` for
`Value`, `HeapObject` and `RegionSlice`, `CURRENT_EPOCH`, every tag a `Value`
can carry, both instruction sets, and the probed layouts below.

A `Value` crosses as its two words, in every slot that holds one and in the
header's root, so the tag keeps the dumping build's numbering. A build that
renumbers a tag reads a stored `@array` as another type, and no layout probe
sees that. The fingerprint therefore records each tag with its name
([values.md](../values.md) owns the encoding).

An instruction set is recorded as its length and a hash of its names in byte
order. A payload's bytecode and its LIR body's nodes store opcodes as bytes,
so a build that renumbers either set reads every body instruction as a
different one, and no layout probe can see that. A `prim_id` needs no entry,
because a primitive travels by name, as described above.

The fragment encoding is an input for the same reason. A payload's body
fragment is the bytes `bincode` wrote for a `LambdaFragment`
([region/template.md](../region/template.md)), and a build whose fragment
types changed shape reads those bytes as another body, or as none. No layout
probe sees a serde shape, so `FRAGMENT_ENCODING` names it, and the payload's
fingerprint component records the number. An image written under another
encoding falls back to a source boot rather than grafting a body it cannot
read.

The boot sources are not fingerprint inputs. An image built before
somebody edited stdlib.lisp has a layout this binary can map and a library it
must not answer with. So the boot configuration carries a digest of its sources
in the body and refuses a mismatch there ([boot.md](boot.md)). Recording them
here instead would invalidate every image — a user's environment image included
— the day the standard library changed a line.

The base page size earns its place because the file's geometry is built from
it. The pages section starts at a base-page boundary, and every page size in
the page table is a multiple of it. Two machines can agree on the target
triple and still disagree here — arm64 Linux ships both 4 KiB and 64 KiB
kernels. Recording the size turns that case into a fingerprint mismatch, which
falls back to sources, instead of a page table the reader rejects as corrupt
or an offset `mmap` refuses.

Size and align alone do not pin field offsets. The fingerprint therefore also
records the probed layout of every variant the dumper can emit: the heap
objects, and the `TableKey` variants a struct entry carries. A probe records
the discriminant byte and each leaf field's offset and length
([measurements.md](measurements.md) records the probe mechanism and the
measured layout). It records the field offsets of every record the dumper
assembles as well: a syntax node, a code payload, the payload's LIR body, and
the LIR records the body names, and the width of the scope ids a node
lists. A build whose layout reorders a field or
moves the discriminant fails the fingerprint instead of hydrating garbage, so
the two-stage embed build cannot pass with a shifted layout. The same extents
drive slot canonicalization ([dumping](dumping.md)).

On mismatch the loader falls back — the `include_str!` sources never go away,
so the image is an optimization, not a correctness dependency. Images are
regenerated, not migrated; epochs stay a source-level concept. An environment
image is binary-locked: durable cross-version data belongs in files or RDF,
and the manifest is designed so a tool running the *old* binary can export
bindings as source. State that limit to users rather than promising migration.
