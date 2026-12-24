(elle/epoch 22)
; audited: 2026-12-24
; tools/land --watch waits until a pull request merges or falls off its way, and --stack lands a stack bottom-up.
; tests/cli/overview.md
; tools/land/overview.md

(include-file "../runner/lib/harness.lisp")
(include-file "lib/land.lisp")

(defn queued [root name on-queue]
  "A landing with `feat` pushed, and #7 to land it, whose queue does ON-QUEUE."
  (let [l (landing root name)]
    (clone-branch l "feat" "main")
    (clone-commit l [["feat.txt" "feat\n"]] "feat: a change")
    (clone-push l "feat")
    (clone-checkout l "main")
    (gh-prs l [(pr 7 "feat" "main" ["bugfix"] {:on-queue on-queue})])
    l))

(with-temp-dir dir
  (eprintln "scenario: the watch exits 0 once the pull request merges")
  (let [l (queued dir "merge" "merge")]
    (landed (land l ["--watch" "7"]))
    (assert (= (origin-git l ["log" "-1" "--format=%s" "main"]) "squash #7")
            "main holds the squash of #7"))

  ; Entering the queue clears auto-merge. The counter-factual: a watch that
  ; read a missing auto-merge alone as a dequeue exited 1 on a pull request the
  ; queue then merged.
  (eprintln "scenario: the watch waits while the queue holds the pull request")
  (let [l (queued dir "enter" "enter")]
    (landed (land l ["--watch" "7"]))
    (assert (= (origin-git l ["log" "-1" "--format=%s" "main"]) "squash #7")
            "main holds the squash of #7"))

  ; The counter-factual: a watch that waited on a pull request no queue held
  ; never ends.
  (eprintln "scenario: the watch exits 1 when the pull request leaves the queue")
  (refused (land (queued dir "dequeue" "dequeue") ["--watch" "7"]) "#7")

  (eprintln "scenario: the watch exits 1 when the pull request conflicts")
  (refused (land (queued dir "conflict" "conflict") ["--watch" "7"]) "#7")

  ; The counter-factual: each layer landed by hand, its cut copied from a note,
  ; and the second layer replayed its base's commits over the base's squash.
  (eprintln "scenario: a stack lands bottom-up")
  (let [l (landing dir "stack")
        merge {:on-queue "merge"}]
    (clone-branch l "base-branch" "main")
    (clone-commit l [["base.txt" "base\n"]] "base: one")
    (clone-push l "base-branch")
    (clone-branch l "kid" "base-branch")
    (clone-commit l [["kid.txt" "kid\n"]] "kid: one")
    (clone-push l "kid")
    (clone-checkout l "main")
    (gh-prs l
            [(pr 6 "base-branch" "main" ["bugfix"] merge)
             (pr 7 "kid" "base-branch" ["bugfix"] merge)])
    (let [out (land l ["--stack" "7"])]
      (landed out)
      (assert (= (origin-git l ["log" "--reverse" "--format=%s" "-2" "main"])
                 "squash #6\nsquash #7")
              (string "main holds both squashes in order: " out:err)))
    (assert (= (origin-git l ["show" "main:kid.txt"]) "kid")
            "the top layer landed")
    (let [log (gh-log l)
          six (string/find log "pr merge 6")
          seven (string/find log "pr merge 7")]
      (assert (and six seven (< six seven))
              (string "the base is queued before the pull request on it: " log))))

  ; Main moves after the stack was cut, so landing #6 rebuilds its commits, and
  ; #7 still sits on the old ones. The counter-factual: the tool cut #7 at the
  ; final head of #6 alone, and replayed `base: one` onto the squash that holds
  ; `base: two`. The base above has one commit, which replays empty there, so
  ; that scenario hides the wrong cut.
  (eprintln "scenario: a stack whose base the tool rebuilt lands bottom-up")
  (let [l (landing dir "rebuilt-stack")
        merge {:on-queue "merge"}]
    (clone-stack l)
    (main-moves l)
    (gh-prs l
            [(pr 6 "base-branch" "main" ["bugfix"] merge)
             (pr 7 "kid" "base-branch" ["bugfix"] merge)])
    (landed (land l ["--stack" "7"]))
    (assert (= (origin-git l ["log" "--reverse" "--format=%s" "-2" "main"])
               "squash #6\nsquash #7") "main holds both squashes in order")
    (assert (= (origin-git l ["show" "main:base.txt"]) "two")
            "main holds the base's last commit")))

(eprintln "all land watch scenarios passed")
