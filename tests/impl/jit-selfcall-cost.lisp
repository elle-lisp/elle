(elle/epoch 22)
; audited: 2026-12-24
; A direct self-call costs well under the same call through the dispatch helper.
; docs/impl/jit-selfcall.md
; docs/testing.md
;
; `count-down` calls itself 2000 deep with an integer argument, so each level
; is a direct self-call. `twin` has the same body, and `dispatched` is `twin`
; under a squelch. A squelched closure takes no direct call, so each of its
; levels goes through `elle_jit_call`. Both are timed on the thread's CPU clock.
;
; The trap: a self tail loop is no control. It compiles to a jump, and the cost
; of a call over that of a jump follows the CPU, from 5 times to 15.
;
; `twin` is a function of its own, because a use of `count-down` as a value
; puts its self-calls on the dispatch helper too.
;
; The counter-factual: every self-call through `elle_jit_call`. The squelch
; check is then all that parts the two, and the ratio reads 1.2.

(def r ((import "std/ratchet")))

(def depth 2000)
(def rounds 50)
(def samples 9)

(defn count-down [n]
  (if (= n 0)
    0
    (+ 1 (count-down (- n 1)))))

(defn twin [n]
  (if (= n 0)
    0
    (+ 1 (twin (- n 1)))))

(def dispatched (squelch :yield twin))

(assert (= (count-down depth) depth) "the recursion counts every level")
(assert (= (dispatched depth) depth) "the squelched twin counts every level")

(defn direct []
  (repeat rounds (count-down depth)))
(defn helped []
  (repeat rounds (dispatched depth)))

; Warm up both, so neither measurement pays a first compile.
(direct)
(helped)

(def [control subject] (r:best-of samples helped direct))

(defn us [seconds]
  (round (* seconds 1000000.0)))

(println "jit-selfcall-cost: the fastest of " samples ": dispatched "
         (us control) " us, direct " (us subject) " us")

(assert (< (* 1.5 subject) control)
        (concat "a dispatched self-call must cost 1.5 times a direct one; "
                "the direct calls took " (string (us subject))
                " us against the dispatched " (string (us control)) " us"))
