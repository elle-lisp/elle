# Values the fiber comes to hold, in the verifier

<!-- audited: 2026-11-30 -->

Hand-built units in which the fiber comes to hold a value that no step of the function makes, and the verdicts each one draws.

[The verifier's checks](verifier.md) states the rules, and its module holds
`verify` and the helpers that build each unit below. [The region IR](ir.md)
says where a step writes a value it takes out.

In `claimed`, the callee's claim that its result is fresh makes the fiber hold
`r`, and without the claim the release of `r` is not the fiber's. `fiber/new`
declares no signature, so each unit below that resumes a fiber value gets it
from a callee claimed fresh.

In `cell`, the overwrite at step 3 takes `x` out of the cell `c` into `o`. `o`
has no use, so it is released at once, beside `c`.

In `taken`, nothing reads the payload of `f` after the resume at step 4, so `r`
takes it out, and the fiber releases `r` after its use. The resume also takes
the old payload out into `o`, which is released at once. In `kept`, no release
names `o`, so the release the spec places after the resume is missing.

In `replaced`, the call of `fiber/status` at step 7 uses `f`, so `r` borrows
the payload the resume at step 4 leaves, and has no release. That resume takes
the payload before it out into `o1`, which is released at once. The resume at
step 8 takes `r` out into `o2`, and ends the hold of `f` on `r`. So `f` and the
new payload `s` are released at once, and `o2` after the use of `r`. Under the
Payload rule alone, `f` and `s` wait for `r`:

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
