(elle/epoch 22)
; audited: 2026-12-24
; tools/land replays a pull request's own commits onto the main it lands on, then runs QA, pushes and queues it.
; tests/cli/overview.md
; tools/land/overview.md

(include-file "../runner/lib/harness.lisp")
(include-file "lib/land.lisp")

(defn after-the-base-landed [root name base-branch-kept?]
  "A base pull request #6 of two commits merged by squash, and #7 stacked on
   it: the landing."
  (let [l (landing root name)]
    (let [base (clone-stack l)]
      (origin-squash l base)
      (let [kid (if base-branch-kept?
                  (pr 7 "kid" "base-branch" ["bugfix"])
                  (begin
                    (origin-git l ["update-ref" "-d" "refs/heads/base-branch"])
                    (pr 7 "kid" "main" ["bugfix"] {:previous-base "base-branch"})))]
        (gh-prs l
                [(pr 6 "base-branch" "main" ["bugfix"]
                     {:state "MERGED" :final-head base}) kid])))
    l))

(defn after-a-rebuilt-base-landed [root name old-heads]
  "The same stack, but #6 was rebuilt on a main that moved before it merged,
   and #7 still sits on the old commits: the landing. OLD-HEADS maps the head
   of #6 before the rebuild to the heads GitHub names for it."
  (let [l (landing root name)]
    (let [old (clone-stack l)]
      (main-moves l)
      (clone-git l ["rebase" "-q" "main" "base-branch"])
      (clone-push l "base-branch")
      (clone-checkout l "main")
      (let [final (clone-git l ["rev-parse" "base-branch"])]
        (origin-squash l final)
        (gh-prs l
                [(pr 6 "base-branch" "main" ["bugfix"]
                     {:state "MERGED"
                      :final-head final
                      :old-heads (old-heads old)})
                 (pr 7 "kid" "main" ["bugfix"] {:previous-base "base-branch"})])))
    l))

