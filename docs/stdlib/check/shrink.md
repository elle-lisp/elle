# Shrinking a case

<!-- audited: 2026-12-23 -->

How `check:run` shrinks a failing case: which sequence is simpler, the steps, the cap, and when the result is minimal.

[check:run](../check.md) stops at the first failing case and shrinks it. It
runs the generator and the property again on simpler choice sequences, the
candidates. It keeps each candidate that is [the same failure](failure.md) as
the first failing case. So a case never shrinks onto another defect, and a
candidate whose case skips is never kept.

A sequence is simpler when it holds fewer choices, or as many and a smaller one
at the first choice that differs. Each draw counts as one, whatever its bound.
The shrinker runs a candidate only when it is simpler than the case it keeps.

## A candidate runs once

Two steps can propose one sequence, and so can one step at two draws: deleting
either of two equal elements leaves the same array. The shrinker runs each
sequence at most once. A candidate it rejected stays rejected, because the case
it keeps is always the same failure and only gets simpler. When the property is
[flaky](flaky.md), a second run could answer otherwise, and there is none.

A repeat does not count towards the cap. Here the deletion of each of five equal
elements makes one sequence, so a cap of 1 is enough:

```lisp
(def check ((import "std/check")))
(def five (check:array-of (check:bool) 5 :min 5))
(var calls 0)
(defn never [_]
  (assign calls (+ calls 1))
  false)
(def r (check:run five never :shrinks 1))
(assert (= [true 3] [(r :minimal) calls])
        "the first case, one candidate, and the shrunk case again")
```

## The steps

| Step | What the shrinker changes |
|------|---------------------------|
| Delete elements | the choices of a run of consecutive elements of an array that `(draw g lo hi)` made, and that array's length, chosen that many less; the array keeps at least `lo` elements |
| Join arrays | two neighboring elements that are each one array of one `lo` and `hi`, joined into one element when it holds at most `hi`; the outer array's length is chosen one less |
| Delete an index | one element of an array whose elements are each one draw, when another element's choice names a later element; each such choice is one less |
| Sort elements | the choices of a run of three or more consecutive elements of an array, sorted, each element's choices moved whole |
| Swap calls | the choices of two neighboring generator calls inside the same calls, each moved to the other's place: two elements of one array, or two parts of one tuple |
| Delete a draw | the choice of one draw whose bound is more than 1 |
| Hoist a call | the choices of a generator call, replaced by those of a call inside it |
| Zero a run | the choices of a run of draws that starts and ends at a choice above 0, all to 0 |
| Lower equal choices | the choice of each draw that holds one choice, all to one smaller choice |
| Lower two choices | the choices of one draw and a later one, each less one amount |
| Move between choices | an even amount from the choice of one draw to the choice of a later draw of the same bound; the later choice stops at the bound less one |
| Lower a choice | the choice of one draw, to a smaller one |
| Lower at a ratio | the choices of one draw and a later one, both lowered while the numbers they name keep their ratio |
| Lower and delete | the choice of one draw, `k` less, with `k` consecutive later draws deleted; or that choice 1 less, with the draws of one later generator call deleted |
| Merge elements | two neighboring elements of an array whose elements are each one draw, made one element whose choice is the sum of both choices, or that sum plus 1; the array's length is chosen one less |

A draw of bound 1 always answers 0, so deleting it would only move each later
choice to the draw before, as deleting the next draw does.

A move takes an even amount because the choices of `check:int` alternate
between a positive and a negative value across 0. An even amount keeps the sign
of both values. The later choice stops at its bound less one, which names the
last value of its draw.

The shrinker does not know which number a choice names, so lowering at a ratio
reads both choices in each way that `check:int` names one: from 0, from 1, and
across 0, where it keeps both signs. It takes a pair whose ratio in lowest terms
is `p:q`, with `p` and `q` different and at most 16. Two numbers that have no
relation rarely reduce so far.

Lowering and deleting tries each `k` at each later place, so a long case has many
candidates. That step, the merge and lowering at a ratio therefore run last, at a
case that every other step leaves as it is. When one of them keeps a candidate, every step runs
again.

## The cap

The shrinker runs at most `m` candidates, given as `:shrinks m`, and `m` is
1000 by default. When `m` is not an integer of 0 or more, `check:run` raises
`:argument-error`. The result is the same failure as the first failing case.

Unless the cap stopped the shrinker, no one step gives a simpler sequence that
is that failure. A lowered choice is then the choice less 1 or 0, and two
choices lowered together are each less 1 or each less the smaller. The numbers
`p * s` and `q * s`, lowered at their ratio, are then those of `s` less 1 or of 0.
A move is then an amount of 2.

A cap of 0 keeps the replayed case. The swap moves the 5 behind the zeros,
because zeros first make simpler choices. A draw counts as one, so one wide
draw is simpler than three narrow ones:

