(elle/epoch 20)
## audited: 2026-11-30
## Under `elle-rig test --charge`, a file whose second run leaves nothing live reads 0 objects.
## tests/runner/overview.md
## docs/test-gauges.md

(include-file "lib/harness.lisp")

(with-temp-dir dir
  # The counter-factual: a window that read every gauge into a table at each
  # end charged every file the tables' entries, one object more per gauge, so
  # each gauge added to the list raised every charge in the ledger. The rig
  # gives the run a build, and the working directory holds no ledger, so the
  # reading lands unjudged.
  (eprintln "scenario: the charge of a run that leaves nothing live reads 0")
  (let [home (path/join dir "charge")]
    (file/mkdir-all home)
    (write-fixture home "quiet.lisp" "(assert true \"leaves nothing live\")\n")
    (let [r (rig-test (path/join home "s.db") ["--charge" "quiet.lisp"]
                      :cwd home)
          objects (scalar r:db
                          (string "SELECT value AS c FROM measurement "
                                  "WHERE axis = 'objects' AND run_id = "
                                  latest-run))]
      (assert (= r:exit 0) (string "the charge runs: " r:err))
      (assert (and (not (nil? objects)) (= (integer objects) 0))
              (string "the window charges nothing of its own, got " objects))))

  (eprintln "all charge scenarios passed"))
