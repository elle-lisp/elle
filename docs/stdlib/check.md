# check

<!-- audited: 2026-12-21 -->

Property-based testing: generators, every small case up to a bound, random cases past it, and a shrunk counterexample.

```lisp
(def check ((import "std/check")))
(def pairs (check:array-of (check:tuple (check:int 0 9) (check:int 0 9)) 8))
(assert (check:assert pairs (fn [xs] (= (sort (sort xs)) (sort xs)))))
```

## A case is the choices of its draws

A generator is a function of one argument, `draw`. `(draw n)` returns an
integer from 0 to `n` less one, and `n` is between 1 and 2^62. A generator
builds its value from the integers it draws, so the sequence of choices
decides the value. Choice 0 is the simplest answer to every draw, and each
generator below makes its simplest value from it.

The choices a case's draws answered, in order, are that case. A random draw
takes its choice from a SplitMix64 stream, each choice as often as any other.
A replay of a choice sequence answers each draw with the next choice. A choice
at or past the draw's bound answers 0, and so does each draw past the end of
the sequence, so every draw ends.

`(draw n edges)` names `edges`, an array of choices from 0 to `n` less one.
One random draw in 8 answers one of them, each as often as the others. The
case records that edge as the draw's choice, so a replay of the case answers
it again. The enumeration and a replay ignore `edges`. A draw that names no
edges takes nothing from the stream to decide.

`(draw ws)` names `ws`, an array of weights, each an integer of 1 or more. It
answers an index of `ws`. A random draw answers each index in proportion to
its weight, and the case records the index as the draw's choice. The
enumeration and a replay answer as `(draw (length ws))` does.

| Generator | Value | Simplest |
|-----------|-------|----------|
| `(check:constant v)` | `v` | `v` |
| `(check:bool)` | `false` or `true` | `false` |
| `(check:int lo hi)` | an integer from `lo` to `hi` | the one nearest 0 |
| `(check:element xs)` | an element of the array `xs` | the first |
| `(check:one-of gens :weights ws)` | a value of one generator in the array `gens`, picked by the weights `ws` when given | the first's |
| `(check:array-of g max :min n)` | an array of `n` to `max` values of `g`; `n` is 0 by default | the shortest |
| `(check:tuple g ...)` | an array of one value of each generator | each part's simplest |
| `(check:map f g)` | `(f v)` for a value `v` of `g` | `f` of `g`'s simplest |
| `(check:bind g f)` | a value of the generator `(f v)`, for `v` of `g` | |
| `(check:filter pred g)` | a value `v` of `g` for which `(pred v)` holds | the simplest of `g`'s that `pred` keeps |
| `(check:function g)` | a function whose every call answers a value of `g`, as [generated functions](check/functions.md) says | one whose every call answers `g`'s simplest |

[Generators of data](check/data.md) and [generators of text](check/text.md)
list the generators built from these. [Reflecting a value](check/reflect.md)
says which generators answer the choices of a value, and what `:from` gives
`check:map` and `check:bind`.

`check:int` draws values nearer 0 first, a positive value before its
negative. Its edges are `lo`, `hi`, and 0 when the range holds 0. A
generator of your own calls `draw` directly:

```lisp
(def check ((import "std/check")))
(def even (fn [draw] (* 2 (draw 50))))
(assert (= [0 2 4] (check:enumerate even 2)))
(assert (= [0 1 -1 2 -2] (check:enumerate (check:int -5 5) 4)))
(def top (fn [draw] (draw 1000 [999])))
(assert (= [0 1 2] (check:enumerate top 2)) "the enumeration ignores edges")
(def coin (fn [draw] (draw [1 9])))
(assert (= [0 1] (check:enumerate coin 1)) "and weights")
(def ones (length (filter (fn [v] (= v 1)) (check:sample coin :count 1000))))
(assert (< 860 ones 940) "nine random draws in ten answer index 1")
(def big (bit/shl 1 40))
(def xs (check:sample (check:int (- big) big) :count 400))
(assert (all? (fn [v] (any? (fn [x] (= x v)) xs)) [(- big) 0 big]))
```

`(draw g lo hi)` returns an array of `lo` to `hi` values of the generator
`g`, where `0 <= lo <= hi`. It draws the length as one choice, then each
element in order. A random case favors a short length
([random lengths](check/lengths.md)). The case records which draws make each
element, so the shrinker can delete a run of them. `check:array-of` makes its
arrays this way.
An array built from a count the generator draws itself gives the shrinker no
element to delete.

