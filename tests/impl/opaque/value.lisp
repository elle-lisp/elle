(elle/epoch 22)
; audited: 2026-12-20
; A value no compile can know, so no graft or fold that reads it decides anything.
; tests/impl/overview.md
;
; `(opaque v)` answers v at run time. Past 100 command-line arguments it
; answers the first of them instead, so no compile can prove what it answers,
; nor its type. A macro, so it adds no closure to the including file's residue.
; It reads the arguments where it is written: bind its value outside any window
; that counts allocations.

(defmacro opaque (v)
  `(if (> (length (sys/argv)) 100) (get (sys/argv) 0) ,v))
