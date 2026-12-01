(elle/epoch 20)
## audited: 2026-12-01
## `elle test --promote` writes an ad-hoc form into the corpus at the runner's epoch, and refuses a durable form.
## tests/runner/overview.md
## docs/test-corpus.md

(include-file "lib/harness.lisp")

(with-temp-dir dir
  # A fresh session DB of its own for one scenario.
  (defn run-test [name extra]
    (elle-test (path/join dir (string "rt-" name ".db")) extra))

  # Promotion writes <corpus>/<name>.lisp under a root the caller names. The
  # promote step reuses the same session DB, so the ad-hoc form is still there
  # to render.
  (eprintln "scenario: ad-hoc -> promote round-trip")
  (let [root (path/join dir "rt-corpus")
        r (run-test "promote" @["-e" "(assert (= 2 2) \"promote me\")"])
        ids (rows r:db
                  "SELECT hash AS hash FROM form WHERE origin = ':adhoc' LIMIT 1")]
    (assert (> (length ids) 0) "promote: need an ad-hoc form to promote")
    (let [id (get (get ids 0) :hash)
          out (path/join root "rt_promoted.lisp")
          pr (elle-test r:db @["--corpus" root "--promote" id "rt_promoted"])]
      (assert (= pr:exit 0)
              (string "promote: exit " pr:exit " — stderr: " pr:err))
      (assert (file-exists? out)
              (string "promote: expected " out " to be written"))
      # The runner read the form at its own epoch, and the file says so. The
      # counter-factual wrote (elle/epoch 10) over every form.
      (let [head (string "(elle/epoch " (elle/epoch) ")\n")]
        (assert (string/starts-with? (slurp out) head)
                (string "promote: the file declares another epoch: " (slurp out))))))

  # A durable form already has its file, at that file's epoch, so promoting
  # one is refused and writes nothing. The counter-factual wrote the form
  # under (elle/epoch 10) and exited 0.
  (eprintln "scenario: a durable form is not promoted")
  (let [root (path/join dir "rt-corpus-durable")
        r (run-test "durable" @[(fixture "pass.lisp")])
        ids (rows r:db
                  (string "SELECT hash AS hash FROM form "
                          "WHERE origin != ':adhoc' AND form_index >= 0 LIMIT 1"))]
    (assert (> (length ids) 0) "durable: need a durable form to promote")
    (let [id (get (get ids 0) :hash)
          pr (elle-test r:db @["--corpus" root "--promote" id "rt_durable"])]
      (assert (not (= pr:exit 0)) "durable: promoting a durable form exited 0")
      (assert (not (file-exists? (path/join root "rt_durable.lisp")))
              "durable: promoting a durable form wrote a file")))

  (eprintln "all promote scenarios passed"))
