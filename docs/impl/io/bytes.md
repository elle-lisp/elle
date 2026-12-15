# Where a stream operation's bytes live

<!-- audited: 2026-12-14 -->

A read lands in the caller's region and a write leaves from the payload's, and the operation holds both while the kernel works.

## A read lands in the caller's buffer

`port/read`, `port/read-line` and `port/read-exact` reserve their answer before
they yield: an `LBytes` in the region the call minted for its result. Both
backends hand the kernel that buffer's address. The ring puts it in the SQE, and
a pool worker passes it to `read(2)`. So the kernel moves each byte once, into
the region, and nothing in user space moves it again.

A `port/read` that comes back short of its count goes out again only on a
regular file, which the ring asks `fstat(2)` about. On any other descriptor
the short read is the answer, as a pool worker's one `read(2)` is
([I/O](../../io.md)).

The answer is that same buffer, truncated to the bytes that answer the request.
On a text port it is transmuted to a string in place. A byte past the answer —
beyond the newline, or past the Nth cluster — goes to the port's remainder
(`FdState`). The remainder is a Rust `Vec`, because it outlives this call's
region and belongs to the next read on the port.

The reservation itself is zeroed in the region. Building it from a `Vec` of
zeroes would stage the whole reservation on the Rust heap first.

## The port hands its remainder to the read

A read that the port's remainder cannot answer on its own still owns those
bytes: they come first in stream order. The submission moves the remainder out
of the port and into the operation, and copies it into the front of the caller's
buffer. The kernel then reads into the buffer behind it, so the bytes the answer
is cut from lie together in the region. A cluster that straddles the remainder
and the new bytes is counted where it lies.

The operation owns the remainder until it answers. A read that ends without
answering gives the remainder back to the front of the port's remainder:

- A cancel gives it back at once, not when the completion arrives. The next
  read on the port is often submitted before the cancelled one is reaped — a
  lost `ev/timeout` followed by another `port/read` — and it must see those
  bytes first.
- A read whose fiber is gone gives it back when its entry is retired. The port
  can still have another reader.
- A read that fails gives it back before it reports the error. A read that
  timed out has taken nothing from the stream.

The remainder moves rather than being copied, so each byte has one owner. A
second read submitted while the first is in flight finds no remainder to answer
from. It cannot hand out bytes the first read will also answer with.

A remainder as large as the buffer stays with the port. The completion joins it
to the new bytes outside the buffer, as the next section describes.

A `port/tty-reset` that puts a terminal's modes back throws the port's
remainder away inside `AsyncBackend::submit`, as a close does
([terminals](../../io/tty.md)). On stdin it asks the stdin worker to throw away
the bytes it holds. The worker takes that request in order, behind the reads
already asked of it.

## When the answer outgrows the buffer

What a read reserves is not a bound on what it answers with. A text
`read-exact` counts grapheme clusters, and a cluster is any number of joined
codepoints. So a read can need more bytes than any reservation holds.

When the buffer fills before a text `read-exact` has its count, the bytes move
to a `Vec`. On the ring that `Vec` is the port's remainder. On the pool it is
the worker's own. The completion then joins the parts and builds the answer at
its `Birthplace`, exactly as `read-all` does. Clamping to the buffer would
drop the bytes past it. The port has already taken those bytes from the kernel,
so nothing would be left to read them again.

A `read-line` whose buffer fills with no newline goes the same way. Its bytes
move to a `Vec`: the port's remainder on the ring, and the worker's own on the
pool. The read goes on into the buffer until the newline or the end of the
stream arrives. The completion joins the parts and cuts the line from the join,
so one call answers one line however long it is. Both backends answer this way,
so a line longer than 64 KiB is one answer on either one. Answering with the
full buffer instead would hand the caller a piece it cannot tell from a line:
`read-line` drops the newline from every answer, so nothing marks a piece as
one.

The submission answers from the remainder alone whenever it can, using
`frame::line_end` and `frame::exact_end`. The completion cuts with the same
two, so the submission and the completion cannot frame one stream two ways.
Answering there is not merely a saved syscall. A read submitted for bytes the
port is already holding would wait for the peer to send more, and a peer that
has said everything never will.

## `read-all` copies once

`read-all` cannot reserve its answer, because its length is unknown until the
stream ends. The bytes accumulate in one Rust buffer the operation owns: a
pooled buffer on the ring, the worker's own on the pool. The kernel reads
straight into that buffer. On a regular file the buffer is sized to the rest of
the file before the first read, so it never grows.

