# Faults the verifier refuses

<!-- audited: 2026-12-01 -->

A hand-built unit for each fault the verifier refuses, and the verdicts each one draws.

[The verifier's checks](verifier.md) states the rules, and its module holds
`verify`. [The points](points.md) holds the helpers that build each unit below.

`twice` releases `a` again, and `foreign` releases `x` after the push moved it
into `c`. `stale` releases `a` before its use, so the use is stale, the release
is early, and no release lies after the use. In `early`, the late capture
moves the immutable `a` into the closure `k`, so a release of `a` is foreign
and early, and in `child` the fiber value holds `k`. `late` releases `a` one
step past the edge.

In `inner`, `e` is read out of `c`, so its region ends with the release of
`c`. In `removed`, `x` may be the `r` that the pop takes out of `c`, so its
region ends with the release of `r`, and `r` waits for `x`.

In `evaled`, an eval passes the parameter `env` as its environment, so
[refused](refused.md) refuses the eval, and no check finds a fault. `counted`
holds a count instruction, which is refused the same way.

The ownership rules refuse the rest, and each unit places its releases where
the spec does. In `boxed`, the cell `c` borrows the parameter `x`, so the push
of `c` into `w` is refused ([view](view.md)). In `again`, each pass
makes `m` while `x` still carries the `h` read out of the last `m`, so the
last `m` is live. In `joined`, the `then` arm stores `b` into the cell `k`,
and `b` is used after the join. In `shared`, the closures `k1` and `k2` each
capture the mutable `a` and are used after it, so `a` moves into `k1`, and the
capture into `k2` stores a value the fiber does not own. A closure is no
borrowing container, so that store stays refused.

In `itself`, the result `r` is fresh on one path and the parameter `a` itself
on the other. In `outlives`, the capture of `x` is late, so `k` holds `x` and
is live after the release of `y`, which `k` borrows. In `crossing`, `w` is used
after the Emit hands it to the parent. In `removing`, `x` is read out of `c`
before a call whose callee removes out of `c`, and is used after it; with no
claim that the callee removes, nothing is refused:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:function function :make-block make-block :alone alone :step step :release release
        :ret ret :made made :spawn spawn} ((import "./points.md")))
  (def {:judges judges} ((import "./verifier.md")))

  ; a in 0: used at 1, released at 2 and again at 3.
  (def twice (fence 'twice :doc "A second release of a value is refused."
    :facts [{:twice [[0 3]]}]
    :check (judges (alone [(made 0) (step :length 1 :src 0) (release 0) (release 0)] (ret 1)) {})))

  ; c in 0, x in 1; the push at 2 moves x into c, x is released at 3, c used at 4.
  (def foreign (fence 'foreign :doc "A release of a value moved into a container is refused."
    :facts [{:foreign [[1 3]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (release 1) (step :length 3 :src 0) (release 0)]
                          (ret 3))
                   {})))

  ; a in 0: released at 1, used at 2.
  (def stale (fence 'stale :doc "A use after its value's release is stale, its release early."
    :facts [{:stale [[0 2]] :early [[0 1]] :late [[0 2 3]]}]
    :check (judges (alone [(made 0) (release 0) (step :length 1 :src 0)] (ret 1)) {})))

  ; a in 1, immutable; k in 2 captures a; a released at 3; k called at 4 and released at 5.
  (def early (fence 'early :doc "A release of a value a closure holds is foreign and early."
    :facts [{:foreign [[1 3]] :early [[1 3]]}]
    :check (judges (alone [(step :const 0 :value nil) (step :list 1 :head 0 :tail 0)
                           (step :make-closure 2 :closure-id 1 :captures [1])
                           (release 1) (step :call 3 :func 2 :args []) (release 2)]
                          (ret 3))
                   {})))

  ; x in 1, held by k, which fiber/new stores into f in 4 at 4; x released at 5; f used at 6
  ; and released at 7.
  (def child (fence 'child :doc "A release of a value a fiber's closure holds is foreign and early."
    :facts [{:foreign [[1 5]] :early [[1 5]]}]
    :check (judges (alone (spawn [(release 1) (step :length 5 :src 4) (release 4)]) (ret 5)) {})))

  ; a in 0: used at 1, released at 3, past the Const at 2.
  (def late (fence 'late :doc "A release past the spec's edge is late."
    :facts [{:late [[0 1 2]]}]
    :check (judges (alone [(made 0) (step :length 1 :src 0) (step :const 2 :value nil) (release 0)]
                          (ret 1))
                   {})))

  ; c in 0, x in 1, pushed into c at 2; e in 3 is read out of c; c released at 4, e used at 5.
  (def inner (fence 'inner :doc "A use of a value read out of a released container is stale."
    :facts [{:stale [[3 5]] :early [[0 4]] :late [[0 5 6]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (step :array-mut-ref-or-nil 3 :src 0) (release 0)
                           (step :length 4 :src 3)]
                          (ret 4))
                   {})))

  ; c in 0, y in 1 pushed at 2; x in 3 read out of c; r in 4 popped from c and released at 5;
  ; x used at 6, c at 7.
  (def removed (fence 'removed :doc "A use of a value that may be a released removal is stale."
    :facts [{:stale [[3 6]] :early [[4 5]] :late [[4 6 7]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (step :array-mut-ref-or-nil 3 :src 0) (step :pop 4 :src 0)
                           (release 4) (step :length 5 :src 3) (step :length 6 :src 0)
                           (release 0)]
                          (ret 5))
                   {})))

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

  ; x in 0 is the parameter; the cell c in 1 borrows x from step 1; w in 2; the push at 3 stores
  ; c into w; w used at 4 and released at 5.
  (def boxed (fence 'boxed :doc "A store of a borrowing container is refused."
    :facts [{:borrowing [[1 3]]}]
    :check (judges (alone [(step :param 0 :index 0) (step :make-capture-cell 1 :value 0) (made 2)
                           (step :array-mut-push 3 :array 2 :value 1) (step :length 4 :src 2)
                           (release 2)]
                          (ret 4))
                   {})))

  ; x in 1 is nil, handed at 1, then h; each pass makes m in 2 at 2 and reads h in 3 out of it
  ; at 3; x used at 4; the Branch at 5 hands h to x; m released at 6, on the way out.
  (def again (fence 'again :doc "A container made again while a value read out of the last one is live is refused."
    :facts [{:again [[2 2]]}]
    :check (judges [(function [(make-block 0 [(step :const 0 :value nil)] {:kind :jump :target 1 :args [0]})
                               (make-block 1 [(made 2) (step :array-mut-ref-or-nil 3 :src 2)
                                              (step :length 4 :src 1)]
                                           {:kind :branch :cond 4 :then-label 1 :then-args [3]
                                            :else-label 2}
                                           :params [1])
                               (make-block 2 [(release 2)] (ret 4))])]
                   {})))

  ; c in 0; the cell k in 2 holds nil in 1; b in 3. The then arm stores b into k at 5, which
  ; takes nil out into o in 4, released at 6. After the join, b is used at 9 and released at 10,
  ; and k used at 11 and released at 12.
  (def joined (fence 'joined :doc "A value one arm stores and the other keeps is refused where it is live after the join."
    :facts [{:join [[3 9]]}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (step :const 1 :value nil)
                                              (step :make-capture-cell 2 :value 1) (made 3)]
                                           {:kind :branch :cond 0 :then-label 1 :else-label 2})
                               (make-block 1 [{:kind :store-capture-cell :cell 2 :value 3 :out 4} (release 4)]
                                           {:kind :jump :target 3})
                               (make-block 2 [] {:kind :jump :target 3})
                               (make-block 3 [(step :length 5 :src 3) (release 3) (step :length 6 :src 2)
                                              (release 2)]
                                           (ret 6))] :params 1)]
                   {})))

  ; a in 0; k1 in 1 and k2 in 2 each capture a; k2 called at 3 and released at 4, k1 called
  ; at 5 and released at 6.
  (def shared (fence 'shared :doc "A second closure that captures a mutable value late is refused."
    :facts [{:unit [[0 2 2]]}]
    :check (judges (alone [(made 0) (step :make-closure 1 :closure-id 1 :captures [0])
                           (step :make-closure 2 :closure-id 2 :captures [0])
                           (step :call 3 :func 2 :args []) (release 2)
                           (step :call 4 :func 1 :args []) (release 1)]
                          (ret 4))
                   {})))

  ; a in 0, c in 1; the then arm makes v in 2 and hands it to r in 3; the else arm hands a to r;
  ; r returned at 6.
  (def itself (fence 'itself :doc "A result fresh on one path and a parameter itself on the other is refused."
    :facts [{:join [[3 6] [3 [:exit 6]]]}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (step :param 1 :index 1)]
                                           {:kind :branch :cond 1 :then-label 1 :else-label 2})
                               (make-block 1 [(made 2)] {:kind :jump :target 3 :args [2]})
                               (make-block 2 [] {:kind :jump :target 3 :args [0]})
                               (make-block 3 [] (ret 3) :params [3])] :params 2)]
                   {})))

  ; c in 0, x in 1, y in 2; k in 3 captures both. then: y used at 5 and released at 6, x used at
  ; 7, k released at 8. else: k called at 10 and released at 11, y used at 12 and released at 13.
  (def outlives (fence 'outlives :doc "A closure live after the release of a value it borrows is refused."
    :facts [{:outlives [[2 3 6] [2 3 7]]}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (made 1) (made 2)
                                              (step :make-closure 3 :closure-id 1 :captures [1 2])]
                                           {:kind :branch :cond 0 :then-label 1 :else-label 2})
                               (make-block 1 [(step :length 4 :src 2) (release 2) (step :length 5 :src 1)
                                              (release 3)]
                                           (ret 5))
                               (make-block 2 [(step :call 6 :func 3 :args []) (release 3)
                                              (step :length 7 :src 2) (release 2)]
                                           (ret 7))] :params 1)]
                   {})))

  ; w in 0 crosses at the Emit at 1; the resume value in 1 is released at 2; w used at 3.
  (def crossing (fence 'crossing :doc "A value used after it crosses is refused."
    :facts [{:crossing [[0 1]]}]
    :check (judges [(function [(make-block 0 [(made 0)]
                                           {:kind :emit :signal |:yield| :value 0 :resume-label 1})
                               (make-block 1 [(release 1) (step :length 2 :src 0)] (ret 2)
                                           :params [1])])]
                   {})))

  ; c in 0, y in 1 pushed into c at 2; x in 3 read out of c; the closure k in 4 is called on c
  ; at 5 and released at 6; x used at 7, c released at 8.
  (def removing (fence 'removing :doc "A value live after a call that removes out of its container is refused."
    :facts [{:removing [[3 5]]}]
    :check (fn [want]
             (def unit (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                               (step :array-mut-ref-or-nil 3 :src 0)
                               (step :make-closure 4 :closure-id 1 :captures [])
                               (step :call 5 :func 4 :args [0]) (release 4)
                               (step :length 6 :src 3) (release 0)]
                              (ret 6)))
             (and ((judges unit {:removes [[[:closure 1] [:param 0]]]}) want)
                  ((judges unit {}) [{}])))))

  {:fences [twice foreign stale early child late inner removed evaled counted boxed again joined
            shared itself outlives crossing removing]})
```
