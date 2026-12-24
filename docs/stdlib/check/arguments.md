# Arguments

<!-- audited: 2026-12-24 -->

Each argument a `check:` call refuses with `:argument-error`, and when the call raises it.

A count is an integer of 0 or more.

| Call | Raises `:argument-error` unless |
|------|---------------------------------|
| `check:run`, `check:assert` | `g` and `prop` are functions, `:depth`, `:pairs`, `:trials`, `:skips` and `:explain` are counts, `:seed` is an integer, and `:deny` is nil or a set that `fiber/new` takes as its `:deny`; [replaying a case](replay.md), [shrinking a case](shrink.md) and [examples](examples.md) say what `:choices`, `:shrinks` and `:examples` take |
| `check:enumerate` | `g` is a function and `depth` is a count |
| `check:sample` | `g` is a function, `:seed` is an integer and `:count` is a count |
| `check:int` | `lo` and `hi` are integers, `lo <= hi`, and the range holds at most 2^62 integers |
| `check:element` | `xs` is an array that is not empty |
| `check:one-of` | `gens` is an array of functions that is not empty, and `:weights` is nil or an array of one weight for each of them |
| `check:array-of` | `g` is a function, and `0 <= n <= max` |
| `check:tuple`, `check:map`, `check:bind`, `check:filter`, `check:function` | each generator and function it takes is a function, and the `:from` of `check:map` or `check:bind` is nil or a function |
| `check:reflect` | `g` is a function, and each part of `g` reflects ([reflecting a value](reflect.md)) |
| `check:reflective` | `g` and `back` are functions |
| `check:classify`, `check:cover` | the class is a keyword, and `share` is a number from 0 to 100 |
| `check:float` | it takes no argument, or two floats `lo <= hi`, neither a NaN, with -0.0 below 0.0 |
| `check:bytes` | `0 <= n <= max` |
| `check:struct` | `shape` is a struct, and each value it holds is a function |
| `check:unique`, `check:set-of` | `g` is a function, and `0 <= n <= max` |
| `check:recursive` | `leaf` and `extend` are functions, `depth` is a count, and `extend` returns a function at each level |
| `check:value` | `:depth` and `:size` are counts, and `:leaf` is nil or a function |
| `check:string`, `check:unicode` | `0 <= n <= max` |
| `check:codepoint` | each class is a keyword that `string/break-ranges` takes |
| `check:keyword` | `1 <= n <= max` |
| `(draw n edges)`, `(draw n edges :number)` | `n` is an integer from 1 to 2^62, and `edges` is nil or an array of choices from 0 to `n` less one |
| `(draw ws)` | `ws` is an array that is not empty, each weight is an integer of 1 or more, and the weights sum to at most 2^62 |
| `(draw g lo hi)` | `g` is a function, and `0 <= lo <= hi` |

Each generator and each run in the table raises when it is called, before any
case runs. `draw` raises when a generator calls it, and `check:bind` raises
when its `f` returns a value that is not a function, so those cases fail in
the generator. `check:classify` and `check:cover` raise inside the case that
calls them, so that case fails where the call is. `check:reflect` raises when
the `back` of a `check:reflective` answers a value that is neither nil nor an
array of choices. The message names the call and the argument:

```lisp
(def check ((import "std/check")))
(def digit (check:int 0 9))
(def [ok? err] (protect (check:run digit (fn [_] true) :seed "x")))
(assert (= [false :argument-error] [ok? (err :error)]))
(assert (= "run: expected :seed to be an integer, got x" (err :message)))
(def [_ none] (protect (check:enumerate digit -1)))
(assert (= :argument-error (none :error)) "a depth below 0")
(def [_ late] (protect (check:map inc 3)))
(assert (= "map: expected g to be a function, got 3" (late :message)))
(def three (check:run (check:bind digit (fn [_] 3)) (fn [_] true)))
(assert (= [:generator :argument-error] [(three :failed-in) (get (three :error) :error)]))
(def [_ deny] (protect (check:run digit (fn [_] true) :deny |:no-such-cap|)))
(assert (string/starts-with? (deny :message) "run: expected :deny to be")
        "a :deny set that fiber/new refuses")
(def [_ flat] (protect (check:recursive digit (fn [_] 3) 2)))
(assert (= "recursive: expected extend to return a function, got 3"
           (flat :message)) "raised when check:recursive is called")
(def [_ odd] (protect (check:one-of [digit digit] :weights [1])))
(assert (string/starts-with? (odd :message) "one-of: expected :weights")
        "one weight for two generators")
```