At the end of the stream the completion copies the bytes once into a region at
its `Birthplace`, with the port's remainder in front. A region slice cannot grow
in place, so this one copy is what an unknown length costs.

The accumulation is not the port's remainder. A `port/close` discards the
remainder, and the kernel may be writing into the accumulation at that moment.
A buffer the operation owns goes away only with the operation.

Memcheck sees a `read(2)` write its buffer, but not a write the kernel makes
through the ring. So each `read-all` read on the ring marks the bytes the kernel
reports as defined, through memcheck's client request, which does nothing
outside valgrind. The room the accumulation reserves is the one ring
destination that nothing initializes. A pooled buffer, the caller's reservation
and a stat's record all start zeroed.
[valgrind.lisp](../../../tests/ratchet/valgrind.lisp) pins it: its file-read
program reads no error context on a ring build.

## A write leaves from the payload

A heap string or an immutable bytes payload lives in region pages. Both backends hand
the kernel its address: the ring in the SQE, and in each resubmission of the
unwritten tail; a pool worker in its `writev(2)`. No byte of it is copied.

A `port/write-many` payload is a sequence of parts, and its write is gathered:
one `iovec` per part, each pointing at the part's own region pages. The ring
submits `IORING_OP_WRITEV`, and a pool worker calls `writev(2)`. A short write
resumes from the first byte the kernel did not take, which can fall inside any
part. One gathered write carries at most `IOV_MAX` parts, so a longer sequence
goes out as several writes, in order, inside the one operation. The ring keeps
the `iovec` array in the operation's pooled buffer, where it outlives every SQE
that names it ([write.rs](../../../src/io/uring/write.rs)).

An inline string held in an immutable array or a list is a part like any
other. Its bytes lie in the container's slot, in the container's region pages,
so its `iovec` points at that slot. The operation holds the container, so the
slot outlives the write, and a short separator such as `"\r\n"` never forces
a copy of the body beside it ([inline strings](../inline.md)).

`Outgoing` ([outgoing.rs](../../../src/io/outgoing.rs)) is the one type every
backend asks about a write's bytes: the parts that lie in region pages, or a
copy taken once. No backend asks which of the two primitives made the write.

These payloads are copied once instead. An inline string that `port/write`
sends alone lies in its value, which has no address in any region. Another
fiber can write to a mutable `@string` or `@bytes` while the operation waits,
and that write shifts its bytes or moves them to a larger extent under the
kernel ([mutable stores](../mutable.md)). Parts held in an `@array` are copied
for the same reason, since another fiber can replace a part and release the one
the kernel is reading. Any other value is written as its display text, which
exists only once it is formatted. And a pool operation that carries no stop
pipe copies, for the reason in the last section. A gathered write with a
mutable or `@array`-held part copies all of its parts into one buffer.
So a write is either read where it lies or copied once, and never a mix. The
copy of those parts is taken at submission, and a write that waits in line
behind another on its port takes it when it joins the line
([writes](write.md)).

## The kernel's operand is held until the completion arrives

The operand hold ([an operation in flight](inflight.md)) retains a read's
buffer and a write's payload like every other operand. A cancel lets go of what
only the completion reads: the port and the fiber that asked. It keeps the one
operand the kernel or a worker addresses — the buffer, the payload, or a
`recv-from` result whose `:data` the ring receives into.

A cancel asks the operation to stop. Until the kernel or the worker reports
that it has, a read may still write into the buffer and a write may still read
the payload. A region let go at the cancel can be reclaimed and handed out
again. A late read would then write into another value's memory, and a late
write would send that value to the peer.

The cost that releasing at the cancel avoids is not paid here. A timer has no
addressed operand, so an `ev/timeout` loop holds nothing more. A cancelled read
or write answers at the next drain, and its hold goes with that completion.

## A backend drains the ring before it goes

An SQE names memory the kernel reaches asynchronously: a `BufferPool` slot for
`read-all`, the caller's buffer for a read, and the payload's pages for a
write. The kernel may read or write that memory at any point until its
completion is reaped. So a backend coming to rest first cancels every
operation on the ring and drains the completions (`quiesce_pending`). It comes
to rest when it is dropped, and when the heap that still carries it tears down
([an operation in flight](inflight.md)).

