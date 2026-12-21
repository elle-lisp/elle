# Sending a region: the plan

<!-- audited: 2026-12-20 -->

The order the send design lands in, the pins each milestone lands with, and
the risks still open.

[The send design](../send.md) owns the argument, and
[mutable stores in region pages](../mutable.md) owns the foundation. The first
seven milestones and the tenth have landed.

## Landing order

Each milestone lands green on its own, and each deletes the machinery it
replaces in the same change.

1. **mutable**: the foundation, landed ([the foundation](../mutable.md)).
2. **policy**: the walk takes a policy, copies mutable values, and runs the
   finish pass ([the walk](walk.md)). Boot keeps the answers it gives today.
   The other three columns are written and tested before any caller selects
   them. The carried rows wait for the parcel.
3. **parcel**: the reserved slot, the carried entries, detach and attach
   ([the parcel](parcel.md)). The parcel's first callers are tests that move
   one between two runtimes.
4. **spawn**: `sys/spawn` moves its closure as a parcel, and the worker moves
   its result back as one ([spawn and join](spawn.md)). `SendBundle` leaves the
   thread handle. A channel half crosses as a carried entry, and a channel
   message is still the value itself.
5. **channels**: the message type, the shared record, the sealed send and the
   staged buffer ([channels](channels.md)). The foreign-heap guards in
   `chan/send` and `chan/recv` go.
