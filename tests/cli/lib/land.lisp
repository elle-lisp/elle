(elle/epoch 22)
; audited: 2026-12-24
; A scratch landing for the tests of tools/land: a bare origin, a clone to land from, and a stand-in GitHub client.
; tests/cli/overview.md
; tools/land/overview.md
;
; Splice this after the runner's harness, whose `elle` and env-without it
; reads. Main is seeded with a ledger of two rows and a Makefile whose `qa`
; records the base it was given in qa.log beside the clone, and fails while
; the tree holds a file named qa-fails. The stand-in is
; tests/fixtures/land/gh.lisp, reached through a wrapper script, because the
; tool runs its client as one program.

(def land-root (path/cwd))
(def land-tool (path/join land-root "tools/land/main.lisp"))
(def gh-fixture (path/join land-root "tests/fixtures/land/gh.lisp"))

; The seeded ledger: rows `a` and `c`, so a row `b` has a place between.
(def ledger-file "tests/ledger/residue-1.lisp")

(def qa-makefile
  "qa:\n\t@echo \"$(BASE)\" >> ../qa.log\n\t@test ! -e qa-fails\n")

; Git, make and the tool see neither the caller's git configuration nor a
; repository or a make the test itself runs inside.
(def land-env
  (-> (env-without "GIT_DIR" "GIT_INDEX_FILE" "GIT_WORK_TREE" "MAKEFLAGS"
                   "MFLAGS" "MAKELEVEL")
      (put "GIT_CONFIG_GLOBAL" "/dev/null")
      (put "GIT_CONFIG_NOSYSTEM" "1")))

(defn ledger [rows]
  "The ledger's text with one `[\"tests/NAME.lisp\" :residue N]` row for each
   [NAME N] in ROWS."
  (string "(elle/epoch 19)\n(producer \"elle test\")\n"
          (string/join (map (fn [r]
                              (string "[\"tests/" (get r 0) ".lisp\" :residue "
                                      (get r 1) "]\n")) rows) "")))

