(elle/epoch 22)
;; audited: 2026-12-13
;; `elle test` keeps each case std/check reports, hands it back to the file's next run, and lets it go once the file passes.
;; tests/runner/overview.md
;; docs/test-cases.md
;;
;; The counter-factual: a store that let a case go when its replay passed,
;; whatever else the file did. A file that fails before the property runs
;; would then lose the case it never replayed. So one scenario fixes the
;; property and fails the file after it, and requires the case to stay.

(include-file "lib/harness.lisp")

; The property fails above 500. At seed 0 its one random case passes; at seed
; 3 it fails and shrinks to 501. Each version keeps `small?` at line 2,
; column 1, so every version has the property's key.
(defn version [bound tail]
  (string "(def check ((import \"std/check\")))\n" "(defn small? [n] (<= n "
          bound "))\n"
          "(check:assert (check:int 0 1000) small? :depth 0 :trials 1)\n" tail))

(with-temp-dir dir
  (def db (path/join dir "cases.db"))
  (def file (path/join dir "small.lisp"))
  (defn write-version [bound tail]
    (file/write file (version bound tail)))
  (defn live []
    "The live rows, as [origin choices] pairs."
    (map (fn [row] [row:origin row:choices])
         (rows db
               "SELECT origin, choices FROM check_case WHERE retired_run IS NULL")))
  (defn run [extra]
    (elle-test db [...extra file]))

  (write-version "500" "")

  (eprintln "scenario: a run from seed 0 passes, and keeps nothing")
  (assert (= 0 (get (run []) :exit)) "the property passes at seed 0")
  (assert (empty? (live)) "no case")

  (eprintln "scenario: a failure from the flag's seed is kept once")
  (assert (= 1 (get (run ["--seed=3"]) :exit)) "the property fails at seed 3")
  (let [cases (live)]
    (assert (= 1 (length cases)) (string "one row for both tiers: " cases))
    (assert (string/ends-with? (get (first cases) 0) "small.lisp:2:1")
            (string "the key names the property: " cases))
    (assert (= "[501]" (get (first cases) 1)) "and the shrunk choices"))

  (eprintln "scenario: the next run hands the case back, and fails on it")
  (let [before (live)]
    (assert (= 1 (get (run []) :exit)) "a run with no seed replays the case")
    (assert (= before (live)) "and keeps it, as one row")
    (assert (= 1
               (scalar db
                       (string "SELECT count(*) AS c FROM check_case "
                               "WHERE seen_run = " latest-run)))
            "the run saw the case again"))

  (eprintln "scenario: an --isolate child is handed the case too")
  (assert (= 1 (get (run ["--isolate" ""]) :exit)) "the child replays the case")

  (eprintln "scenario: a file that fails keeps its cases")
  (write-version "9999" "(assert false \"the file fails after the property\")\n")
  (assert (= 1 (get (run []) :exit)) "the file fails")
  (assert (= 1 (length (live))) "the case stays")

  (eprintln "scenario: a file that passes lets the case go")
  (write-version "9999" "")
  (assert (= 0 (get (run []) :exit)) "the fixed property passes its stored case")
  (assert (empty? (live)) "the case is gone")
  (assert (= 1
             (scalar db
                     (string "SELECT count(*) AS c FROM check_case "
                             "WHERE retired_run = " latest-run)))
          "and names the run that let it go")

  (eprintln "all cases scenarios passed"))
