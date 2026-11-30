# Sending a region: channels

<!-- audited: 2026-11-29 -->

How a channel passes a value on one thread and a parcel across threads, and
seals its buffer when a receiver leaves.

[The send design](../send.md) owns the argument, and [the parcel](parcel.md)
owns seal and attach. [Threads](../../threads.md) states what a program sees,
and it changes with the milestone that lands this. Nothing here is implemented
yet.

## A message is a value or a parcel

```rust
pub(crate) enum Message {
    Value(Value),    // an immediate, or a heap value of the channel's home thread
    Sealed(Parcel),  // a heap message for a store that is not the sender's
}
```

`Message` takes the place of the wrapper around a bare `Value` in
[chan.rs](../../../src/primitives/chan.rs). An immediate rides as a `Value` on
every channel.

## The shared record

Every half of a channel shares one wake list today. That record grows into the
channel's shared state, and every half holds it:

| Field | Holds |
|-------|-------|
| the wake list | the wake fds of parked selectors, as today |
| the phase | local, crossed or sealed |
| the prefix | messages a receiver reads before the crossbeam buffer |

The phase only moves forward, and only the channel's home thread moves it out
of local: the thread every half lives on until the first one leaves.

| Phase | Means |
|-------|-------|
| **local** | no half has left the thread |
| **crossed** | a half has left, and the buffer may still hold the home thread's heap values |
| **sealed** | a receiver has left, and no home-thread heap value waits anywhere |

A thread's completion channel is born sealed. Its sender moves to the worker
with no walk, and it carries one integer.

## Send

1. An immediate enqueues as a `Value` in every phase.
2. On a local channel a heap value enqueues as a `Value`, with the retain it
   takes today.
3. On a crossed or sealed channel `chan/send` seals the heap value and
   enqueues the parcel. A refusal raises `:send-error` and enqueues nothing.

A full bounded channel answers `[:full]` before step 3 seals anything. A race
that fills the channel after the check drops the parcel.

## Receive

One function answers the next message of a set of receivers. It reads each
receiver's prefix first, in index order, and then the crossbeam buffer.
`chan/recv` and both select paths in
[select.rs](../../../src/primitives/chan/prims/select.rs) call it. A receiver
is disconnected only when its prefix is empty and crossbeam says so.

- A `Value` answers as it does today, and a heap value releases its retain
  after the result holds it. In a debug build the receive asserts that the
  value lies in the receiving store.
- A `Sealed` message attaches. The result array takes its reference to the
  root, and then the receive releases the reference the attach answered.

## A receiver's crossing seals the buffer

A message a receiver has not read yet may be a heap value of the home thread.
It is safe while every receiver is on that thread, and a crossed sender does
not change that. A receiver that leaves does.

The walk only records each half it carries. `Parcel::seal` settles them after
the walk succeeds, in two steps, so a refused send changes no channel.

**Stage.** For each carried receiver whose channel is not sealed:

1. Move every message in the crossbeam buffer to the back of the prefix. A
   receiver reads the prefix first, so the order holds.
2. Seal each heap `Value` in the prefix into a parcel, into a staged list. A
   refusal fails the whole send and leaves the prefix as step 1 left it.

A buffered message can carry a half of a channel this send is already staging.
The inner seal records that half and stages nothing for it.

**Commit.** Nothing here can fail.

1. Put each staged parcel in the place of its value, and release the retain
   that value held.
2. Set the phase of each carried receiver's channel to sealed, and of each
   carried sender's channel to crossed when it was local.
3. Wake every selector the channels list.

The drain needs a receiver, and a walk that carries a receiver holds one. A
walk that carries only a sender leaves the buffer alone, because every reader
is still at home.

The walk runs on the home thread before the parcel exists, and the parcel's
hand-off synchronizes the two threads. So no send on another thread precedes
the phase it reads.

A prefix message no longer counts against a bounded channel's capacity. A
channel can therefore hold its capacity again while a prefix drains.

## What a program sees change

- A heap message a worker sends outlives the worker.
- A push into an `@array` after its send on a crossed channel is invisible to
  the receiver.
- A fiber on the home thread that reads a crossed channel reads a copy.
- `chan/send` on a crossed channel raises `:send-error` on a value the move
  policy refuses.
- A channel that never leaves its thread behaves as it does today.

## Every route runs the walk

The phase is correct only when every value that reaches another thread passes
through the walk. The routes are a spawn's closure, a join's result, and a
message on a crossed channel. The debug assertion in the receive is the pin
that finds a route added without one.

## Where the code lands

| File | Change |
|------|--------|
| [chan.rs](../../../src/primitives/chan.rs) | `Message`, and the shared record on both halves |
| [wake.rs](../../../src/primitives/chan/wake.rs) | the wake list as a field of the shared record |
| [prims.rs](../../../src/primitives/chan/prims.rs) | the sealed send, the one receive function, and the guards that go |
| [select.rs](../../../src/primitives/chan/prims/select.rs) | both select paths through that function |
| [thread.rs](../../../src/value/heap/thread.rs) | the completion channel's shared record |
| the parcel's module | stage and commit |
