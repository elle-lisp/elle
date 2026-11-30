(elle/epoch 20)
# audited: 2026-11-30
# tools/land applies each ledger row a commit removes, rewrites or adds to the row as main holds it, and adds where repin adopts.
# tests/cli/overview.md
# tools/land/overview.md
#
# The counter-factual every scenario here shares: git merges a ledger by its
# lines, so two branches that each touch the last rows of a file conflict
# there, though their rows have nothing to do with each other.

(include-file "../runner/lib/harness.lisp")
(include-file "lib/land.lisp")

(defn both-edit [root name main feat]
  "A landing where main and `feat` each wrote the seeded ledger anew: MAIN on
   main, after `feat` forked, and FEAT on `feat`. Pull request #7 lands
   `feat`. An empty MAIN leaves main as seeded."
  (let [l (landing root name)]
    (clone-branch l "feat" "main")
    (clone-commit l [[ledger-file (ledger feat)]] "feat: ledger")
    (clone-push l "feat")
    (clone-checkout l "main")
    (unless (empty? main)
      (clone-commit l [[ledger-file (ledger main)]] "main: ledger")
      (clone-push l "main"))
    (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
    l))

(defn lands-as [l rows]
  "Land #7, and require that origin's `feat` holds the ledger ROWS."
  (landed (land l ["7"]))
  (let [got (string (origin-git l ["show" (string "feat:" ledger-file)]) "\n")]
    (assert (= got (ledger rows)) (string "the landed ledger: " got))))

(with-temp-dir dir
  (eprintln "scenario: a row added at the tail goes where repin adopts it")
  (lands-as (both-edit dir "adopt" [] [["a" 0] ["c" 0] ["b" 0]])
            [["a" 0] ["b" 0] ["c" 0]])

  (eprintln "scenario: two rows added at the tail by main and the branch both land")
  (lands-as (both-edit dir "tails" [["a" 0] ["c" 0] ["d" 0]]
                       [["a" 0] ["c" 0] ["b" 0]])
            [["a" 0] ["b" 0] ["c" 0] ["d" 0]])

  (eprintln "scenario: a row the branch removes is removed beside a row main added")
  (lands-as (both-edit dir "remove" [["a" 0] ["c" 0] ["d" 0]] [["a" 0]])
            [["a" 0] ["d" 0]])

  (eprintln "scenario: a bound the branch moves moves where the row stands")
  (lands-as (both-edit dir "move" [["a" 0] ["c" 0] ["d" 0]] [["a" 0] ["c" 5]])
            [["a" 0] ["c" 5] ["d" 0]])

  # The clone recorded a resolution of the same conflict by hand, with `b`
  # after `d`, and rerere stages a resolution it replays. The counter-factual:
  # a replay whose git used that resolution found no conflict to apply the
  # row rule to, and refused the commit as one that does not apply.
  (eprintln "scenario: a resolution rerere recorded is not replayed")
  (let [l (both-edit dir "rerere" [["a" 0] ["c" 0] ["d" 0]]
                     [["a" 0] ["c" 0] ["b" 0]])]
    (each kv in [["rerere.enabled" "true"] ["rerere.autoupdate" "true"]]
      (clone-git l ["config" (get kv 0) (get kv 1)]))
    (let [picked (subprocess/system "git" ["cherry-pick" "--no-commit" "feat"]
                                    {:env land-env :cwd l:work})]
      (assert (not (= picked:exit 0))
              "the branch's ledger conflicts with main's"))
    (file/write (path/join l:work ledger-file)
                (ledger [["a" 0] ["c" 0] ["d" 0] ["b" 0]]))
    (clone-git l ["rerere"])
    (clone-git l ["reset" "-q" "--hard"])
    (lands-as l [["a" 0] ["b" 0] ["c" 0] ["d" 0]]))

  # The counter-factual: the tool took the branch's bound over main's, and a
  # re-pin main needed was undone with no conflict to show it.
  (eprintln "scenario: a row main and the branch both rewrote is refused")
  (let [l (both-edit dir "both" [["a" 0] ["c" 3]] [["a" 0] ["c" 5]])
        head (origin-ref l "feat")]
    (refused (land l ["7"]) "tests/c.lisp")
    (assert (= (origin-ref l "feat") head) "the head branch moved")))

(eprintln "all land ledger scenarios passed")
