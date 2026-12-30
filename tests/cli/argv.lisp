(elle/epoch 22)
;; audited: 2026-12-30
;; The binary's positional contract: one program, a file or one -e, then that program's argv.
;; tests/cli/overview.md
;; docs/config.md

(include-file "../runner/lib/harness.lisp")

; The counter-factual: the usage line read `elle [file...] [-- args...]`, and a
; caller who believed it, a Makefile passing a glob, got exit 0 with every
; file after the first unrun. The files reached the program through
; `*arguments*`, and nothing advertised that reading.
(eprintln "scenario: the usage line advertises one file")
(let [r (elle-run ["--help"])]
  (assert (= r:exit 0) "--help exits 0")
  (assert (string/contains? r:out "elle [file] [args...]")
          (string "the usage line names one file and the program's args: " r:out))
  (assert (not (string/contains? r:out "[file...]"))
          (string "the usage line advertises several program files: " r:out)))

; A second `.lisp` path is an argument, not a second program: it does not run,
; and the program reads it from `*arguments*`.
(with-temp-dir dir
  (eprintln "scenario: everything after the file is the program's argv")
  (let [main (write-fixture dir "main.lisp" "(print (*arguments*))")
        second (write-fixture dir "second.lisp" "(print \"second ran\")")
        r (elle-run [main second "8080"])]
    (assert (= r:exit 0) (string "the run exits 0; stderr: " r:err))
    (assert (not (string/contains? r:out "second ran"))
            (string "the second file is an argument, so it must not run: " r:out))
    (assert (and (string/contains? r:out second) (string/contains? r:out "8080"))
            (string "the program reads both arguments from *arguments*: " r:out))))

; The counter-factual ran each `-e` as a program of its own, so a `def` in the
; first was unbound in the second, while the WASM backend joined the two texts
; into one program. One `-e` gives every backend the same program.
(eprintln "scenario: a second -e is a usage error that names begin")
(let [r (elle-run ["-e" "(println :first)" "-e" "(println :second)"])]
  (assert (not (= r:exit 0))
          (string "two -e expressions must be refused: " r:out))
  (assert (= r:out "") (string "a refused run runs neither expression: " r:out))
  (assert (string/contains? r:err "begin")
          (string "the refusal names the remedy: " r:err)))

(eprintln "scenario: one -e holding a begin reaches its own def")
(let [r (elle-run ["-e" "(begin (def a 1) (println a))"])]
  (assert (= r:exit 0) (string "the run exits 0; stderr: " r:err))
  (assert (= r:out "1\n") (string "the def reaches the form after it: " r:out)))

(with-temp-dir dir
  (eprintln "scenario: elle test refuses a second -e and opens no store")
  (let [db (path/join dir "t.db")
        r (elle-run ["test" "--db" db "-e" "(+ 1 1)" "-e" "(+ 2 2)"])]
    (assert (= r:exit 2) (string "elle test exits 2 on two -e: " r:err))
    (assert (string/contains? r:err "begin")
            (string "the refusal names the remedy: " r:err))
    (assert (not (file/exists? db)) "a refused run opens no store")))

(eprintln "all argv scenarios passed")
