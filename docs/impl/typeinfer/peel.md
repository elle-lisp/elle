# Type inference: peeling a loop's first turn

<!-- audited: 2026-12-30 -->

A loop whose later turns start from a narrower type than its first runs the first turn once ahead of the loop.

[What a guard's fact survives](facts.md) owns the join at a loop's head, and
[grafting a call](../graft.md) owns the fold. This document owns the peel: when
a loop runs its first turn ahead of itself, and the shape that turn takes. The
pass is [the peel](../../../src/hir/typeinfer/peel.rs).

## What a first turn costs every turn

A loop's head joins the type a binding enters with and the type each turn
hands the next. A counter that starts from an unknown value reads unknown at
the head on every turn, although every turn after the first starts from the
number the turn before it wrote. So a test over the counter runs on every turn:
here, the `number?` and the type dispatch of the grafted `<`.

```lisp
(defn find-dash [xs from]
  "The index of the first \"-\" in xs at or after from."
  (def n (length xs))
  (var i from)
  (while (and (number? i) (< i n) (not (= (xs i) "-"))) (assign i (inc i)))
  i)
(def finders [find-dash])
(assert (= ((finders 0) ["a" "b" "-"] 0) 2) "the counter stops at the dash")
```

The array holds `find-dash` as a value, so no call site proves `from`
([type inference](../typeinfer.md)).

## The peel

The peel runs the body once ahead of the loop, and the loop starts from what
that turn wrote. Its head then joins only types that a turn wrote. After the
peel, inference runs again, and the fold deletes the tests the narrower head
decides.

| Part | What it holds |
|---|---|
| the first turn | a copy of the body, with a fresh binding for each binding the body introduces |
| the carried bindings | bound ahead of the first turn to the loop's initial values, and written in place by that turn |
| the loop | the body as it was, carrying each binding under a fresh name that starts from the first turn's value |
| each exit of the loop | a write of each carried value back to the first turn's binding |

Code after a loop reads the bindings the loop carried. A first turn that exits
leaves them where that code reads them, and so does a loop that exits later:

```lisp
(defn count-to [from stop]
  "Count from from towards 10, and break at stop."
  (var i from)
  (while (and (number? i) (< i 10))
    (when (= i stop) (break))
    (assign i (inc i)))
  i)
(def counters [count-to])
(def count-with (counters 0))
(assert (= (count-with 12 -1) 12) "the condition ends the first turn")
(assert (= (count-with 0 0) 0) "a break ends the first turn")
(assert (= (count-with 0 4) 4) "a break ends a later turn")
(assert (= (count-with 0 -1) 10) "the condition ends a later turn")
(assert (= (count-with 7.5 -1) 10.5) "a float counter is a number")
```

The `number?` proves `i` a number on every turn that reaches the body, so the
`inc` hands back a number. Without that test the loop stays whole: the grafted
`<` proves nothing about `i`, because a restart can answer its raise
([what a guard's fact survives](facts.md)), and the turn hands back an unknown
`i`.

## When a body justifies a peel

A peel doubles the body, so the pass peels a loop only where the body gains.
The type a turn hands back is the type of the `recur` operand. The pass retypes
each read of a carried binding in the body with the meet of its type and that
type. It peels when the fold decides a test under those types that it cannot
decide under the inferred ones.

The retyped reads are an estimate, and nothing downstream reads them. The
proofs the backends spend come from the inference that runs over the peeled
tree.

A loop is peeled at most once. Its later turns already start from the type a
turn wrote, so a second peel gains nothing.

## What the peel leaves alone

The peel declines a loop when it cannot copy the body or route its exits.

| The loop | Why the peel declines it |
|---|---|
| hands back a value that is not an immediate | the write back at an exit would move a heap value between two bindings, and the region system is frozen ([conformance](../conformance.md)) |
| holds a lambda | a lambda's template and its declared ceiling are keyed by its node |
| holds a destructuring write, or a `match` arm that binds | the copy renames only the binders it models |
| introduces a binding that code after the loop reads | the first turn's copy would leave that binding unwritten |
| holds a `return`, or more than one `recur` | the turn has an exit the write back does not reach |
| ends a turn other than at the condition, a `break` or a raise | the same |

## Pinning tests

- `hir::typeinfer::tests::peel::*`: a counter from an unknown parameter that
  its loop tests keeps no guard in the loop, and computes what it computed
  before. The same counter with no test of its own stays whole. A counter
  that enters with the type its turns hand back, a body that holds a lambda,
  and a loop that hands back a list stay whole.
- `hir::typeinfer::tests::record::the_copy_of_a_grafted_body_still_counts`:
  the first turn's copy of a grafted body contributes to the definition as the
  body it copies does.
