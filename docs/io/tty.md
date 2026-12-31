# Terminals

<!-- audited: 2026-12-30 -->

Whether a port is a terminal, how to turn off its echo and line editing, how to put them back, and its size.

The [I/O](../io.md) document owns the ports these calls take.

## The calls

| Call | Answers |
|------|---------|
| `(port/tty? p)` | `true` when the port's descriptor is a terminal, `false` otherwise |
| `(port/set-options p :echo b :canonical b)` | `nil`, after it changes the terminal's modes |
| `(port/tty-reset p)` | `nil`, after it puts back the modes the port kept |
| `(port/tty-size p)` | `{:rows :cols :x-pixels :y-pixels}` |

The stdio ports test descriptors 0, 1 and 2, which they do not own. A closed
port has no descriptor, so `port/tty?` answers `false` for it.

## Echo and line editing

A terminal starts with two modes on. Echo shows each typed byte on the screen.
Canonical mode holds input until a newline, so the user can edit the line, and
a read answers one line at a time.

- `:echo false` stops the echo, and `:echo true` starts it again.
- `:canonical false` hands each byte to a read as it arrives, and
  `:canonical true` holds input for a line again.

A change takes effect at once, and keeps the input not yet read. It never waits
for the terminal to read the output written before it, so a terminal that stops
reading cannot stop the program. A port that is no terminal refuses both keys
with an `:io-error`, and a value other than a boolean is a `:type-error`.

There is no `:raw`. The usual raw mode also stops Ctrl-C from sending SIGINT,
and turns off the conversion of a newline to a carriage return and newline.

## Putting the modes back

The first change of `:echo` or `:canonical` keeps the terminal's modes on the
port. `port/tty-reset`, `port/close`, and a port dropped without a close put
them back. Each one throws away the input not yet read, so a late answer to a
query never reaches the next reader. That input includes the bytes a read took
past its answer, such as the rest of a line typed after its newline
([I/O](../io.md)). None of them waits for the terminal to read the output, as a
change does not. After that, the port keeps nothing, and the next change keeps
the modes afresh.

`port/tty-reset` yields to the scheduler, as `port/close` does, because the
scheduler holds those bytes. So a fiber denied `:io` cannot call it.

A port that kept nothing has nothing to put back, so `port/tty-reset` on it
answers `nil` and changes nothing. The modes belong to the port that changed
them. Another port on the same terminal keeps a copy of its own, from the moment
it made its own first change.

## The size

`port/tty-size` answers the terminal's rows and columns, and its size in pixels.
A terminal that does not report its pixels answers `0` for both. The size
changes when the user resizes the window, so read it again before each drawing.
A port that is no terminal raises an `:io-error`.

```lisp
(with-temp-dir dir
  (let [p (port/open (path/join dir "plain.txt") :write)]
    (assert (not (port/tty? p)) "a file is no terminal")
    (let [[ok? err] (protect (port/tty-size p))]
      (assert (not ok?) "a file has no size in rows")
      (assert (= (get err :error) :io-error)))
    (let [[ok? err] (protect (port/set-options p :echo false))]
      (assert (not ok?) "a file has no echo to stop")
      (assert (= (get err :error) :io-error)))
    (assert (nil? (port/tty-reset p)) "a port that kept nothing puts nothing back")
    (port/close p)
    (assert (not (port/tty? p)) "a closed port has no descriptor")))
```

## The controlling terminal

A process has at most one controlling terminal, and `/dev/tty` names it even
when stdin and stdout are redirected. When that terminal hangs up, the kernel
sends SIGHUP to the process that leads its session, which ends a program that
does not watch for it ([POSIX signals](../posix-signals.md)).

No `port/` or `file/` call gives the program a controlling terminal. A plain
`open(2)` can give one to a process that leads its session and has none, such
as a service. `port/open`, `port/open-bytes` and `file/sync` open with
`O_NOCTTY`, so a service outlives the terminals it opens.

Opening `/dev/tty` raises an `:io-error` in a process that has no controlling
terminal. In a build without io_uring, an open that writes waits there instead
(elle-lisp/elle#1740), so give it a `:timeout`.

## Asking the terminal a question

A program asks the terminal what it can do by writing a query and reading the
answer. The query `ESC [ c` asks for the terminal's attributes, and a terminal
that can draw sixel graphics lists attribute 4 in its answer. The answer
arrives as input with no newline, so the read needs both modes off. A terminal
that does not answer leaves the read waiting, so the port's `:timeout` ends it
([I/O deadlines](timeout.md)).

```lisp
(defn attributes [answer]
  "The fields of an answer `ESC [ ? 62 ; 4 c`, or none when it has another shape."
  (if (and (string? answer)
           (string/starts-with? answer "\x1b[?")
           (string/ends-with? answer "c"))
    (string/split (slice answer 3 (- (length answer) 1)) ";")
    []))

(assert (= ["62" "4" "6"] (attributes "\x1b[?62;4;6c")))
(assert (empty? (attributes nil)) "no answer has no fields")

(defn sixel? []
  "True when the controlling terminal answers that it draws sixel graphics."
  (let [tty (port/open "/dev/tty" :read-write)]
    (defer (port/close tty)
      (port/set-options tty :echo false :canonical false :timeout 0.5)
      (port/write tty "\x1b[c")
      (let [[ok? answer] (protect (port/read tty 64))]
        (and ok? (any? (fn [field] (= field "4")) (attributes answer)))))))
```

The close puts the modes back, and throws away an answer that arrives after the
timeout. The example defines `sixel?` and never calls it, because the build
that runs this document has no terminal.
