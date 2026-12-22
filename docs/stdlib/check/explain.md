# Explaining a case

<!-- audited: 2026-12-21 -->

After `check:run` shrinks a case, it can vary each part of the case and report the parts whose value does not matter.

A shrunk case shows the simplest value that fails, but not which parts of it
make the case fail. Given `:explain n`, [check:run](../check.md) varies each
part of the shrunk case `n` times at random and once more to its simplest
value, after [shrinking a case](shrink.md), and reports a part as free when
every variation still fails. `n` is a count, and the default is 0, so
`check:run` explains nothing unless asked. `check:assert` takes `:explain`
too, and its default is 10.

A part is one generator call that drew: a part of a tuple, an element of an
array, or a whole array. A random variation replays the shrunk case, but the
draws of that one call take fresh random choices until the call returns. The
draws after the call answer the shrunk case's choices again, so a call can draw
more or fewer times than before without moving the draws that follow it. The
random choices come from a SplitMix64 stream seeded with `:seed`, so a run
explains the same way each time.

A part is free when at least half of its variations run without skipping,
and each of them is [the same failure](failure.md) as the shrunk case. The
variation to the simplest value replays the case the same way, but answers
each draw of the call with choice 0. So a part whose simplest value passes is
not free, though a random variation seldom finds such a value. A variation
that changes the value shows where the part sits in it: the longest path that
leads to every difference. The parts inside a free part are not varied again.

| Part | How `:free` treats it |
|------|-----------------------|
| a free part | holds its path |
| a part whose variations never change the value | leaves it out, since no path names it |
| a free part at or above the path of a part that is not free | leaves it out, since a value there can pass |
| an answer of a [generated function](functions.md) | leaves it out, since it is not part of the value |

`:free` holds the path of each free part, in order. A path is an array of the
indexes and keys that lead from the value to the part, as `get` takes them.
The path `[]` is the whole value. `:free` is empty when `n` is 0, when no
part is free, or when the case failed in the generator, which leaves no value
to explain.

The variations are random, so a free part is evidence, and not a proof, that
the part's value does not matter.

```lisp
(def check ((import "std/check")))
(def pair (check:tuple (check:int 0 100) (check:int 0 100)))
(def r (check:run pair (fn [[a b]] (< b 50)) :explain 10))
(assert (= [[0 50] [[0]]] [(r :value) (r :free)]) "the first part may be anything")
(def same (check:run pair (fn [[a b]] (not (= a b))) :explain 10))
(assert (= [] (same :free)) "each part of an equal pair matters")
(def any (check:run (check:int 0 9) (fn [_] false) :explain 10))
(assert (= [[]] (any :free)) "the whole value")
(def low (check:run (check:int 0 1000) (fn [n] (< n 3)) :explain 10))
(assert (= [3 []] [(low :value) (low :free)]) "0 passes, so the value matters")
(def two (check:run (check:array-of (check:int 0 9) 5) (fn [xs] (< (length xs) 2))
                    :explain 10))
(assert (= [[0 0] [[0] [1]]] [(two :value) (two :free)])
        "each element, but not the length")
(assert (= [] (get (check:run pair (fn [[a b]] (< b 50))) :free)) "0 by default")
```

The message of `check:assert` prints the counterexample with the symbol `_`
in place of each free part:

```lisp
(def check ((import "std/check")))
(def pair (check:tuple (check:int 0 100) (check:int 0 100)))
(def [_ err] (protect (check:assert pair (fn [[a b]] (< b 50)))))
(assert (string/contains? (err :message) "fails on [_ 50]"))
(assert (= [0 50] (err :value)) "the error's :value is the case itself")
```
