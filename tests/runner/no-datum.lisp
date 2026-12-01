(elle/epoch 22)
;; audited: 2026-12-01
;; A file whose form has no datum, a struct template that splices, runs and passes like any other file.
;; tests/runner/overview.md
;; docs/test-corpus.md
;;
;; The counter-factual: the runner read every file with read-all, which
;; refuses a struct literal of three forms. So the file was one file-level
;; failure, though elle compiles and runs it.

(include-file "lib/harness.lisp")

; Each fixture holds the template in source text, so that this file stays
; readable as data.
(def check
  "(assert (= spliced '(struct :k 1 :b 1)) \"a splice into a struct template\")")

(with-temp-dir dir
  (defn passes [name src what]
    "Run the fixture NAME holding SRC into a store of its own, and require that
     the run ends with every result a pass."
    (let [db (path/join dir (string name ".db"))
          r (elle-test db [(write-fixture dir name src)])]
      (assert (= r:exit 0) (string what ": the run must pass; stderr: " r:err))
      (every-row db "status = 'pass'" what)))

  (eprintln "scenario: a file of several forms, one with no datum")
  (passes "several.lisp"
          (string "(def kvs [:k 1])\n(def spliced `{,...kvs :b 1})\n" check "\n")
          "several forms")

  (eprintln "scenario: a file of one form with no datum")
  (passes "one.lisp"
          (string "(let [kvs [:k 1]\n      spliced `{,...kvs :b 1}]\n  " check
                  ")\n") "one form")

  (eprintln "all no-datum scenarios passed"))
