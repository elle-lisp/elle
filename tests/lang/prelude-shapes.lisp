(elle/epoch 22)
; audited: 2026-12-01
; A prelude macro takes its bindings as an array or a list, and a malformed call fails the compile at the form.
; docs/errors.md
; docs/control.md
;
; The trap: the formatter rewrites a list of bindings written in a file to an
; array, so each list case is source text, read and evaluated here.

; The compile error SRC fails with, or nil when it compiles.
(defn compile-failure [src]
  (let [[ok? err] (protect (compile/whole-module src "<test>"))]
    (if ok? nil err)))

; The message of the compile error SRC fails with, or nil when it compiles.
(defn compile-error [src]
  (let [err (compile-failure src)]
    (if err (get err :message) nil)))

; The value of the one form SRC holds.
(defn run [src]
  (eval (read src)))

;; ── assert ──────────────────────────────────────────────────────────

; The counter-factual: assert read its whole predicate as a datum, which
; refuses a struct literal of three forms, so the program did not compile.
(assert (nil? (compile-error "(def kvs [:k 1])\n(assert (= `{,...kvs :b 1} '(struct :k 1 :b 1)))"))
        "assert takes a predicate that holds a struct literal of three forms")

;; ── let* ────────────────────────────────────────────────────────────

(assert (= (run "(let* [a 1 b (+ a 1)] [a b])") [1 2]) "let* binds in order")
(assert (= (run "(let* (a 1 b (+ a 1)) [a b])") [1 2])
        "let* takes a list of bindings")
(assert (= (run "(let* [] 5)") 5) "let* with no bindings is its body")
(assert (string/contains? (compile-error "(let* [a 1 b] b)") "even number")
        "let* refuses an odd count, as let does")

;; ── try ─────────────────────────────────────────────────────────────

; The counter-factual: try took the last form's second element as the
; binding whatever its head, so a misspelled catch caught.
(let [err (compile-failure "(try (/ 1 0)\n  (rescue e :caught))")]
  (assert (string/starts-with? (get err :message) "macro 'try'")
          "a last form that is no catch clause fails naming try")
  (assert (= [(get err :line) (get err :col)] [2 3])
          "a last form that is no catch clause fails at that form"))
(assert (compile-error "(try 42)") "a try with no catch clause")
(assert (compile-error "(try)") "a try with no forms")

;; ── when-ok ─────────────────────────────────────────────────────────

(assert (= (run "(when-ok (x 1) x)") 1) "when-ok takes a list binding")
(assert (string/contains? (compile-error "(when-ok [x] x)") "macro 'when-ok'")
        "a binding with no expression")
(assert (compile-error "(when-ok [x 1 y] x)") "a binding of three forms")

;; ── ffi/with-stack ──────────────────────────────────────────────────

; Each binding is [name type value] or [name size]. These compile alone, so no
; FFI runs.
(assert (nil? (compile-error "(ffi/with-stack ([p 8] [q :int 1]) [p q])"))
        "ffi/with-stack takes a list of bindings")
(assert (string/contains? (compile-error "(ffi/with-stack [[p]] p)")
                          "macro 'ffi/with-stack'") "a binding with no size")
(assert (compile-error "(ffi/with-stack [[p :int 1 2]] p)")
        "a binding of four forms")
