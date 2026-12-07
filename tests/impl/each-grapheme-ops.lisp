(elle/epoch 22)
; audited: 2026-12-06
;; each reads a string or an @string with %grapheme-at and %grapheme-end, never through the validating wrappers.
;; docs/loops.md
;; docs/intrinsics.md
;;
;; The template's string arms narrow the sequence to one kind each, and keep the
;; byte offset in a local that only ever holds an integer, so both ops prove at
;; every step. The counter-factual: an offset shared with the list cursor reads
;; unknown, no site proves, and the walk calls string/grapheme-at and
;; string/grapheme-end, which check both operands on every step.

(defn fhir [src]
  "The FHIR the compiler makes of SRC."
  (get (compile/dumps src "<each>") :fhir))

(def walker "(defn walk [s] (def seen @[]) (each g in s (push seen g)) seen)")

(defn reads-by-op [shape what]
  "Assert that the FHIR SHAPE reads each grapheme by the two ops, for WHAT."
  (assert (string/contains? shape "(%grapheme-at#")
          (string what ": the read is %grapheme-at"))
  (assert (string/contains? shape "(%grapheme-end#")
          (string what ": the advance is %grapheme-end"))
  (assert (not (string/contains? shape "string/grapheme-at"))
          (string what ": no read calls string/grapheme-at"))
  (assert (not (string/contains? shape "string/grapheme-end"))
          (string what ": no advance calls string/grapheme-end")))

(reads-by-op (fhir walker) "a sequence of no known type")
(reads-by-op (fhir (string walker "\n(walk \"ab\")")) "a string")
(reads-by-op (fhir (string walker "\n(walk @\"ab\")")) "an @string")