```lisp
(def check ((import "std/check")))
(def digits (fn [draw] (draw (check:int 0 9) 1 3)))
(assert (= [[0] [1] [2] [0 0] [0 1] [1 0] [0 0 0]] (check:enumerate digits 2)))
```

## Every small case, then random cases

The size of a case is the sum of its choices. `(check:enumerate g depth)`
returns the value of every choice sequence whose size is at most `depth`,
in the lexicographic order of the sequences. A draw past the end of a
sequence answers 0, so the enumeration is finite for a generator that stops
on choice 0.

`(check:sample g :seed s :count n)` returns `n` values of `g` drawn from
random choices, from a SplitMix64 stream seeded with `s`. The same seed gives the
same values on every run and every build, so a property test stays
deterministic. The defaults are seed 0 and 100 values.

```lisp
(def check ((import "std/check")))
(def g (check:array-of (check:bool) 3))
(assert (= (check:sample g :seed 7 :count 5) (check:sample g :seed 7 :count 5)))
(assert (= [[] [false] [true] [false false]] (check:enumerate g 2)))
```

## Skipping a case

`(check:assume ok)` returns `true` when `ok` is true. When `ok` is `false` or
`nil`, it skips the case, which then neither passes nor fails. A generator or
a property can call it. `check:filter` calls it on `(pred v)`, so a value
the filter rejects skips the whole case, and the filter draws nothing again.

`check:assume` skips a case in two steps. First it emits the user signal
`:check/skip`, which the case catches and no `protect` does. The case notes
the skip and resumes, and `check:assume` then raises the error `:check/skip`,
so a `defer` or `with` around it cleans up. The case skips whatever its code
does after that. Outside a case no fiber catches the signal, and the program
stops.

`check:enumerate` leaves a skipped case out. `check:sample` draws until it has
`n` values, and raises `:check-gave-up` when `10 * n` cases skip.

```lisp
(def check ((import "std/check")))
(def odd (check:filter odd? (check:int 0 9)))
(assert (= [1 3 5 7 9] (check:enumerate odd 9)))
(assert (all? odd? (check:sample odd :seed 3 :count 20)))
(def f (fiber/new (fn [] (check:assume (> 1 2))) |:check/skip :error|))
(fiber/resume f)
(assert (fiber/signaled? f :check/skip) "first the signal")
(assert (= :check/skip (get (fiber/resume f) :error)) "then the error")
(def pairs (check:tuple (check:int 0 9) (check:int 0 9)))
(defn ascending? [[a b]]
  (protect (check:assume (< a b)))
  (neg? (- a b)))
(assert (check:assert pairs ascending?) "the case skips through a protect")
```

## Running a property

`(check:run g prop :depth d :trials t :seed s :skips k :shrinks m)`
tests the property `prop` on every case `check:enumerate` gives at depth `d`,
then on `t` random cases from the seed `s`. A case fails when `prop` returns
`false` or `nil`, or raises an error. A case also fails when the generator
raises, and then the case has no value. The defaults are depth 4, 100 trials
and the seed `(vm/config :seed)` holds, which `elle --seed=N` sets
([config](../config.md)), or 0 when it holds nil. So a run with no flag and no
`:seed` repeats itself, and a run with the flag tries other random cases.

```lisp
(def check ((import "std/check")))
(defn first-random [& seed]
  (get (check:run (check:int 0 1000) zero? :depth 0 :shrinks 0
                  ...seed) :original))
(vm/config-set :seed 5)
(def flagged (first-random))
(vm/config-set :seed nil)
(assert (= (first-random :seed 5) flagged) "the flag's seed is the default")
(assert (= (first-random :seed 0) (first-random)) "and 0 without it")
(assert (not (= (first-random :seed 0) flagged)) "seeds 0 and 5 differ here")
```

A skipped case does not count as one of the `t` random cases, so `check:run`
draws random cases until `t` of them pass or one fails. When `k` random
cases skip, `check:run` gives up. The default of `k` is `10 * t`. The
enumeration ends by itself, so its skipped cases do not count towards `k`.

`check:run` stops at the first failing case and shrinks it to a simpler case
that is [the same failure](check/failure.md). The shrinker runs at most `m`
candidates, as [shrinking a case](check/shrink.md) says.

Given `:choices`, `check:run` tests one case and shrinks it, as
[replaying a case](check/replay.md) says. Given `:examples`, it first tests
the case of each example value, as [examples](check/examples.md) says. Given
`:explain`, it varies each part of the shrunk case, as
[explaining a case](check/explain.md) says. It replays the shrunk case once
more, and given `:deny`, it withholds capabilities from each case, as
[flaky properties](check/flaky.md) says. No option bounds its time: a timer
does, as [the time of a run](check/time.md) says.

