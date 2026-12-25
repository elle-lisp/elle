# Pairs of edges

<!-- audited: 2026-12-24 -->

Between the enumeration and the random cases, a run tests the edges of its draws together, so that each two of them meet in a case.

A defect often needs two values at once: one integer at its lowest while
another is at its highest. The enumeration reaches only small choices. A random
draw answers an edge one time in 8, so a random case seldom holds one given
pair of edges. This phase of [check:run](../check.md) makes the cases that hold
them.

```lisp
(def check ((import "std/check")))
(def g (check:tuple (check:int -1000000 1000000) (check:int -1000 1000)))
(defn holds? [[a b]] (not (and (= a -1000000) (= b 1000))))
(each seed in (range 5)
  (let [r (check:run g holds? :depth 0 :seed seed)]
    (assert (= [:pairs [-1000000 1000]] [(r :origin) (r :original)])
            "every seed finds the one pair that fails")))
```

## The edges of a draw

The phase gives each draw a few choices, its edges here. The first row that
applies says which:

| Draw | Its edges |
|------|-----------|
| `(draw n edges)` or `(draw n edges :number)`, with `edges` not empty | 0 and each of `edges` |
| the length of `(draw g lo hi)` | 0, 1 and 2, so the lengths from `lo` to `lo + 2`, up to `hi` |
| a draw of at most 8 choices, weights included | each choice |
| any other draw | none |

The first 16 draws of a case that have 2 edges or more take part, so an array
of many elements costs no more pairs than a short one. Each later draw answers
one of its edges at random. A draw with fewer than 2 edges takes no part, and
answers as in a random case.

## The cases of the phase

A pair is one edge of each of two draws that take part in one case. Two draws of
different cases are the same draw when as many draws came before each, and their
bounds and edges are equal.

A draw can depend on the choices before it, so no list of the draws exists
before a case runs. The phase runs the generator alone to find them, and its
first run answers 0 to every draw. It then aims first at each edge of each draw
it found, and then at each pair no tested case held, in an order the seed
decides. Each case it aims also answers its other draws with the edges that make
the most new pairs. So one case holds many pairs,
and 16 integers need a few tens of cases where one case for each pair would take
hundreds.

The run tests a case only when it holds a new pair. So a generator that draws
once adds no case. Given `:pairs p`, the phase runs the generator at most `p`
times to find its cases, and tests at most `p` of them. The default of `p` is
`:trials`. `:pairs 0` turns the phase off, and changes no random case.

```lisp
(def check ((import "std/check")))
(defn cases [g & opts]
  (get (check:run g (fn [_] true) :depth 0 ...opts) :cases))
(def n (check:int -1000 1000))
(assert (= 101 (cases n)) "one draw: the enumerated case and 100 trials")
(assert (= 110 (cases (check:tuple n n))) "two draws of 3 edges: 9 more")
(assert (= 101 (cases (check:tuple n n) :pairs 0)) "and none with :pairs 0")
(assert (= 1 (cases (check:tuple n n) :trials 0)) "or with no trials")
(assert (= 10 (cases (check:tuple n n) :trials 0 :pairs 100)) "the pairs alone")
(def row (apply check:tuple (map (fn [_] n) (->array (range 16)))))
(assert (< 109 (cases row) 141) "1080 pairs take at most 40 cases")
```

A pair can need an array that is long enough, or one branch of a
`check:one-of`. The phase starts from a case that held both draws, so it
reaches them again:

```lisp
(def check ((import "std/check")))
(def xs (check:array-of (check:int 0 1000000) 50))
(defn holds? [v] (not (= v [1000000 1000000])))
(def r (check:run xs holds? :depth 0))
(assert (= [:pairs [1000000 1000000]] [(r :origin) (r :original)]))
(def far (check:tuple (check:int 0 5000) (check:int 0 5000)))
(def either (check:one-of [(check:constant :none) far]))
(def b (check:run either (fn [v] (not (= v [5000 0]))) :depth 0))
(assert (= [:pairs [5000 0]] [(b :origin) (b :original)]))
```

## What the seed decides

The phase reads a SplitMix64 stream of its own, seeded with `:seed`. The stream
decides the order of the pairs, which of two edges that make as many new pairs a
draw answers, and each draw that takes no part. So one seed always tests the same
cases.

Every seed tests each pair when the pairs fit in `:pairs`, the generator skips
no case, and no draw that takes no part decides which draws follow. Otherwise a
seed can leave a pair untested that another seed tests, so `elle --seed=N`
reaches pairs that seed 0 does not:

```lisp
(def check ((import "std/check")))
(def eight (fn [draw] (draw 8)))
(def row (apply check:tuple (map (fn [_] eight) (->array (range 16)))))
(defn pairs-at [seed]
  (let [seen @[]]
    (check:run row (fn [v] (push seen v) true) :depth 0 :trials 30 :seed seed)
    (apply set (map (fn [v] [(get v 0) (get v 1)]) (slice (freeze seen) 1 31)))))
(def one (pairs-at 1))
(assert (= one (pairs-at 1)) "a seed repeats its cases")
(assert (< (length one) 64) "30 cases cannot hold the 64 pairs of two draws")
(assert (< (length one) (length (union one (pairs-at 2)))) "seed 2 holds others")
```

A failing case shrinks and replays as any other does.

## Cases that skip, and draws of the property

A case whose generator skips is not tested, and its pairs count as not held. The
phase tries a pair once more as a replay of the first case that had both draws,
with the two edges in place. When that case skips too, a filter can be rejecting
the other edges, or no case at all can hold the pair.

The phase cannot tell which. So a pair that a skip kept out waits until each
other pair was tried. The phase then tries the waiting pairs in turn, with a
random edge for each other draw, until none waits or the generator ran `:pairs`
times. A pair that no case holds costs runs of the generator, and none of the
property.

This filter keeps one edge of the third draw. The edges that it rejects always
seem to make new pairs, so only the later tries find each pair of the first two
draws:

```lisp
(def check ((import "std/check")))
(def n (check:int -1000 1000))
(def top (check:filter (fn [[_ _ c]] (= c 1000)) (check:tuple n n n)))
(def ends [-1000 0 1000])
(each a in ends
  (each b in ends
    (let [r (check:run top (fn [v] (not (= v [a b 1000]))) :depth 0
                       :trials 1000 :skips 0)]
      (assert (= [:pairs [a b 1000]] [(r :origin) (r :original)])))))
```

A case that the property skips counts toward `:skipped`, but never toward
`:skips`, and its pairs count as held.

The property can draw too, through a [generated function](functions.md). The
phase does not see those draws, and each answers 0.
