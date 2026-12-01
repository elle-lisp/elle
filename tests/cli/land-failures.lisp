(elle/epoch 20)
# audited: 2026-11-30
# tools/land stops at a conflict it cannot resolve, a failed QA or a refused push, and leaves the clone as it was.
# tests/cli/overview.md
# tools/land/overview.md

(include-file "../runner/lib/harness.lisp")
(include-file "lib/land.lisp")

(defn nothing-left [l head]
  "Require that nothing left the clone, and that the clone is back on main
   with nothing staged."
  (assert (= (origin-ref l "feat") head) "the head branch moved")
  (assert (not (string/contains? (gh-log l) "pr merge"))
          "a failed landing was queued")
  (assert (= (clone-git l ["rev-parse" "--abbrev-ref" "HEAD"]) "main")
          "the clone is back on main")
  (assert (= (clone-git l ["status" "--porcelain"]) "")
          "the clone is left mid-replay"))

(with-temp-dir dir
  # The counter-factual: the tool took one side of the conflict and pushed a
  # branch whose change was not the author's.
  (eprintln "scenario: a conflict outside the ledgers stops the replay and names the commit")
  (let [l (landing dir "conflict")]
    (clone-commit l [["shared.txt" "one\n"]] "main: shared")
    (clone-push l "main")
    (clone-branch l "feat" "main")
    (let [head (clone-commit l [["shared.txt" "feat\n"]] "feat: shared")]
      (clone-push l "feat")
      (clone-checkout l "main")
      (clone-commit l [["shared.txt" "main\n"]] "main: shared again")
      (clone-push l "main")
      (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
      (let [out (land l ["7"])]
        (refused out (slice head 0 9))
        (refused out "shared.txt"))
      (nothing-left l head)))

  # The counter-factual: the tool pushed before QA, and the pull request's own
  # QA job failed the branch an hour later in CI.
  (eprintln "scenario: a failed QA pushes nothing")
  (let [l (landing dir "qa")]
    (clone-branch l "feat" "main")
    (let [head (clone-commit l [["qa-fails" ""]] "feat: fails QA")]
      (clone-push l "feat")
      (clone-checkout l "main")
      (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
      (refused (land l ["7"]) "qa")
      (assert (not (= (qa-log l) "")) "QA ran")
      (nothing-left l head)))

  # The counter-factual: the push raised past the restore, and left the clone
  # detached at the rebuilt commit, so the next commit there went to no
  # branch. Main moves first, so the rebuilt commit differs from the head and
  # the push reaches origin's hook.
  (eprintln "scenario: a push origin refuses leaves the clone on its branch")
  (let [l (landing dir "push")]
    (clone-branch l "feat" "main")
    (let [head (clone-commit l [["feat.txt" "feat\n"]] "feat: a change")]
      (clone-push l "feat")
      (clone-checkout l "main")
      (clone-commit l [["main.txt" "main\n"]] "main: moves on")
      (clone-push l "main")
      (origin-refuses-pushes l)
      (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
      (refused (land l ["7"]) "push")
      (assert (not (= (qa-log l) "")) "QA ran")
      (nothing-left l head))))

(eprintln "all land failure scenarios passed")
