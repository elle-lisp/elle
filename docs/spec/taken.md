# Values the fiber comes to hold, in the verifier

<!-- audited: 2026-12-02 -->

Hand-built units in which the fiber comes to hold a value that no step of the function makes, and the verdicts each one draws.

[The verifier's checks](verifier.md) states the rules, and its module holds
`verify`. [The points](points.md) holds the helpers that build each unit below,
and [the region IR](ir.md) says where a step writes a value it takes out. A
Move gives each value taken out to the fiber ([moves](moves.md)). Under
`:units`, the module also answers each unit by its name, and
[leek-accepted](../../tests/lang/leek-accepted.lisp) runs it under
[leek](../../src/leek/overview.md), where no unit draws a verdict.

In `claimed`, the claims cover the closure that `k` holds, and their claim that
its result is fresh makes the fiber hold `r`. Where the claims cover the
closure and do not claim its result fresh, the release of `r` is not the
fiber's. Where they do not cover the closure, the call is refused, so `r` has
no owner and its release is foreign. The unit holds function 1, which returns
a value it makes.

Each unit below that resumes a fiber value gets it from function 1, claimed
fresh. Function 1 makes a closure over function 2, moves it into the fiber value
`fiber/new` makes, and returns that value. Function 2 emits a value it makes.
After each resume, it releases the value the resume hands it, then makes a
value and emits it the first time, and returns it the second.

In `cell`, the overwrite at step 4 takes `x` out of the cell `c` into `o`. `o`
has no use, so it is released after the Moves of the overwrite, beside `c`.

In `taken`, nothing reads the payload of `f` after the resume at step 4, so `r`
takes it out, and the fiber releases `r` after its use. The resume also takes
the old payload out into `o`, which is released at once. In `kept`, no release
names `o`, so the release the spec places after the resume is missing. Leek
gives `kept` no verdict, because a fiber value holds nil before its first
resume, so `o` holds no value of the heap.

In `replaced`, the call of `fiber/status` at step 8 uses `f`, so `r` borrows
the payload the resume at step 4 leaves, and has no release. That resume takes
the payload before it out into `o1`, which is released at once. The resume at
step 9 takes `r` out into `o2`, and ends the hold of `f` on `r`. So `f` and the
new payload `s` are released at once, and `o2` after the use of `r`. Under the
Payload rule alone, `f` and `s` wait for `r`:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:native native} ((import "./form.md")))
  (def {:alone alone :step step :release release :move move :ret ret :made made}
    ((import "./points.md")))
  (def {:judges judges} ((import "./verifier.md")))

  ; k in 0 is called at 1 into r in 1; k released at 2; r used at 3 and released at 4.
  (def claimed-unit
    (alone [(step :make-closure 0 :closure-id 1 :captures []) (step :call 1 :func 0 :args [])
            (release 0) (step :length 2 :src 1) (release 1)]
           (ret 2)))
  (def claimed (fence 'claimed :doc "A callee claimed fresh gives the fiber its result."
    :facts [[{}] [{:foreign [[1 4]]}] [{:refused [[:call 1]] :foreign [[1 4]]}]]
    :check (fn [[with without uncovered]]
             (and ((judges claimed-unit {:fresh [[:closure 1]] :claimed [[:closure 1]]}) with)
                  ((judges claimed-unit {:claimed [[:closure 1]]}) without)
                  ((judges claimed-unit {}) uncovered)))))

  ; x in 0 is the cell c's value at 1, moved at 2; y in 2 overwrites it at 4, which takes x out
  ; into o in 3; y and o moved at 5 and 6; o released at 7, c at 8.
  (def cell (fence 'cell :doc "A cell's old value lies in the overwrite's out register."
    :facts [{}]
    :check (judges (alone [(made 0) (step :make-capture-cell 1 :value 0) (move 0 :into 1) (made 2)
                           {:kind :store-capture-cell :cell 1 :value 2 :out 3} (move 2 :into 1)
                           (move 3) (release 3) (release 1) (step :const 4 :value nil)]
                          (ret 4))
                   {})))

  (def resume-fn (get (native "fiber/resume") :fn))
  (def fresh {:fresh [[:closure 1]] :claimed [[:closure 1]]})
  ; k in 0 is called at 1 into the fiber value f in 1, claimed fresh; k released at 2;
  ; fiber/resume in 2 at 3.
  (def opening [(step :make-closure 0 :closure-id 1 :captures []) (step :call 1 :func 0 :args [])
                (release 0) (step :value-const 2 :value resume-fn)])

  ; f resumed at 4 into r in 3, its old payload into o in 4, both moved at 5 and 6; f released
  ; at 7, o at 8; r used at 9 and released at 10.
  (def taken (fence 'taken :doc "A payload nothing reads again is the fiber's, and so is the old one."
    :facts [{}]
    :check (judges (alone [...opening (step :call 3 :func 2 :args [1] :out 4) (move 3) (move 4)
                           (release 1) (release 4) (step :length 5 :src 3) (release 3)]
                          (ret 5))
                   fresh)))

  ; taken, with no release of o.
  (def kept (fence 'kept :doc "An old payload no release names is late."
    :facts [{:late [[4 4 5]]}]
    :check (judges (alone [...opening (step :call 3 :func 2 :args [1] :out 4) (move 3) (move 4)
                           (release 1) (step :length 5 :src 3) (release 3)]
                          (ret 5))
                   fresh)))

  ; f resumed at 4 into r in 3, o1 in 4 moved at 5 and released at 6; fiber/status in 5 called on
  ; f at 8; f resumed at 9 into s in 7, o2 in 8, both moved at 10 and 11; f released at 12, s at
  ; 13; r used at 14, o2 released at 15.
  (def replaced (fence 'replaced :doc "A resume ends the fiber value's hold on the payload before it."
    :facts [{}]
    :check (judges (alone [...opening (step :call 3 :func 2 :args [1] :out 4) (move 4) (release 4)
                           (step :value-const 5 :value (get (native "fiber/status") :fn))
                           (step :call 6 :func 5 :args [1]) (step :call 7 :func 2 :args [1] :out 8)
                           (move 7) (move 8) (release 1) (release 7) (step :length 9 :src 3)
                           (release 8)]
                          (ret 9))
                   fresh)))

  {:fences [claimed cell taken kept replaced]})
```