```lisp
(def check ((import "std/check")))
(def g (check:int 0 1000))
(def capped (check:run g (fn [n] (< n 17)) :choices [1000] :shrinks 0))
(assert (= [1000 false] [(capped :value) (capped :minimal)]))
(def digits (check:array-of (check:int 0 9) 6 :min 3))
(def small? (fn [xs] (all? (fn [x] (< x 5)) xs)))
(def swapped (check:run digits small? :choices [0 5 0 0]))
(assert (= [[5 0 0] [0 0 5]] [(swapped :original) (swapped :value)]))
(def wide-or-three
  (fn [draw]
    (if (= 0 (draw 2)) [(draw 2) (draw 2) (draw 2)] [(draw 1000000)])))
(def one (check:run wide-or-three (fn [_] false) :choices [1 999999]))
(assert (= [[0] [1 0]] [(one :value) (one :choices)]))
```

Two parts of one tuple swap as two elements of one array do, so the full
array moves behind the empty ones:

```lisp
(def check ((import "std/check")))
(def part (check:array-of (check:int 0 9) 1))
(defn small? [xss] (< (fold + 0 (fold concat [] xss)) 5))
(def r (check:run (check:tuple part part part) small? :choices [1 5 0 0]))
(assert (= [[[5] [] []] [[] [] [5]]] [(r :original) (r :value)]))
```

## Related values

A case that fails only while two values keep their relation shrinks both at
once. Lowering either one alone passes:

```lisp
(def check ((import "std/check")))
(def pair (check:tuple (check:int 0 1000) (check:int 0 1000)))
(defn differ? [[a b]] (or (< a 10) (not (= a b))))
(assert (= [10 10] (get (check:run pair differ? :choices [500 500]) :value)))
(defn not-one-apart? [[a b]] (or (< a 10) (not (= 1 (- a b)))))
(def apart (check:run pair not-one-apart? :choices [500 499]))
(assert (= [10 9] (apart :value)))
```

Two values can also keep a ratio, and then no one amount lowers both. The step
finds the ratio in the values themselves:

```lisp
(def check ((import "std/check")))
(defn shrunk [n fails? v]
  (get (check:run (check:tuple n n) (fn [p] (not (fails? p)))
                  :examples [v] :depth 0) :value))
(defn twice? [[a b]] (and (>= a 10) (= a (* 2 b))))
(assert (= [10 5] (shrunk (check:int 0 5000) twice? [2000 1000])))
(assert (= [10 5] (shrunk (check:int 1 5000) twice? [2000 1000])))
(defn opposite? [[a b]] (and (<= a -10) (= a (* -2 b))))
(assert (= [-10 5] (shrunk (check:int -5000 5000) opposite? [-2000 1000])))
```

A case that fails only while one value falls as the other rises shrinks by a
move. Lowering -800 alone passes, and so does lowering both:

```lisp
(def check ((import "std/check")))
(def pair (check:tuple (check:int -1000 1000) (check:int -1000 1000)))
(defn above? [[a b]] (> (+ a b) -1500))
(def r (check:run pair above? :choices [1600 1400]))
(assert (= [[-800 -700] [-500 -1000]] [(r :original) (r :value)]))
```

## A draw that decides later draws

A generator can draw a count first, and then draw as many values as the count
says. Deleting a value alone leaves the count too high, and lowering the count
alone drops the last value. Lowering and deleting does both, so any value can
go:

```lisp
(def check ((import "std/check")))
(def counted
  (check:bind (check:int 1 9)
              (fn [n] (check:array-of (check:int 0 99) n :min n))))
(defn small? [xs] (all? (fn [x] (< x 50)) xs))
(def r (check:run counted small? :choices [2 0 0 0 70]))
(assert (= [[0 0 70] [50]] [(r :original) (r :value)]))
```

A counted value can take several draws. The deletion of a whole generator call
removes such a value while its count falls by 1:

```lisp
(def check ((import "std/check")))
(def row (check:tuple (check:int 0 9) (check:int 0 9)))
(def rows (check:bind (check:int 1 4) (fn [n] (check:array-of row n :min n))))
(defn low? [rs] (all? (fn [[_ b]] (< b 5)) rs))
(def r (check:run rows low? :choices [1 0 0 0 0 7]))
(assert (= [[[0 0] [0 7]] [[0 5]]] [(r :original) (r :value)]))
```

## Values that share a sum

A case can fail only while the sum of its values stays high. Deleting 1 from
`[1 999]` lowers the sum, and a move of an even amount cannot empty a choice of
1. The merge makes one element of both and keeps their sum.

When the range of `check:int` crosses 0, the choice of a positive `v` is
`2v - 1`. So the choice of the sum of two positive values is the sum of their
choices plus 1. For two negative values, or in a range that starts at 0, it is
the sum of their choices. The merge tries both, and skips a sum at or past the
bound of the draw.

```lisp
(def check ((import "std/check")))
(defn under? [xs] (< (fold + 0 xs) 1000))
(def signed (check:array-of (check:int -5000 5000) 4))
(def r (check:run signed under? :examples [[1 999]] :depth 0))
(assert (= [[1 999] [1000]] [(r :original) (r :value)]))
(def positive (check:array-of (check:int 0 5000) 4))
(def p (check:run positive under? :examples [[1 999]] :depth 0))
(assert (= [[1 999] [1000]] [(p :original) (p :value)]))
```
