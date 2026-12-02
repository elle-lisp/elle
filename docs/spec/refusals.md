# Units the ownership rules refuse

<!-- audited: 2026-12-02 -->

A hand-built unit for each refusal of the ownership rules that the verifier answers, with each release where the spec places it.

[The verifier's checks](verifier.md) names each refusal, and its module holds
`verify`. [The points](points.md) holds the helpers that build each unit below,
and [faults](faults.md) holds a unit for each fault of the checks.

Each unit places its releases and its [Moves](moves.md) where the spec does,
so no check finds a fault.
In `boxed`, the cell `c` borrows the parameter `x`, so the push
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
before a call whose callee removes out of `c`, and is used after it. Where the
claims cover the callee and do not claim that it removes, nothing is refused.

In `referred`, the push at step 4 is a back store, so `b` refers to `a`, and
the pop out of `b` at step 5 is refused ([reference](reference.md)). In
`strands`, the pair `r` borrows `x`, which is read out of `a`, so `a` is live
at the exit, and the fiber still holds it ([stranded](stranded.md)):

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:function function :make-block make-block :alone alone :step step :release release
        :move move :ret ret :made made} ((import "./points.md")))
  (def {:judges judges} ((import "./verifier.md")))

  ; x in 0 is the parameter; the cell c in 1 borrows x from step 1; w in 2; the push at 3 stores
  ; c into w, moved at 4; w used at 5 and released at 6.
  (def boxed (fence 'boxed :doc "A store of a borrowing container is refused."
    :facts [{:borrowing [[1 3]]}]
    :check (judges (alone [(step :param 0 :index 0) (step :make-capture-cell 1 :value 0) (made 2)
                           (step :array-mut-push 3 :array 2 :value 1) (move 1 :into 2)
                           (step :length 4 :src 2) (release 2)]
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
  ; takes nil out into o in 4; b and o moved at 6 and 7, o released at 8. After the join, b is
  ; used at 11 and released at 12, and k used at 13 and released at 14.
  (def joined (fence 'joined :doc "A value one arm stores and the other keeps is refused where it is live after the join."
    :facts [{:join [[3 11]]}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (step :const 1 :value nil)
                                              (step :make-capture-cell 2 :value 1) (made 3)]
                                           {:kind :branch :cond 0 :then-label 1 :else-label 2})
                               (make-block 1 [{:kind :store-capture-cell :cell 2 :value 3 :out 4}
                                              (move 3 :into 2) (move 4) (release 4)]
                                           {:kind :jump :target 3})
                               (make-block 2 [] {:kind :jump :target 3})
                               (make-block 3 [(step :length 5 :src 3) (release 3) (step :length 6 :src 2)
                                              (release 2)]
                                           (ret 6))] :params 1)]
                   {})))

  ; a in 0; k1 in 1 captures a, moved at 2, and k2 in 2 captures a at 3; k2 called at 4 and
  ; released at 5, k1 called at 6 and released at 7.
  (def shared (fence 'shared :doc "A second closure that captures a mutable value late is refused."
    :facts [{:unit [[0 2 3]]}]
    :check (judges (alone [(made 0) (step :make-closure 1 :closure-id 1 :captures [0]) (move 0 :into 1)
                           (step :make-closure 2 :closure-id 2 :captures [0])
                           (step :call 3 :func 2 :args []) (release 2)
                           (step :call 4 :func 1 :args []) (release 1)]
                          (ret 4))
                   {:claimed [[:closure 1] [:closure 2]]})))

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

  ; c in 0, x in 1, y in 2; k in 3 captures both, and x moves into k at 4. then: y used at 6 and
  ; released at 7, x used at 8, k released at 9. else: k called at 11 and released at 12, y used
  ; at 13 and released at 14.
  (def outlives (fence 'outlives :doc "A closure live after the release of a value it borrows is refused."
    :facts [{:outlives [[2 3 7] [2 3 8]]}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (made 1) (made 2)
                                              (step :make-closure 3 :closure-id 1 :captures [1 2])
                                              (move 1 :into 3)]
                                           {:kind :branch :cond 0 :then-label 1 :else-label 2})
                               (make-block 1 [(step :length 4 :src 2) (release 2) (step :length 5 :src 1)
                                              (release 3)]
                                           (ret 5))
                               (make-block 2 [(step :call 6 :func 3 :args []) (release 3)
                                              (step :length 7 :src 2) (release 2)]
                                           (ret 7))] :params 1)]
                   {:claimed [[:closure 1]]})))

  ; w in 0 crosses at the Emit at 1; the resume value in 1 is released at 2; w used at 3.
  (def crossing (fence 'crossing :doc "A value used after it crosses is refused."
    :facts [{:crossing [[0 1]]}]
    :check (judges [(function [(make-block 0 [(made 0)]
                                           {:kind :emit :signal |:yield| :value 0 :resume-label 1})
                               (make-block 1 [(release 1) (step :length 2 :src 0)] (ret 2)
                                           :params [1])])]
                   {})))

  ; c in 0, y in 1 pushed into c at 2 and moved at 3; x in 3 read out of c; the closure k in 4
  ; is called on c at 6 and released at 7; x used at 8, c released at 9.
  (def removing (fence 'removing :doc "A value live after a call that removes out of its container is refused."
    :facts [{:removing [[3 6]]}]
    :check (fn [want]
             (def unit (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                               (move 1 :into 0) (step :array-mut-ref-or-nil 3 :src 0)
                               (step :make-closure 4 :closure-id 1 :captures [])
                               (step :call 5 :func 4 :args [0]) (release 4)
                               (step :length 6 :src 3) (release 0)]
                              (ret 6)))
             (and ((judges unit {:removes [[[:closure 1] [:param 0]]] :claimed [[:closure 1]]}) want)
                  ((judges unit {:claimed [[:closure 1]]}) [{}])))))

  ; a in 0, b in 1; the push at 2 stores b into a, moved at 3, and the push at 4 stores a into
  ; b, a back store; r in 4 is popped from b at 5, moved at 6 and released at 7; a used at 8 and
  ; released at 9.
  (def referred (fence 'referred :doc "A removal out of a container that refers is refused."
    :facts [{:reference [[1 5]]}]
    :check (judges (alone [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                           (move 1 :into 0) (step :array-mut-push 3 :array 1 :value 0)
                           (step :pop 4 :src 1) (move 4) (release 4) (step :length 5 :src 0)
                           (release 0)]
                          (ret 5))
                   {})))

  ; nil in 0; the @array in 1 is the head of the list a in 2, moved at 3; x in 3 is read out of
  ; a; the pair r in 4 is made with x as its head, and returned at 6.
  (def strands (fence 'strands :doc "A value the fiber holds that is live at the exit is refused."
    :facts [{:stranded [[2 [:exit 6]]]}]
    :check (judges (alone [(step :const 0 :value nil) (step :make-array-mut 1 :elements [])
                           (step :list 2 :head 1 :tail 0) (move 1 :into 2) (step :first 3 :pair 2)
                           (step :list 4 :head 3 :tail 0)]
                          (ret 4))
                   {})))

  {:fences [boxed again joined shared itself outlives crossing removing referred strands]})
```