A stat on the ring writes its `statx` into an allocation its entry owns, not a
pooled slot. The drain gives up on an operation that does not answer, such as
a stat on a mount that has stopped answering. Such an entry is dropped without
being retired, and the allocation is never freed, so a late write lands in
memory nothing reuses.

Work in flight at a drop is ordinary. `(io/submit backend req)` with no
`io/wait` after it leaves the operation in flight when the backend value goes
out of scope.

## A worker that addresses a region is waited for at teardown

A pool worker that reads into a buffer or writes from a payload is in the
position the ring's kernel is in. Its bytes land in, or leave from, a region
that the heap frees at teardown. So a backend coming to rest stops every pool
operation that carries a stop pipe and waits for its completion before it lets
the holds go. The wait is bounded, as the ring's drain is.

A `File` operation that walks carries a stop pipe and addresses no region
([cancelling an operation](cancel.md)). The teardown stops it and does not wait
for it, because a step on a mount that has stopped answering would hold up the
teardown.

A pool operation addresses the region only when it carries a stop pipe. When
the process is out of descriptors there is no pipe, and nothing could end the
operation at teardown. The worker then reads into a buffer of its own and
writes from a copy, and the completion copies once. So every operation the
teardown waits for is one it can end.

The stdin worker always reads into a buffer of its own. It serves a descriptor
the whole process shares, and its teardown is not a backend's.

## Pinned by

- [io_copies.rs](../../../tests/io_copies.rs) counts the Rust heap bytes a read,
  a write and a `read-all` allocate on the platform's own backend. That backend
  is the ring on Linux, and the pool on a Mac or in a build without the `uring`
  feature. The
  count must not grow with the bytes moved, except for the one copy `read-all`
  makes and the one copy a write of mutable parts makes. It counts a gathered
  write too.
- [write-copies.lisp](../../../tests/impl/write-copies.lisp) counts the page
  bytes the heap claims per byte written: through `port/write`, through
  `port/write-many`, and through each library that writes a protocol over a
  port. The count must not grow with the bytes moved. A `concat` before a
  write is the control, which must claim a byte per byte, so a gauge that
  stopped counting fails as well. [io_copies.rs](../../../tests/io_copies.rs)
  cannot see such a copy, because a region page comes from `mmap` rather than
  the allocator it counts.
- `a_gathered_write_hands_the_kernel_each_part_where_it_lies`
  ([writemany.rs](../../../src/io/aio/tests/writemany.rs)) holds both backends
  to the addresses.
  [port-write-many.lisp](../../../tests/lang/port-write-many.lisp) holds them
  to the order, and
  [port-write-many-changes.lisp](../../../tests/lang/port-write-many-changes.lisp)
  to the parts a program changes while the write waits.
- `a_write_hands_the_kernel_the_payload_where_it_lies`
  ([bytes.rs](../../../src/io/aio/tests/bytes.rs)) changes a payload after its
  write parks. The peer receives the changed bytes.
- `a_short_string_is_copied_at_submission`
  ([outgoing tests](../../../src/io/outgoing/tests.rs)) holds a write to a copy of
  an inline string. `a_short_part_is_sent_from_its_slot` in the same file holds
  a gathered write to the slot of each inline part.
- `a_mutable_payload_is_written_as_it_was_at_submission`
  ([mutable.rs](../../../src/io/aio/tests/mutable.rs)) overwrites and grows an
  `@bytes` after its write parks. The peer receives the bytes the write was
  submitted with. `a_gathered_write_with_a_part_that_can_change_copies_every_part`
  in the same file overwrites the immutable parts beside such a part, and the
  peer receives them as they were submitted.
- `a_read_that_ends_unanswered_gives_the_port_its_remainder_back`
  ([bytes.rs](../../../src/io/aio/tests/bytes.rs)) cancels a read and times one
  out, and reads the remainder afterwards.
- `a_pool_teardown_waits_for_the_workers_that_address_a_region`
  ([bytes.rs](../../../src/io/aio/tests/bytes.rs)), and
  `a_teardown_waits_for_no_file_walk`
  ([walkcancel.rs](../../../src/io/aio/tests/walkcancel.rs)).
- `a_cancelled_entry_keeps_what_the_kernel_addresses`
  ([hold.rs](../../../src/io/pending/tests/hold.rs)).
- [port-longline.lisp](../../../tests/lang/port-longline.lisp) and
  [port-text-framing.lisp](../../../tests/lang/port-text-framing.lisp), which
  every build runs, the thread-pool build among them
  ([testing](../../testing.md)).
