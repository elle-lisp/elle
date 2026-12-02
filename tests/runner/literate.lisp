(elle/epoch 20)
## audited: 2026-12-01
## elle test runs a .md path as elle does: the code in its lisp fences, never its prose.
## tests/runner/overview.md
## docs/test-runner.md
##
## The counter-factual: the runner read a document as Lisp source, so its prose
## raised a reader error. A document `elle FILE.md` runs cleanly was one
## file-level fail under `elle test`. The failing document shows that the fence
## runs: a runner that read no code at all would pass it.

(include-file "lib/harness.lisp")

(def prose "# A document\n\nProse is not code: a colon, then a word.\n\n")

(with-temp-dir dir
  (def passes
    (write-fixture dir "passes.md"
                   (string prose
                           "```lisp\n(assert (= 3 (+ 1 2)) \"the fence runs\")\n```\n")))
  (def fails
    (write-fixture dir "fails.md"
                   (string prose
                           "```lisp\n(assert (= 4 (+ 1 2)) \"a false fence\")\n```\n")))

  (defn statuses [db]
    "The status of every result of the latest run in DB, by file."
    (rows db
          (string "SELECT f.file AS file, r.status AS status, r.reason AS reason "
                  "FROM result r JOIN form f ON f.hash = r.form_hash "
                  "WHERE r.run_id = " latest-run)))

  (eprintln "scenario: a document whose fence holds passes")
  (let [db (path/join dir "passes.db")
        r (elle-test db [passes])
        res (statuses db)]
    (assert (= r:exit 0) (string "the document passes; stderr: " r:err))
    (assert (and (not (empty? res)) (all? (fn [row] (= row:status "pass")) res))
            (string "every result passes, got " res)))

  (eprintln "scenario: a document whose fence fails fails on that fence")
  (let [db (path/join dir "fails.db")
        r (elle-test db [fails])
        res (statuses db)]
    (assert (not (= r:exit 0)) "a failing fence gates the run")
    (assert (any? (fn [row]
                    (and (= row:status "fail")
                         (string/contains? row:reason "a false fence"))) res)
            (string "the fence's own assertion fails, got " res)))

  (eprintln "all literate scenarios passed"))
