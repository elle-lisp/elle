(elle/epoch 22)
; audited: 2026-12-30
; syntax/->string answers a node as text that reads back as the same data, strings quoted.
; docs/macros/syntax.md

(defn first-form [source]
  (first (compile/read-forms source "<test>")))

(defn reads-back [source]
  "Require that the text of SOURCE's one form reads as the same data."
  (let [text (syntax/->string (first-form source))]
    (assert (= (read text) (read source)) (string source " came back as " text))))

; The counter-factual: `string` over the data drops the quotes, so "a b" came
; back as the two symbols a and b.
(each source in ["(f \"a b\" \"\" \"q\\\"\\n\\\\\")"
                 "[1 -2 2.0 1e30 nil true :k]" "{:a \"x\" :b [1]}" "|1 2|"
                 "b[1 2]" "()" "'(a `(b ,c))" "(let [@x 1] x)"]
  (reads-back source))
(assert (= (type-of (read (syntax/->string (first-form "@\"s t\"")))) :@string)
        "a mutable string stays mutable")
(assert (= (syntax/->string (first-form "(f  1\n   2) ; a note")) "(f 1 2)")
        "the text holds no layout and no comment")
(assert (= (syntax/->string (first-form "(f ...xs)")) "(f (splice xs))")
        "a splice takes the spelling every epoch reads")

(assert (= (get (get (protect (syntax/->string 5)) 1) :error) :type-error)
        "a plain value is no syntax object, so it has no text")
