(elle/epoch 22)
;; audited: 2026-12-30
;; A form's stored text reads back as the form, names it on every path that records it, and is what `--promote` writes.
;; tests/runner/overview.md
;; docs/test-corpus.md
;;
;; The counter-factual: the store held (string form), which drops the quotes
;; of a string. The promoted file then named the variables a and b, and
;; (f "a") had the hash of (f a).

(include-file "lib/harness.lisp")

(with-temp-dir dir
  (defn store [name]
    (path/join dir (string name ".db")))

  (defn hashes [db]
    "The hash of each form DB holds, the row of no file-level failure."
    (map (fn [row] row:hash)
         (rows db "SELECT hash AS hash FROM form WHERE form_index >= 0")))

  (defn only-hash [db what]
    (let [all (hashes db)]
      (assert (= (length all) 1) (string what ": the forms are " all))
      (first all)))

  (defn promote [db id name]
    "Promote ID into a corpus beside DB. Answer the run, and the file as :file."
    (let [corpus (string db ".corpus")]
      (put (elle-test db ["--corpus" corpus "--promote" id name])
           :file (path/join corpus (string name ".lisp")))))

  (defn round-trip [name form]
    "Run FORM as a snippet, promote it, and run the file: one form, one hash."
    (let [db (store name)
          r (elle-test db ["-e" form])]
      (assert (= r:exit 0) (string name ": the snippet passes; " r:err))
      (let [id (only-hash db name)
            p (promote db id name)]
        (assert (= p:exit 0) (string name ": the promotion ends well; " p:err))
        (let [direct (elle-run [p:file])]
          (assert (= direct:exit 0)
                  (string name ": the promoted file runs: " (slurp p:file)
                          direct:err)))
        (let [again (elle-test db [p:file])]
          (assert (= again:exit 0) (string name ": the file passes; " again:err)))
        (assert (= (only-hash db (string name ", after its file ran")) id)
                (string name ": the file is the form the snippet was")))))

  (eprintln "scenario: a promoted form keeps its strings")
  (round-trip "strings" "(assert (= \"a b\" (string \"a\" \" b\")) \"joined\")")

  (eprintln "scenario: a form that runs as a script is named the same way")
  (round-trip "script"
              "(assert (= \"a b\" (begin (ev/sleep 0) \"a b\")) \"the sleep ends\")")

  (eprintln "scenario: a string and a symbol of one spelling are two forms")
  (let [db (store "spelling")]
    (elle-test db ["-e" "(let [a \"a\"] (assert (= a \"a\")))"])
    (elle-test db ["-e" "(let [a \"a\"] (assert (= a a)))"])
    (assert (= (length (hashes db)) 2)
            (string "two forms have two hashes: " (hashes db))))

  (eprintln "scenario: layout and comments name no new form")
  (let [db (store "layout")]
    (elle-test db ["-e" "(assert (= 1 1) \"one\")"])
    (elle-test db ["-e" "(assert (= 1  1) ; a note\n  \"one\")"])
    (only-hash db "two layouts of one form"))

  (eprintln "scenario: an isolated run names the form an in-process run does")
  (let [db (store "isolated")
        file (write-fixture dir "isolated.lisp"
                            "(elle/epoch 22)\n; a note\n(assert (= \"a\" \"a\") \"same\")\n")]
    (elle-test db [file])
    (elle-test db ["--isolate" "" file])
    (only-hash db "two ways to run one file"))

  ; A store an older elle wrote has no reads_back column, and so no mark.
  (eprintln "scenario: a row an older elle wrote is refused, and a rerun marks it")
  (let [db (store "older")
        form "(assert (= 2 2) \"two\")"]
    (elle-test db ["-e" form])
    (let [id (only-hash db "older")
          c (sqlite:open db)]
      (sqlite:exec c "ALTER TABLE form DROP COLUMN reads_back" [])
      (sqlite:close c)
      (let [p (promote db id "older")]
        (assert (= p:exit 1) (string "the promotion is refused, got " p:exit))
        (assert (string/contains? p:err "run the form again")
                (string "the message says what to do: " p:err))
        (assert (not (file-exists? p:file)) "a refusal writes no file"))
      (elle-test db ["-e" form])
      (let [p (promote db id "older")]
        (assert (= p:exit 0) (string "the rerun marked the row; " p:err)))))

  ; Its row holds the error's message where a form's text would stand.
  (eprintln "scenario: a snippet that never compiled is not promoted")
  (let [db (store "broken")]
    (elle-test db ["-e" "(no-such-name 1)"])
    (let [ids (rows db "SELECT hash AS hash FROM form WHERE form_index < 0")
          p (promote db (get (first ids) :hash) "broken")]
      (assert (= p:exit 1) (string "the promotion is refused, got " p:exit))
      (assert (not (file-exists? p:file)) "a refusal writes no file")))

  (eprintln "all form-text scenarios passed"))
