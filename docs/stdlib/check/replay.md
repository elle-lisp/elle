# Replaying a case

<!-- audited: 2026-12-05 -->

`check:run` tests the one case that the choices of an earlier run make, and shrinks it when it fails.

Given `:choices cs`, [check:run](../check.md) replays the case whose draws
answer the choices of `cs` in order, and shrinks it when it fails. A choice at
or past its draw's bound answers 0, and so does each draw past the end of
`cs`. It runs no enumeration and no random case, so `:depth`, `:trials`,
`:seed` and `:skips` change nothing. When that case skips, the run passes
with `:cases` 0 and `:skipped` 1. `cs` is an array of integers of 0 or more,
such as the `:choices` of an earlier run. A replay of a run's `:choices` makes
the case that run shrank to.

When `cs` is not such an array, `check:run` raises `:argument-error`.
`check:assert` takes `:choices`, as `check:run` does.

```lisp
(def check ((import "std/check")))
(def g (check:int 0 1000))
(defn below-17 [n] (< n 17))
(def r (check:run g below-17 :choices [1000]))
(assert (= [1000 17 1 true] [(r :original) (r :value) (r :cases) (r :minimal)]))
(def again (check:run g below-17 :choices (r :choices)))
(assert (= [17 17] [(again :original) (again :value)]) "a replay of :choices")
(assert (get (check:run g below-17 :choices [1001]) :passed) "1001 answers 0")
(assert (get (check:run g below-17 :choices []) :passed) "and so does the end")
```
