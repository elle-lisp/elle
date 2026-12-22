# Generators of data

<!-- audited: 2026-12-21 -->

Generators of floats, bytes, structs, sets, arrays of distinct values, nested values and a value of any kind.

[check](../check.md) says what a generator is. `check:float` draws its fields,
and each other generator here calls the generators it is given.

| Generator | Value | Simplest |
|-----------|-------|----------|
| `(check:float)` | a float of any 64-bit pattern: a zero, a subnormal, an infinity and a NaN among them | `0.0` |
| `(check:float lo hi)` | a float from `lo` to `hi`, never a NaN | `0.0` when the range holds it, else the least float of the first exponent the range holds |
| `(check:bytes max :min n)` | bytes, `n` to `max` of them; `n` is 0 by default | the shortest, each byte 0 |
| `(check:struct shape)` | a struct with each key of the struct `shape`, holding a value of that key's generator | each part's simplest |
| `(check:unique g max :min n)` | an array of `n` to `max` values of `g`, no two of them equal; `n` is 0 by default | the shortest |
| `(check:set-of g max :min n)` | a set of `n` to `max` values of `g`; `n` is 0 by default | the smallest |
| `(check:recursive leaf extend depth)` | a value of `leaf`, or a value that nests values of `leaf` at most `depth` levels deep | `leaf`'s simplest |
| `(check:value :depth d :size n :leaf g)` | a value of any kind that holds data, nested at most `d` levels, with at most `n` parts in each container; `d` is 2 and `n` is 3 by default | `nil` |

## Floats

`check:float` draws the fields of an IEEE 754 double, and `math/f64-from-bits`
joins them ([stdlib](../../stdlib.md)). Each 64-bit pattern has one case. The
first draw chooses the exponent:

| Choice | Float | Draws after it |
|--------|-------|----------------|
| 0 | a zero | the sign |
| 1 to 2046 | a normal float, whose power of two is 0, 1, -1, 2, -2 and on in that order, down to -1022 and then 1023 | the fraction, the sign |
| 2047 | a subnormal | the fraction, the sign |
| 2048 | an infinity or a NaN | 0 and the sign for an infinity; 1, the fraction and the sign for a NaN |

The fraction's choice holds the 52 fraction bits in the opposite order, so a
float with fewer fraction bits is simpler. Choice 0 is 1.0 times the power of
two, choice 1 is 1.5 times, and choice 2 is 1.25 times. A subnormal and a NaN
have a fraction above 0. Their choice is one less than the choice a normal
float has for that fraction. The sign's choice is 0 for a positive float.

A zero draws twice and a NaN four times. So 0.0 is the simplest float, 1.0
the simplest that is not a zero, and each NaN is less simple than any other
float. The edges of the first draw are choice 0, the powers 0, -1022 and 1023,
and choices 2047 and 2048. The edges of a fraction are its first choice, its
last, and the choice of the smallest fraction above 0.

```lisp
(def check ((import "std/check")))
(def floats (check:float))
(assert (= (map math/f64-bits [0.0 -0.0 1.0 -1.0 1.5 2.0])
           (map math/f64-bits (check:enumerate floats 2))))
(def nonzero (check:run floats (fn [x] (= x 0.0))))
(assert (= [1.0 [1 0 0]] [(nonzero :value) (nonzero :choices)]))
(def negative (check:run floats (fn [x] (not (< x 0.0)))))
(assert (= [-1.0 [1 0 1]] [(negative :value) (negative :choices)]))
(def nan (check:run floats (fn [x] (not (nan? x))) :trials 2000))
(assert (= [2048 1 0 0] (nan :choices)) "the NaN with the simplest fraction")
(assert (= 0x7ff8000000000000 (math/f64-bits (nan :value))))
```

## Floats in a range

`(check:float lo hi)` draws among the floats from `lo` to `hi`, both
included. The range is in the order of the numbers, with -0.0 below 0.0. So
`(check:float 0.0 1.0)` makes no -0.0, and `(check:float -0.0 1.0)` makes
both zeros. Neither end is a NaN, and no value is.

It draws the fields as `check:float` does, with the sign before the fraction:

| Draw | Choices |
|------|---------|
| the exponent | the choices of the table above that the range holds a float of, in the same order; choice 2048 is an infinity alone |
| the sign | the signs the range holds for that exponent, a positive float first |
| the fraction | as above, when the range holds every fraction of that exponent and sign; otherwise a place among the fractions the range holds, the least first |

A zero draws no fraction. Every other float draws its exponent, its sign and
its fraction, an infinity too, so no float but a zero draws fewer choices
than another. The edges of the first draw are its first choice, its last, and
the exponents of `lo` and `hi`. The edges of a place are both its ends, so
the fractions of `lo` and `hi` are edges.

```lisp
(def check ((import "std/check")))
(def unit (check:float 0.0 1.0))
(assert (= [0.0 1.0 0.5 0.75 0.25] (check:enumerate unit 3))
        "a zero, the one float of power 0, then the powers below it")
(def cut (check:float 3.0 100.0))
(def above-3 (math/f64-from-bits (+ 1 (math/f64-bits 3.0))))
(assert (= [3.0 above-3 4.0] (check:enumerate cut 1))
        "the least fraction of the range's first power, the next, then 4.0")
(assert (all? (fn [x] (<= 3.0 x 100.0)) (check:sample cut :count 500)))
(def ends (check:sample cut :seed 2 :count 2000))
(assert (and (any? (fn [x] (= x 3.0)) ends) (any? (fn [x] (= x 100.0)) ends))
        "a sample reaches both ends")
(def r (check:run (check:float -2.0 2.0) (fn [x] (not (< x 0.0)))))
(assert (= [-1.0 [1 1 0]] [(r :value) (r :choices)]))
```

