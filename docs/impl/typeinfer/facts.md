# Type inference: what a guard's fact survives

<!-- audited: 2026-12-27 -->

Where a guard's fact about a binding holds, and the write, loop turn, call or closure that ends it.

[Type inference](../typeinfer.md) owns the ascent that computes the types. This
document owns the facts a guard adds on top of them: the type facts inference
applies, and the nonzero facts the [operand contracts](../../intrinsics.md)
carry. The fold deletes a branch whose test a fact decides, so a fact that
outlives the value it describes deletes code that runs.

## A fact holds in the branch it governs

A guard's fact holds inside the branch it governs: `(nil? x)` makes `x` nil in
the then-branch, and `(%int? n)` makes `n` an int. A guard's fact meets the
binding's type, and a `(type-of x)` arm overrides it. When the branch ends, the
binding takes back the type it had before the fact, unless the branch wrote the
binding. Then the binding takes the join of that type and what the write left,
because the write outlives the branch. So the code after a loop reads what the
loop body wrote:

```lisp
(defn walk [& xs]
  "Whether a loop of at most ten turns walks xs to its end."
  (def @cur xs)
  (def @n 0)
  (while (and (pair? cur) (< n 10))
    (assign n (+ n 1))
    (assign cur (rest cur)))
  (if (pair? cur) :stopped :walked))
(assert (= (walk 1 2 3) :walked) "cur is the empty list the body wrote")
```

A `(type-of x)` arm narrows `x` only when the scrutinee calls the `type-of` the
runtime supplies, or its alias `type`, on `x` itself. A parameter named
`type-of` holds whatever the caller passed, and an operand spliced with `;`
hands `type-of` an element of `x`. Neither proves a type of `x`, in an arm or
through a condition, and neither lets dead-arm pruning delete an arm:

```lisp
(defn compiles? [src]
  "Whether src compiles through the file front end."
  (first (protect (compile/whole-module src "<doc>"))))

(assert (not (compiles? "(defn f [type-of x] (match (type-of x) :integer (%add x 1) _ :other))
                         (f (fn [v] :integer) \"s\")"))
        "a parameter named type-of narrows no arm")
(assert (not (compiles? "(defn f [x] (match (type-of ;x) :integer (%add x 1) _ :other))
                         (f [1])"))
        "type-of reads the element the splice hands it, not x")
(defn arm-for [type-of]
  "The arm a caller's type-of picks for an array."
  (let [a [1 2]]
    (match (type-of a) :string :string-arm :array :array-arm _ :other)))
(assert (= (arm-for (fn [v] :string)) :string-arm)
        "a parameter named type-of deletes no arm")
```

A fact holds only while the binding keeps the value the guard tested. A write
in the branch is one way the value changes, and the pass sees it where it
stands. The sections below are the ways the pass cannot see in walk order, and
what the pass does at each one.

## What a condition proves

A condition proves one set of facts for a truthy result and one for a falsy
result. `(%not P)` swaps the two sets. An `if` is a branch, and so are `and` and
`or`: `(and a b)` gives `a`'s value when `a` is falsy, and `b`'s value when it
is not. A branch proves a fact for one truth value of its result when every arm that can give that value proves it.
An arm that ends in a `break` or a loop's `recur` gives no value:

```lisp
(assert (compiles? "(defn low [x]
                      (block :b (if (if (%int? x) true (break :b 0)) (%bit-and x 1) 0)))")
        "the arm that breaks gives no value")
```

A statement leaves for the statements after it a fact that every arm that falls through it leaves, and a sequence leaves what its statements leave.
A sequence used as a condition proves what its statements leave and what its last form proves.

```lisp
(assert (compiles? "(defn low [x c]
                      (block :b
                        (if c
                          (when (%not (%int? x)) (break :b 0))
                          (when (%not (%int? x)) (break :b 1)))
                        (%bit-and x 1)))")
        "both arms that fall through leave x an int")
(assert (compiles? "(defn low [x]
                      (block :b
                        (begin (when (%not (%int? x)) (break :b 0)) nil)
                        (%bit-and x 1)))")
        "the inner sequence leaves what its guard leaves")
```

### A raise falls through

A raise is a call that can return. A parent can resume it, and the resume value becomes the raise's result ([fiber primitives](../../signals/primitives.md)).
So an arm that raises gives a value nobody knows, and a statement that raises falls through to the next one. Neither proves anything:

```lisp
(assert (not (compiles? "(defn low [x]
                           (when (%not (%int? x)) (error :x))
                           (%bit-and x 1))"))
        "a restart runs the %bit-and over the x the guard rejected")
(assert (not (compiles? "(defn low [x] (if (if (%int? x) true (error :x)) (%bit-and x 1) 0))"))
        "a restart with true takes the branch")
```

Put the op in the branch the test governs, and the raise in the other. A restart then supplies the result of the whole branch:

