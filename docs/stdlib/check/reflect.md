# Reflecting a value

<!-- audited: 2026-12-23 -->

`check:reflect` answers the choices that make a value, so a run replays and shrinks a value that no case of its own drew.

A generator makes a value from choices ([check](../check.md)). A generator
that reflects also goes back, from a value to the choices of a case that makes
it. So a value from a defect report or a log becomes a case: `:choices`
replays it, and the shrinker shrinks it
([replaying a case](replay.md)).

| Call | Answers |
|------|---------|
| `(check:reflect g v)` | the choices of a case of `g` whose value is `identical?` to `v`, or `nil` when `g` makes no such value |
| `(check:reflective g back)` | the function of `draw` `g`, as a generator that reflects through the function `back` |

```lisp
(def check ((import "std/check")))
(def digits (check:array-of (check:int -5 5) 4 :min 1))
(def cs (check:reflect digits [3 -2 0]))
(assert (= [2 5 4 0] cs) "the length less 1, then the choice of each integer")
(assert (nil? (check:reflect digits [9])) "no case of digits holds a 9")
(def r (check:run digits (fn [xs] (< (length xs) 2)) :choices cs))
(assert (= [[3 -2 0] [0 0]] [(r :original) (r :value)])
        "the value is a case, and the case shrinks")
```

## The choices of each generator

| Generator | The choices of `v` | Makes `v` when |
|-----------|--------------------|----------------|
| `check:constant` | none | `v` is identical to its value |
| `check:bool` | 0 for `false`, 1 for `true` | `v` is a boolean |
| `check:int` | the one choice that names `v` | `v` is an integer of the range |
| `check:element` | the index of the first element identical to `v` | `xs` holds such an element |
| `check:one-of` | the index of the first generator that makes `v`, then the choices of `v` in that generator | a generator of `gens` makes `v` |
| `check:array-of` | the length of `v` less `n`, then the choices of each element in order | `v` is an array of `n` to `max` values that `g` makes |
| `check:tuple` | the choices of each part in order | `v` is an array of one value of each generator |
| `check:filter` | the choices of `v` in `g` | `g` makes `v`, and `pred` keeps `v` |
| `check:bytes` | the choices of the array of its bytes | `v` is `n` to `max` bytes |
| `check:struct` | the choices of each key's value, in the order `(keys shape)` gives | `v` is a struct of the keys of `shape`, each value made by its key's generator |
| `check:unique` | as `check:array-of` | `v` is such an array, and holds no value twice |
| `check:set-of` | as `check:unique`, for the array of its members | `v` is a set of `n` to `max` values that `g` makes |
| `check:recursive` | as its `check:one-of` at each level | `leaf` makes `v`, or a level at most `depth` deep does |
| `check:float` | the choices of its fields, as [generators of data](data.md) lists them | `v` is a float, and one of the range when `check:float` took one |
| `check:string` | the count of its clusters less `n`, then the draws of each cluster, as [generators of text](text.md) lists them | `v` is a string of `n` to `max` clusters |
| `check:unicode` | the count of its code points less `n`, then the draws of each | `v` is a string of `n` to `max` code points |
| `check:grapheme` | the draws of its cluster | `v` is a string of one cluster |
| `check:codepoint` | the class, when it took more than one, then the draws of the code point | `v` is an integer that one of its classes holds |
| `check:keyword` | the count of its letters less `n`, then one choice for each letter | `v` is a keyword of `n` to `max` letters from a to z |
| `check:value` | as its `check:recursive`, over the kinds [generators of data](data.md) lists | `v` is of one of those kinds at every level, at most `d` levels deep, with at most `n` parts in each container |

`check:reflect` answers one case, and a generator can make one value from
several. `check:one-of` takes its first generator that makes `v`, and
`check:element` its first element, so each answers its smallest choice. The
generators of text take the first kind that holds a code point: a letter
answers `:ascii`, though `:other` holds it too. In `check:unicode` the joiner
answers its own choice, though `:control` holds it.

`check:reflect` compares with `identical?` ([types](../../types.md)), so the
case it answers makes `v` and no near value. A mutable container does not
answer the choices of its immutable twin, and 1.0 does not answer the choices
of 1. A NaN answers the choices of a NaN of the same bits.

```lisp
(def check ((import "std/check")))
(def five (check:one-of [(check:int 0 9) (check:constant 5)]))
(assert (= [0 5] (check:reflect five 5)) "the first generator, though [1] makes 5")
(assert (= [] (check:reflect (check:constant 7) 7)) "a constant draws nothing")
(assert (= [2 1 255] (check:reflect (check:bytes 3) (bytes 1 255))))
(def tree (check:recursive (check:int 0 9) (fn [t] (check:tuple t t)) 1))
(assert (= [1 0 1 0 2] (check:reflect tree [1 2])))
(assert (nil? (check:reflect tree [[1 2] 3])) "a level too deep")
(def short (check:array-of (check:int 0 9) 3))
(assert (= [1 4] (check:reflect short [4])))
(assert (nil? (check:reflect short @[4])) "no case makes a mutable array")
(assert (nil? (check:reflect short [4.0])) "or a float")
(def floats (check:float))
(assert (= [[1 0 0] [1 0 1] [0 1]]
           (map (fn [x] (check:reflect floats x)) [1.0 -1.0 -0.0])))
(assert (= [2048 1 0 0]
           (check:reflect floats (math/f64-from-bits 0x7ff8000000000000)))
        "a NaN reflects by its bits")
(assert (nil? (check:reflect floats 1)) "an integer is no float")
(assert (nil? (check:reflect (check:float 0.0 1.0) -0.0))
        "the range holds no -0.0")
(def text (check:string 2))
(assert (= [2 0 0 0 0 1 0] (check:reflect text "ab"))
        "the count, then a head, a letter and a stop for each cluster")
(assert (= [1 12 0 0 1 0 0 0] (check:reflect text "\r\n"))
        "a CR and the LF that joins it are one cluster")
(assert (nil? (check:reflect text "abc")) "three clusters are past max")
(assert (nil? (check:reflect text @"ab")) "no case makes a mutable string")
(assert (= [0 3] (check:reflect (check:keyword 3) :d)))
(assert (= [0 1] (check:reflect (check:codepoint :l) 0x1101)))
(def anything (check:value))
(assert (= [[0 2 9] [1 0 1 0 2 1] [1 4 1 0 2 1]]
           (map (fn [v] (check:reflect anything v)) [5 [1] @[1]]))
        "a leaf, an array, and a mutable array as the case of its own kind")
(assert (nil? (check:reflect anything [[[1]]])) "three levels are past depth 2")
```

