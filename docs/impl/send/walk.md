# Sending a region: the walk

<!-- audited: 2026-11-29 -->

How the dumper's copying walk takes a policy, copies mutable and carried
values, and settles each sorted container.

[The send design](../send.md) owns the policy table, and
[sealing](../image/sealing.md) owns what the boot column accepts. Everything
here is implemented, and [the parcel](parcel.md) holds what a seal carries.

## One walk, one policy

The walk in [copy.rs](../../../src/image/dump/copy.rs) takes a `Policy`: boot,
environment with its opt-in, move, or bytes. A policy answers one question,
`verdict(class)`, where a class is a row of the policy table. Each arm of the
walk matches on the verdict, and no arm names a policy. A new configuration is
then a new column of one function, and the compiler lists every row it must
answer.

The walk and its finish pass become one entry point, `seal`. It takes the
heap, the display memo, the root and the policy. It answers the copied root,
the scratch region, the name table, the reconstruction entries and the carried
entries. A dump is `seal` then the emit pass. A parcel is `seal` then a detach
([the parcel](parcel.md)).

[copy.rs](../../../src/image/dump/copy.rs) is over the source cap, so it takes
no new arm. Its catch-all arm hands a mutable variant, a capture cell, an
external and an FFI type descriptor to arms in files of their own, and the
policy and the finish pass each get a file.

## A mutable value is reserved, then filled

A mutable value is its shell's address. A closure that captures the container
it is stored in re-enters the walk at that container. So the walk reserves the
shell, enters it in the visited map, and only then walks its contents, as the
closure arm does. A second visit answers the one copy.

| Variant | Reserved as | Filled by |
|---------|-------------|-----------|
| `@array` | an empty `@array` | one `extend_with_incref` of the copied elements |
| box, capture cell | a shell that holds nil | `lbox_store_with_rebind`, `capture_store_with_rebind` |
| `@set`, `@struct` | an empty shell | the finish pass, through `set_add_with_incref` and `struct_put_with_rebind` |
| `@string`, `@bytes` | nothing | built whole, because bytes name no value |

Every fill goes through the tracked funnels in
[mutate.rs](../../../src/value/arena/mutate.rs). A copied value lies in the
scratch region with its container, and the funnels count no self-edge, so the
scratch region records no edge at all. The walk writes no store directly.

A capture cell's origin copies unchanged. A cell the column snaps copies its
content instead, with no cell between ([sealing](../image/sealing.md)). A store
that a Rust-side write holds borrowed refuses the seal by name.

A fill by insertion builds a tree one entry at a time, where the store's own
build loads sorted entries into exactly the nodes they need. A build that fills
a reserved shell is the later optimization, and [the plan](plan.md) lists it.

## A carried value is a reserved slot

The move column carries a channel half, an FFI type descriptor and a
standard-stream port. For each one the walk reserves an object slot in the
scratch region and answers a value that points at it. The slot is counted and
listed nowhere: no destructor list and no reference list names it, so no scan
reads it. The walk records the slot's address with the Rust-side object:

| Source value | The entry holds |
|--------------|-----------------|
| `chan/sender` | a clone of the crossbeam sender, and the channel's shared record |
| `chan/receiver` | a clone of the crossbeam receiver, and the channel's shared record |
| a standard-stream port | which stream |
| an FFI type descriptor | a clone of the descriptor |

An entry also holds what the source's traits slot crosses as: the copy of a
user table, or the tag of a default traitset, which the attach resolves. Every
entry is `Send`, and none holds an `Rc`. A closed channel half refuses the send
by name.

The visited map keys the source object, so two references to one sender arrive
as one sender. Under the move column a parameter's standard-stream default
takes this route too. A parcel therefore needs no companion region, and its
only reconstruction entry is a default traitset, which is a lookup.

## The finish pass

The finish pass runs when the root's copy returns. Every copy is complete by
then, which a compare needs: a pair the walk reserved and has not filled reads
as a pair of nils. The pass settles each set and struct in the order its copy
completed, so a container nested in another settles first.

1. It refuses a set or struct whose order reads a carried slot. An external
   ranks by its handle, which exists only after the attach, and a fill or a
   sort would read the empty slot.
2. It fills each reserved `@set` and `@struct` from its copied entries.
3. It asks the policy about each set and struct whose order reads an address.
   The move column sorts an immutable one again, because a closure, a
   parameter and a syntax object rank by address, and a copy has a new address.
   The bytes column refuses one, mutable or not, because an image's pages land
   at new offsets.

A set's order reads an address when a member does, and a struct's when a key
does. A value reads one when it ranks by address, or holds such a value through
an array, a pair, a set, a struct or a box, which compare by content. A carried
slot is read the same way, through the same containers. The sort in step 3
runs in place on the copy's slice, which is scratch memory only the
walk has seen. A filled store needs no sort, because each insertion compares
the copies.

The boot and environment columns keep the order the copy has, the answer the
dumper gives today. `SendKey` refused every struct key that is a pair, bytes, a
set or a struct. The walk copies those, because each ranks by content.

## Code under the move column

- A closure whose signal or squelch mask names a declared bit copies as it
  stands.
- A native-fn crosses as its id, with no name check.
- A code payload that names a WASM dispatch index copies with the index
  cleared. A payload with a dispatch index and no bytecode refuses the send.
- The defining span, the LIR, the fragment and the child table cross as body
  data, as they do in an image. So `meta/origin` answers on the far side, where
  a `SendBundle` dropped the span.

## The object limit

The walk allocates in the sender's heap, and `SendBundle` allocated outside it.
A heap under an object limit would refuse an allocation in the middle of a
copy. So `seal` lifts the limit for its own run and restores it, as the
interpreter does around its error path. The scratch region leaves the heap's
object count when it detaches.

## A refusal

A refusal is `ImageError::Unsupported`, and its text names the variant and the
policy. A refused walk frees the scratch region, drops the carried entries and
changes nothing else. Each route raises an error of its own, and words its
message around the text:

| Route | Error | Message |
|-------|-------|---------|
| `sys/spawn` | `:send-error` | `spawn: cannot send <what>` |
| a worker's result | `:thread-error`, `:cause :unsendable` | `cannot send the result: <what>` |
| `chan/send` on a crossed channel | `:send-error` | `chan/send: cannot send <what>` |

A spawn and a send refuse before anything runs. A result's refusal comes after
the worker ran, so it stays a thread's failure, and its cause says why. The
test runner reads the error and the cause to choose its in-process path, and
never the message ([the test runner](../../test-runner.md)).

## Where the code lands

| File | Change |
|------|--------|
| [dump/mod.rs](../../../src/image/dump/mod.rs) | `seal`, and `dump_into` as `seal` then emit |
| [copy.rs](../../../src/image/dump/copy.rs) | the walk holds the policy, and its catch-all hands off |
| [code.rs](../../../src/image/dump/code.rs) | the signal and WASM checks ask the policy |
| [crossing.rs](../../../src/image/dump/crossing.rs) | a parameter's default asks the policy |
| new, beside them | the policy, the mutable arms, the carried arms, the finish pass |
| new, beside [regionpool.rs](../../../src/value/fiberheap/regionpool.rs) | the reserved object slot |