```lisp
(defn low-bit [x] (if (%int? x) (%bit-and x 1) (error :not-int)))
(assert (= (low-bit 7) 1))
(def restarted (fiber/new (fn [] (low-bit "s")) |:error|))
(assert (= (fiber/resume restarted) :not-int))
(assert (= (fiber/resume restarted 41) 41) "no op read the string")
```

The stdlib `<` raises over operands it cannot order, so a restart can answer it. A true `(< i n)` therefore proves nothing about `i`.

A fact one part of a condition proves ends at a later part of that condition that may change the binding: a write to it, or a call or an emit while the binding is shared.
A shared binding is the kind § "A call and an emit" names:

```lisp
(assert (not (compiles? "(defn low [x]
                           (var y x)
                           (if (and (%int? y) (begin (assign y \"s\") true))
                             (%bit-and y 1)
                             0))
                         (low 1)"))
        "the second operand wrote y after the first tested it")
(assert (not (compiles? "(defn low [x]
                           (var y x)
                           (def g (fn [] (assign y \"s\") true))
                           (if (and (%int? y) (g)) (%bit-and y 1) 0))
                         (low 1)"))
        "the call ran the closure that writes y")
```

## A loop's next turn

A loop body runs again over what its last turn wrote. So the pass walks the
body, joins each binding the body writes with the type it had at the head, and
walks the body again from that join. It stops when a walk leaves the head as it
found it. A fact from outside the loop then governs the first turn alone:

```lisp
(assert (= (let [@found nil]
             (while (nil? found)
               (each m in [1 2 5]
                 (when (nil? found) (assign found m))))
             found)
           1)
        "the second turn reads the 1 the first turn wrote")
```

The lattice has height four, so each binding moves at most three times, and the
walks end. A binding the body introduces is bound again on every turn, so it
carries nothing across the back edge and does not take part in the join.

A binding that enters the loop unknown stays unknown at the head, so a test
over it runs on every turn. Where the body gains,
[peeling the first turn](peel.md) narrows the head to what the turns write.

## A call and an emit

A call or an `emit` lets other code run before the expression after it: the
closure the call runs, or another fiber while this one is parked. `yield` is an
`emit`. Such code can write a **shared binding**, which is one of two kinds:

| Shared binding | Who writes it while the code runs |
|---|---|
| a binding a closure may write | that closure |
| inside a lambda, a binding the lambda captures and the unit writes | the function that owns it, or another closure of that function |

After a call or an `emit`, a shared binding loses every fact in force about it.
It takes the join of its type and every type those facts hid. Here the call
runs the closure that writes `x`:

```lisp
(assert (= (let [@x nil]
             (def set-x (fn [] (assign x 1)))
             (match (type-of x)
               :nil (begin (set-x) (match (type-of x) :nil :nil _ :int))
               _ :other))
           :int)
        "the call wrote x after the arm tested it")
```

Here the fiber's lambda captures `x`, and the function that owns `x` writes it
while the fiber is parked at the `yield`:

```lisp
(assert (= (let [@x nil]
             (def f (fiber/new
                      (fn []
                        (match (type-of x)
                          :nil (begin (yield 1)
                                      (match (type-of x) :nil :nil _ :int))
                          _ :other))
                      |:yield|))
             (fiber/resume f)
             (assign x 1)
             (fiber/resume f))
           :int)
        "the parent wrote x while the fiber was parked")
```

The analyzer marks the binding a closure may write
([the operands](../graft/operands.md) asks the same question). Any other
binding keeps its facts across a call in the function that owns it. That
function is the code running, so no other code can write the binding until
the next expression.

A call to a primitive declared to run no Elle code ends no fact. Such a
primitive calls no closure, resumes no fiber and parks nothing, so no other
code runs before the expression after it. `type-of` and the type predicates
the runtime supplies declare it. Every other primitive may run Elle code, as
the trait dispatch inside `first` or `length` does, so a call to one ends the
facts about a shared binding:

```lisp
(defn tagged [@x]
  "A closure that adds 1 to the int x holds, after it asks the type of a keyword."
  (assign x 1)
  (fn [] (if (%int? x) (begin (type-of :k) (%add x 1)) (error :x))))
(assert (= ((tagged 0)) 2) "the call to type-of leaves the guard's fact on x")
```

## A closure's body

A lambda's body runs when the lambda is called, which may be after a write or
outside the branch the lambda stands in. So inside a lambda, a binding the unit
writes anywhere reads with no fact that is in force where the lambda stands. A
binding nothing writes keeps its facts, because its value never changes:

```lisp
(assert (= (let [@x nil @hits 0]
             (when (nil? x)
               (let [count-nil (fn [] (when (nil? x) (assign hits (+ hits 1))))]
                 (count-nil)
                 (assign x 1)
                 (count-nil)))
             hits)
           1)
        "the second call runs after the write")
(defn adder [x] (when (%int? x) (fn [] (%add x 1))))
(assert (= ((adder 5)) 6) "the guard still proves the x nothing writes")
```

A lambda whose body writes such a binding leaves the join of the binding's type
before the lambda and what the body wrote.

