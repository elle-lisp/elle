# Threads

<!-- audited: 2026-11-29 -->

OS threads for CPU-bound work. For I/O-bound concurrency, prefer
`ev/spawn` / `ev/join` (see [concurrency.md](concurrency.md)).

## spawn and join

```lisp
(def handle (sys/spawn (fn [] (+ 1 2))))
(assert (= 3 (sys/join handle)) "join answers the worker's result")
(assert (integer? (sys/thread-id)) "the current OS thread ID")
```

`sys/spawn` **copies** the closure and every value it reaches into the new
thread, so a mutation on one side is invisible to the other. The copy keeps
the sharing inside it: two closures over one `@array` arrive over one `@array`
([sending a region](impl/send.md)). The thread's result comes back the same
way, and every join of one thread answers that one value.

```lisp
(def journal @[])
(assert (= (sys/join (sys/spawn (fn [] (push journal :worker) journal))) @[:worker]))
(assert (= journal @[]) "the worker pushed onto a copy")

(let [shared @[]
      add (fn [x] (push shared x))
      size (fn [] (length shared))]
  (assert (= 1 (sys/join (sys/spawn (fn [] (add :x) (size)))))
          "two closures over one @array share it in the worker"))

(def twice (sys/spawn (fn [] @[1 2])))
(push (sys/join twice) 3)
(assert (= (sys/join twice) @[1 2 3]) "both joins answer one @array")
```

A value that cannot be copied (a fiber, an open file or socket port) makes the
spawn raise a `:send-error`, before any thread starts. A result that cannot be
copied ends the join with a `:thread-error` whose `:cause` is `:unsendable`,
because the worker ran. A worker that raises ends the join with a
`:thread-error` and no `:cause`:

```lisp
(def a-fiber (fiber/new (fn [] 1) 0))
(let [[ok? err] (protect (sys/spawn (fn [] a-fiber)))]
  (assert (not ok?) "a fiber cannot cross to another thread")
  (assert (= (get err :error) :send-error) "the spawn refuses the send"))

(let [[ok? err] (protect (sys/join (sys/spawn-vm (fn [] (fiber/new (fn [] 1) 0)))))]
  (assert (= (get err :error) :thread-error) "the worker ran")
  (assert (= (get err :cause) :unsendable) "and its result could not cross"))

(let [[ok? err] (protect (sys/join (sys/spawn-vm (fn [] (error {:error :boom})))))]
  (assert (= (get err :error) :thread-error) "the worker raised")
  (assert (nil? (get err :cause)) "and nothing refused a send"))
```

The signal registry is not a value, and the threads share it. It belongs to
the process, so a signal that a worker declares is registered in every thread:

```lisp
(sys/join (sys/spawn (fn [] (eval '(signal :from-a-worker)) nil)))
(assert (get (signals) :from-a-worker)
        "the spawning thread sees the signal the worker declared")
```

A worker inherits four things from the instance that spawns it, and nothing
else:

| What | Why |
|------|-----|
| The spawning fiber's withheld capabilities | [Capabilities](signals/capabilities.md) |
| The boot image the instance holds, if any | [Booting from an image](impl/image/boot.md) |
| The Unicode generation | A program has one set of string semantics, whichever VM computes a length |
| The primitives the host registered on the instance ([embedding](embedding.md)) | Code the worker compiles names what code compiled on the instance names |

A worker passes each of the four on to the workers it spawns. A closure
compiled on the instance already carries a host primitive it calls, so without
the fourth a worker could call that primitive and could not name it in an
`eval`.

### Two worker environments: `sys/spawn` vs `sys/spawn-vm`

Both run a copied closure on a fresh OS thread with its own VM. They differ in
how much of the language is *materialized* in that worker. That matters for
**runtime reflection** (`eval`, `read`, `meta`): code the worker compiles on
the fly resolves names against the worker's own symbol table and globals. The
shipped closure itself does not need them, because its references are baked in
at compile time and cross with it.

