# Sending a region

<!-- audited: 2026-12-20 -->

A design where a value crosses a thread as a sealed region whose pages move,
and crosses a process as an image: one copy, and no decode.

This document owns the design argument and the message policy. The companions
carry the mechanism:

| Document | Owns |
|----------|------|
| [the walk](send/walk.md) | how the copying walk applies the policy, and what fails a send |
| [the parcel](send/parcel.md) | detaching a region from one store and attaching it to another |
| [detach in place](send/detach.md) | moving a value's own region, with no copy, where the send holds its only reference |
| [spawn and join](send/spawn.md) | the worker's receive region, and the box that holds a joined result |
| [channels](send/channels.md) | the crossed channel, the sealed send, and the buffer sealed at crossing |
| [bytes](send/bytes.md) | `image/encode` and `image/decode`, and what the bytes column refuses for now |
| [the plan](send/plan.md) | the landing order, the pins and the open risks |

[Mutable stores in region pages](mutable.md) owns the foundation this rests
on. The design is implemented, except the three later milestones
[the plan](send/plan.md) lists. The copy is [the dumper's](image/dumping.md),
and the bytes are [an image](image.md).

## Why a region

The image dumper already walks every heap variant into a sealed region. A send
that encoded a value another way would need a second walk of every variant, a
copy into that encoding and a rebuild of each object on the far side.

A channel that enqueued the value itself would let a receiver on another thread
read the sender's heap without holding a count on it. When the sending worker
exits, its heap tears down, and the receiver reads freed pages.

A process boundary needs bytes ([fleet](fleet.md)), and an image is bytes.

## A message is a sealed region

A send copies its root's graph once, with the dumper's walk, into a fresh
scratch region of the sender's heap. That region is **sealed**: every internal
reference is a self-edge, and no object in it owns memory outside its pages
([sealing](image/sealing.md)). Then the two transports part:

| Transport | Crosses to | After the copy | The receiver |
|-----------|------------|----------------|--------------|
| **move** | another store in this process: a worker, a joiner, a crossed channel | detach the region into a parcel | attach the parcel's pages |
| **bytes** | another process, a file, Redis, a socket | write the image sections | hydrate from an anonymous file |

The bytes transport is an image exactly: a data image whose root is the message
([the image file](image/format.md)). This design adds no format.

## A parcel moves pages

A **parcel** is a sealed region between two stores. It owns its pages, it is
`Send`, and Rust's move makes a second owner unrepresentable
([the parcel](send/parcel.md)).

No pointer is rewritten. Within one process a page keeps its address, so every
internal pointer of the sealed region stays valid. The sender pays one copy.
The receiver stamps each page and fills the slots the sender left for it, with
no allocation per object and no decode.

A region still belongs to one store at a time. A page pool is a per-thread
cache of process memory, so a moved page that frees goes to the receiver's
pool. A parcel nobody attaches unmaps its pages.

This document says **attach** for a store taking a parcel's pages. In the
region system, adopt names the ownership forest's link
([ownership adopts](region/adopt.md)), which is another operation.

## The message policy

The dumper's refusals become one table with four configurations. Boot and
environment are [the image's](image.md); move and bytes are the transports.

| Value | Boot | Environment | Move | Bytes |
|-------|------|-------------|------|-------|
| immutable data, syntax, the parameters a boot made, closures and their code | body | body | body | body |
| a parameter made after boot | body | body | body | refused |
| a mutable store ([mutable](mutable.md)) | refused | opt-in | body | refused |
| a capture cell of a binding no code assigns | snapped | snapped | body | snapped |
| any other capture cell | refused | opt-in | body | refused |
| a default traitset | rebuilt | rebuilt | rebuilt | rebuilt |
| a standard-stream port that is a parameter's default | rebuilt | rebuilt | carried | rebuilt |
| a standard-stream port anywhere else | refused | refused | carried | refused |
| a channel half, an FFI type descriptor | refused | refused | carried | refused |
| a declared signal bit, a native-fn outside the canonical tables | refused | refused | body | refused |
| a closure a WASM module built | refused | refused | body, less its dispatch index | refused |
| a set or struct whose order reads an address | source order | source order | sorted again | refused |
| a fiber, a thread handle, a file or socket port, an FFI handle or signature, a managed pointer, any other external | refused | refused | refused | refused |

- **Body** is a copy in the sealed region.
- **Snapped** is the cell's content with no cell between
  ([sealing](image/sealing.md)).
- **Rebuilt** is a reconstruction entry: the receiving instance answers the
  slot with a value of its own.
- **Carried** means the parcel holds the Rust-side object, and the attaching
  store builds the value around it in a slot the sender reserved
  ([the walk](send/walk.md)).

The move column admits what the bytes column refuses, because the signal
registry, the primitive registry, the file interner, the parameter counter and
the static-region counter are process-wide. A bit, an id or a file means the
same thing in every store of one process. So the move transport writes no
primitive or file stream, and raises no watermark. [Bytes](send/bytes.md) says
why the bytes column refuses a store, an assigned cell and a parameter made
after boot.

A hygiene scope needs no column. Its id names the unit that minted it, in
every instance ([the syntax tree](syntax.md)).

A closure a WASM module built carries bytecode beside its WASM body
([the WASM backend](wasm.md)). The move column copies it without the dispatch
index, and the worker runs the bytecode, as it does today.

## What a receiver sees

A message is a copy. A mutable store sent is a new store on the far side, and a
mutation on either side is invisible to the other, as it is today.

Sharing inside one message crosses with it. Two references to one `@array`
arrive as two references to one `@array`. A closure that captures the
container it is stored in arrives as that cycle.

A capture cell crosses as a cell under the move column, its origin unchanged.
A snap is the image's answer for a boot whose bindings are settled, and a send
can meet a cell its `letrec` has not filled yet.

Repeated joins of one thread answer one value
([spawn and join](send/spawn.md)). A mutation through the first answer shows
through the second.

A channel is **local** until a half of it leaves its thread, and **crossed**
after. A local channel passes the value itself, so fibers on one thread keep
sharing a message. A crossed channel passes a parcel
([channels](send/channels.md)).

## Bytes

Two primitives carry a value across a process boundary under the bytes column:
`image/encode` answers a value's image as bytes, and `image/decode` hydrates
bytes into a value, through an anonymous file ([bytes](send/bytes.md)).
Decoding is hydration, so it trusts its input as `dlopen` does
([hydration](image/hydration.md)).

The bytes are locked to the binary layout that wrote them, like every image
([the image file](image/format.md)). Data that must cross builds belongs in
files or RDF; this design provides no portable value format.

## Rejected alternatives

- **A second encoding of every heap variant, on the Rust heap.** A send pays
  two walks, two copies and an allocation per object, and a change to a heap
  layout is written twice.
- **Share regions between threads.** Region RC would pay an atomic on every
  increment, and a region would belong to several stores at once.
- **Encode every send as image bytes, in-process too.** Relocation and an
  anonymous file buy nothing where every address stays valid.
- **Copy the pages at the receiver.** A second copy of memory both threads can
  already address.
- **Build a carried value in a companion region.** Every slot that names the
  value needs a patch, and the walk cannot name a slot before it allocates the
  container. A reserved slot is an address that every reference already holds.
- **Let the sender build a carried value in the parcel's pages.** An external
  holds an `Rc`, which would be made on one thread and dropped on another.
- **Seal every channel send.** A fiber could no longer pass a port, a fiber or
  a shared `@array` to another fiber of its thread.
- **Refuse a receiver whose buffer holds heap messages.** A program that fills
  a queue and then spawns its consumers is the common shape.
- **Detach every region a value reaches, with no copy at all.** Each part needs
  a reference of the send's own, and each pointer into the sender's boot image
  needs a rewrite. [Detach in place](send/detach.md) moves a value whose graph is
  one region, and the copy takes the rest.