## A written parameter

A parameter the function writes enters with a value no call site proves
([type inference](../typeinfer.md)), and an entry the pass holds no type for
reads as unknown. A write joins with that unknown, so the parameter stays
unknown, before the write and after it:

```lisp
(defn fresh? [@x]
  "Whether x was nil before the function wrote it."
  (def was (nil? x))
  (assign x 1)
  was)
(assert (fresh? nil) "the read before the write sees the caller's nil")
```

A write that narrowed the parameter would hold over the whole function on the
next pass, because each pass starts from the environment the last one left.

## Nonzero facts

The div family needs a divisor the walk proves nonzero, and the walk carries
that proof as a fact under the same rules. A write ends it. A loop body starts
with no fact about a binding the body writes. A lambda body starts with no
fact. A call or an `emit` ends the fact about a shared binding, and a later
part of a condition ends a fact an earlier part proved:

```lisp
(assert (not (compiles? "(defn q [x]
                           (var d x)
                           (if (and (%ne d 0) (begin (assign d 0) true)) (%div 10 d) 0))
                         (q 2)"))
        "the second operand set d to zero after the first tested it")
(assert (not (compiles? "(var d 1)
                         (defn zero! [] (assign d 0))
                         (defn q [] (if (%ne d 0) (begin (zero!) (%div 10 d)) 0))
                         (q)"))
        "the call may have set d to zero")
(assert (not (compiles? "(let [@d 1]
                           (def f (fiber/new
                                    (fn [] (when (%ne d 0) (yield 1) (%div 10 d)))
                                    |:yield|))
                           (fiber/resume f)
                           (assign d 0)
                           (fiber/resume f))"))
        "the owner may have set d to zero while the fiber was parked")
(assert (compiles? "(defn q [d] (if (%ne d 0) (%div 10 d) 0)) (q 2)")
        "with no call between, the guard proves d")
```

`(zero? x)`, `(= x 0)` and a type predicate prove a fact about `x` only as the
functions the runtime supplies, and only when `x` is not spliced. A parameter
with the name holds what the caller passed, and `(int? ;x)` tests an element
of `x`:

```lisp
(assert (not (compiles? "(defn h [zero? x]
                           (if (%int? x) (if (zero? x) 0 (%div 10 x)) (error :x)))
                         (def g h) (g (fn [v] false) 0)"))
        "a parameter named zero? proves no divisor")
(assert (not (compiles? "(defn h [= x]
                           (if (%int? x) (if (= x 0) 0 (%div 10 x)) (error :x)))
                         (def g h) (g (fn [a b] false) 0)"))
        "a parameter named = proves no divisor")
(assert (not (compiles? "(defn f [x] (if (int? ;x) (%add x 1) 0)) (def g f) (g [1])"))
        "int? tests an element of x")
```

## Pinning tests

- `hir::typeinfer::tests::branch::a_write_in_a_guarded_branch_outlives_the_branch`
  and `…::a_write_in_a_type_of_arm_outlives_the_arm` — a write outlives the
  branch that narrowed its binding.
- `hir::typeinfer::tests::facts::*` — each way a fact ends: a loop turn, a
  call, an emit, a closure body and a written parameter, for type facts and for
  nonzero facts. Their controls keep the proofs a fact still gives: a counter
  a closure writes, an int loop counter, and a guard on a binding nothing
  writes. A call to a primitive declared to run no Elle code keeps a type fact
  and a nonzero fact, and a call to `length` still ends both.
- `hir::typeinfer::tests::facts::condition::*` — what a condition proves. An
  arm that cannot give a truth value or that breaks adds nothing to it. A
  branch statement and a sequence leave what their parts leave. A later part
  of a condition that may change a binding ends an earlier part's fact.
- `hir::typeinfer::tests::facts::raise::*` — a raise falls through: a guard
  statement, a condition, a zero guard and a grafted `<` each prove nothing.
- [raise-falls-through.lisp](../../../tests/lang/raise-falls-through.lisp) — a
  restart of each arithmetic wrapper answers the call, and no op reads the
  operand the wrapper refused.
- `hir::typeinfer::tests::callsite::a_parameter_named_type_of_*`,
  `…::a_spliced_type_of_operand_proves_nothing` and
  `hir::typeinfer::tests::prune::typeof_match_does_not_prune_through_a_parameter_named_type_of`
  — only the supplied `type-of`, on an operand not spliced, narrows or prunes.
- `hir::typeinfer::tests::callsite::a_parameter_named_*_proves_no_divisor`
  and `…::a_spliced_predicate_operand_proves_nothing` — the same for `zero?`,
  `=` and a predicate.
- `primitives::registration::tests::the_primitives_that_run_no_elle_*` — the
  declarants are `type-of` and the type predicates, and no primitive that
  calls a closure or answers with a resume declares it.
- [guard-facts.lisp](../../../tests/lang/guard-facts.lisp) — the language
  suite's peer: each program computes what it computes with no fold.
