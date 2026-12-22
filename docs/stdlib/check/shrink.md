# Shrinking a case

<!-- audited: 2026-12-21 -->

How `check:run` shrinks a failing case: which sequence is simpler, the steps, the cap, and when the result is minimal.

[check:run](../check.md) stops at the first failing case and shrinks it. It
runs the generator and the property again on simpler choice sequences, the
candidates. It keeps each candidate that is [the same failure](failure.md) as
the first failing case. So a case never shrinks onto another defect, and a
candidate whose case skips is never kept.

A sequence is simpler when it holds fewer choices, or as many and a smaller one
at the first choice that differs. Each draw counts as one, whatever its bound.
The shrinker runs a candidate only when it is simpler than the case it keeps.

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

A draw of bound 1 always answers 0, so deleting it would only move each later
choice to the draw before, as deleting the next draw does.

A move takes an even amount because the choices of `check:int` alternate
between a positive and a negative value across 0. An even amount keeps the sign
of both values. The later choice stops at its bound less one, which names the
last value of its draw.

## The cap

The shrinker runs at most `m` candidates, given as `:shrinks m`, and `m` is
1000 by default. When `m` is not an integer of 0 or more, `check:run` raises
`:argument-error`. The result is the same failure as the first failing case.

Unless the cap stopped the shrinker, no one step gives a simpler sequence that
is that failure. A lowered choice is then the choice less 1 or 0, and two
choices lowered together are each less 1 or each less the smaller. A move is
then an amount of 2.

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

A case that fails only while one value falls as the other rises shrinks by a
move. Lowering -800 alone passes, and so does lowering both:

```lisp
(def check ((import "std/check")))
(def pair (check:tuple (check:int -1000 1000) (check:int -1000 1000)))
(defn above? [[a b]] (> (+ a b) -1500))
(def r (check:run pair above? :choices [1600 1400]))
(assert (= [[-800 -700] [-500 -1000]] [(r :original) (r :value)]))
```
