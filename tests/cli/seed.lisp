(elle/epoch 22)
;; audited: 2026-12-12
;; `elle --seed=N` names the seed `(vm/config :seed)` reads, and the seed check:run starts its random cases from.
;; tests/cli/overview.md
;; docs/config.md

(include-file "../runner/lib/harness.lisp")

; The counter-factual: a seed read from a variable or from the program's own
; argv. A `--seed=5` after the program then reached the VM, and the program
; lost an argument it was given. So one scenario puts the flag after the
; program, and requires the VM to see no seed.

(defn printed [args]
  "What elle printed to stdout when run with ARGS, which must exit 0."
  (let [r (elle-run args)]
    (assert (= r:exit 0) (string "elle " args " failed: " r:err))
    (string/trim r:out)))

(with-temp-dir dir
  (def prints-seed (write-fixture dir "seed.lisp" "(print (vm/config :seed))\n"))
  (def prints-first
    (write-fixture dir "first.lisp"
                   (string "(def check ((import \"std/check\")))\n"
                           "(def g (check:int 0 1000))\n"
                           "(defn first-random [& seed]\n"
                           "  (get (check:run g zero? :depth 0 :shrinks 0 ...seed)\n"
                           "       :original))\n"
                           "(print [(first-random) (first-random :seed 5)])\n")))

  (eprintln "scenario: --seed=N sets the seed the VM reads")
  (assert (= "5" (printed ["--seed=5" prints-seed])) "the flag's seed")
  (assert (= "-4" (printed ["--seed=-4" prints-seed])) "a negative seed")

  (eprintln "scenario: no flag reads nil")
  (assert (= "nil" (printed [prints-seed])) "no flag, no seed")

  (eprintln "scenario: a --seed after the program is the program's")
  (assert (= "nil" (printed [prints-seed "--seed=5"]))
          "the program's argument does not reach the VM")

  (eprintln "scenario: a seed that is no integer is refused")
  (let [r (elle-run ["--seed=x" prints-seed])]
    (assert (not (= r:exit 0)) "elle refuses --seed=x")
    (assert (string/contains? r:err "--seed")
            (string "the refusal names the flag: " r:err)))

  (eprintln "scenario: check:run's random cases start from the flag's seed")
  (let [flagged (printed ["--seed=5" prints-first])
        plain (printed [prints-first])
        [default five] (read flagged)
        [zero _] (read plain)]
    (assert (= five default) "with the flag, the default seed is the flag's")
    (assert (not (= zero default)) "and without it, the default is another seed"))

  (eprintln "scenario: --help lists --seed")
  (assert (string/contains? (printed ["--help"]) "--seed=N")
          "the usage names it")

  (eprintln "all seed scenarios passed"))
