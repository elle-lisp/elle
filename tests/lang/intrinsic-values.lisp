(elle/epoch 22)
; audited: 2026-12-06
; A bare %-op is a native that checks its arguments, and declares :error unless its op is total.
; docs/intrinsics.md
;
; The counter-factual: a native that declared itself silent made every call
; through its value silent, so a misuse inside a function body ended the
; program with a broken proof, where a catchable error was promised.

(defn run-error [f]
  "The :error keyword F raises, or nil when it returns."
  (let [[ok? err] (protect (f))]
    (if ok? nil (get err :error))))

(def len %length)
(def add %add)
(def head %first)
(def pop-text %pop-string)
(def put-in %put)

; ── A misuse inside a function body is catchable ──────────────────────

(assert (= (run-error (fn [] (len 42))) :type-error)
        "a bare %length refuses a number")
(assert (= (run-error (fn [] (add "a" 1))) :type-error)
        "a bare %add refuses a string")
(assert (= (run-error (fn [] (head 7))) :type-error)
        "a bare %first refuses a value that is not a pair")
(assert (= (run-error (fn [] (pop-text [1]))) :type-error)
        "a bare %pop-string refuses an array")
(assert (= (run-error (fn [] (put-in 1 2 3))) :type-error)
        "a bare %put refuses a number")
(assert (= (run-error (fn [] (map len [[1] 2]))) :type-error)
        "a bare op passed to map raises inside it")
(assert (= (len [1 2]) 2) "a bare op reads what its op reads")

; ── What a silent! function may call ──────────────────────────────────

(defn refusal [src]
  "The message of the compile error SRC raises, or the empty string."
  (let [[ok? err] (protect (compile/whole-module src "<values>"))]
    (if ok? "" (get err :message))))

(assert (string/contains? (refusal "(def len %length)\n(defn f [x] (silent!) (len x))\n(f [1])")
                          "body may emit {:error}")
        "a silent! function may not call a bare op that checks")
(assert (= ""
           (refusal "(def same %eq)\n(defn f [a b] (silent!) (same a b))\n(f 1 2)"))
        "a total op's value is silent")
(assert (= "" (refusal "(defn f [s] (silent!) (%grapheme-end s 0))\n(f \"ab\")"))
        "a proven call-position op that lowers to its native is silent")
(assert (= "" (refusal "(defn f [a] (silent!) (%pop a))\n(f @[1])"))
        "a proven %pop is silent")
(assert (= "" (refusal "(defn f [] (silent!) (%length \"abc\"))\n(f)"))
        "a proven call-position op that lowers to an opcode is silent")