## Bytes and structs

`check:bytes` draws its bytes as `check:array-of` draws an array of
`(check:int 0 255)`. So the shrinker deletes a byte, and the edges of each
byte are 0 and 255.

`check:struct` draws one value for each key, in the order `(keys shape)`
gives the keys. That order is the same on every run and every build
([structs](../../structs.md)). Each key's value is a part of the case, so
[explaining a case](explain.md) names a free one by its key.

```lisp
(def check ((import "std/check")))
(assert (= [(bytes) (bytes 0) (bytes 1) (bytes 0 0)]
           (check:enumerate (check:bytes 2) 2)))
(def point (check:struct {:x (check:int 0 9) :on (check:bool)}))
(assert (= [{:x 0 :on false}] (check:enumerate point 0)))
(def r (check:run point (fn [p] (or (< (p :x) 5) (not (p :on))))))
(assert (= {:x 5 :on true} (r :value)))
(def free (check:run point (fn [p] (< (p :x) 5)) :explain 10))
(assert (= [{:x 5 :on false} [[:on]]] [(free :value) (free :free)]))
```

## Distinct values

`check:unique` draws an array as `check:array-of` does. Of the values that a
set holds as one, it keeps the first, as `distinct` does. So the array can
hold fewer values than it drew. When it holds fewer than `n`, the case skips.
`check:set-of` draws as `check:unique` does, and answers the set of those
values.

```lisp
(def check ((import "std/check")))
(def digit (check:int 0 9))
(assert (= [[] [0] [1] [0]] (check:enumerate (check:unique digit 3) 2))
        "the last case drew 0 twice")
(assert (= [[0 1] [1 0]] (check:enumerate (check:unique digit 3 :min 2) 1))
        "a case that drew two values and kept one skips")
(assert (= [|| |0| |1| |0|] (check:enumerate (check:set-of digit 3) 2)))
(def r (check:run (check:set-of digit 5) (fn [s] (< (length s) 2))))
(assert (= [|0 1| [2 0 1]] [(r :value) (r :choices)]))
```

## Nested values

`(check:recursive leaf extend depth)` builds one generator for each level
when it is called. `extend` is a function of a generator, `inner`. It answers
a generator whose values hold values of `inner`. At depth 0 the generator is
`(check:one-of [leaf])`. At each depth above 0 it is
`(check:one-of [leaf (extend inner)])`, where `inner` is the generator one
level below.

Choice 0 picks `leaf` at every level, so the enumeration ends. A value starts
with that draw at every level, and at depth 0 the draw has one choice. So the
shrinker replaces a nested value with a value inside it from any level, down
to one of `leaf`.

```lisp
(def check ((import "std/check")))
(def digit (check:int 0 9))
(def tree (check:recursive digit (fn [t] (check:tuple t t)) 1))
(assert (= [0 1 2 [0 0] [0 1] [1 0]] (check:enumerate tree 2)))
(def nest (check:recursive digit (fn [t] (check:array-of t 3)) 4))
(defn levels [v]
  (if (array? v) (+ 1 (fold max 0 (map levels v))) 0))
(defn small? [v]
  (if (array? v) (all? small? v) (< v 5)))
(def deep (check:run nest (fn [v] (< (levels v) 2))))
(assert (= [[[]] [1 1 1 0]] [(deep :value) (deep :choices)]))
(def leaf (check:run nest small?))
(assert (= [5 [0 5]] [(leaf :value) (leaf :choices)]) "a nested 5 shrinks to 5")
(def bottom (check:run nest small? :choices [1 1 1 1 1 1 1 1 0 5]))
(assert (= [[[[[5]]]] 5 [0 5]]
           [(bottom :original) (bottom :value) (bottom :choices)])
        "a 5 at depth 0 draws its one choice, then shrinks to 5 as well")
```

## A value of any kind

`check:value` is `check:recursive` over a leaf and a container, `d` levels
deep. It makes each kind of value that holds data, and a mutable kind beside
its immutable twin:

| Part | Kinds, in the order of their choices |
|------|--------------------------------------|
| leaf | `nil`, a boolean, an integer from -2^61 to 2^61 less one, a float of any bit pattern, a string, a keyword, bytes, a symbol of `a b c x y z foo bar`, an `@string`, `@bytes` |
| container | an array, a list, a struct, a set, an `@array`, an `@struct`, an `@set` |

A string holds at most `n` grapheme clusters, bytes at most `n` bytes, and a
container at most `n` values of the level below. A keyword holds 1 to `n`
letters, and one letter when `n` is 0. The keys of a struct are keywords. A
set freezes a mutable member, so no set holds one.

A float can be a NaN, which is not `=` to itself. So a property that compares
a value with `=` fails on a value that holds a NaN. `:leaf g` replaces the
leaf with the generator `g`, and the containers then hold values of `g`.

```lisp
(def check ((import "std/check")))
(assert (= [nil false true 0 [] [nil] ()] (check:enumerate (check:value) 2)))
(assert (= [nil false] (check:enumerate (check:value :depth 0) 1))
        "at depth 0 a value is a leaf")
(def kinds (apply set (map type-of (check:sample (check:value) :count 3000))))
(assert (= kinds
           |:nil :boolean :integer :float :string :keyword :bytes :symbol
            :@string :@bytes :array :list :struct :set :@array :@struct :@set|))
(def sevens (check:value :leaf (check:constant 7)))
(assert (= [7 [] [7] ()] (check:enumerate sevens 2)))
(def r (check:run (check:value) (fn [v] (not (= :@set (type-of v))))))
(assert (= [(thaw ||) [1 6 0]] [(r :value) (r :choices)])
        "a container, the last kind of container, and no member")
```
