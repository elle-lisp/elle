(elle/epoch 22)
; audited: 2026-12-27
; A restart of each arithmetic wrapper's raise answers the call, and the program runs on with that value.
; docs/signals/primitives.md
;
; The counter-factual: the wrapper ran on past its guard after the restart, so
; a silent op read the operand the guard refused. The call then answered 0 or
; nil, and the restart value was lost.

(defn restarted [thunk value]
  "What THUNK answers when its first raise is restarted with VALUE."
  (let [f (fiber/new thunk |:error|)]
    (fiber/resume f)
    (assert (= (fiber/status f) :paused) "the call raises")
    (let [answer (fiber/resume f value)]
      (assert (= (fiber/status f) :dead) "one restart is enough")
      answer)))

(def text "a string long enough for the heap")
(def zero (first [0]))

(each [name thunk] in [["+" (fn [] (+ text 1))]
                       ["+, second operand" (fn [] (+ 1 text))]
                       ["+, three operands" (fn [] (+ 1 text 3))]
                       ["+, first of three" (fn [] (+ text 2 3))]
                       ["-" (fn [] (- text 1))]
                       ["-, one operand" (fn [] (- text))]
                       ["-, three operands" (fn [] (- 9 text 1))]
                       ["*" (fn [] (* text 2))]
                       ["*, three operands" (fn [] (* 2 text 2))]
                       ["/" (fn [] (/ text 2))]
                       ["/, one operand" (fn [] (/ text))]
                       ["/, by zero" (fn [] (/ 10 zero))]
                       ["/, one over zero" (fn [] (/ zero))]
                       ["rem" (fn [] (rem text 2))]
                       ["rem, by zero" (fn [] (rem 10 zero))]
                       ["mod" (fn [] (mod text 2))]
                       ["mod, by zero" (fn [] (mod 10 zero))]
                       ["min" (fn [] (min text 1))]
                       ["min, second operand" (fn [] (min 1 text))]
                       ["max" (fn [] (max text 1))]
                       ["max, second operand" (fn [] (max 1 text))]
                       ["inc" (fn [] (inc text))] ["dec" (fn [] (dec text))]
                       ["<" (fn [] (< text 1))]]
  (assert (= 41 (restarted thunk 41)) (string name " answers the restart value"))
  (assert (= :other (restarted thunk :other))
          (string name " answers a restart value of any type")))

; A wrapper over the restart's answer checks it as it checks any operand.
(assert (= 42 (restarted (fn [] (+ 1 (+ text 1))) 41)))
(let [f (fiber/new (fn [] (+ 1 (+ text 1))) |:error|)]
  (fiber/resume f)
  (assert (= :type-error (get (fiber/resume f :other) :error))
          "the outer + refuses the keyword the restart supplied"))

(println "raise-falls-through: all tests passed")
