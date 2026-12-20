# Sending a region: spawn and join

<!-- audited: 2026-12-20 -->

How `sys/spawn` moves its closure to a worker as a parcel, how the result
comes back, and what keeps a joined result alive.

[The send design](../send.md) owns the argument, and [the parcel](parcel.md)
owns seal and attach. [Threads](../../threads.md) states what a program sees.
Everything here is implemented except [detach in place](detach.md).

## The closure goes out

`sys/spawn` seals the closure it was given, after
[detach in place](detach.md) refuses it. The value is already a heap value, so
the spawn builds no second closure to send. A refusal raises `:send-error`
before any thread starts.

The worker thread owns the parcel from its first instruction. It boots as it
does today ([booting](../image/boot.md)), then attaches the parcel. The
attached region is the worker's **receive region**: it takes the place of the
region the worker mints today to rebuild a bundle into. The root is the
closure the worker runs.

What the worker builds around the closure does not change. Each captured local
still gets a capture cell in a region of its own, and the closure still enters
through its template's code with the executing-closure register set.

## The result comes back

When the body answers a value, the worker moves it into a parcel, then
releases the receive region. It detaches the result's own region where
[detach in place](detach.md) admits it, and seals a copy otherwise. The seal
copies whatever the result shares with the receive region, and a detach refuses
a region with an edge into it, so the release leaves the parcel whole. The worker stores
the outcome before it signals completion, as it does today:

| Outcome | Holds | A join answers |
|---------|-------|----------------|
| `Ready` | the result's parcel | the value, after the first join attaches it |
| `Joined` | nothing | the value in the handle's box |
| `Unsendable` | a message | `:thread-error` with `:cause :unsendable` |
| `Failed` | a message | `:thread-error` |
| `Killed` | nothing | `:killed` |

A result the move policy refuses is an `Unsendable` outcome, which
`sys/thread-state` answers as `[:unsendable message]`. An unjoined handle that
dies drops its outcome, and a `Ready` outcome unmaps its parcel's pages. The
worker's heap tears down whole when its thread ends, and the parcel's pages
are no longer part of it.

## A box holds the joined result

A parcel's pages enter one heap once. So the first join attaches them as a
region of the joiner's heap, and every later join must answer the same value.
That region has to stay alive while the handle lives and free when it dies.

A region stays alive while a counted reference names it. The outcome slot is
an `Arc` the handle shares with the worker thread, and the free-time scan
cannot see a value inside it. `with-traits` copies a handle into a second heap
object that shares the slot.

So `sys/spawn` allocates an ordinary box beside the handle, holding nil, and
the handle carries it in a field of its own.

1. The first `sys/thread-state` that finds `Ready` takes the parcel, leaves
   `Joined`, and attaches the parcel.
2. It stores the root in the box with `lbox_store_with_rebind`, which counts
   the reference from the box's region.
3. It releases the reference the attach answered, and answers `[:ready value]`.
4. A later call finds `Joined` and reads the box.

An attach that refuses leaves `Failed` with its message. A result that is an
immediate has no region, and step 3 releases nothing.

The cross-reference scan in
[introspect.rs](../../../src/value/fiberheap/regionpool/introspect.rs) has a
thread-handle arm that reads the box field. A `with-traits` copy of the handle
therefore counts its own reference to the box's region at allocation, like any
field. Every copy reads one box, so every copy answers one value.

When the last handle goes, the box goes, and the cascade frees the result's
region. No free path learns about thread handles.

`sys/thread-state` keeps its fresh region effect. Its answer is a new array in
the call's region that names a value in a counted region, which is the shape
`chan/recv` answers.

## What a program sees change

- Two joins of one handle answer one value, where each built a copy. A
  mutation through the first shows through the second.
- A message keeps its internal sharing and its cycles
  ([the send design](../send.md)).
- A struct keyed by a pair, bytes, a set or a struct crosses, where the spawn
  refused it.
- A sent closure answers `meta/origin` in the worker.
- A spawn's refusal is a `:send-error`, and a result's refusal is a
  `:thread-error` with `:cause :unsendable` ([the walk](walk.md)).

## The test runner

The runner ships a file's syntax to a worker inside a closure's captures
([the test runner](../../test-runner.md)). A syntax object is body data, so it
crosses in the closure's parcel with its spans and scopes. The mirror type that
carried it has no caller left.

A form whose value cannot cross runs in the runner's own process. The runner
tells that refusal from a worker's own failure by the error alone: a
`:send-error` from the spawn, or a `:thread-error` whose `:cause` is
`:unsendable` from the join. It never reads the message.

## Where the code lands

| File | Change |
|------|--------|
| [worker.rs](../../../src/primitives/concurrency/worker.rs) | attach in the worker, seal the result |
| [concurrency.rs](../../../src/primitives/concurrency.rs) | seal the argument, and raise `:send-error` on a refusal |
| [thread.rs](../../../src/value/heap/thread.rs) | the outcome holds a parcel, `Joined`, `Unsendable`, and the handle's box field |
| [stdlib.lisp](../../../src/stdlib.lisp) | `sys/join` raises an unsendable result's `:thread-error` with its cause |
| [build.rs](../../../src/primitives/ctx/build.rs) | the handle's constructor, which takes the box |
| [handle.rs](../../../src/primitives/concurrency/handle.rs) | the first join attaches, and later joins read the box |
| [introspect.rs](../../../src/value/fiberheap/regionpool/introspect.rs) | the thread-handle arm of the scan, which moves the pool's other questions to a file beside it |
| [exec.lisp](../../../src/test/exec.lisp) | the in-process fallback reads the error and its cause |
| [vocabulary.rs](../../../src/value/keyword/vocabulary.rs) | `send-error`, `cause` and `unsendable` |
