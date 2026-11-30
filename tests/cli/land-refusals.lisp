(elle/epoch 19)
# audited: 2026-11-29
# tools/land refuses a pull request that is not ready, and leaves its branch, the queue and QA alone.
# tests/cli/overview.md
# tools/land/overview.md
#
# The counter-factual every scenario here shares: a tool that went ahead pushed
# a rebuilt branch and queued it, so a pull request nobody meant to land ran
# the merge queue, and an unpushed commit was lost.

(include-file "../runner/lib/harness.lisp")
(include-file "lib/land.lisp")

(defn one-change [root name]
  "A landing whose clone holds `feat`, one commit over main, pushed, as
   [landing head]."
  (let [l (landing root name)]
    (clone-branch l "feat" "main")
    (let [head (clone-commit l [["feat.txt" "feat\n"]] "feat: a change")]
      (clone-push l "feat")
      (clone-checkout l "main")
      [l head])))

(defn untouched [l head]
  "Require that nothing moved: origin's `feat` is HEAD, the client took no
   write, and QA never ran."
  (assert (= (origin-ref l "feat") head) "the head branch moved")
  (let [log (gh-log l)]
    (assert (not (or (string/contains? log "pr merge")
                     (string/contains? log "pr edit")))
            (string "a refused pull request was changed on GitHub: " log)))
  (assert (= (qa-log l) "") "QA ran on a pull request the tool refused"))

(with-temp-dir dir
  (eprintln "scenario: a pull request with no label is refused")
  (let [[l head] (one-change dir "label")]
    (gh-prs l [(pr 7 "feat" "main" [])])
    (refused (land l ["7"]) "label")
    (untouched l head))

  (eprintln "scenario: a pull request that is not open is refused")
  (let [[l head] (one-change dir "closed")]
    (gh-prs l [(pr 7 "feat" "main" ["bugfix"] {:state "CLOSED"})])
    (refused (land l ["7"]) "not open")
    (untouched l head))

  (eprintln "scenario: a head in another repository is refused")
  (let [[l head] (one-change dir "fork")]
    (gh-prs l [(pr 7 "feat" "main" ["bugfix"] {:fork true})])
    (refused (land l ["7"]) "another repository")
    (untouched l head))

  # The counter-factual: the tool replayed the stacked pull request onto main
  # without its base, and the queue landed commits that need the base's.
  (eprintln "scenario: a base that is an open pull request is refused without the stack")
  (let [[l head] (one-change dir "open-base")]
    (gh-prs l
            [(pr 6 "base-branch" "main" ["bugfix"])
             (pr 7 "feat" "base-branch" ["bugfix"])])
    (refused (land l ["7"]) "#6")
    (untouched l head))

  # The counter-factual: the tool rebuilt the local head from GitHub's commits,
  # and the commit only this clone held was gone.
  (eprintln "scenario: a local head branch with an unpushed commit is refused")
  (let [[l head] (one-change dir "unpushed")]
    (clone-checkout l "feat")
    (let [local (clone-commit l [["local.txt" "local\n"]] "feat: not pushed")]
      (clone-checkout l "main")
      (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
      (refused (land l ["7"]) (slice local 0 9))
      (untouched l head)
      (assert (= (clone-git l ["rev-parse" "feat"]) local)
              "the local commit is kept")))

  # The counter-factual: `make qa` read a working tree that held more than the
  # branch, and passed a branch that fails without it.
  (eprintln "scenario: a working tree with a change to a tracked file is refused")
  (let [[l head] (one-change dir "dirty")]
    (file/write (path/join l:work "Makefile") "qa:\n\t@true\n")
    (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
    (refused (land l ["7"]) "Makefile")
    (untouched l head))

  (eprintln "scenario: a command line with no pull request is refused as a usage")
  (let [[l _] (one-change dir "usage")]
    (assert (= (get (land l []) :exit) 2) "a usage error exits 2")))

(eprintln "all land refusal scenarios passed")
