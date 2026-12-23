(elle/epoch 22)
;; audited: 2026-12-12
;; `elle test --seed=N` gives the seed to every file it runs: each worker, each whole-file script and each --isolate child.
;; tests/runner/overview.md
;; docs/test-cli.md
;;
;; The counter-factual: a runner that set the seed on its own VM alone. A
;; worker VM starts from the process's configuration, so it would read the
;; seed, but an --isolate child is a new process and would read none. So one
;; scenario runs the same file as a child.

(include-file "lib/harness.lisp")

(with-temp-dir dir
  (def single
    (write-fixture dir "single.lisp"
                   "(assert (= 5 (vm/config :seed)) \"the worker reads the run's seed\")\n"))
  (def whole
    (write-fixture dir "whole.lisp"
                   (string "(def seed (vm/config :seed))\n"
                           "(assert (= 5 seed) \"the script reads the run's seed\")\n")))
  (def unseeded
    (write-fixture dir "unseeded.lisp"
                   "(assert (nil? (vm/config :seed)) \"no flag, no seed\")\n"))

  (eprintln "scenario: each worker reads the run's seed")
  (let [r (elle-test (path/join dir "workers.db") ["--seed=5" single whole])]
    (assert (= r:exit 0) (string "the seeded run failed: " r:err))
    (every-row r:db "status = 'pass'" "every tier of both files passes"))

  (eprintln "scenario: each --isolate child reads the run's seed")
  (let [r (elle-test (path/join dir "children.db")
                     ["--seed=5" "--isolate" "" single])]
    (assert (= r:exit 0) (string "the seeded child failed: " r:err))
    (one-row r:db "tier = 'process' AND status = 'pass'" "the child passes"))

  (eprintln "scenario: a run with no --seed gives none")
  (let [r (elle-test (path/join dir "plain.db") [unseeded])]
    (assert (= r:exit 0) (string "the plain run failed: " r:err)))
  (let [r (elle-test (path/join dir "plain-child.db") ["--isolate" "" unseeded])]
    (assert (= r:exit 0) (string "the plain child failed: " r:err)))

  (eprintln "all seed scenarios passed"))