## Going back through a function

`check:map` and `check:bind` each call a function of yours, and no library
inverts a function. So each takes `:from`, a function `h` of the value `v`
that answers the value of `g` behind it:

| Call | `(h v)` answers | The choices of `v` |
|------|-----------------|--------------------|
| `(check:map f g :from h)` | the value `u` of `g` that `f` maps to `v` | the choices of `u` in `g` |
| `(check:bind g f :from h)` | the value `u` of `g` whose generator `(f u)` made `v` | the choices of `u` in `g`, then the choices of `v` in `(f u)` |

The way forward checks `h`. `check:map` makes `v` only when `g` makes `u` and
`(f u)` is identical to `v`. `check:bind` makes `v` only when `g` makes `u` and
`(f u)` makes `v`. So a wrong `h` answers `nil`, and never the choices of
another value.

`h` takes each value `check:reflect` asks about. Under `check:one-of` it takes
the values of the generators after it too. `check:reflect` raises what `h`
raises, so answer `nil` for a value of another shape.

```lisp
(def check ((import "std/check")))
(defn search-tree [lo hi]
  (if (> lo hi)
    (check:constant nil)
    (check:one-of
      [(check:constant nil)
       (check:bind (check:int lo hi)
                   (fn [x]
                     (check:map (fn [[l r]] {:l l :x x :r r})
                                (check:tuple (search-tree lo (- x 1))
                                             (search-tree (+ x 1) hi))
                                :from (fn [t] [(t :l) (t :r)])))
                   :from (fn [t] (when (struct? t) (t :x))))])))
(def trees (search-tree 0 9))
(def t {:l {:l nil :x 1 :r nil} :x 4 :r {:l nil :x 7 :r nil}})
(assert (= [1 4 1 1 0 0 1 2 0 0] (check:reflect trees t)))
(assert (nil? (check:reflect trees {:l {:l nil :x 8 :r nil} :x 4 :r nil}))
        "8 is not left of 4, so no case makes this tree")
(assert (nil? (check:reflect trees 5)) "a value of another shape")
(def twice (check:map (fn [n] (* 2 n)) (check:int 0 9) :from (fn [v] v)))
(assert (nil? (check:reflect twice 6)) "a wrong :from: 6 goes back to 6, and on to 12")
```

## A generator of your own

`(check:reflective g back)` gives a function of `draw` its way back. `(back
v)` answers an array of choices, or `nil` when `g` makes no `v`.
`check:reflect` replays those choices through `g`. When the replay makes a
value identical to `v`, it answers the choices the replay drew. When the replay
makes another value, skips or raises, it answers `nil`. So `back` need not
check a bound: a choice at or past its draw's bound replays as 0.

```lisp
(def check ((import "std/check")))
(def even (check:reflective (fn [draw] (* 2 (draw 50)))
                            (fn [v] (when (and (int? v) (<= 0 v)) [(bit/shr v 1)]))))
(assert (= [21] (check:reflect even 42)))
(assert (nil? (check:reflect even 7)) "the choice 3 makes 6")
(assert (nil? (check:reflect even 100)) "the choice 50 is past the bound, and makes 0")
(assert (= [0 2 4] (check:enumerate even 2)) "the generator draws as the function did")
```

## What does not reflect

A generator reflects when each of its parts does. These parts have no way
back:

- `check:map` and `check:bind` without `:from`;
- `check:function`, whose calls draw after the generator returns;
- a function of `draw` that `check:reflective` did not make.

`check:value` given `:leaf g` reflects when `g` does. `check:reflect` raises
`:argument-error` for a generator that holds such a part, and names the first
one. A generator knows its parts when it is built,
so the call raises whatever `v` is. `check:bind` builds `(f u)` during the
call, so a `(f u)` that does not reflect raises then.

```lisp
(def check ((import "std/check")))
(def digit (check:int 0 9))
(def [ok? err] (protect (check:reflect (check:tuple digit (check:map inc digit)) [0 1])))
(assert (= [false :argument-error] [ok? (err :error)]))
(assert (= "reflect: expected a generator that reflects, got a map without :from"
           (err :message)))
(def lazy (check:one-of [(check:constant 1) (fn [draw] (draw 3))]))
(def [_ bare] (protect (check:reflect lazy 1)))
(assert (string/ends-with? (bare :message) "got a function of draw")
        "though the first generator makes 1")
```

## Every value a generator makes

Whatever `check:reflect` answers replays to a value identical to `v`: the way
forward checks each `:from` and each `back`. The other half is yours to keep:
a generator should answer choices for every value it makes. The parts of the
library do. Test a `:from` or a `back` with the library itself:

```lisp
(def check ((import "std/check")))
(def g (check:struct {:id (check:int 0 99) :tags (check:set-of (check:int 0 9) 3)}))
(assert (check:assert g (fn [v] (check:reflect g v)) :trials 50))
```
