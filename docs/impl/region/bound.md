# A tail-call operand bound by a branch

<!-- audited: 2026-12-14 -->

The release each arm of a binding's branch init owes, where a tail call later reads the binding whole.

[What a tail-call operand hands the call](operand.md) owns the reading this
document extends. An arm of a branch operand releases what only a sibling arm
hands the call. This document covers the same branch one binding away, where the
operand is a name and the branch is its init.

## The name hands the call one arm's value

A binding names the regions of every arm of its init, because the reading of a
name is the union of its sources ([the operand reading](operand.md)). So a tail
call that reads the name exempts every region any arm hands over. On a path
through one arm, the name holds that arm's value alone, and the frame still owes
its release of what a sibling arm would have handed over. That release stays
behind the `TailCall`, where a closure callee never arrives. It strands one
region per call, plus its cascade.

The everyday shape is a text helper that takes a string or the graphemes of
one. On the string path the callee receives a fresh array, and the frame still
holds the string:

```lisp
(defn walk-back [gs]
  "The count of gs's items left once its trailing spaces are dropped."
  (def @i (length gs))
  (while (and (> i 0) (= (gs (dec i)) " ")) (assign i (dec i)))
  i)
(defn trimmed-length [s]
  (def gs (if (string? s) (->array s) s))
  (walk-back gs))
(defn stranded-by [f]
  "How many regions 200 runs of f leave live."
  (def r0 (arena/region-count))
  (def @j 0)
  (while (%lt j 200) (f) (assign j (%add j 1)))
  (- (arena/region-count) r0))
(assert (= (trimmed-length ["a" " "]) 1) "the array arm hands the call s itself")
(assert (< (stranded-by (fn [] (trimmed-length (string "abcdefgh " 1 "  ")))) 50)
        "the string arm releases s before the call")
```

The call with an array keeps the type of `s` unknown, so the branch survives
the fold ([grafting a call](../graft.md)).

## Each arm of the init opens a point

So each arm of the init opens a point at its end, as an arm of a branch operand
does. The tail call that reads the name claims those points when it opens its
own. A point admits a region the call exempts through the name alone, which the
arm's own value does not name. It also admits none that the init allocates
outside the arm's prefix ([the operand reading](operand.md)).

The binder qualifies when four things hold:

- it is a `def` or a `let` binding of the function being lowered;
- nothing writes the binding and no closure captures it;
- one of the function's own tail calls reads the binding as a whole argument;
- no loop of the function encloses the binder.

A loop is refused because a later turn runs the init again, and the init reads
what an arm released.

## Everything after the binder is a later read

Between an operand arm's end and its call runs only the evaluation of the later
operands and the callee. Between a binder's arm and the call runs everything
that follows the binder. So the point admits a region only where no evaluation
after the binder reads it, by any name but the binding's own. On the path
through the arm, the binding holds the arm's value, and the arm's own value is
what the point already keeps.

What follows the binder is read off the enclosing forms, out to the function
body. In a `begin` or a block, it is each expression after the one that holds
the binder. In a `let`, it is each later init and the body. In any other form,
it is every other child. A lambda among them reads each binding it captures.

A point here releases and never postpones. An operand arm's postponed copy is
read by the `DecrefPostponed` of the call that owns it, on every path from the
arm. A binder's arm can end on a path that leaves the scope by another exit, and
a copy written there would wait in its slot for a later release to run it twice.

The count argument is the frame-held admission ([held.md](held.md)), as for
every replica, and the merges carry these points as they carry an operand arm's
([the relocation point](replicate.md)).

## Pins

- `a_bound_branch_arm_releases_what_only_its_sibling_hands_the_call` and
  `a_bound_branch_arm_releases_nothing_a_later_form_reads` in
  [lir::lower::tests::release::bound](../../../src/lir/lower/tests/release/bound.rs).
- [region-tail-operand-bound.lisp](../../../tests/impl/region-tail-operand-bound.lisp),
  the reclamation, with the arm that hands the call the parameter as the control.
- [region-tail-operand-bound-uaf.lisp](../../../tests/impl/region-tail-operand-bound-uaf.lisp),
  the soundness complement. The parameter survives a later form that reads it,
  an arm that borrows out of it, a closure that captures it, and a native callee.
