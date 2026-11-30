# Values the fiber comes to hold, in the verifier

<!-- audited: 2026-11-30 -->

Hand-built units in which the fiber comes to hold a value that no step of the function makes, and the verdicts each one draws.

[The verifier's checks](verifier.md) states the rules, and its module holds
`verify` and the helpers that build each unit below.

In `claimed`, the callee's claim that its result is fresh makes the fiber hold
`r`, and without the claim the release of `r` is not the fiber's:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:judges judges :alone alone :step step :release release :ret ret}
    ((import "./verifier.md")))

  ; k in 0 is called at 1 into r in 1; k released at 2; r used at 3 and released at 4.
  (def claimed-unit
    (alone [(step :make-closure 0 :closure-id 1 :captures []) (step :call 1 :func 0 :args [])
            (release 0) (step :length 2 :src 1) (release 1)]
           (ret 2)))
  (def claimed (fence 'claimed :doc "A callee claimed fresh gives the fiber its result."
    :facts [[{}] [{:foreign [[1 4]]}]]
    :check (fn [[with without]]
             (and ((judges claimed-unit {:fresh [[:closure 1]]}) with)
                  ((judges claimed-unit {}) without)))))

  {:fences [claimed]})
```
