# Sending a region: detach in place

<!-- audited: 2026-12-24 -->

How a send that holds a value's only reference moves the value's own region,
with no copy, and when it falls back to the copy.

[The send design](../send.md) owns the argument, [the parcel](parcel.md) owns
detach and attach, and [the walk](walk.md) owns the copy this path skips. The
copy stays the fallback for every value this path refuses.

## Two conditions

A send detaches a value's own region instead of copying it when both hold:

1. **The send holds the only reference.** No other holder can read the value
   after the send, so moving the pages takes nothing from the sender.
2. **The region is the whole graph.** Every pointer inside it points into it,
   so the parcel owns everything the root reaches.

A value one native builds meets the second condition: a fresh string, an
`@bytes`, a `json/parse` tree, a `string/split` array. A value whose parts came
from separate calls does not, because each call's result lies in a region of
its own ([the region model](../region/model.md)).

## Who holds the only reference

| Send | Why the send holds it |
|------|-----------------------|
| `chan/send` | the call moves the frame's reference to the message, where the call is the message's last use |
| `sys/spawn`, `sys/spawn-vm` | the call moves the frame's reference to the closure, on the same terms |
| a worker's result | the worker's heap drops after the seal, so nothing the worker runs reads the result again |

A closure never meets the second condition, because its code payload lies in
its compile unit's code region. So a spawn takes the move and then copies. It
takes the move so that every send reads one rule.

## A native takes a move

A call offers to move the frame's reference into its callee where the call is
the argument's last use ([what a call hands its callee](../region/handoff.md)).
A native receives the offers at the positions its `PrimitiveDef::takes` lists.
`chan/send` lists the message, and both spawns list the closure. The list is
apart from the region effect, because taking a move says nothing about where
a value escapes: a spawn copies its closure, and its effect stays `Fresh`
([effects](../region/effects.md)).

The offer is the same on every call shape. `Call`, `SuspendingCall` and
`TailCall` each carry it, on the interpreter and in compiled code. A tail call
to a native keeps the frame, so the offer names the slot its fall-through
releases.

The native's ctx answers whether position *i* was offered. A native takes an
offer only on the path where the reference stays with it: the detach below, or
a local channel's buffer. The dispatch reports each position the native took,
and the frame stamps that slot `nil`, as it does for a closure callee. A native
that takes nothing leaves the call as it was, so a tier that offers nothing
stays correct. The WASM tier counts no references and offers nothing.

## The detach

`Parcel::detach_owned` takes the heap, the display memo and the root, and
answers a parcel or nothing. It changes nothing when it answers nothing.
`Parcel::seal_owned` tries it, then seals a copy as [the parcel](parcel.md)
says, and a worker's result goes through it. A native calls `detach_owned` at
an offered position, takes the offer when a parcel comes back, and seals a copy
when nothing does.

It first checks the region the root lies in:

| Check | Refuses |
|-------|---------|
| the root is a heap value with a counted region, at one reference | a value another holder counts |
| the region owns no child, has no owner and has no incoming edge | a member of the ownership forest, or a value another region holds |
| it is no hydrated image | the pages of a mapping |
| each outgoing edge ends at the region of a default traitset | a value with a part in another region |

Then it reads every object the region lists, and the root:

| Object | Admitted when |
|--------|---------------|
| a pair, an array, a string, bytes, a set, a struct, each mutable twin, a box, a float | every value it holds lies in the region, or is an immediate |
| any other variant | never; the copy decides it |
| a `traits` field | nil, or one of this heap's default traitsets |
| a mutable store | no write runs on it |
| a string or bytes | its payload lies in the region, so a view refuses |

A symbol or keyword the region holds, a struct key included, leaves its
spelling in the parcel's name table, as the walk records it.

Every check passes before anything changes. Then the detach clears each
`traits` field that names a default traitset, records it as a default-traits
entry, and releases the edge it held. It also clears what each string's
[grapheme cache](../graphemes.md) holds for the sender's Unicode generation
alone. The region is then sealed by the terms of [the parcel](parcel.md), and
`detach_region` moves it out.

The parcel carries no carried entry, because a carried value owns memory
outside the pages and the region check refuses it. A set or struct keeps its
order, because no address changes.

## Each send

- **`chan/send` on a local channel.** A taken move is the buffer's reference,
  so the send takes no retain of its own ([channels](channels.md)).
- **`chan/send` on a crossed channel.** A full channel answers `[:full]`
  before the detach. A detached message enqueues as a parcel, and a race that
  fills the channel after the check drops it.
- **`sys/spawn`.** The spawn tries the detach, then the copy.
- **A worker's result.** The worker tries the detach, then the copy, before it
  releases its receive region ([spawn and join](spawn.md)).

## What a program sees

Nothing changes in what a program reads. The sender never reads the value
again, and the receiver reads the same value a copy would hold. A detached send
claims no page, and `arena/detaches` counts it as it counts a sealed copy
([diagnostics](../region/diagnostics.md)).

## Pins

| Pin | Shows |
|-----|-------|
| a crossed `chan/send` of a fresh 900,000-byte string | it claims no page in the sender, and the receiver reads every byte |
| `Parcel::detach_owned` of a fresh 1 MiB `@bytes` | it claims no page, and a second heap attaches every byte |
| the same send where a later form reads the message | the send copies, and both sides read their own bytes |
| a send of an array that holds a string built by another call | the send copies |
| `Parcel::seal_owned` of a fresh string at one reference | it claims no page, and a second heap attaches the string |
| a worker that answers a fresh string over 8 bytes | the join reads it |
| a local `chan/send` with a taken move | the region count after the receive matches a send without the move |
| a tail-position send, `(fn [c x] (chan/send c x))`, with the graft off | the tail call offers the move, and the send detaches |
| a refusal at each row of both tables | `detach_owned` answers nothing and the heap's region count stays |
| the lowerer's offers to a native | a native receives offers at the positions it takes, and any other native none |
| guardfree over each send | no page the sender freed is read |

## Where the code lands

| File | Change |
|------|--------|
| new, beside [the parcel's module](../../../src/image/parcel/mod.rs) | `detach_owned`: the checks, the names and the default-traits entries |
| [regionstore/parcel.rs](../../../src/value/fiberheap/regionstore/parcel.rs) | release a default-traits edge, and the region checks as a question |
| [def.rs](../../../src/primitives/def.rs) | `takes`, the positions a native may take a move at |
| [handoff.rs](../../../src/lir/lower/control/call/handoff.rs) | offers to a native, at the positions it takes |
| [tail.rs](../../../src/lir/lower/control/call/tail.rs) | a tail call's offers to a native |
| [handoff.rs](../../../src/vm/call/handoff.rs) | the positions a native takes |
| [natives.rs](../../../src/vm/core/region/natives.rs) | the dispatch hands the ctx its offers and answers what it took |
| [callops.rs](../../../src/jit/calls/callops.rs), [tail.rs](../../../src/jit/calls/callops/tail.rs) | both helpers report a native's taken positions |
| [prims.rs](../../../src/primitives/chan/prims.rs), [worker.rs](../../../src/primitives/concurrency/worker.rs), [concurrency.rs](../../../src/primitives/concurrency.rs) | each send tries the detach first |