(with-temp-dir dir
  ; The counter-factual: a tool that pushed the branch as it stood queued a
  ; branch two commits behind main, and QA had read neither.
  (eprintln "scenario: the pull request's own commits land on the main that moved")
  (let [l (landing dir "replay")]
    (clone-branch l "feat" "main")
    (clone-commit l [["one.txt" "1\n"]] "feat: one")
    (clone-commit l [["two.txt" "2\n"]] "feat: two")
    (clone-push l "feat")
    (clone-checkout l "main")
    (clone-commit l [["other.txt" "main moved\n"]] "main: moved")
    (clone-push l "main")
    (let [main (origin-git l ["rev-parse" "main"])]
      (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
      (landed (land l ["7"]))
      (origin-holds l "feat" "feat: one\nfeat: two")
      (assert (= (origin-git l ["merge-base" "main" "feat"]) main)
              "the rebuilt branch sits on the main that moved")
      (assert (= (qa-log l) (string main "\n")) "QA read the tree against main")
      (assert (string/contains? (gh-log l) "pr merge 7 --auto --squash")
              (string "the pull request is queued: " (gh-log l)))
      (assert (= (clone-git l ["rev-parse" "--abbrev-ref" "HEAD"]) "main")
              "the clone is back on the branch the tool started on")))

  ; GitHub deletes the base branch and retargets #7 to main, and the squash
  ; holds none of the base's commits. The counter-factual: a tool that replayed
  ; every commit main lacks replayed `base: one` onto its own squash, where it
  ; conflicts with `base: two`. A base of one commit replays empty there, and
  ; the tool skips an empty commit, so that base hides the wrong cut.
  (eprintln "scenario: after the base lands, the stacked pull request replays its own commits alone")
  (let [l (after-the-base-landed dir "cut" false)]
    (landed (land l ["7"]))
    (origin-holds l "kid" "kid: one"))

  ; The counter-factual: the tool cut #7 at the final head of #6 alone. That
  ; head is not under #7, so the tool replayed `base: one` too, and it
  ; conflicts with the squash.
  (eprintln "scenario: a base rebuilt before it landed is cut at its old head")
  (let [l (after-a-rebuilt-base-landed dir "rebuilt" (fn [old] [old]))]
    (landed (land l ["7"]))
    (origin-holds l "kid" "kid: one"))

  ; GitHub names a head this clone never fetched, and answers null for one it
  ; no longer keeps. The counter-factual: git refuses a commit it does not
  ; hold, and the landing stopped there.
  (eprintln "scenario: an old head the clone does not hold is passed over")
  (let [absent "0123456789abcdef0123456789abcdef01234567"
        l (after-a-rebuilt-base-landed dir "absent" (fn [old] [absent nil old]))]
    (landed (land l ["7"]))
    (origin-holds l "kid" "kid: one"))

  ; #7 was rebased onto main by hand after its base landed, so the base's final
  ; head is no longer under it, and main's squash sits between the two. Then
  ; main moved on and rewrote the base's file. The counter-factual: the tool
  ; replayed that squash onto main, where it conflicts with the rewrite.
  (eprintln "scenario: a pull request already rebased onto main replays only its own commits")
  (let [l (after-the-base-landed dir "rebased" false)]
    (clone-git l ["fetch" "-q" "origin"])
    (let [base (clone-git l ["rev-parse" "kid^"])]
      (clone-git l ["rebase" "-q" "--onto" "origin/main" base "kid"]))
    (clone-push l "kid")
    (clone-branch l "main" "origin/main")
    (clone-commit l [["base.txt" "three\n"]] "main: three")
    (clone-push l "main")
    (landed (land l ["7"]))
    (origin-holds l "kid" "kid: one"))

  ; Main made the change of the pull request's first commit in a commit of its
  ; own. The counter-factual: the replayed first commit changes nothing, and
  ; committing it stopped the landing.
  (eprintln "scenario: a commit whose change main already holds replays empty and is skipped")
  (let [l (landing dir "empty")]
    (clone-branch l "feat" "main")
    (clone-commit l [["one.txt" "1\n"]] "feat: one")
    (clone-commit l [["two.txt" "2\n"]] "feat: two")
    (clone-push l "feat")
    (clone-checkout l "main")
    (clone-commit l [["one.txt" "1\n"]] "main: one, made again")
    (clone-push l "main")
    (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
    (landed (land l ["7"]))
    (origin-holds l "feat" "feat: two"))

  ; The counter-factual: the tool queued #7 against a base that had landed, and
  ; the queue never took it.
  (eprintln "scenario: a pull request whose base landed is retargeted to main")
  (let [l (after-the-base-landed dir "retarget" true)]
    (landed (land l ["7"]))
    (origin-holds l "kid" "kid: one")
    (assert (string/contains? (gh-log l) "pr edit 7 --base main")
            (string "the pull request is retargeted: " (gh-log l))))

  ; The trap: a commit starts git's automatic maintenance in the background,
  ; and its `rerere gc` holds the lock the next replayed commit takes. This
  ; clone runs a commit-graph task in the foreground at every maintenance run,
  ; so a run leaves a file behind. The counter-factual: a replay whose git
  ; commands ran maintenance wrote that file.
  (eprintln "scenario: a replay starts no git maintenance")
  (let [l (landing dir "maintenance")]
    (clone-branch l "feat" "main")
    (clone-commit l [["one.txt" "1\n"]] "feat: one")
    (clone-commit l [["two.txt" "2\n"]] "feat: two")
    (clone-push l "feat")
    (clone-checkout l "main")
    (each kv in [["maintenance.autoDetach" "false"]
                 ["maintenance.commit-graph.enabled" "true"]
                 ["maintenance.commit-graph.auto" "-1"]]
      (clone-git l ["config" (get kv 0) (get kv 1)]))
    (gh-prs l [(pr 7 "feat" "main" ["bugfix"])])
    (landed (land l ["7"]))
    (origin-holds l "feat" "feat: one\nfeat: two")
    (let [info (path/join l:work ".git" "objects" "info")]
      (each f in ["commit-graph" "commit-graphs"]
        (assert (not (file-exists? (path/join info f)))
                (string "no maintenance run wrote " f))))))

(eprintln "all land replay scenarios passed")