(defn pr [number head base labels &opt extra]
  "One pull request of the client's state, in the stand-in's field names.
   EXTRA merges fields such as {:on-queue \"merge\"}; it is open unless EXTRA
   names a state."
  (merge {:number number :head head :base base :labels labels :state "OPEN"}
         (or extra {})))

(defn git-in [dir args]
  "Git ARGS in DIR, which must succeed: its stdout, trimmed."
  (let [r (subprocess/system "git"
                             ["-c" "user.name=land" "-c"
                              "user.email=land@example.invalid" ...args]
                             {:env land-env :cwd dir})]
    (assert (= r:exit 0) (string "git " args " failed: " r:stderr))
    (string/trim r:stdout)))

(defn clone-git [l args]
  (git-in l:work args))

(defn origin-git [l args]
  "Git ARGS in the bare origin, which must succeed: its stdout, trimmed."
  (git-in l:origin args))

(defn clone-commit [l files message]
  "Write each [REL BODY] of FILES in the clone and commit them all: the new
   commit."
  (each f in files
    (let [path (path/join l:work (get f 0))]
      (file/mkdir-all (path/parent path))
      (file/write path (get f 1))))
  (clone-git l ["add" "-A"])
  (clone-git l ["commit" "-q" "-m" message])
  (clone-git l ["rev-parse" "HEAD"]))

(defn clone-branch [l name from]
  "Check out a branch NAME made at FROM in the clone."
  (clone-git l ["checkout" "-q" "-B" name from]))

(defn clone-checkout [l branch]
  (clone-git l ["checkout" "-q" branch]))

(defn clone-push [l branch]
  "Push the clone's BRANCH to the same name on origin."
  (clone-git l ["push" "-q" "-f" "origin" (string branch ":" branch)]))

(defn clone-stack [l]
  "Push `base-branch`, two commits over main, and `kid`, one commit on it, and
   check out main: the base's head. The base's second commit rewrites its
   first's line, so its first commit conflicts with a squash of both."
  (clone-branch l "base-branch" "main")
  (clone-commit l [["base.txt" "one\n"]] "base: one")
  (let [base (clone-commit l [["base.txt" "two\n"]] "base: two")]
    (clone-push l "base-branch")
    (clone-branch l "kid" "base-branch")
    (clone-commit l [["kid.txt" "kid\n"]] "kid: one")
    (clone-push l "kid")
    (clone-checkout l "main")
    base))

(defn main-moves [l]
  "Push one more commit to main, from a clone that is on main."
  (clone-commit l [["main.txt" "main\n"]] "main: moves on")
  (clone-push l "main"))

(defn origin-refuses-pushes [l]
  "Make origin refuse every push from here on, as GitHub refuses a push to the
   head branch of a queued pull request."
  (let [hook (path/join l:origin "hooks/pre-receive")]
    (file/write hook "#!/bin/sh\necho 'the branch is queued' >&2\nexit 1\n")
    (subprocess/system "chmod" ["755" hook])))

(defn origin-ref [l branch]
  "The commit origin's BRANCH names, or nil when origin has no such branch."
  (let [r (subprocess/system "git"
                             ["rev-parse" "--verify" "--quiet"
                              (string "refs/heads/" branch)]
                             {:env land-env :cwd l:origin})]
    (when (= r:exit 0) (string/trim r:stdout))))

(defn origin-subjects [l branch]
  "The subjects of the commits origin's BRANCH holds over its main, oldest
   first, one per line."
  (origin-git l ["log" "--reverse" "--format=%s" (string "main.." branch)]))

(defn origin-holds [l branch subjects]
  "Require that origin's BRANCH holds the commits SUBJECTS over its main, the
   lines of one string, and no other."
  (let [got (origin-subjects l branch)]
    (assert (= got subjects)
            (string "origin's " branch " holds its own commits alone: " got))))

(defn origin-squash [l head]
  "Squash HEAD onto origin's main, as a queue landing it would."
  (let [tree (origin-git l ["rev-parse" (string head "^{tree}")])
        main (origin-git l ["rev-parse" "refs/heads/main"])
        squash (origin-git l ["commit-tree" tree "-p" main "-m" "squash"])]
    (origin-git l ["update-ref" "refs/heads/main" squash])))

(defn gh-prs [l prs]
  "Set the client's pull requests to the array PRS."
  (file/write l:state (json/serialize {:origin l:origin :log l:gh-log :prs prs})))

(defn landing [root name]
  "A landing named NAME under ROOT: origin's main seeded, the clone on main,
   and a client that holds no pull request."
  (let [dir (path/join root name)
        l {:work (path/join dir "work")
           :origin (path/join dir "origin.git")
           :gh (path/join dir "gh")
           :gh-log (path/join dir "gh.log")
           :qa-log (path/join dir "qa.log")
           :state (path/join dir "state.json")}]
    (file/mkdir-all dir)
    (git-in dir ["init" "-q" "--bare" "-b" "main" "origin.git"])
    ; A bare repository keeps no reflog unless it is told to, and the stand-in
    ; client reads a branch's old heads from it.
    (git-in dir ["-C" "origin.git" "config" "core.logAllRefUpdates" "true"])
    (git-in dir ["clone" "-q" "origin.git" "work"])
    (clone-commit l
                  [["Makefile" qa-makefile]
                   [ledger-file (ledger [["a" 0] ["c" 0]])]] "seed")
    (clone-git l ["push" "-q" "origin" "HEAD:main"])
    (file/write l:gh-log "")
    (file/write l:gh
                (string "#!/bin/sh\nexec '" elle "' '" gh-fixture "' '" l:state
                        "' \"$@\"\n"))
    (subprocess/system "chmod" ["755" l:gh])
    (gh-prs l [])
    l))

(defn land [l args]
  "The tool, landing from the clone through the stand-in client: what it left."
  (let [r (subprocess/system elle
                             [land-tool "--root" l:work "--gh" l:gh "--poll" "0"
                              ...args] {:env land-env :cwd land-root})]
    {:exit r:exit :out r:stdout :err r:stderr}))

(defn gh-log [l]
  "Every call the client took, one per line."
  (file/read l:gh-log))

(defn qa-log [l]
  "Every base `make qa` was given, one per line."
  (if (file-exists? l:qa-log) (file/read l:qa-log) ""))

(defn refused [out why]
  "Require that the tool refused, with the status a refusal exits with, and
   said WHY."
  (assert (= out:exit 1) (string "a refusal exits 1: " out:err))
  (assert (string/contains? out:err why)
          (string "the refusal says " why ": " out:err)))

(defn landed [out]
  "Require that the tool landed, and exited 0."
  (assert (= out:exit 0) (string "the tool lands it: " out:err)))
