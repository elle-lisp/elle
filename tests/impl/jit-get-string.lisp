(elle/epoch 22)
; audited: 2026-12-24
; Compiled code reads a string by %get as the interpreter does.
; docs/intrinsics.md
; docs/impl/jit.md
;
; `compile/run-on :jit` compiles the closure whatever the JIT policy. The trap:
; a helper with no string arm panics in compiled code alone, and that aborts
; the process where no `protect` can catch it.

(def _jit-available
  (let [[ok? v] (protect (compile/run-on :jit (fn [] 0)))]
    (if (and (not ok?) (= (get v :error) :tier-rejected))
      (error (struct :error :gated :reason "JIT tier not compiled in"))
      true)))

(assert (= (compile/run-on :jit (fn [] (%get "abc" 1))) "b") "a short string")
(assert (= (compile/run-on :jit (fn [] (%get "a string past eight bytes" 2)))
           "s") "a long string")
(assert (= (compile/run-on :jit (fn [] (%get "a👨‍👩‍👧‍👦b" 1)))
           "👨‍👩‍👧‍👦") "a grapheme past eight bytes")
(assert (nil? (compile/run-on :jit (fn [] (%get "abc" 3)))) "past the end")

(println "jit-get-string: ok")
