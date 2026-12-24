# Classes of cases

<!-- audited: 2026-12-23 -->

`check:classify` puts a case in a class, `check:cover` requires a share of the cases in one, and a run counts each class.

A property that passes says nothing about the cases it passed on. A generator
of arrays can make mostly short ones, and a property of long arrays then
passes on almost none. A class names a kind of case, and a run counts how
many of its cases are in each class.

| Call | Does |
|------|------|
| `(check:classify ok class)` | puts the case in `class`, a keyword, when `ok` is true |
| `(check:cover share ok class)` | does the same, and requires that at least `share` in a hundred of the counted cases are in `class`; `share` is a number from 0 to 100 |

Each call returns `true` when `ok` is true, and `false` when it is `false` or
`nil`. A generator or a property calls either one, as it calls `check:assume`
([check](../check.md)). The call emits the user signal `:check/class`, which
the case catches and resumes. Outside a case no fiber catches the signal, and
the program stops. A case is in a class once, however often it names the
class.

## The cases a run counts

A run of `check:run` or `check:assert` counts each random case that passes.
No other case counts, toward a class or toward a cover: an enumerated case, a
case of the [pairs of edges](pairs.md), a stored case, an example, a replay of
`:choices`, a case that skips, a candidate of the shrinker, a variation of the
explanation. The enumeration and the pairs hold chosen cases in a fixed order,
so their classes say nothing about what the generator makes.

`:classes` of the result is a struct that holds, for each class, how many
counted cases are in it. A class no counted case is in has no key.

```lisp
(def check ((import "std/check")))
(def xs (check:array-of (check:int 0 9) 8))
(defn sorts-twice? [v]
  (check:classify true :any)
  (check:classify (empty? v) :empty)
  (check:classify (> (length v) 3) :long)
  (check:classify (> (length v) 8) :too-long)
  (= (sort (sort v)) (sort v)))
(def classes (get (check:run xs sorts-twice?) :classes))
(assert (= 100 (classes :any)) "each of the 100 random cases")
(assert (< 0 (classes :long) (classes :empty) 100)
        "more empty arrays than long, since early cases are short")
(assert (nil? (get classes :too-long)) "no case is in it")
(assert (= {} (get (check:run xs sorts-twice? :trials 0) :classes))
        "the enumeration counts nothing")
```

## A cover the run does not meet

A run whose cases all pass then checks each cover a counted case named. A
class with `c` of `n` counted cases meets a share `s` when `100 * c` is at
least `s * n`. When one class has two covers, the larger share holds. A cover
that no counted case named requires nothing, so a run of `:trials 0` meets
every cover.

A run that does not meet a cover fails: `:passed` is `false`, the result has
no counterexample, and `:error` is the `:check-uncovered` error.
`check:assert` raises that error. A run that fails on a case, or that gives
up, reports that and checks no cover.

| Key of the error | Holds |
|------------------|-------|
| `:error` | `:check-uncovered` |
| `:message` | each unmet class with its count, the counted cases and its share |
| `:uncovered` | an array of one struct for each unmet class, in the order of the class names: its `:class`, its `:share`, its `:count`, and the counted `:cases` |

```lisp
(def check ((import "std/check")))
(def xs (check:array-of (check:int 0 9) 8))
(defn wants-long [v]
  (check:cover 5 (> (length v) 3) :long)
  (check:cover 90 (> (length v) 3) :long)
  (check:cover 100 (int? (length v)) :counted)
  true)
(def short (check:run xs wants-long))
(assert (= [false :check-uncovered] [(short :passed) (get (short :error) :error)]))
(def unmet (get (short :error) :uncovered))
(assert (= [[:long 90 100]]
           (map (fn [u] [(u :class) (u :share) (u :cases)]) unmet))
        "the larger share of :long, and :counted is met")
(assert (= (get (get unmet 0) :count) (get (short :classes) :long)))
(def [ok? err] (protect (check:assert xs wants-long)))
(assert (= [false :check-uncovered] [ok? (err :error)]) "check:assert raises it")
(assert (get (check:run xs wants-long :trials 0) :passed) "no counted case")
```

A share is a share of one run's random cases, and another seed gives another
count. `elle --seed=N` changes the seed of every run that names none
([config](../../config.md)). So set a share well under the share the
generator gives.
