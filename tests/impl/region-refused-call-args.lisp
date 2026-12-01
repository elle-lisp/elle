(elle/epoch 20)
# audited: 2026-12-01
# A call refused while it binds its arguments leaves no argument's region behind, in tail position or not.
# docs/impl/region/handoff.md
#
# A call moves each argument whose last use it is into the callee, and the
# callee's environment takes it over. An unknown &named key refuses the call
# while the environment is built, so the callee never takes the argument, and
# the caller's own error exit releases it. The counter-factual reads the
# refused move as taken: the caller forgets its reference, nothing else holds
# one, and each refusal leaves its argument's region behind.
#
# This file is the LEAK gauge: arena/count and arena/region-count deltas over
# a fixed window. The control passes a valid key, which the callee takes and
# releases.

(def window 300)

(include-file "gauge/window.lisp")

(defn serve [a &named t]
  [a t])

# The call is not in tail position: the def keeps protect's thunk going.
(defn refused []
  (protect (begin
             (def r (serve (string "a" 1) :bogus 3))
             r)))
(defn refused-tail []
  (protect (serve (string "a" 1) :bogus 3)))
(defn accepted []
  (protect (begin
             (def r (serve (string "a" 1) :t 3))
             r)))

(assert (not (first (refused))) "an unknown key refuses the call")
(assert (not (first (refused-tail))) "and refuses it in tail position")
(assert (= [true ["a1" 3]] (accepted)) "a valid key binds")

(def slack 50)

(each face [["a refused call" refused accepted]
            ["a refused tail call" refused-tail accepted]]
  (let [[label subject control] face
        d (measure-both subject 20 window)
        c (measure-both control 20 window)
        objects (- (get d 0) (get c 0))
        regions (- (get d 1) (get c 1))]
    (println "  " label " " d " control " c)
    (assert (< objects slack)
            (concat label ": objects beyond the control, delta="
                    (number->string objects)))
    (assert (< regions slack)
            (concat label ": regions beyond the control, delta="
                    (number->string regions)))))

(println "region-refused-call-args: ok")