| Primitive | Worker has | `eval` can resolve |
|-----------|-----------|--------------------|
| `sys/spawn-vm` | primitives, the host's primitives and `%`-intrinsics | special forms, primitives, intrinsics |
| `sys/spawn` | the above **+ the standard library** | special forms, primitives, intrinsics, **stdlib** (`+`, `map`, …) |

A worker boots as the spawning instance did
([boot.md](impl/image/boot.md)). When that instance hydrated a boot image, a
worker of either kind hydrates the same image, so a spawn maps pages rather
than compiling. When that instance compiled, a light worker compiles core.lisp
and prelude.lisp, and a heavy worker compiles the standard library as well.

**Special forms** (`if`, `fn`, `begin`/`do`, `def`/`var`, `let`, `quote`, …) are
recognized by the analyzer *by name*, so they resolve in **either** worker — they
are not stdlib and need no materialization.

`eval` in a worker compiles in the worker's global scope, so it cannot see
the spawning closure's lexical upvalues. When the spawning instance boots from
source and the worker needs no stdlib at run time, prefer `sys/spawn-vm`: a
heavy worker of that instance compiles the standard library at every spawn.

```lisp
# Light worker — special forms + primitives + intrinsics resolve; stdlib does not.
(assert (= 3 (sys/join (sys/spawn-vm (fn [] (eval '(%add 1 2)))))))
(assert (= 7 (sys/join (sys/spawn-vm (fn [] (eval '(begin (def x 7) x)))))))
(let [[ok? err] (protect (sys/join (sys/spawn-vm (fn [] (eval '(+ 1 2))))))]
  (assert (not ok?) "+ is stdlib, so the light worker cannot resolve it")
  (assert (= (get err :error) :thread-error)))

# Heavy worker — stdlib is loaded, so eval resolves the full vocabulary.
(assert (= [2 3 4] (sys/join (sys/spawn (fn [] (eval '(map inc [1 2 3])))))))
```

#### Quoted symbols cross the boundary unchanged

A symbol id is the FNV-1a hash of its name ([impl/symbol.md](impl/symbol.md)),
so a symbol crosses as itself, in a quoted datum and in compiled bytecode
alike. That is what lets `(eval '(begin …))` work in a worker: `begin`'s id in
the worker is `begin`'s id everywhere.

Aliases: `sys/spawn` = `os/spawn` (heavy); `sys/spawn-vm` = `os/spawn-vm` (light).
There is no bare `spawn`, because it would collide with the
`(ev/scope (fn [spawn] …))` nursery parameter.

#### A closure crosses with its whole code object

A closure crosses with its LIR, the body fragment a graft reads and its
defining span. So the worker's JIT compiles it as the sending thread's could,
a later compile grafts it ([impl/graft.md](impl/graft.md)), and `meta/origin`
answers in the worker.

#### Worker stack size matches the main thread

A worker must be able to compile and run anything the main thread can. The test
runner ships a file's *syntax* to a worker, which compiles it with the worker's
own stdlib. The frontend's HIR passes (notably `functionalize`) recurse
depth-first over the program, so a deep file needs as much stack as the main
thread has. Without it the worker overflows mid-compile, and the result is a raw
`SIGSEGV`: a stack overflow on a secondary thread blows past the guard page with
no panic message.

Rust's `std::thread::spawn` gives a new thread only a **2 MB** default stack,
versus the main thread's `RLIMIT_STACK` (commonly 8 MB). Workers are therefore
spawned with an explicit stack sized to the main thread's limit. Resolution
order:

1. `RUST_MIN_STACK`, if set — the same override `std` itself honors, so it works
   for workers too;
2. otherwise the main thread's `RLIMIT_STACK` soft limit;
3. otherwise an 8 MB fallback (when the limit is unbounded or unreadable),

clamped to a `[2 MB, 64 MB]` range, so no worker reserves an absurd stack.

#### A worker owns its heap and gives it back

