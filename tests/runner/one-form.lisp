(elle/epoch 22)
;; audited: 2026-12-24
;; A file of one form that imports, evals or yields passes on every row, as the same form does in a file of two.
;; tests/runner/overview.md
;; docs/test-runner.md
;;
;; The counter-factual: every file of one form ran as a thunk under
;; compile/run-on, in a worker that held the primitives alone. An import or an
;; eval met names nobody had defined, so it failed. A form that yields was
;; refused by the JIT, so its row read `skip`, and the run still gated green.
;; So each scenario reads the status of every row, and not the exit alone.

(include-file "lib/harness.lisp")

(with-temp-dir dir
  ; A module that names a standard library function, which a worker with no
  ; standard library cannot compile.
  (def module
    (write-fixture dir "adder.lisp"
                   "(elle/epoch 22)\n(fn [] (map (fn [x] (+ x 1)) [1]))\n"))
  (def importing
    (string "(assert (= ((import \"" module "\")) [2]) \"the import answers\")"))

  (defn file-run [name form]
    "Run FORM as the one form of NAME.lisp, in a store of its own."
    (elle-test (path/join dir (string name ".db"))
               [(write-fixture dir (string name ".lisp")
                               (string "(elle/epoch 22)\n" form "\n"))]))

  (defn tiers-of [r]
    "The tiers of the rows the run R recorded."
    (row-tiers (rows r:db
                     (string "SELECT tier FROM result WHERE run_id = "
                             latest-run))))

  (defn reasons [r]
    "Each row of the run R that did not pass, for a message."
    (rows r:db
          (string "SELECT tier, status, reason FROM result WHERE status <> "
                  "'pass' AND run_id = " latest-run)))

  (defn passes-as-script [what r]
    "Require the run R to hold one passing row for each JIT policy."
    (assert (= r:exit 0)
            (string what ": the run gates green, got " (reasons r) r:err))
    (assert (= (tiers-of r) (tier-list script-tiers))
            (string what ": one row per JIT policy, got " (tiers-of r)))
    (every-row r:db "status = 'pass'" (string what ": " (reasons r))))

  (eprintln "scenario: one form imports a module that names the standard library")
  (passes-as-script "a file that imports" (file-run "imports" importing))

  (eprintln "scenario: the same form as a snippet")
  (passes-as-script "a snippet that imports"
                    (elle-test (path/join dir "snippet.db") ["-e" importing]))

  (eprintln "scenario: one form checks a property with std/check")
  (passes-as-script "a file that checks a property"
                    (file-run "checks"
                              (string "(let [check ((import \"std/check\"))]\n"
                                      "  (assert (check:assert (check:int 0 9) int?) "
                                      "\"each value is an integer\"))")))

  (eprintln "scenario: one form that yields runs on the JIT too")
  (passes-as-script "a file that yields"
                    (file-run "yields"
                              "(assert (= :ok (begin (ev/sleep 0) :ok)) \"the sleep ends\")"))

  ; The compiler finds no bit but `error` in this form, so it still runs as a
  ; thunk on each tier. A tier that cannot host an eval skips it.
  (eprintln "scenario: one form evals a name of the standard library")
  (let [r (file-run "evals"
                    "(assert (= 3 (eval '(+ 1 2))) \"the eval answers\")")]
    (assert (= r:exit 0)
            (string "a file that evals gates green, got " (reasons r) r:err))
    (assert (= (tiers-of r) (tier-list form-tiers))
            (string "a silent form has one row per tier, got " (tiers-of r)))
    (one-row r:db "tier = 'vm' AND status = 'pass'"
             (string "the vm row passes: " (reasons r))))

  ; A script that fails must still say so, on each row.
  (eprintln "scenario: one form that yields and then fails")
  (let [r (file-run "fails"
                    "(assert (= :no (begin (ev/sleep 0) :ok)) \"wrong\")")]
    (assert (not (= r:exit 0)) "a failing form gates the run")
    (assert (= (tiers-of r) (tier-list script-tiers))
            (string "one row per JIT policy, got " (tiers-of r)))
    (every-row r:db "status = 'fail' AND signal = ':failed-assertion'"
               "every row is the failed assertion"))

  (eprintln "all one-form scenarios passed"))
