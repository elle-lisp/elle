# Stored cases

<!-- audited: 2026-12-23 -->

`check:assert` replays the failing cases a store kept for its property before any other case, and reports each new one.

`elle test` is the store ([test cases](../../test-cases.md)). It hands each
file the cases it keeps for that file, and reads back each case the file
reports. A program run with `--check-cases=PATH` reads the cases from a file
instead ([config](../../config.md)).

## A property's key

The key of a property is where it was written: `(meta/origin prop)`, as the
text `file:line:col`. A `defn` answers the line of the `defn`, and an inline
`fn` the column of its own form. A property with no origin has no key, and
`check:assert` neither replays nor reports a case of it. Two properties that
one function makes share a key, and each replays the cases of both; a case
of one property is a valid case of the other.

## Replaying the stored cases first

`(vm/config :check-cases)` holds nil, or JSON text: an array of objects, each
with an `origin`, a key, and `choices`, an array of choices. When the text
names cases for the property's key, and the call gives no `:choices`,
`check:assert` replays each of them in order, before the enumeration. The run
shrinks a stored case that fails as it shrinks any failing case. The message
says that the case came from a stored case, and the error's `:origin` is
`:stored`. When every stored case passes, the run goes on as it would have
without them. [A run in a fence](fence.md) says what a refused read gives.

`check:run` replays no stored case, and reports none: its caller reads the
result, often to see a property fail on purpose.

```lisp
(def check ((import "std/check")))
(def digit (check:int 0 99))
(defn below-50 [n]
  (< n 50))
(def at (meta/origin below-50))
(def key (string (at :file) ":" (at :line) ":" (at :col)))
(vm/config-set :check-cases (json/serialize [{:origin key :choices [70]}]))
(def [ok? err] (protect (check:assert digit below-50 :depth 0 :trials 0)))
(assert (= [false [50]] [ok? (err :choices)]) "the stored case fails, and shrinks")
(assert (string/contains? (err :message) "from a stored case"))
(assert (= :stored (err :origin)))
(assert (get (check:run digit below-50 :depth 0 :trials 0) :passed)
        "check:run replays none")
(vm/config-set :check-cases (json/serialize [{:origin "x.lisp:1:1" :choices [70]}]))
(assert (check:assert digit below-50 :depth 0 :trials 0)
        "a case of another key is not replayed")
(vm/config-set :check-cases nil)
```

## Reporting a case

When the property fails and the call gives no `:choices`, `check:assert`
reports the shrunk case before it raises, if either of these holds:

- the call gave no `:seed`, and `(vm/config :seed)` holds one, which
  `elle --seed=N` sets;
- the text named cases for the property's key.

A run from seed 0 or from a `:seed` of its own makes the same cases each time,
so its failure repeats with no store. A seed from the flag finds a case that
the next run without the flag would not make. A case reported again stays in
the store, so a stored case that still fails is kept. The report is one line
on stdout: the word `check-case`, a space, and a JSON object with the key as
`origin` and the shrunk case's choices as `choices`.

```
check-case {"choices":[50],"origin":"tests/lang/digits.lisp:3:1"}
```
