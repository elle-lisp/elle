(elle/epoch 22)
; audited: 2026-12-24
; The git half of tools/land: the checks on the clone, the replay of a pull request's commits, and the push.
; tools/land/overview.md
;
; A replay works detached at the remote's main, so a refusal or a failure
; restores the clone with a checkout and leaves every branch where it was.

(fn [root remote]
  (def rows ((import "./rows")))

  (defn run [words]
    "Git WORDS in the clone, with git's automatic maintenance and rerere off."
    (subprocess/system "git"
                       (concat ["-C" root "-c" "maintenance.auto=false" "-c"
                                "rerere.enabled=false"] words)))

  (defn refuse [message]
    (error {:error :land-refusal :message message}))

  (defn git [& words]
    "What git answers for WORDS, trimmed, or a failure naming the call."
    (let [r (run (->array words))]
      (unless (= (get r :exit) 0)
        (error {:error :land-error
                :message (string "git " (string/join (->array words) " ") ": "
                                 (string/trim (get r :stderr)))}))
      (string/trim (get r :stdout))))

  (defn maybe [& words]
    "What git answers for WORDS, trimmed, or nil when it fails."
    (let [r (run (->array words))]
      (when (= (get r :exit) 0) (string/trim (get r :stdout)))))

  (defn lines [text]
    (filter (fn [l] (not (empty? l))) (string/split text "\n")))

  (defn show [rev file]
    "FILE's text at REV, or nil where REV holds no such file."
    (let [r (run ["show" (string rev ":" file)])]
      (when (= (get r :exit) 0) (get r :stdout))))

  (defn changed []
    "The tracked files the working tree changes, submodule pointers aside."
    (map (fn [l] (slice l 3 (length l)))
         (lines (get (run ["status" "--porcelain" "--ignore-submodules=all"
                           "--untracked-files=no"]) :stdout))))

  (defn fetch []
    (git "fetch" "-q" "--prune" remote))

  (defn main-oid []
    (git "rev-parse" (string remote "/main")))

  (defn unpushed [head]
    "A commit the local HEAD branch holds and the remote's HEAD does not, or nil."
    (when (maybe "rev-parse" "--verify" "--quiet" (string "refs/heads/" head))
      (let [extra (lines (git "rev-list" (string remote "/" head ".." head)))]
        (when (not (empty? extra)) (first extra)))))

  (defn tip [head]
    "The commit the remote's HEAD branch names as last fetched, or nil."
    (maybe "rev-parse" "--verify" "--quiet"
           (string "refs/remotes/" remote "/" head)))

  (defn merge-base [oid]
    (git "merge-base" (string remote "/main") oid))

  (defn own [cut oid]
    "The commits up to OID that neither a commit of CUT nor the remote's main
     holds, oldest first. A commit of CUT the clone lacks is passed over."
    (lines (git "rev-list" "--ignore-missing" "--reverse" "--no-merges" oid
                (string "^" remote "/main") ...(map (fn [c] (string "^" c)) cut))))

  (defn where []
    "The branch the clone has checked out, or its commit when it is detached."
    (or (maybe "symbolic-ref" "-q" "--short" "HEAD") (git "rev-parse" "HEAD")))

  (defn who [c]
    "The identity a replayed commit is committed under: the clone's, or C's."
    (let [name (or (maybe "config" "user.name")
                   (git "log" "-1" "--format=%cn" c))
          mail (or (maybe "config" "user.email")
                   (git "log" "-1" "--format=%ce" c))]
      ["-c" (string "user.name=" name) "-c" (string "user.email=" mail)]))

  (defn replay-one [c]
    "Apply commit C to the detached HEAD, its ledger rows by row."
    (let [ledgers (lines (git "diff-tree" "--no-commit-id" "--name-only" "-r" c
                              "--" "tests/ledger"))
          by-row (filter (fn [f]
                           (let [a (show c f)]
                             (and a
                                  (rows:rows-only?
                                    (or (show (string c "^") f) "") a))))
                         ledgers)
          picked (run ["cherry-pick" "--no-commit" c])
          stuck (lines (git "diff" "--name-only" "--diff-filter=U"))
          bad (filter (fn [f] (not (find (fn [g] (= g f)) by-row))) stuck)]
      (unless (empty? bad)
        (refuse (string "commit " (slice c 0 12) " conflicts with main in "
                        (string/join bad ", "))))
      (when (and (not (= (get picked :exit) 0)) (empty? stuck))
        (refuse (string "commit " (slice c 0 12) " does not apply: "
                        (string/trim (get picked :stderr)))))
      (each f in by-row
        (let [now (show "HEAD" f)
              after (show c f)]
          (spit (path/join root f)
                (if now
                  (rows:apply-edit now (or (show (string c "^") f) "") after)
                  after))
          (git "add" "--" f)))
      (if (= (get (run ["diff" "--cached" "--quiet"]) :exit) 0)
        (maybe "cherry-pick" "--quit")
        (git ...(who c) "commit" "-q" "--no-verify" "-C" c))
      (maybe "cherry-pick" "--quit")))

  (defn replay [commits]
    "Detach at the remote's main and apply COMMITS in order."
    (git "checkout" "-q" "--detach" (string remote "/main"))
    (each c in commits
      (replay-one c)))

  (defn restore [to]
    "Undo a replay in flight, and check out TO."
    (maybe "cherry-pick" "--abort")
    (git "reset" "-q" "--hard")
    (git "checkout" "-q" to))

  (defn publish [head oid to]
    "Push the replayed HEAD to the remote's HEAD branch, if it still names OID,
     move the local HEAD branch to it, and check out TO."
    (git "push" "-q" (string "--force-with-lease=refs/heads/" head ":" oid)
         remote (string "HEAD:refs/heads/" head))
    (if (= to head)
      (git "checkout" "-q" "-B" head)
      (begin
        (git "branch" "-f" head "HEAD")
        (git "checkout" "-q" to))))

  {:changed changed
   :fetch fetch
   :main-oid main-oid
   :unpushed unpushed
   :tip tip
   :merge-base merge-base
   :own own
   :where where
   :replay replay
   :restore restore
   :publish publish
   :git git})
