# The filesystem watcher

<!-- audited: 2026-12-05 -->

How `watch-next` hears a change below a watched path: inotify on Linux, an FSEvents stream on macOS, each read through one descriptor.

## One descriptor per watcher

A watcher hands the backend one descriptor, and `watch-next` reads one batch of
events from it ([the two platforms](platforms.md)). On Linux the descriptor is
the inotify instance. On macOS it is the read end of a pipe that the watcher's
FSEvents stream writes. So the thread pool reads both the same way: one
`read(2)` under the operation's bound.

## Linux: inotify

`watch-add` gives inotify the path and, for a recursive watch, each directory
below it. A watch on a directory reports a change to each entry in it:
`IN_CREATE`, `IN_MODIFY`, `IN_DELETE`, and either half of a move. A directory
made after the `watch-add` gets no watch of its own. The kernel hands back
whole events, so a read never ends inside one.

## macOS: FSEvents

The watcher runs one FSEvents stream over all its paths, with an event per file
(`kFSEventStreamCreateFlagFileEvents`) and no latency. FSEvents follows a tree
with no descriptor per file. kqueue, the other macOS interface, needs an open
descriptor for each file it reports on, and a large tree runs out of them.

The stream calls back on a serial dispatch queue. The callback writes each
event into the pipe as one record: the flags, the length of the path, then the
path. A read of the pipe can end inside a record, so the watcher keeps the
partial record and completes it from the next read.

FSEvents cannot change the paths of a running stream. So `watch-add` and
`watch-remove` replace the stream: the new stream starts from the last event id
the old one delivered, and the history covers the gap between the two.

FSEvents watches every path recursively. For a path added with
`{:recursive false}`, the watcher drops each event deeper than the path's own
entries.

FSEvents can join several changes to one file into one event. The first row
whose flag the event carries decides its kind:

| FSEvents flag | Kind |
|---------------|------|
| `ItemRemoved` | `:remove` |
| `ItemRenamed` | `:rename` |
| `ItemCreated` | `:create` |
| any other | `:modify` |

The callback reaches the pipe's write end through a reference that the stream
holds and releases. `watch-close` first closes the read end, so a callback
blocked on a full pipe returns with `EPIPE`. Then it stops and releases the
stream.

## Pinned by

[watch.lisp](../../../tests/lang/watch.lisp), on each platform: a new file and
a write to an existing file each give an event that names the file.
