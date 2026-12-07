(elle/epoch 22)
; audited: 2026-12-06
; assert passes a truthy value, and raises :failed-assertion with its message on a falsy one.
; docs/test-runner.md

(assert true "assert true")
(assert 1 "assert truthy int")
(assert "x" "assert truthy string")
(def [ok err] (protect (assert false "boom")))
(assert (not ok) "assert false signals")
(assert (= err:error :failed-assertion) "assert error type")
(assert (= err:message "boom") "assert error message")
(def [ok err] (protect (assert nil)))
(assert (not ok) "assert nil signals")
(assert (= err:error :failed-assertion) "assert nil error type")