A worker builds a whole instance of its own: a VM, a symbol table, a compile
context, and the region heap all its values live in. The result crosses back to
the joiner as a copy whose pages leave the worker's heap, so nothing the worker
allocated is reachable once the thread ends. The worker therefore **owns** its
heap: the thread's exit tears every region down and returns the pages to the
OS. A handle that dies unjoined releases its result's pages too.

This is what bounds a program that runs many workers in sequence. The test
runner is the extreme case: it ships each corpus file to its own worker, twice
(once per JIT policy). A worker heap that outlived its thread would make the
runner's memory the sum of every file it has run; instead a run's peak is the
largest single file.

[worker_heap.rs](../tests/worker_heap.rs) pins the bound with the mapped-page
gauge (`elle::value::fiberheap::mapped_bytes`), which counts the bytes the
region page pools hold from the OS across every thread.

#### A worker has no scheduler

Neither worker starts a scheduler. Wrap the body in `(ev/run …)` if it does
I/O, and that includes every `file/` call that takes a path and every `path/`
probe that touches the disk ([files](io/files.md)).
The closure carries its reference to `ev/run`, so a light worker can call it
too. An I/O call outside one ends the worker with a `:thread-error`.

```lisp
(let [[ok? err] (protect (sys/join (sys/spawn (fn [] (ev/sleep 0) :slept))))]
  (assert (not ok?) "a worker has no scheduler of its own")
  (assert (= (get err :error) :thread-error)))
(assert (= :slept (sys/join (sys/spawn (fn [] (ev/run (fn [] (ev/sleep 0) :slept))))))
        "ev/run gives it one")

(with-temp-dir dir
  (let [note (path/join dir "note")]
    (let [[ok? err] (protect (sys/join (sys/spawn-vm (fn [] (file/write note "hi")))))]
      (assert (not ok?) "file/write is I/O, so a bare light worker cannot run it")
      (assert (= (get err :error) :thread-error)))
    (let [[ok? err] (protect (sys/join (sys/spawn-vm (fn [] (path/exists? note)))))]
      (assert (not ok?) "so is a probe of the disk")
      (assert (= (get err :error) :thread-error)))
    (sys/join (sys/spawn-vm (fn [] (ev/run (fn [] (file/write note "hi"))))))
    (assert (= (file/read note) "hi") "under ev/run a light worker writes the file")
    (assert (sys/join (sys/spawn-vm (fn [] (ev/run (fn [] (path/exists? note))))))
            "and probes it")))
```

### join with a deadline

`(sys/join handle)` waits indefinitely and returns the result;
`(sys/join handle :timeout 5)` waits at most five seconds, and `:deadline`
ends the wait at a `(clock/monotonic)` reading ([I/O deadlines](io/timeout.md)).

`sys/join` (alias `os/join`) **cooperates with the scheduler**:
it does not poll and it does not park the OS thread. While it waits, other
fibers on the same scheduler continue to run. It is built on the same
cross-thread wake path as `chan/select` — when the worker finishes it
signals a completion channel, waking any parked joiner exactly once;
`(doc sys/join)` describes the protocol.

- With no bound, `sys/join` waits until the thread completes.
- With a bound, if the thread has not finished when it passes, `sys/join`
  raises a typed timeout error — the struct `{:error :timeout :message ...}`
  — which `protect` catches as `[false {:error :timeout ...}]`. The worker
  runs on: a timed-out worker is abandoned and its result is discarded,
  unless the join names `:kill true`, which kills it. Each worker has its
  own VM and its own heap, so an abandoned worker cannot corrupt the
  joiner's values.
- A worker that vanishes without producing a result (an unwinding panic
  in the thread) surfaces as `{:error :thread-error ...}`.

`sys/join` is idempotent: once a thread has completed, repeated joins
return the same result without waiting.

