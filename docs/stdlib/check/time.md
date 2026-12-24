# The time of a run

<!-- audited: 2026-12-24 -->

No option bounds the time of a run: a run yields to the scheduler at fixed places, so a timer around it ends it there.

A run of [check:run](../check.md) yields with `(ev/sleep 0)` once before each
of these:

| Place | What lies between two yields |
|-------|------------------------------|
| a phase of the search: the stored cases, the examples, the enumeration, the [pairs of edges](pairs.md), the random cases, or a replay | every case of the phase: each stored case or example, the cases `:depth`, `:pairs` and `:trials` allow, or the one case of the replay |
| a sweep of the shrinker over the draws of the case it holds | every candidate of the sweep, which `:shrinks` bounds |
| a part the explanation varies | every variation of the part, which `:explain` bounds |
| the replay of the shrunk case | one case |

A run holds a phase of stored cases or of examples only when it has one.
`check:assert` yields as `check:run` does, and `check:enumerate` and
`check:sample` each search one phase.

No yield is inside the loop over cases, because a yield costs a large part of
what a small case costs. So the count of yields follows from the run alone,
and never from the count of its cases or candidates. A fiber whose mask holds
`:io` catches each yield of the run it resumes, and counts them:

```lisp
(def check ((import "std/check")))
(defn yields-of [thunk]
  (let [f (fiber/new thunk |:io|)
        @n 0]
    (fiber/resume f)
    (while (fiber/signaled? f :io)
      (assign n (+ n 1))
      (fiber/resume f nil))
    n))
(def g (check:int 0 1000))
(assert (= 3 (yields-of (fn [] (check:run g int? :trials 10))))
        "the enumeration, the pairs of edges and the random cases")
(assert (= 3 (yields-of (fn [] (check:run g int? :trials 1000))))
        "whatever the count of cases")
(assert (= 3 (yields-of (fn [] (check:run g int? :pairs 0))))
        "a phase that tests no case yields too")
(assert (= 1 (yields-of (fn [] (check:run g int? :choices [7])))) "one replay")
(assert (= 4 (yields-of (fn [] (check:run g int? :trials 10 :examples [3 4]))))
        "one more for the examples")
(assert (= 3 (yields-of (fn [] (check:run g int? :trials 10 :examples []))))
        "no phase of examples when there is none")
(def many (check:array-of (check:int 0 99) 45))
(assert (= 3 (yields-of (fn [] (check:run many (fn [xs] (< (length xs) 45))
                                          :choices [45 ...(range 1 46)]))))
        "the replay, one sweep of a thousand candidates, and the shrunk case")
```

## A timer around a run

A yield gives a fiber whose timer is due its turn. So `ev/timeout` and
`ev/race` end a run at its next yield ([concurrency](../../concurrency.md)).
Between two yields a run keeps the thread, and the options of the table bound
how long.

```lisp
(def check ((import "std/check")))
(var cases 0)
(defn slow [n]
  (assign cases (+ cases 1))
  (let [until (+ (clock/monotonic) 0.001)]
    (while (< (clock/monotonic) until) nil))
  (< cases 70))
(def r (ev/timeout 0.05 (fn [] (check:run (check:int 0 1000) slow :depth 60))))
(assert (nil? r) "the enumeration outlasts the timer, and the next yield ends the run")
(def quick (ev/timeout 60 (fn [] (check:run (check:int 0 9) int? :trials 10))))
(assert (quick :passed) "a run that ends first answers its result")
```

`ev/timeout` answers `nil` when the timer wins. The run then answers nothing,
and a failing case it had found is lost with it. So assert what `ev/timeout`
answers.

## What a timer does not end

A yield ends no case. A property that waits on the scheduler gives the timer
its turn, and the timer ends the run inside that case. A property that loops
without such a wait keeps the thread, and no timer fires until it returns.
Put an `(ev/sleep 0)` in a loop that may not end.

```lisp
(def check ((import "std/check")))
(defn sleeper [n]
  (ev/sleep 30)
  true)
(assert (nil? (ev/timeout 0.05 (fn [] (check:run (check:int 0 9) sleeper))))
        "the timer ends a case that waits")
```

## Where a run does not yield

A fiber that withholds `:io` cannot reach the scheduler
([capability bits](../../signals/bits.md)). A run in such a fiber does not
yield, and it ends as it would with no timer.

A run that yields suspends its fiber. A host that holds no suspension refuses
every run with its own error, as `eval` does
([fiber primitives](../../signals/primitives.md)).

```lisp
(def check ((import "std/check")))
(defn run-it []
  (check:run (check:int 0 9) int? :trials 10))
(def withheld (fiber/new run-it |:error| :deny |:io|))
(assert (get (fiber/resume withheld) :passed) "no yield, and the run ends")
(def [ok? err] (protect (eval '(run) {'run run-it})))
(assert (= [false :eval-error] [ok? (get err :error)]) "eval refuses the run")
```
