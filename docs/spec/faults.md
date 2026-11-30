# Faults the verifier refuses

<!-- audited: 2026-11-29 -->

A hand-built unit for each fault the verifier's checks refuse, and the verdicts each one draws.

[The verifier's checks](verifier.md) states the rules, and its module holds
`verify` and the helpers that build each unit below.

`twice` releases `a` again, and `foreign` releases `x` after the push moved it
into `c`. `stale` releases `a` before its use, so the use is stale, the release
is early, and no release lies after the use. In `early`, the closure `k`
borrows the immutable `a`, so `a` waits for `k`. `late` releases `a` one step
past the edge.

In `inner`, `e` is read out of `c`, so its region ends with the release of
`c`. In `removed`, `x` may be the `r` that the pop takes out of `c`, so its
region ends with the release of `r`, and `r` waits for `x`:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:judges judges :alone alone :step step :release release :ret ret :made made}
    ((import "./verifier.md")))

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
  (def early (fence 'early :doc "A release while a closure borrows the value is early."
    :facts [{:early [[1 3]] :late [[1 4 5]]}]
    :check (judges (alone [(step :const 0 :value nil) (step :list 1 :head 0 :tail 0)
                           (step :make-closure 2 :closure-id 1 :captures [1])
                           (release 1) (step :call 3 :func 2 :args []) (release 2)]
                          (ret 3))
                   {})))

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

  {:fences [twice foreign stale early late inner removed]})
```