`check:run` returns a struct:

| Key | Holds |
|-----|-------|
| `:passed` | `true` when every case that did not skip passed, and the run met each cover |
| `:cases` | how many cases passed or failed |
| `:skipped` | how many cases skipped |
| `:failed-in` | `:generator` or `:property`: where the shrunk case failed |
| `:value` | the shrunk counterexample, or `nil` when its generator raised |
| `:choices` | the choice each draw of the shrunk case answered |
| `:minimal` | `false` when the cap stopped the shrinker, else `true` |
| `:calls` | the calls of each function the shrunk case made, as [generated functions](check/functions.md) says |
| `:free` | the path of each part of `:value` that does not matter, as [explaining a case](check/explain.md) says |
| `:flaky` | `true` when a replay of the shrunk case was not the same failure, as [flaky properties](check/flaky.md) says |
| `:original` | the value of the first failing case, before shrinking |
| `:origin` | where the first failing case came from: `:choices`, `:example`, `:enumeration` or `:random` |
| `:classes` | how many random cases are in each class, as [classes of cases](check/classes.md) says |
| `:error` | what the shrunk case raised, or `nil` when it returned false; the `:check-gave-up` error when `check:run` gave up; the `:check-uncovered` error when it did not meet a cover |

```lisp
(def check ((import "std/check")))
(def r (check:run (check:int 0 1000) (fn [n] (< n 17))))
(assert (not (r :passed)))
(assert (= 17 (r :value)) "shrinking finds the smallest failure")
(assert (= [17] (r :choices)) "from one draw")
(assert (= :random (r :origin)) "no case of depth 4 fails")
(def ok (check:run (check:int 0 9) (fn [n] (< n 10)) :trials 5))
(assert (ok :passed))
(assert (nil? (get ok :origin)) "no case failed")
```

A generator that raises fails its case in the generator. Seed 1 first finds a
case that fails in the property, so its shrinking passes over 36:

```lisp
(def check ((import "std/check")))
(defn raises-at [bad]
  (fn [draw]
    (let [n (draw 1001)]
      (when (bad n) (error {:error :bad-draw :message (string n)}))
      n)))
(def r (check:run (raises-at (fn [n] (= n 36))) (fn [n] (< n 30)) :seed 1))
(assert (= [:property 30] [(r :failed-in) (r :value)]))
(def g (check:run (raises-at (fn [n] (>= n 500))) (fn [n] true) :seed 1))
(assert (= [:generator nil [500]] [(g :failed-in) (g :value) (g :choices)]))
(assert (= :bad-draw (get (g :error) :error)))
```

A run that gives up has `:passed` false and no counterexample. A filtered
generator shrinks to the simplest value its filter keeps:

```lisp
(def check ((import "std/check")))
(def evens (check:filter even? (check:int 0 1000)))
(assert (= 10 (get (check:run evens (fn [n] (< n 10))) :value)))
(def none (check:run (check:filter (fn [_] false) (check:int 0 9)) (fn [_] true)))
(assert (= [false 0 nil] [(none :passed) (none :cases) (none :value)]))
(assert (= :check-gave-up (get (none :error) :error)))
```

`(check:assert g prop ...)` takes the same arguments and returns `true` when
the property holds. When it fails, it raises `:failed-assertion`. When
`check:run` gives up, `check:assert` raises its `:check-gave-up` error.
`check:assert` also replays the failing cases a store kept for its property
first, and reports each new one, as [stored cases](check/store.md) says.

The message of `:failed-assertion` names the shrunk counterexample, marked as
[explaining a case](check/explain.md) says, or what its generator raised. It
names where the case came from: the seed, the depth of the enumeration,
replayed choices, a stored case or an example. It ends with `:choices` and the
choices of the shrunk case, ready to paste into a call of `check:run` or
`check:assert`. The error carries the result's `:choices` and `:origin`.

```lisp
(def check ((import "std/check")))
(def [ok? err] (protect (check:assert (check:int 0 99) (fn [n] (< n 50)))))
(assert (not ok?))
(assert (= :failed-assertion (err :error)))
(assert (= [50] (err :choices)) "the one choice of 50")
(assert (= :random (err :origin)))
(assert (string/ends-with? (err :message) ":choices [50]") "a form to paste")
(def [_ low] (protect (check:assert (check:int 0 99) zero?)))
(assert (string/contains? (low :message) "from the enumeration at depth 4"))
```

## Arguments

Every `check:` call refuses a bad argument with `:argument-error`, as
[arguments](check/arguments.md) says.