```lisp
(def busy (sys/spawn-vm (fn []
  (let [@i 0]
    (while (%lt i 5000000) (assign i (%add i 1)))
    i))))
(let [[ok? err] (protect (sys/join busy :timeout 0.001))]
  (assert (not ok?) "the bound passes first")
  (assert (= (get err :error) :timeout)))
(assert (= 5000000 (sys/join busy)) "a later join still gets the result")
(assert (= 5000000 (sys/join busy)) "and so does every join after it")
```

> A scheduler must be present at the join site (it always is for
> top-level code and inside `ev/run`). Joining a still-running thread
> from a context with no scheduler raises a yield error — give that
> context a scheduler by running under `ev/run`.

## Killing a worker

`(sys/kill handle)` kills a worker. It sets the worker's kill word, which
every charge site the worker runs reads: each call and each backward jump, on
the bytecode and JIT tiers, inside a silent function as outside one
([runtime](runtime.md)). At the next charge site the worker raises the
terminal error `{:error :killed}`. No mask catches a terminal error, so no
`protect`, `try` or `defer` body in the worker runs again. The thread ends,
its heap is freed whole, and a join answers `{:error :killed}`.

```lisp
(def spinner (sys/spawn-vm (fn [] (def @i 0) (while true (assign i (%add i 1))) i)))
(sys/kill spinner)
(let [[ok? err] (protect (sys/join spinner))]
  (assert (not ok?) "a killed worker answers no value")
  (assert (= (get err :error) :killed) "the join says the worker was killed"))
```

A kill lands where the worker next charges. A worker waiting in a port call,
a channel, a futex, a join or a foreign call reaches a charge site when that
wait ends, and not before. A kill releases nothing the worker holds, and the
workers it spawned run on. A worker that has finished keeps its result: a kill
after the end changes nothing.

```lisp
(def done (sys/spawn-vm (fn [] 7)))
(assert (= 7 (sys/join done)) "the worker finished")
(sys/kill done)
(assert (= 7 (sys/join done)) "a kill after the end leaves the result standing")
```

A bounded join takes `:kill true`, and kills the worker when the bound
passes. The join raises `{:error :timeout}` as it does without the flag, and
a later join answers `{:error :killed}` once the kill has landed. `:kill
true` with no bound is an `:argument-error`.

```lisp
(def busy (sys/spawn-vm (fn [] (def @i 0) (while true (assign i (%add i 1))) i)))
(let [[ok? err] (protect (sys/join busy :timeout 0.05 :kill true))]
  (assert (= (get err :error) :timeout) "the bound passes, and the join kills"))
(let [[ok? err] (protect (sys/join busy))]
  (assert (= (get err :error) :killed) "the kill landed"))
```

## Channels

Crossbeam-based channels for inter-fiber and inter-thread messaging.
`chan/send` and `chan/recv` do not block: a send answers `[:ok]`, `[:full]`
or `[:disconnected]`, and a receive answers `[:ok msg]`, `[:empty]` or
`[:disconnected]`.

```lisp
(def [tx rx] (chan))                     # unbounded channel

(assert (= [:ok] (chan/send tx 42)))
(assert (= [:ok 42] (chan/recv rx)))

(def tx2 (chan/clone tx))                # clone sender (multiple producers)
(chan/close tx)                          # close one sender
(chan/send tx2 1)
(assert (= [:ok 1] (chan/recv rx)) "the clone still delivers")
(chan/close tx2)                         # close the last sender
(assert (= [:disconnected] (chan/recv rx)))
(chan/close-recv rx)                     # close receiver half
```

A channel passes the value itself, never a copy. Across threads, a receiver
of a heap value reads the sender's heap, so the message is valid only while
the sending thread lives. Do not send a heap value from a worker that exits
before the receive. The receiver then reads freed pages, and the process
faults. Send an immediate, or return the value as the worker's result.
[Sending a region](impl/send.md) designs the fix.

## See also

- [concurrency.md](concurrency.md) — async concurrency with ev/spawn
- [fibers](signals/fibers.md) — fiber architecture
