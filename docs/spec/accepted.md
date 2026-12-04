# Units the verifier accepts

<!-- audited: 2026-12-03 -->

Hand-built units whose releases and Moves each lie where the spec places them, so the verifier's checks refuse none of them.

[The verifier's checks](verifier.md) states the rules, and its module holds
`verify`. A check imports that module at its first run
([how a written part runs](../spec.md)), so an import that reads `:units` alone
never loads it. [The points](points.md) holds the helpers that build each unit below.
A Move follows each store of a value the fiber holds, and each removal
([moves](moves.md)). The module answers each unit under `:units`, and
[leek-accepted](../../tests/lang/leek-accepted.lisp) runs each one under
[leek](../../src/leek/overview.md), where it draws no verdict.

In `clean`, each arm releases what it no longer uses on entry or after its
last use, and the `then` arm releases `a` and `b` in one run. In `edge`, the
Branch hands `b` to each arm's parameter, and the `else` edge enters a block
that takes one, so the release of `a` lies at that block's first step.

`returned` holds no release of the array it returns, and `crossed` none of the
array its Emit hands to the parent. In `spawned`, `fiber/new` stores `k` into
the fiber value `f`, and the late capture moves the immutable `x` into `k`, so
`x` has no release and dies with `f`. The unit holds the function `k` runs.

In `knotted`, the push at step 4 stores `a` into `b`, which `a` holds, so it is
a back store ([back](back.md)) with no Move. The fiber keeps `a` and releases
it after its use at step 5. In `popped`, the pop at step 5 takes `r` out of
`a`, and `r` may be `b`, which refers to `a`. So `a` waits while `r` is
reached, and both are released after the use of `x`.

In `typed`, a List makes `x`, so the call to `first` reads the declaration for
a list, which no claim names, and `x` is released after the use of the element
`r`. In `pushed`, `%push-array-mut` declares its result the array itself, so
the push at the last use of `a` hands `a` to its result `r`. In `celled`, the
cell `c` borrows the parameter `x`, and in `thawed` the mutable copy `d`
borrows `x` the same way ([borrowing](borrowing.md)).

In `mixed`, `a` borrows an element of the parameter and then `y`, which a
later step makes, so `y` waits for `a` from the push on and is not live where
it is made. In `filtered`, each pass reads `x` out of the parameter `xs` and
pushes it into `out`, which borrows it, and no pass makes `xs` again
([made again](again.md)). Each pass hands false to the block parameter `c`, so
the loop ends after one pass:

```lisp
(fn []
  (def {:fence fence :deferred deferred} ((import "../spec.md")))
  (def {:native native} ((import "./form.md")))
  (def {:function function :make-block make-block :alone alone :step step :release release
        :move move :ret ret :made made :spawn spawn} ((import "./points.md")))
  (def verifier (deferred (fn [] ((import "./verifier.md")))))
  (defn judges [unit sigs]
    "A check that UNIT's functions draw its wants under SIGS, as verifier.md's judges is."
    (fn [wants] (((get (verifier) :judges) unit sigs) wants)))

  (def units @{})
  (defn accepts [name doc facts unit]
    "The fence NAME, whose claim DOC holds where UNIT's functions draw FACTS with no claims;
     the module answers UNIT under NAME's keyword in its :units."
    (put units (keyword (string name)) unit)
    (fence name :doc doc :facts facts :check (judges unit {})))

  ; a in 1, b in 2; then: both used at 4, released at 5 and 6; else: a at 8, b used at 9.
  (def clean (accepts 'clean "Each release lies on the spec's edge, two in one run." [{}]
    [(function [(make-block 0 [(step :param 0 :index 0) (made 1) (made 2)]
                            {:kind :branch :cond 0 :then-label 1 :else-label 2})
                (make-block 1 [(step :identical 3 :lhs 1 :rhs 2) (release 1) (release 2)] (ret 3))
                (make-block 2 [(release 1) (step :length 4 :src 2) (release 2)] (ret 4))]
               :params 1)]))

  ; a in 1 and b in 2; the Branch at 3 hands b to 5 and to 6; the else block starts at 9.
  (def edge (accepts 'edge "A release on an edge point lies at the first step of its block." [{}]
    [(function [(make-block 0 [(step :param 0 :index 0) (made 1) (made 2)]
                            {:kind :branch :cond 0 :then-label 1 :then-args [2]
                             :else-label 2 :else-args [2]})
                (make-block 1 [(step :length 7 :src 1) (release 1) (step :length 8 :src 5)
                               (release 5)]
                            (ret 8) :params [5])
                (make-block 2 [(release 1) (step :length 9 :src 6) (release 6)] (ret 9)
                            :params [6])]
               :params 1)]))

  ; a in 0: used at 1 and returned at 2.
  (def returned (accepts 'returned "A returned value has no release." [{}]
    (alone [(made 0) (step :length 1 :src 0)] (ret 0))))

  ; a in 0 crosses at the Emit at 1; the resume value in 5 is released at 2.
  (def crossed (accepts 'crossed "A value an Emit hands to the parent has no release." [{}]
    [(function [(make-block 0 [(made 0)] {:kind :emit :signal |:yield| :value 0 :resume-label 1})
                (make-block 1 [(release 5) (step :const 6 :value nil)] (ret 6) :params [5])])]))

  ; x in 1 is a list; k in 2 captures x, and the Move at 3 states the late capture; fiber/new in
  ; 3 stores k into f in 4 at 5, with the mask in 0, and the Move at 6 states it; f used at 7
  ; and released at 8, and x dies with it. Function 1, which k runs, returns nil.
  (def spawned (accepts 'spawned "A value a fiber's closure holds dies with the fiber value."
    [{} {}]
    [(function [(make-block 0 (spawn [(step :identical 5 :lhs 4 :rhs 4) (release 4)]) (ret 5))])
     (function [(make-block 0 [(step :const 0 :value nil)] (ret 0))] :id 1 :params 1
               :captures ['x])]))

  ; a in 0, b in 1; the push at 2 stores b into a, moved at 3, and the push at 4 stores a into
  ; b, a back store with no Move; a used at 5 and released at 6.
  (def knotted (accepts 'knotted "A store into a container that dies with the value leaves it the fiber's."
    [{}]
    (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1) (move 1 :into 0)
            (step :array-mut-push 3 :array 1 :value 0) (step :length 4 :src 0) (release 0)]
           (ret 4))))

  ; knotted's first steps; r in 4 is popped from a at 5 and moved at 6, x in 5 is read out of r
  ; and used at 8; a and r are released at 9 and 10.
  (def popped (accepts 'popped "A value waits while a removal that may hold its back container is reached."
    [{}]
    (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1) (move 1 :into 0)
            (step :array-mut-push 3 :array 1 :value 0) (step :pop 4 :src 0) (move 4)
            (step :array-mut-ref-or-nil 5 :src 4 :index 0) (step :length 6 :src 5) (release 0)
            (release 4)]
           (ret 6))))

  ; x in 1 is a list; first in 2 is called on x at 3 into r in 3; r used at 4, x released at 5.
  (def typed (accepts 'typed "A call to first on a proven list reads its result out of the list."
    [{}]
    (alone [(step :const 0 :value nil) (step :list 1 :head 0 :tail 0)
            (step :value-const 2 :value (get (native "first") :fn)) (step :call 3 :func 2 :args [1])
            (step :identical 4 :lhs 3 :rhs 3) (release 1)]
           (ret 4))))

  ; a in 0, x in 1; the push at 2 stores x into a, moved at 3, and hands a to r in 2; r used at
  ; 4 and released at 5.
  (def pushed (accepts 'pushed "A push at its array's last use hands the array to its result." [{}]
    (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1) (move 1 :into 0)
            (step :length 3 :src 2) (release 2)]
           (ret 3))))

  ; x in 0 is the parameter; the cell c in 1 borrows x from step 1; c used at 2 and released at 3.
  (def celled (accepts 'celled "A cell that borrows a parameter is accepted." [{}]
    (alone [(step :param 0 :index 0) (step :make-capture-cell 1 :value 0)
            (step :identical 2 :lhs 1 :rhs 1) (release 1)]
           (ret 2) :params 1)))

  ; x in 0 is the parameter; the copy d in 1 borrows x from step 1; d used at 2 and released at 3.
  (def thawed (accepts 'thawed "A mutable copy of a parameter is accepted, and borrows it." [{}]
    (alone [(step :param 0 :index 0) (step :thaw 1 :src 0) (step :length 2 :src 1) (release 1)]
           (ret 2) :params 1)))

  ; coll in 0 is the parameter, a in 1; x in 2 is read out of coll and pushed into a at 3; y in 4
  ; is made at 4 and pushed at 5; a used at 6 and released at 7, y released at 8.
  (def mixed (accepts 'mixed "A value a borrowing container borrows later is not live where it is made."
    [{}]
    (alone [(step :param 0 :index 0) (made 1) (step :array-mut-ref-or-nil 2 :src 0 :index 0)
            (step :array-mut-push 3 :array 1 :value 2) (made 4)
            (step :array-mut-push 5 :array 1 :value 4) (step :length 6 :src 1) (release 1)
            (release 4)]
           (ret 6) :params 1)))

  ; xs in 0 is the parameter, out in 2; block 0 hands true in 1 to c in 5, which block 1 tests;
  ; each pass reads x in 3 out of xs at 5, pushes it into out at 6, and hands false in 6 to c.
  (def filtered (accepts 'filtered "A loop that keeps each element of a parameter borrowed is accepted."
    [{}]
    [(function [(make-block 0 [(step :param 0 :index 0) (step :const 1 :value true) (made 2)]
                            {:kind :jump :target 1 :args [1]})
                (make-block 1 [] {:kind :branch :cond 5 :then-label 2 :else-label 3} :params [5])
                (make-block 2 [(step :array-mut-ref-or-nil 3 :src 0 :index 0)
                               (step :array-mut-push 4 :array 2 :value 3)
                               (step :const 6 :value false)]
                            {:kind :jump :target 1 :args [6]})
                (make-block 3 [] (ret 2))]
               :params 1)]))

  {:fences [clean edge returned crossed spawned knotted popped typed pushed celled thawed mixed filtered]
   :units (freeze units)})
```
