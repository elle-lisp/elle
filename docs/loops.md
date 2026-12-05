# Loops

<!-- audited: 2026-12-05 -->

Elle's loop forms are `while`, `forever`, `repeat`, and `each`. All
support early exit via `break`. See [control.md](control.md) for the
full control flow picture.

## while

Loops while the test is truthy. Returns `nil` unless you `break` with
a value. The implicit block is named `:while`. The body of every loop form is
a body, so a `def` there binds on each pass ([bindings](bindings.md)).

```lisp
(var i 0)
(while (< i 5)
  (assign i (+ i 1)))
i                          ; => 5
```

## forever

Sugar for `(while true ...)`. Use `break` to exit.

```lisp
(var n 1)
(forever
  (assign n (* n 2))
  (when (> n 100) (break :while n)))  ; => 128
```

## repeat

Runs the body N times. Returns `nil`.

```lisp
(var count 0)
(repeat 10 (assign count (+ count 1)))
count                      ; => 10
```

## each

`(each name in coll body...)` binds `name` to each element of `coll` in
turn and runs `body`. The `in` is optional. `each` returns the value a
`break` carries. Without a `break`, a loop over a fiber returns the value the
fiber returns, and any other loop returns `nil`.

```lisp
(var total 0)
(each x in [10 20 30]
  (assign total (+ total x)))
(assert (= total 60))
(assert (nil? (each x [1 2 3] x)))
```

The collection decides what an element is:

| Collection | Element |
|------------|---------|
| list, array, `@array` | each item, in order |
| string, `@string` | each grapheme cluster, as a string |
| bytes, `@bytes` | each byte, as an integer |
| set, `@set` | each member, in the order of all values ([types.md](types.md)) |
| struct, `@struct` | each `[key value]` array, in the order `pairs` gives |
| fiber | each value the fiber yields |
| a value whose traits carry `:iter` | each value its iterator yields |

```lisp
(def graphemes @[])
(each g in "a👋🏽b" (push graphemes g))
(assert (= (freeze graphemes) ["a" "👋🏽" "b"]))

(def entries @[])
(each [k v] in {:a 1 :b 2} (push entries [k v]))
(assert (= (freeze entries) (->array (pairs {:a 1 :b 2}))))
```

[structs.md](structs.md) holds the key order, and [traits.md](traits.md)
the `:iter` protocol.

`each` walks a list from the front: it reads `first` and steps by `rest`. It
walks a string or an `@string` by a byte offset it keeps to itself. Each pass
reads the grapheme at the offset, and after the body the offset moves to the
end of the grapheme that then holds it. So it reads each grapheme once, and
builds nothing but the grapheme ([strings](strings.md)). It visits any other
indexed collection's positions from the first while the position is below the
collection's length. It reads the length of a mutable collection (`@array`,
`@string`, `@bytes`) before every pass. So an element the body pushes is
visited, and a pop ends the walk at the new length. A body that always pushes
never ends. An immutable collection cannot change its length, so `each` reads
it once. `map`, `filter` and `mapcat` walk a collection by the same rules.

A `put` that changes the byte size of a grapheme ahead of the offset moves the
bytes under it. The walk goes on from the end of the grapheme that then holds
the offset. So a grapheme that grew ahead of the offset can be read twice, and
one that shrank can make the walk skip. A `put` on the grapheme being visited
moves nothing that the walk reads next.

```lisp
(def grown @"abc")
(def seen-grown @[])
(each g in grown
  (when (= g "b") (put grown 0 "👋🏽"))
  (push seen-grown g))
(assert (= (freeze seen-grown) ["a" "b" "b" "c"])
        "a grapheme that grew ahead of the offset makes the walk read b twice")

(def shrunk @"👋🏽bcd")
(def seen-shrunk @[])
(each g in shrunk
  (when (= g "b") (put shrunk 0 "a"))
  (push seen-shrunk g))
(assert (= (freeze seen-shrunk) ["👋🏽" "b"])
        "a grapheme that shrank ahead of the offset ends the walk early")

(def visited @"abc")
(def seen-visited @[])
(each g in visited
  (when (= g "a") (put visited 0 "👋🏽"))
  (push seen-visited g))
(assert (= (freeze seen-visited) ["a" "b" "c"])
        "a put on the grapheme being visited leaves the rest of the walk alone")
```

```lisp
(def queue @[1 2 3])
(def seen @[])
(each x in queue
  (when (= x 1) (push queue 9))
  (push seen x))
(assert (= (freeze seen) [1 2 3 9]))

(def stack @[1 2 3])
(def popped @[])
(each x in stack
  (push popped x)
  (when (= x 1) (pop stack) (pop stack)))
(assert (= (freeze popped) [1]))
```

`each` places its body once, whatever the collection, so a nested `each` adds
the same amount of code at each level ([types.md](macros/types.md)).

`each` resumes a fiber once per pass. Every value the fiber yields is an
element, `nil` and `false` included. The loop ends when the fiber completes.
The value the fiber returns is not an element; it is the value of the `each`.
An error inside the fiber
propagates out of `each`, also when the fiber's mask catches errors. A fiber
that has already completed signals an error, as `fiber/resume` does.

```lisp
(def gen (fiber/new (fn [] (yield 1) (yield nil) (yield false) :done)
                    |:yield|))
(def yielded @[])
(assert (= (each v in gen (push yielded v)) :done))
(assert (= (freeze yielded) [1 nil false]))
```

Any other value signals a `:type-error`, and `nil` is no exception.

```lisp
(let [[ok? err] (protect (each x nil x))]
  (assert (not ok?))
  (assert (= (err :error) :type-error)))
```

The linter reports no binding that `each` makes for itself. A warning at an
`each` names a binding in `name` or in `body`.

```lisp
(assert (empty? (compile/diagnostics (compile/analyze "(each x in [1 2 3] x)")))
        "the loop's own bindings draw no lint warning")
```

## Early exit

A `break` with no label leaves the `each`, and its value becomes the value
of the `each`:

```lisp
(assert (= (each x [2 4 6 8 10] (when (> x 7) (break x))) 8))
```

Use `block` + `break` to leave a form around the `each`:

```lisp
(block :found
  (each x [2 4 6 8 10]
    (when (> x 7)
      (break :found x)))
  nil)                     ; => 8
```

## Iterate with index

```lisp
(var i 0)
(each x in [:a :b :c]
  (println i " " x)
  (assign i (+ i 1)))
```

---

## See also

- [control.md](control.md) — full control flow reference
- [traits.md](traits.md) — the `:iter` protocol a custom collection carries
- [signals/primitives.md](signals/primitives.md) — fibers as generators
