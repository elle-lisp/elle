# Type inference: the nonzero facts

<!-- audited: 2026-12-30 -->

What proves that a divisor is not zero, and what ends that proof.

[What a guard's fact survives](facts.md) owns the rules for a guard's type
facts, and a nonzero fact follows the same ones. The
[operand contracts](../../intrinsics.md) say which op needs the fact. The walk
that carries it is [the contract check](../../../src/hir/typeinfer/contract/walk.rs).

```lisp
(defn compiles? [src]
  "Whether src compiles through the file front end."
  (first (protect (compile/whole-module src "<doc>"))))
```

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

- `hir::typeinfer::tests::facts::*` — a call, an emit and a write each end a
  nonzero fact, and a call to a primitive declared to run no Elle code keeps
  one.
- `hir::typeinfer::tests::facts::raise::*` — a zero guard that raises proves
  nothing after it.
- `hir::typeinfer::tests::callsite::a_parameter_named_*_proves_no_divisor`
  and `…::a_spliced_predicate_operand_proves_nothing` — only the supplied
  `zero?`, `=` and predicates, on an operand not spliced, prove a fact.
