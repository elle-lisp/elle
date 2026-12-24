(elle/epoch 22)
; audited: 2026-12-24
; A stand-in for the GitHub client tools/land runs: it answers from a JSON state file, logs each call, and merges in a bare repository.
; tools/land/overview.md
;
;   elle tests/fixtures/land/gh.lisp STATE ARGS...
;
; STATE holds {:origin :log :prs}. Each pull request carries its number, state,
; head, base, labels, mergeable, checks, and :on-queue, which says what a queue
; does with it: "merge", "dequeue", "conflict", "enter", or "wait". A pull
; request that enters the queue loses its auto-merge, as on GitHub, and merges
; at the second read that follows. An open pull request's head commit is the
; tip of its head branch in the bare repository, unless it carries :oid, which
; stands for GitHub not yet having read a push. A merged pull request carries
; :final-head, and in :old-heads the commits its head branch named before a
; force push. A merge here reads both from the bare repository's reflog.

(def args (->array (sys/args)))
(def state-path (get args 0))
(def words (slice args 1 (length args)))
(def st (json/parse (slurp state-path) :keys :keyword))

(spit (get st :log) (string (slurp (get st :log)) (string/join words " ") "\n"))

(defn git [& more]
  "What git answers in the bare repository, trimmed, or nil on a failure."
  (let [r (subprocess/system "git"
                             (concat ["-C" (get st :origin) "-c" "user.name=gh"
                                      "-c" "user.email=gh@example.invalid"]
                                     (->array more)))]
    (when (= (get r :exit) 0) (string/trim (get r :stdout)))))

(defn head-oid [pr]
  (cond
    (= (get pr :state) "MERGED") (get pr :final-head)
    (get pr :oid) (get pr :oid)
    true
      (git "rev-parse" "--verify" "--quiet"
           (string "refs/heads/" (get pr :head)))))

(defn shape [pr]
  "PR as the GraphQL answer the tool reads."
  {:number (get pr :number)
   :state (get pr :state)
   :isCrossRepository (get pr :fork false)
   :headRefName (get pr :head)
   :headRefOid (head-oid pr)
   :baseRefName (get pr :base)
   :mergeable (get pr :mergeable "MERGEABLE")
   :labels {:nodes (map (fn [l] {:name l}) (get pr :labels))}
   :autoMergeRequest (when (get pr :auto false) {:enabledAt "now"})
   :mergeQueueEntry (when (get pr :queue) {:state (get pr :queue)})
   :commits {:nodes [{:commit {:statusCheckRollup {:state (get pr
                                                            :checks "SUCCESS")}}}]}
   :timelineItems {:nodes (if (get pr :previous-base)
                            [{:previousRefName (get pr :previous-base)}]
                            [])}
   :forcePushes {:nodes (map (fn [oid] {:beforeCommit (when oid {:oid oid})})
                             (get pr :old-heads []))}})

(defn field [name]
  "The value of the -F or -f field NAME=VALUE among the words, or nil."
  (let [hit (find (fn [w] (string/starts-with? w (string name "="))) words)]
    (when hit
      (slice hit (+ (length name) 1) (length hit)))))

(defn by-number [n]
  (find (fn [pr] (= (get pr :number) n)) (get st :prs)))

(defn saved [n]
  "Pull request N as the state file now holds it."
  (find (fn [pr] (= (get pr :number) n))
        (get (json/parse (slurp state-path) :keys :keyword) :prs)))

(defn save [prs]
  (spit state-path (json/serialize (put st :prs prs))))

(defn change [n f]
  "Save the state with pull request N replaced by (f N's record)."
  (save (map (fn [pr] (if (= (get pr :number) n) (f pr) pr)) (get st :prs))))

(defn merge-into-main [pr]
  "Squash PR's head onto main in the bare repository, as the queue would, and
   retarget the pull requests based on its head."
  (let [head (get pr :head)
        oid (head-oid pr)
        old (filter (fn [was] (not (= was oid)))
                    (string/split (git "reflog" "show" "--format=%H"
                                       (string "refs/heads/" head)) "\n"))
        tree (git "rev-parse" (string oid "^{tree}"))
        main (git "rev-parse" "refs/heads/main")
        squash (git "commit-tree" tree "-p" main "-m"
                    (string "squash #" (get pr :number)))]
    (git "update-ref" "refs/heads/main" squash)
    (git "update-ref" "-d" (string "refs/heads/" head))
    (save (map (fn [p]
                 (cond
                   (= (get p :number) (get pr :number))
                     (merge p
                            {:state "MERGED"
                             :final-head oid
                             :old-heads old
                             :auto false
                             :queue nil})
                   (and (= (get p :base) head) (= (get p :state) "OPEN"))
                     (merge p {:base "main" :previous-base head})
                   true p)) (get st :prs)))))

(defn queue [pr]
  (case (get pr :on-queue "wait")
    "merge" (merge-into-main pr)
    "dequeue"
      (change (get pr :number) (fn [p] (merge p {:auto false :queue nil})))
    "conflict"
      (change (get pr :number) (fn [p] (merge p {:mergeable "CONFLICTING"})))
    "enter"
      (change (get pr :number)
              (fn [p] (merge p {:auto false :queue "QUEUED" :reads 2})))
    (change (get pr :number) (fn [p] (put p :auto true)))))

(defn read-queued [pr]
  "Count one read of PR while it sits in the queue, and merge it at the
   second."
  (if (> (get pr :reads) 1)
    (change (get pr :number) (fn [p] (put p :reads (- (get p :reads) 1))))
    (merge-into-main pr)))

(defn answer [data]
  (println (json/serialize {:data {:repository data}})))

(def verb (string/join (slice words 0 2) " "))
(cond
  (= verb "api graphql")
    (let [query (field "query")]
      (cond
        (string/contains? query "query Land")
          (let [n (parse-int (field "number"))]
            (when (= (get (by-number n) :queue) "QUEUED")
              (read-queued (by-number n)))
            (answer {:pullRequest (shape (saved n))}))
        (string/contains? query "query PullsByHead")
          (answer {:pullRequests {:nodes (map shape
                                           (filter
                                             (fn [pr]
                                               (and
                                                 (= (get pr :head)
                                                   (field "head"))
                                                 (= (get pr :state)
                                                   (field "states"))))
                                             (get st :prs)))}})
        true
          (begin
            (eprintln "gh: no such query")
            (sys/exit 2))))
  (= verb "pr edit")
    (change (parse-int (get words 2))
            (fn [p]
              (put p
                   :base (get words
                              (+ 1 (find-index (fn [w] (= w "--base")) words))))))
  (= verb "pr merge")
    (queue (by-number (parse-int (get words 2))))
  true
    (begin
      (eprintln "gh: no such command: " verb)
      (sys/exit 2)))
