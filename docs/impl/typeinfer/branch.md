# Type inference: the value of a branching form

<!-- audited: 2026-12-30 -->

Which arms give a `block`, an `if` or a `cond` its type, and what a `break` adds.

[Type inference](../typeinfer.md) owns the ascent that computes the types. A
guard's fact, and the write, loop turn, call or closure that ends it, belong to
[what a guard's fact survives](facts.md).

```lisp
(defn rejected? [src]
  "Whether the file front end rejects src."
  (not (first (protect (compile/whole-module src "<doc>")))))
```

## A block

A `block` evaluates to its tail, or to the value of a `break` that names it. So
its type joins the tail's type with the type of every such `break` value. A
`break` leaves no value where it stands, so its own type is Bottom:

```lisp
(defn pick [x]
  "Which kind of value the block hands back."
  (let [v (block :b (when (> x 0) (break :b "s")) 1)]
    (if (int? v) :int :other)))
(assert (= (pick 5) :other) "v joins the string the break carries")
```

## An if and a cond

An `if` joins its two arms, and a `cond` its clauses, unless the types a test
reads decide it. Then the form takes the type of the arm that runs, as the fold
will leave it ([grafting a call](../graft.md)). A grafted `(- n 1)` is a number
test with its `%sub` in one arm and a raise in the other, and a raise gives a
value nobody knows. Over an int `n` the test is decided, so the call is an int
while the raise still stands in the tree. A type only rises during the ascent,
so a decided test can become undecided and never turns round. While nothing has
reached the operand a test reads, no arm runs, and the form adds nothing.

A `cond` with no else branch is nil when no clause matches, so its type joins
Nil:

```lisp
(assert (rejected? "(defn g [y] (%bit-and (cond (> y 0) 1) 1)) (def h g) (h 1)")
        "the cond may be nil")
```

## Pinning tests

- `hir::typeinfer::tests::branch::a_block_joins_the_values_of_its_breaks`,
  `…::a_break_adds_nothing_where_it_stands` and `…::a_cond_with_no_else_joins_nil`
  — a block joins its `break`s, and a `cond` nil.
- `…::branch::a_decided_if_takes_the_arm_that_runs` — a raise in the arm no
  value reaches leaves the other arm's type standing, through a recursion too.
