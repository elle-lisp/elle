# Random integers

<!-- audited: 2026-12-23 -->

A random case draws a `check:int` as an edge, near an earlier integer of the case, small, or anywhere in its range.

A uniform draw from a wide range almost never answers a small integer, and
almost never answers two integers that are close. So `check:int` draws with
`(draw n edges :number)`, which says that the choice names a number.
A generator of your own can draw the same way. `edges` is what `(draw n edges)`
takes ([check](../check.md)).

The enumeration and a replay answer such a draw as they answer any draw. A
random case takes the first row that applies, and records the choice, so a
replay of the case makes the same integer. One case in 2 favors some integers,
and the other cases skip the rows that say so.

| Step | When it applies | The choice |
|------|-----------------|------------|
| an edge | one draw in 8 that names an edge | one of `edges`, each as often as the others |
| an earlier choice | one draw in 2 of a case that favors, once the case holds a number draw of the same bound | the choice of one of those draws, each as often as the others, or a choice near it |
| a small choice | one draw in 2 of a case that favors | a width `w` from 0 to `k`, each as often as any other, where `k` is the least integer with `2^k >= n`; then a choice from 0 to the smaller of `2^w - 1` and `n - 1` |
| any choice | always | a choice from 0 to `n - 1`, each as often as any other |

A draw of bound 1 has one choice, and reads nothing from the stream to decide
it.

A case decides once whether it favors, at its first number draw that answers
no edge. Small integers and earlier ones repeat often, and a `check:unique` with
a high `:min` skips a case that repeats too many. The cases that do not favor
keep the skips of such a run to about twice those of a uniform draw.

## An earlier choice

Half the draws that reuse answer the earlier choice itself. The others add -2,
-1, 1 or 2 to it, each as often as the others. A sum outside the range answers
the earlier choice instead.

The choices of a range across 0 alternate between a positive value and its
negative. There a step of 1 can answer the negative of an earlier integer, and
a step of 2 answers a neighbor of it. In any other range each step answers a
neighbor.

Two draws share choices only when their bounds are equal, so `(check:int 0 9)`
and `(check:int 0 10)` never reuse each other's. The random variations of
[explaining a case](explain.md) reuse only the choices of the same variation.

```lisp
(def check ((import "std/check")))
(def big (bit/shl 1 40))
(defn sampled [g] (check:sample g :count 1000))
(defn count-if [pred xs] (length (filter pred xs)))
(def small (count-if (fn [n] (< 1 n 1000)) (sampled (check:int 0 big))))
(assert (< 10 small 100) "a few in a hundred are small")
(defn inner? [n] (< 0 (abs n) big))
(defn pairs-where [lo pred]
  (let [n (check:int lo big)]
    (count-if (fn [[a b]] (and (inner? a) (inner? b) (pred a b)))
              (sampled (check:tuple n n)))))
(defn one-apart? [a b] (= 1 (abs (- a b))))
(assert (< 40 (pairs-where 0 =) 200) "about one pair in 10 is equal")
(assert (< 10 (pairs-where 0 one-apart?)) "some are one apart")
(assert (< 10 (pairs-where (- big) one-apart?)) "across 0 too")
(assert (< 5 (pairs-where (- big) (fn [a b] (= a (- b)))))
        "and there some are opposite")
(def own (fn [draw] (draw 1000 [999] :number)))
(assert (= [0 1 2] (check:enumerate own 2)) "the enumeration ignores all of it")
```
