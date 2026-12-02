(elle/epoch 22)
;; audited: 2026-12-01
;; A script that starts with #! runs, lints, formats and rewrites, and each position names the line the file holds.
;; tests/cli/overview.md
;; docs/syntax.md

(include-file "../runner/lib/harness.lisp")

;; The counter-factual stripped the shebang line before the lexer saw the
;; text, so each position below read one line early, and `elle fmt` and `elle
;; rewrite`, which lex the whole file, refused the `#` of every current-epoch
;; script.

(def shebang "#!/usr/bin/env elle\n")

(defn mentions [stream text what]
  (assert (string/contains? stream text)
          (string what ": no " text " in " stream)))

(defn tagged [path what]
  "Require the file at PATH to hold the shebang line, an epoch tag, then
   `(println 1)`."
  (let [text (file/read path)
        lines (string/split text "\n")]
    (assert (and (= (get lines 0) "#!/usr/bin/env elle")
                 (string/starts-with? (get lines 1) "(elle/epoch ")
                 (= (get lines 2) "(println 1)") (= (length lines) 4))
            (string what " wrote: " text))))

(with-temp-dir dir
  (def undefined
    (write-fixture dir "c.lisp" (string shebang "(defn f []\n  (nope 1))\n")))

  (eprintln "scenario: a compile error names the line of its form")
  (let [r (elle-run [undefined])]
    (mentions r:err (string undefined ":3:4") "the compile error")
    (mentions r:err "3 |   (nope 1))" "the compile error's excerpt"))

  (eprintln "scenario: a lint diagnostic names the line of its form")
  (let [r (elle-run ["lint" undefined])]
    (mentions r:out (string undefined ":3:4 error: undefined-variable")
              "the lint diagnostic"))

  (eprintln "scenario: a runtime error names the line of its form")
  (let [raises (write-fixture dir "r.lisp"
                              (string shebang
                                      "(defn f [x]\n  (error {:error :boom :message \"boom\"}))\n(f 1)\n"))
        r (elle-run [raises])]
    (mentions r:err (string raises ":3:3") "the runtime error"))

  (eprintln "scenario: elle fmt tags a script below its shebang line")
  (let [script (write-fixture dir "f.lisp" (string shebang "(println   1)\n"))
        r (elle-run ["fmt" script])]
    (assert (= r:exit 0) (string "elle fmt refused the script: " r:err))
    (tagged script "elle fmt")
    (let [again (elle-run ["fmt" "--check" script])]
      (assert (= again:exit 0)
              (string "elle fmt --check refused its own output: " again:err
                      again:out))))

  (eprintln "scenario: elle rewrite tags a script below its shebang line")
  (let [script (write-fixture dir "w.lisp" (string shebang "(println 1)\n"))
        r (elle-run ["rewrite" script])]
    (assert (= r:exit 0) (string "elle rewrite refused the script: " r:err))
    (tagged script "elle rewrite")))

(eprintln "all shebang scenarios passed")
