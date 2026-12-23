# Examples

<!-- audited: 2026-12-21 -->

`check:run` tests the case of each value in `:examples` before the enumeration, and shrinks one that fails.

Given `:examples vs`, [check:run](../check.md) first tests one case for each
value of the array `vs`, in order. The case of a value is the one
`check:reflect` answers for it ([reflecting a value](reflect.md)). The run
then goes on to the enumeration and the random cases, as it does without
examples. `check:assert` takes `:examples` too, and tests them after its
stored cases ([stored cases](store.md)).

An example is a value, where `:choices` names a case
([replaying a case](replay.md)). The choices of a case make another value once
the generator changes, and nothing says so. A run reflects an example through
the generator as it is now. So a value that failed once stays a test of that
value, or the run refuses it.

The run raises `:argument-error` before any case runs when `vs` is not an
array, when `g` does not reflect, or when `g` makes no value identical to an
example.

```lisp
(def check ((import "std/check")))
(def pairs (check:array-of (check:tuple (check:int 0 99) (check:int 0 99)) 5))
(defn ascending? [xs]
  (all? (fn [[a b]] (<= a b)) xs))
(def ok (check:run pairs ascending? :examples [[[3 4]]] :depth 0 :trials 0))
(assert (= [true 2] [(ok :passed) (ok :cases)])
        "the example, then the one case of depth 0")
(def [_ err] (protect (check:run pairs ascending? :examples [[[3 400]]])))
(assert (= "run: expected each example to be a value g makes, got [[3 400]]"
           (err :message)))
```

## An example that fails

An example counts toward `:cases`, and an example that skips toward
`:skipped`. It counts toward no class ([classes of cases](classes.md)). The
run stops at the first example that fails, and shrinks it as it shrinks any
failing case. So `:original` holds the example, `:value` the shrunk case, and
`:origin` is `:example`. The message of `check:assert` says that the case came
from an example.

Given `:choices`, the run tests that one case and no example.

```lisp
(def check ((import "std/check")))
(def pairs (check:array-of (check:tuple (check:int 0 99) (check:int 0 99)) 5))
(defn rising? [xs]
  (all? (fn [[a b]] (<= a b)) xs))
(def reported [[1 2] [70 20] [5 5]])
(def r (check:run pairs rising? :examples [[[3 4]] reported [[9 1]]]))
(assert (= [false 2] [(r :passed) (r :cases)]) "the second example fails")
(assert (= [reported [[1 0]] :example] [(r :original) (r :value) (r :origin)])
        "and shrinks")
(def [_ err] (protect (check:assert pairs rising? :examples [reported])))
(assert (string/contains? (err :message) "from an example"))
(def one (check:run pairs rising? :examples [reported] :choices [0]))
(assert (= [true 1] [(one :passed) (one :cases)]) "the case of :choices alone")
```
