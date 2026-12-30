(elle/epoch 22)
;; audited: 2026-12-30
;; What reaches the running program: `*arguments*` and `sys/argv`, end to end.
;; tests/cli/overview.md
;; docs/config.md
;; docs/parameters.md
;;
;; Every argument after the source file, or the stdin `-`, belongs to the
;; program, a `--` included, and no separator is needed to say so. `main` is
;; what fills the program's arguments, so these start the binary.

(include-file "../runner/lib/harness.lisp")

(defn answers [r want what]
  "Require that the run R exits 0 with WANT on stdout."
  (assert (= r:exit 0) (string what "; stderr: " r:err))
  (assert (= (string/trim r:out) want)
          (string what ": printed " r:out ", wanted " want)))

(defn prints [args source want what]
  "Run SOURCE on stdin under ARGS, and require exit 0 and WANT on stdout."
  (answers (elle-feed args source) want what))

; A flag named like one of elle's own still belongs to the program once `--`
; has ended elle's flags. The counter-factual: a `main` that scans the whole
; argv for `--help` and `--version` answers these with the banner, and the
; program never runs.
(eprintln "scenario: --help and --version after the separator belong to the program")
(prints ["-" "--" "--help"] "(print (*arguments*))" "(-- --help)"
        "--help after --")
(prints ["-" "--" "--version"] "(print (*arguments*))" "(-- --version)"
        "--version after --")

(eprintln "scenario: --help and --version before the separator are elle's own")
(let [version (elle-run ["--version"])
      help (elle-run ["--help"])]
  (assert (string/starts-with? (string/trim version:out) "Elle v")
          (string "--version before any source is elle's: " version:out))
  (assert (string/contains? help:out "Usage: elle")
          (string "--help before any source is elle's: " help:out)))

; `--` ends elle's flags for every flag, which is the rule `--help` and
; `--version` join rather than a special case written for them.
(eprintln "scenario: an ordinary flag after the separator reaches the program untouched")
(prints ["-" "--" "--trace=call"]
        "(print (*arguments*)) (println \" trace=\" (vm/config :trace))"
        "(-- --trace=call) trace=||"
        "the program gets the flag and tracing stays off")

(eprintln "scenario: *arguments* is empty with no trailing arguments")
(prints ["-"] "(print (*arguments*))" "()" "an empty list, never nil")

(eprintln "scenario: *arguments* holds every trailing argument")
(prints ["-" "foo" "bar"] "(print (*arguments*))" "(foo bar)" "two arguments")

(eprintln "scenario: a flag after the source is a program argument")
(prints ["-" "-v" "foo"] "(print (*arguments*))" "(-v foo)"
        "-v after the source")

(eprintln "scenario: -e takes the arguments after the separator")
(answers (elle-run ["-e" "(print (*arguments*))" "--" "foo" "bar"]) "(foo bar)"
         "an expression's arguments")

(eprintln "scenario: a fiber and a module the program loads read the same list")
(prints ["-" "foo"] "(print (ev/join (ev/spawn (fn [] (*arguments*)))))" "(foo)"
        "a spawned fiber")
(with-temp-dir dir
  (write-fixture dir "mod.lisp" "(fn [] (*arguments*))")
  (let [main (write-fixture dir "main.lisp" "(print ((import \"./mod\")))")]
    (answers (elle-run [main "foo"]) "(foo)" "an imported function")))

; The counter-factual for the second: a primitive left beside the parameter
; keeps the ambient read in the language.
(eprintln "scenario: sys/args is a name of epoch 22 and older")
(prints ["-" "foo"] "(elle/epoch 22)\n(print (sys/args))" "(foo)"
        "a file of epoch 22 reads the same list")
(let [r (elle-feed ["-" "foo"] "(print (sys/args))")]
  (assert (not (= r:exit 0))
          (string "the current epoch has no sys/args: " r:out))
  (assert (string/contains? r:err "sys/args")
          (string "the error names it: " r:err)))

(eprintln "scenario: sys/argv puts the source name first")
(prints ["-" "foo" "bar"] "(print (sys/argv))" "(- foo bar)" "stdin and two")
(prints ["-"] "(print (sys/argv))" "(-)" "the source name alone")
(prints ["-" "-v" "foo"] "(print (sys/argv))" "(- -v foo)" "a flag after it")

(eprintln "all arguments scenarios passed")
