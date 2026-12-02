# Faults the verifier refuses

<!-- audited: 2026-12-02 -->

A hand-built unit for each fault the verifier refuses, and the verdicts each one draws.

[The verifier's checks](verifier.md) states the rules, and its module holds
`verify`. [The points](points.md) holds the helpers that build each unit below,
and [refusals](refusals.md) a unit for each refusal of the ownership rules.

`twice` releases `a` again, and `foreign` releases `x` after the push moved it
into `c`. `stale` releases `a` before its use, so the use is stale, the release
is early, and no release lies after the use. In `early`, the late capture
moves the immutable `a` into the closure `k`, so a release of `a` is foreign
and early, and in `child` the fiber value holds `k`. `late` releases `a` one
step past the edge.

In `alias`, the call to `first` on a list reads the declaration for a list,
and no claim names `first`. So `r` is read out of `x`, the release of `x`
before the use of `r` is early, and that use is stale.

In `inner`, `e` is read out of `c`, so its region ends with the release of
`c`. In `removed`, `x` may be the `r` that the pop takes out of `c`, so its
region ends with the release of `r`, and `r` waits for `x`.

In `unmoved`, no [Move](moves.md) states the store of `x` into `a` at the
push. In `stray`, a Move of `x` into `a` follows no store. In its second unit,
a step stands between the push and the Move of `x`, so that Move states
nothing, and the store stays unmoved.

In `evaled`, an eval passes the parameter `env` as its environment, so
[refused](refused.md) refuses the eval, and no check finds a fault. `counted`
holds a count instruction, which is refused the same way:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:native native} ((import "./form.md")))
  (def {:function function :make-block make-block :alone alone :step step :release release
        :move move :ret ret :made made :spawn spawn} ((import "./points.md")))
  (def {:judges judges} ((import "./verifier.md")))

  ; a in 0: used at 1, released at 2 and again at 3.
  (def twice (fence 'twice :doc "A second release of a value is refused."
    :facts [{:twice [[0 3]]}]
    :check (judges (alone [(made 0) (step :length 1 :src 0) (release 0) (release 0)] (ret 1)) {})))

  ; c in 0, x in 1; the push at 2 moves x into c, stated at 3; x is released at 4, c used at 5.
  (def foreign (fence 'foreign :doc "A release of a value moved into a container is refused."
    :facts [{:foreign [[1 4]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (move 1 :into 0) (release 1) (step :length 3 :src 0) (release 0)]
                          (ret 3))
                   {})))

  ; a in 0: released at 1, used at 2.
  (def stale (fence 'stale :doc "A use after its value's release is stale, its release early."
    :facts [{:stale [[0 2]] :early [[0 1]] :late [[0 2 3]]}]
    :check (judges (alone [(made 0) (release 0) (step :length 1 :src 0)] (ret 1)) {})))

  ; a in 1, immutable; k in 2 captures a, moved at 3; a released at 4; k called at 5 and
  ; released at 6.
  (def early (fence 'early :doc "A release of a value a closure holds is foreign and early."
    :facts [{:foreign [[1 4]] :early [[1 4]]}]
    :check (judges (alone [(step :const 0 :value nil) (step :list 1 :head 0 :tail 0)
                           (step :make-closure 2 :closure-id 1 :captures [1]) (move 1 :into 2)
                           (release 1) (step :call 3 :func 2 :args []) (release 2)]
                          (ret 3))
                   {:claimed [[:closure 1]]})))

  ; x in 1, held by k, which fiber/new stores into f in 4 at 5; x released at 7; f used at 8
  ; and released at 9.
  (def child (fence 'child :doc "A release of a value a fiber's closure holds is foreign and early."
    :facts [{:foreign [[1 7]] :early [[1 7]]}]
    :check (judges (alone (spawn [(release 1) (step :length 5 :src 4) (release 4)]) (ret 5)) {})))

  ; a in 0: used at 1, released at 3, past the Const at 2.
  (def late (fence 'late :doc "A release past the spec's edge is late."
    :facts [{:late [[0 1 2]]}]
    :check (judges (alone [(made 0) (step :length 1 :src 0) (step :const 2 :value nil) (release 0)]
                          (ret 1))
                   {})))

  ; x in 1 is a list; first in 2 is called on x at 3 into r in 3; x released at 4, r used at 5.
  (def alias (fence 'alias :doc "A native's declaration gives its alias row with no claim."
    :facts [{:early [[1 4]] :stale [[3 5]] :late [[1 5 6]]}]
    :check (judges (alone [(step :const 0 :value nil) (step :list 1 :head 0 :tail 0)
                           (step :value-const 2 :value (get (native "first") :fn))
                           (step :call 3 :func 2 :args [1]) (release 1) (step :length 4 :src 3)]
                          (ret 4))
                   {})))

  ; c in 0, x in 1, pushed into c at 2 and moved at 3; e in 3 is read out of c; c released at 5,
  ; e used at 6.
  (def inner (fence 'inner :doc "A use of a value read out of a released container is stale."
    :facts [{:stale [[3 6]] :early [[0 5]] :late [[0 6 7]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (move 1 :into 0) (step :array-mut-ref-or-nil 3 :src 0) (release 0)
                           (step :length 4 :src 3)]
                          (ret 4))
                   {})))

  ; c in 0, y in 1 pushed at 2 and moved at 3; x in 3 read out of c; r in 4 popped from c at 5,
  ; moved at 6 and released at 7; x used at 8, c at 9.
  (def removed (fence 'removed :doc "A use of a value that may be a released removal is stale."
    :facts [{:stale [[3 8]] :early [[4 7]] :late [[4 8 9]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (move 1 :into 0) (step :array-mut-ref-or-nil 3 :src 0)
                           (step :pop 4 :src 0) (move 4) (release 4) (step :length 5 :src 3)
                           (step :length 6 :src 0) (release 0)]
                          (ret 5))
                   {})))

  ; a in 0, x in 1; the push at 2 stores x into a, and no Move states it; r used at 3 and
  ; released at 4.
  (def unmoved (fence 'unmoved :doc "A store of a value the fiber holds with no Move after it is refused."
    :facts [{:unmoved [[1 0 2]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (step :length 3 :src 2) (release 2)]
                          (ret 3))
                   {})))

  ; First: a in 0, x in 1, a Move of x into a at 2 that no store precedes; x released at 3, a used
  ; at 4 and released at 5. Second: the push at 2 stores x into a, r is used at 3, and the Move
  ; at 4 stands past it; r released at 5.
  (def stray (fence 'stray :doc "A Move that follows no store, or stands past a step that is no Move, is refused."
    :facts [[{:stray [[1 0 2]]}] [{:unmoved [[1 0 2]] :stray [[1 0 4]]}]]
    :check (fn [[lone past]]
             (and ((judges (alone [(made 0) (made 1) (move 1 :into 0) (release 1)
                                   (step :length 2 :src 0) (release 0)]
                                  (ret 2))
                           {}) lone)
                  ((judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                                   (step :length 3 :src 2) (move 1 :into 0) (release 2)]
                                  (ret 3))
                           {}) past)))))

  ; d in 0 and env in 1 are the parameters; the eval at 2 passes env as its environment, and its
  ; result in 2 is returned at 3.
  (def evaled (fence 'evaled :doc "An eval that passes an environment is refused."
    :facts [{:refused [[:eval 2]]}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (step :param 1 :index 1)
                                              (step :eval 2 :expr 0 :env 1)]
                                           (ret 2))] :params 2)]
                   {})))

  ; a in 0: used at 1, released at 2; the count instruction is at 3.
  (def counted (fence 'counted :doc "A count instruction is refused."
    :facts [{:refused [[:decref-region 3]]}]
    :check (judges (alone [(made 0) (step :length 1 :src 0) (release 0)
                           {:kind :decref-region :region-id 0}]
                          (ret 1))
                   {})))

  {:fences [twice foreign stale early child late alias inner removed unmoved stray evaled counted]})
```
