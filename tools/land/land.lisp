(elle/epoch 22)
; audited: 2026-12-24
; The steps of tools/land in order: read, refuse, cut, replay, QA, push, queue, and watch, for one pull request or a stack.
; tools/land/overview.md

(fn []
  (def usage
    "usage: tools/land/main.lisp [--root DIR] [--remote NAME] [--gh PROGRAM] [--poll SECONDS] [--watch] [--stack] N")

  (defn parse [args]
    "The command line as {:root :remote :gh :poll :watch :stack :number}, or nil."
    (let [@o @{:root (path/cwd)
               :remote "origin"
               :gh "gh"
               :poll 60
               :watch false
               :stack false
               :number nil}
          @at 0
          @ok true]
      (while (and ok (< at (length args)))
        (let [w (get args at)
              v (get args (+ at 1))]
          (cond
            (and (find (fn [f] (= f w)) ["--root" "--remote" "--gh" "--poll"]) v)
              (begin
                (put o (keyword (slice w 2 (length w)))
                     (if (= w "--poll") (parse-int v) v))
                (assign at (+ at 2)))
            (= w "--watch")
              (begin
                (put o :watch true)
                (assign at (+ at 1)))
            (= w "--stack")
              (begin
                (put o :stack true)
                (assign at (+ at 1)))
            (and (nil? (get o :number)) (not (string/starts-with? w "-")))
              (begin
                (put o :number (parse-int w))
                (assign at (+ at 1)))
            true (assign ok false))))
      (when (and ok (get o :number)) o)))

  (defn refuse [message]
    (error {:error :land-refusal :message message}))

  (defn say [& parts]
    (eprintln "land: " ...parts))

  (defn cut-of [gh repo p]
    "The commits the pull request P's own commits follow, and whether P must be
     retargeted to main, as [cut retarget?]."
    (let [n (get p :number)
          base (get p :base)
          landed (fn [head] (last (gh:on-head head "MERGED")))]
      (if (= base "main")
        (let [was (when (get p :previous-base) (landed (get p :previous-base)))]
          [(if was
             (get was :heads)
             [(repo:merge-base (get p :oid))]) false])
        (let [open (gh:on-head base "OPEN")]
          (unless (empty? open)
            (refuse (string "#" n " is based on #" (get (last open) :number)
                            ", which is open: land it first, or land the stack with --stack")))
          (let [was (landed base)]
            (unless was
              (refuse (string "#" n "'s base " base
                              " is neither main nor a pull request")))
            [(get was :heads) true])))))

  (defn land-one [o gh repo n]
    "Land pull request N: every check, then the replay, QA, the push and the queue."
    (let [p (gh:pull n)
          head (get p :head)]
      (unless (= (get p :state) "OPEN")
        (refuse (string "#" n " is not open: it is " (get p :state))))
      (when (empty? (get p :labels)) (refuse (string "#" n " carries no label")))
      (when (get p :fork)
        (refuse (string "#" n "'s head is in another repository")))
      (let [dirty (repo:changed)]
        (unless (empty? dirty)
          (refuse (string "the working tree holds changes: "
                          (string/join dirty ", ")))))
      (repo:fetch)
      (let [oid (get p :oid)
            tip (repo:tip head)]
        (unless (= tip oid)
          (refuse (string "GitHub names " (slice oid 0 12) " as #" n
                          "'s head, but " (get o :remote) "/" head " is "
                          (if tip (slice tip 0 12) "absent")
                          ": wait until GitHub reads the push"))))
      (let [[cut retarget?] (cut-of gh repo p)]
        (let [extra (repo:unpushed head)]
          (when extra
            (refuse (string "the local branch " head " holds "
                            (slice extra 0 12) ", which " (get o :remote) "/"
                            head " does not"))))
        (let [to (repo:where)
              main (repo:main-oid)
              commits (repo:own cut (get p :oid))]
          (say "#" n ": replaying " (length commits) " commits onto "
               (slice main 0 12))
          (let [[ok? e] (protect (begin
                                   (repo:replay commits)
                                   (let [qa (subprocess/system "make"
                                              ["qa" (string "BASE=" main)]
                                              {:cwd (get o :root)
                                               :stdout :inherit})]
                                     (unless (= (get qa :exit) 0)
                                       (eprint (get qa :stderr))
                                       (refuse
                                         (string
                                           "make qa failed on the rebuilt #" n))))
                                   (repo:publish head (get p :oid) to)))]
            (unless ok?
              (repo:restore to)
              (error e)))
          (when retarget? (gh:retarget n))
          (gh:queue n)
          (say "#" n ": pushed " head " and queued it"))))
    nil)

  (defn watch [o gh n]
    "Wait until N merges, as 0, or falls off its way, as 1."
    (let [@result nil]
      (while (nil? result)
        (let [p (gh:pull n)
              fell (cond
                     (= (get p :state) "MERGED") nil
                     (not (= (get p :state) "OPEN"))
                       (string "is " (get p :state))
                     (= (get p :mergeable) "CONFLICTING") "conflicts with main"
                     (find (fn [s] (= s (get p :checks))) ["FAILURE" "ERROR"])
                       "failed a check"
                     (= (get p :queue) "UNMERGEABLE")
                       "cannot merge in the queue"
                     (and (nil? (get p :queue)) (not (get p :auto)))
                       "left the queue"
                     true false)]
          (cond
            (= (get p :state) "MERGED")
              (begin
                (say "#" n ": merged")
                (assign result 0))
            fell
              (begin
                (say "#" n " " fell)
                (assign result 1))
            true
              (when (> (get o :poll) 0) (ev/sleep (get o :poll))))))
      result))

  (defn stack-of [gh n]
    "N and the open pull requests under it, the lowest first."
    (let [@layers @[n]
          @p (gh:pull n)
          @going true]
      (while going
        (let [under (if (= (get p :base) "main")
                      []
                      (gh:on-head (get p :base) "OPEN"))]
          (if (empty? under)
            (assign going false)
            (begin
              (push layers (get (last under) :number))
              (assign p (gh:pull (get (last under) :number)))))))
      (reverse layers)))

  (defn main [args]
    "Run the command line ARGS, and answer the exit status."
    (let [o (parse args)]
      (if (nil? o)
        (begin
          (eprintln usage)
          2)
        (let [gh ((import "./github") (get o :gh) (get o :root))
              repo ((import "./replay") (get o :root) (get o :remote))
              [ok? r] (protect (if (get o :stack)
                                 (let [@code 0]
                                   (each n in (stack-of gh (get o :number))
                                     (when (= code 0)
                                       (land-one o gh repo n)
                                       (assign code (watch o gh n))))
                                   code)
                                 (begin
                                   (land-one o gh repo (get o :number))
                                   (if (get o :watch)
                                     (watch o gh (get o :number))
                                     0))))]
          (if ok?
            r
            (begin
              (eprintln "land: " (get r :message r))
              1))))))

  {:main main})
