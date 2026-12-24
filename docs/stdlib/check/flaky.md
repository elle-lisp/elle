# Flaky properties

<!-- audited: 2026-12-23 -->

`check:run` replays the shrunk case once more to find a flaky property, and can withhold capabilities from every case.

## A replay of the shrunk case

A property is flaky when one case passes on one run and fails on another. The
cause is state the case does not draw: a clock, a file, a counter that
outlives the case, or a scheduler. The shrinker assumes that a case fails
each time it runs, so a flaky property shrinks to a case that may not fail
again.

After [check:run](../check.md) shrinks a failing case, it replays the choices
of the shrunk case once more. `:flaky` is `false` when that replay is
[the same failure](failure.md) as the shrunk case. It is `true` when the
replay passes, skips, or is another failure. A run that passes or gives up
has no `:flaky`. The replay counts in neither `:cases` nor `:skipped`, and
`check:assert` raises the same error whatever `:flaky` holds.

```lisp
(def check ((import "std/check")))
(def @seen @{})
(defn new-to-me? [n]
  (let [fresh (nil? (get seen n))]
    (put seen n true)
    (not fresh)))
(def r (check:run (check:int 0 9) new-to-me?))
(assert (= [false 0 true] [(r :passed) (r :value) (r :flaky)])
        "0 fails once, then passes on the replay")
(def steady (check:run (check:int 0 9) (fn [n] (< n 3))))
(assert (= [3 false] [(steady :value) (steady :flaky)]))
(assert (nil? (get (check:run (check:int 0 9) int?) :flaky)) "a pass has none")
(var runs 0)
(defn changes [n]
  (assign runs (+ runs 1))
  (error {:error (if (= runs 1) :first :later) :message "raised"}))
(def c (check:run (check:int 0 9) changes :choices [7] :shrinks 0))
(assert (= [:first true] [(get (c :error) :error) (c :flaky)])
        "the replay raised another error")
```

## Withholding capabilities

Given `:deny caps`, the generator and the property of each case run in a
fiber that withholds the capabilities of the set `caps`, as the `:deny` of
`fiber/new` withholds them ([capabilities](../../signals/capabilities.md)). A
call that needs a withheld capability does not run. The case fails with the
`:capability-denied` error the call raised, in the generator or the property,
whichever made the call. Every case of the run is withheld the same set: the
enumeration, the [pairs of edges](pairs.md), the random cases, a replay, each
candidate of the shrinker, the explanation and the replay of the shrunk case.

`:deny |:io :exec|` finds a property that reaches the scheduler or starts a
process, and each is a common cause of a flaky property.

```lisp
(def check ((import "std/check")))
(defn noisy [n]
  (println n)
  true)
(def r (check:run (check:int 0 9) noisy :deny |:io|))
(assert (= [:property 0] [(r :failed-in) (r :value)]))
(assert (= :capability-denied (get (r :error) :error)))
(assert (= |:io| (get (r :error) :denied)) "the error names what it withheld")
(assert (get (check:run (check:int 0 9) int? :deny |:io :exec|) :passed))
```

`check:assert` takes `:deny`, as `check:run` does. A set that `fiber/new`
refuses raises `:argument-error` when `check:run` is called, as
[arguments](arguments.md) says.