6. **bytes**: `image/encode` and `image/decode`, over the bytes column
   ([bytes](bytes.md)). [Fleet's store](../fleet/plan.md) waits on this
   milestone. The `image` plugin's codec pair becomes `image/to-bytes` and
   `image/from-bytes`, so no plugin doc shadows the two.
7. **delete**: `src/value/send` goes, with `SendKey`, once nothing moves a
   `SendValue`.

Three milestones follow them. The tenth has landed, and the eighth and ninth
wait:

8. **stores**: the layout probe, the emit pass and the verifier learn the
   mutable stores, the B-tree node and the capture cell, and the bytes column
   admits them. The fingerprint changes once, and the environment
   configuration's opt-in needs the same emit pass.
9. **layers**: a message stops copying what the boot image provides, and
   writes a reference into the layer beneath, as an environment dump does
   ([image.md](../image.md)). A spawned closure that calls `map` then carries
   no copy of `map`. The copying send stays its fallback.
10. **detach**: a send that holds a value's only reference moves the value's
    own region, with no copy, landed ([detach in place](detach.md)). The
    copying send stays its fallback.

## What each milestone sweeps

A milestone changes the documents that state the behavior it changes.

| Milestone | Documents |
|-----------|-----------|
| policy | [sealing](../image/sealing.md) and [dumping](../image/dumping.md), which say the dumper refuses a mutable value |
| parcel | [diagnostics](../region/diagnostics.md) and [the runner's gauges](../../test-gauges.md), which list the reclaim counters |
| spawn | [threads](../../threads.md), [traits](../../traits.md), [the test runner](../../test-runner.md), [the value module](../../../src/value/AGENTS.md), [merging](../region/merging.md) |
| channels | [threads](../../threads.md), and the foreign-shell rule in [mutable stores](../mutable.md) |
| bytes | [sealing](../image/sealing.md), which says a parameter's id crosses unchanged |
| delete | [values](../values.md), [the syntax tree](../syntax.md), [foundations](../image/foundations.md), [symbols](../symbol.md), [LIR](../lir.md), [code objects](../region/template.md), [the heap-type recipe](../../cookbook/heap-types.md) |
| detach | [the parcel](parcel.md), [channels](channels.md), [spawn and join](spawn.md), [what a call hands its callee](../region/handoff.md), [effects](../region/effects.md), [bytecode](../bytecode.md) |

At the spawn milestone a user trait table crosses on every variant that
carries one, a string, a closure, a syntax object and a channel half included.
[Traits](../../traits.md) already says so.

## Test plan

A pin that fails today names the failure it shows. A pin that holds today
guards a behavior its milestone must keep.

### mutable

- **Growth.** An `@array`, an `@string`, an `@bytes`, a `@set` and a `@struct`
  each grow past three doublings, and every element reads back.
- **Gauges.** A loop that pushes onto one store raises `arena/page-claims`. A
  Rust-heap store keeps the count flat, because `realloc` serves its growth.
- **Teardown.** A store in region pages has no destructor, so its variant
  leaves a region's destructor list for its reference list.
- **Foreign shells.** A growing write to a store whose shell lies in another
  heap panics, and the panic names the cause.
- **Borrows.** A write while a Rust-side read of the same store is live panics,
  as a `RefCell` does. Two dumps of one `@array`, one of them taken while
  a read is live, are byte-identical, because a dump writes the count as zero.
- **Copies stay copies.** A mutation through a `with-traits` copy leaves its
  source unchanged, and a write's payload survives a growth of the store it was
  read from while the write waits.
- **Benchmark.** An `@set` add and delete, and a `@struct` put and delete, run
  at 10³, 10⁴ and 10⁵ random keys beside std's `BTreeSet` and `BTreeMap` on the
  same keys. At 10⁵ each stays within twice std's time. The bound gated both
  tree steps, and an `@set` on a sorted extent fails it.

### policy

- **The table.** One value per row of the policy table, sealed under each
  column. Every refusal names the variant and the policy. Every admission
  reads back equal from the scratch region.
- **Counter-factual.** Boot refuses an `@array` that the move column admits,
  so one function with one column per policy is what the test reads.
- **Cycles.** An `@array` that holds a closure that captures the `@array`
  seals to one `@array`. The same holds for an `@set`, an `@struct` and a box.
  Without the reservation, the closure names a second copy.
- **Sorted again.** Seal an array of a closure `b` and a set of closures `a`
  and `b`, where `a` ranks first. The walk copies `b` first, so the copied set
  is out of order until the finish pass sorts it.
- **The limit.** A seal under an object limit below the graph's size succeeds,
  and the limit stands afterward.
- **A refusal is clean.** A refused seal leaves the heap's region count and
  object count where they were.
- **Boot is unchanged.** The boot image is byte-identical before and after
  the milestone.

### parcel

- **Two stores.** Seal a list of heap strings in one runtime, detach it, attach
  it to a second runtime on the same thread, and drop the first runtime whole.
  The second reads every string. Read the first runtime's pointer instead, and
  the read faults.
- **No decode.** Attaching a parcel of 10⁴ objects claims no page in the
  receiving store. A decode would claim a page per page sent.
- **Pages.** The attached region names the receiving store in every page
  header, and the `backed_bytes` gauge reads the same before and after the move.
  A parcel dropped unattached returns the gauge to its baseline.
- **Names.** The receiver prints a symbol and a keyword it never interned.
- **Carried.** A sender in a parcel delivers to its receiver after the attach.
  Two references to one sender attach as one value. A parcel dropped unattached
  disconnects its sender.
- **Sorted containers refuse a carried member.** A set that holds a sender
  fails the seal by name.
- **Assertions.** Detaching a region with an outgoing edge panics, and the
  panic names the edge.
- **Teardown.** Under `--trace=guardfree`, the attached region's free releases
  each default-traits reference once and runs each carried destructor once.
- **Counters.** A store's mints, frees, detaches and attaches balance after a
  seal, a move and a free.
- **Hydrated code.** A closure hydrated from an image crosses in a parcel, with
  its child code objects, and runs in the receiving store.

### spawn

- **Join identity.** Two joins of one handle answer one object: `%identical?`
  holds, and a push through the first answer shows through the second. Today
  each join builds a fresh copy, so `%identical?` is false.
- **A copied handle.** A `with-traits` copy of a handle joins the same object
  after the original handle is gone.
- **Copy semantics.** A worker that mutates a captured `@array` leaves the
  spawner's copy unchanged, and the spawner's later mutation is invisible to
  the worker.
- **Sharing.** A closure that captures one `@array` twice pushes through one
  capture and reads through the other in the worker. Today it reads two arrays.
- **Process-wide state.** A closure whose signal names a declared bit crosses a
  spawn, and the worker raises that signal by name.
- **Origin.** `meta/origin` of a spawned closure answers its span in the
  worker. Today it answers nothing.
- **Traits.** A user trait table on a string and on a closure crosses a spawn.
  Today it is dropped.
- **Keys.** A struct keyed by a pair, bytes, a set and a struct crosses a
  spawn. Today the spawn refuses it.
- **A copied handle outlives its original.** Under `--trace=guardfree`, a
  `with-traits` copy joins after the original handle's region is freed.
  Without the scan's thread-handle arm the box frees with that region, and the
  join faults.
- **Refusals.** A closure that captures a file port or a fiber fails its spawn
  with `:send-error`. A worker whose result is a fiber fails its join with
  `:thread-error` and `:cause :unsendable`, and a worker that raises fails its
  join with no cause. No pin reads a refusal's message.
- **Bounded memory.** [The worker heap pin](../../../tests/worker_heap.rs)
  holds: a program that spawns workers in sequence peaks at its largest worker.
  An unjoined handle that dies releases its parcel's pages.
- **The runner's fallback.** A form whose value cannot cross still runs
  in-process, so both runner fixtures for an unsendable value pass. The runner
  chooses that path by the error and its cause alone.

### channels

- **The crash.** A worker sends a heap string on a channel and exits, and the
  receiver reads the string after the worker's heap is gone. Today the process
  faults with SIGSEGV, in release and in debug.
- **The buffer.** A worker enqueues two heap strings on a channel of its own,
  answers the receiver as its result, and exits. The joiner receives both, in
  order. Today it faults, because crossing does not seal the buffer.
- **A filled queue.** A thread enqueues heap messages, then spawns a worker
  with the receiver. The worker receives every one, in order, before any
  message sent after the spawn.
- **Local channels share.** On a channel that never crossed, the received
  message is `%identical?` to the sent one. Sealing every send would break this
  pin.
- **A refused crossing changes nothing.** A receiver whose buffer holds a fiber
  fails its spawn with `:send-error`. The channel still shares: the fiber is
  still received, and a later message is `%identical?` on receipt.
- **A refused send.** `chan/send` of a fiber on a crossed channel raises
  `:send-error` and enqueues nothing.
- **Crossed channels copy.** A push into an `@array` after its send is
  invisible to a receiver on another thread, and an immediate arrives as
  itself.
- **Carried halves.** A sender that rides inside a message on a crossed channel
  delivers to its receiver on the first thread. Its own channel has crossed, so
  a message the first thread then sends on it arrives there as a copy.
- **One store.** In a debug build, a receive that meets a heap message of
  another store panics, and the panic says so. Today the receive answers the
  message.

### bytes

- **Round-trip.** Every row the bytes column admits encodes and decodes to an
  equal value, in a fresh process as well as in the encoding one: a list, a
  string, bytes, an array, a set, a struct, a float, a symbol, a keyword, a
  syntax object and a parameter the boot made. A closure that captures a cell
  no code assigns answers in the decoding process what it answers in the
  encoding one, and so does a closure that reads `*stdout*`.
- **Determinism.** Two encodings of one graph are byte-identical.
- **Refusals.** A channel half, a closure that names a declared signal, a
  mutable store, an assigned capture cell, a parameter made after boot, a set
  of closures and a fiber each fail the encode with `:image-error` and
  `:cause :unsendable`. No pin reads a refusal's message.
- **The lock.** Bytes with one fingerprint byte flipped fail the decode with
  `:cause :fingerprint`, and the heap's region count stays where it was.
- **No residue.** A decode leaves no file in `TMPDIR`.
- **Lifetime.** A loop of decodes, an immediate root's among them, holds the
  heap's region count flat once each answer is dropped.
- **One mark.** A source boot and an image boot leave the parameter counter at
  one mark.

### detach

[Detach in place](detach.md) lists its pins.

### delete

- **A received closure.** A closure sealed in one runtime and attached to a
  second lies on the second runtime's heap, its code payload included, and on
  none of the first runtime's pages.

## Open risks

1. **Join identity is a change users see.** A program that mutated one join's
   answer and expected the next join to be fresh reads the mutation. The
   corpus has no such program.
2. **Fills by insertion.** A reserved `@set` or `@struct` fills one entry at a
   time. Measure a 10⁵-entry `@struct` crossing a spawn against the bundle it
   replaces, before the spawn milestone lands.
3. **A channel that holds its own half.** A parcel in a channel's prefix or
   buffer can carry that channel's last receiver. The channel then owns the
   parcel that owns it, and no pool discards the pages until the process ends.
4. **Boot keeps source order.** A boot graph that held a set or a struct
   whose order reads an address would hydrate out of order. No pin shows that
   the boot graph holds none.
