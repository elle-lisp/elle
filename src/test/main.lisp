(elle/epoch 22)
; audited: 2026-12-13
;; elle test — the command line, the store it opens, and the run it drives.
;; docs/test-cli.md
;;
;; A fragment of one module (see store.lisp), and the last one: everything
;; below the definitions runs the invocation.

; ── argv ─────────────────────────────────────────────────────────────
; (rest (sys/argv)) drops the program name; tolerate a leading "--" so an
; argument list that arrives behind a separator reads the same as `elle test ...`.
(defn drop-sep [args]
  (if (and (not (empty? args)) (= (first args) "--")) (rest args) args))

; Every flag the runner takes, as [key how-it-reads]. Written as data because
; the alternative is a stack of `if`s one level deeper per flag, where adding
; one re-indents every flag under it and the diff hides which one was added.
;
; How a flag reads is the whole vocabulary: `:flag` takes nothing, `:value` the
; next argument, `:int` the next argument as a number, `:append` the next
; argument onto a list, `:pair` the next two. Anything not named here is a
; path.
(def flag-spec
  @{"--db" [:db :value]
    "--timeout" [:timeout :int]
    "--wide" [:wide :append]
    "--wide-timeout" [:wide-timeout :int]
    "--budget" [:budget :flag]
    "--isolate" [:isolate :value]
    "--host" [:host :value]
    "--corpus" [:corpus :value]
    "--reset" [:reset :flag]
    "--import" [:import :value]
    "--query" [:query :value]
    "--summary" [:summary :flag]
    "--repin" [:repin :flag]
    "--charge" [:charge :flag]
    "-e" [:eval :append]
    "--promote" [:promote :pair]})

; How many arguments a flag consumes after itself.
(defn flag-width [how]
  (case how
    :flag 0
    :pair 2
    1))

; Record one flag's value under `key` and answer nothing; `rest-args` is what
; follows the flag itself.
(defn apply-flag [acc key how rest-args]
  (case how
    :flag (put acc key true)
    :value (put acc key (first rest-args))
    :int
      (put acc key (parse-int (first rest-args)))
    :append
      (put acc key (concat (get acc key) [(first rest-args)]))
    :pair
      (put acc key [(first rest-args) (first (rest rest-args))]))
  nil)

(defn drop-n [xs n]
  (if (or (= n 0) (empty? xs)) xs (drop-n (rest xs) (- n 1))))

(defn parse-args [args acc]
  (if (empty? args)
    acc
    (let [a (first args)
          spec (get flag-spec a)]
      (if (= spec nil)
        (begin
          (put acc :paths (concat (get acc :paths) [a]))
          (parse-args (rest args) acc))
        (let [how (get spec 1)]
          (apply-flag acc (get spec 0) how (rest args))
          (parse-args (drop-n (rest args) (flag-width how)) acc))))))

; ── main ─────────────────────────────────────────────────────────────
(def opts
  (parse-args (drop-sep (rest (sys/argv)))
              @{:db nil
                :corpus "tests"
                :reset false
                :timeout 60000
                :wide []
                :wide-timeout nil
                :budget false
                :eval []
                :isolate nil
                :host nil
                :promote nil
                :import nil
                :query nil
                :summary false
                :repin false
                :charge false
                :paths []}))

; `--isolate FLAGS` runs each path as its own child, `elle FLAGS PATH`, for a
; mode the process sets once and no worker thread can vary
; (docs/test-runner.md). The flag string may be empty; nil here is the ordinary
; in-process run. `--host PROGRAM` names the program each child runs instead of
; this binary; nil runs this one.
(def isolate-flags (get opts :isolate))
(assign host-program (get opts :host))

; A host names the program an isolated child runs, so it means nothing without
; --isolate. Refuse it rather than run the selection in-process and leave the
; host unread.
(if (and host-program (not isolate-flags))
  (begin
    (eprintln "elle test: --host names the program each --isolate child runs, and there is no --isolate")
    (os/exit 2))
  nil)

; One `-e` is one ad-hoc form, as one `-e` is one program under elle
; (docs/config.md). Refuse a second before the store opens.
(if (> (length (get opts :eval)) 1)
  (begin
    (eprintln "elle test: -e takes one form: write them in one (begin ...)")
    (os/exit 2))
  nil)

; An ad-hoc form has no file, and a child process is given a path. Refuse the
; combination up front, rather than running part of the selection in-process
; and leaving the run to read as though one mode covered all of it.
(if (and isolate-flags (not (empty? (get opts :eval))))
  (begin
    (eprintln "elle test: --isolate runs a path in its own process, and -e has no file to give one")
    (os/exit 2))
  nil)

; The charge is what a file's second run cost this process's heap
; (docs/test-gauges.md). An isolated child leaves the runner nothing but the
; spawn to charge, and an ad-hoc form has no file to name the reading.
(def charging (get opts :charge))

(if (and charging isolate-flags)
  (begin
    (eprintln "elle test: --charge reads the runner's own heap, and --isolate runs each path in a child")
    (os/exit 2))
  nil)

(if (and charging (not (empty? (get opts :eval))))
  (begin
    (eprintln "elle test: --charge names each reading by its file, and -e has no file")
    (os/exit 2))
  nil)

; The child is this binary, so a box whose OS will not name the running
; executable cannot have this mode. Say so here: the alternative is every path
; failing on a spawn with no program, which reads as the corpus being broken.
(if (and isolate-flags (not host-program) (= (elle/executable) nil))
  (begin
    (eprintln "elle test: --isolate needs the path of this binary, and the OS did not give one")
    (os/exit 2))
  nil)

; The default per-form wall-clock budget (ms), which every path takes unless it
; earns the wider one below. A test form whose worker does not finish within its
; budget is recorded `timeout` (not fail/pass), and the run gates non-zero.
; os/join yields to the scheduler while waiting (no polling); on the deadline it
; raises {:error :timeout} and the runaway worker is abandoned (docs/test-runner.md).
(assign test-timeout-ms (get opts :timeout))

; A budget follows the FILE a form came from, not the run. Some corpus families
; carry a `deadline` of their own that is wider than the default budget, and a
; form killed at the narrower one never prints the report that deadline exists
; to give. `--wide` names a path substring and `--wide-timeout` is what a named
; path's forms get. The Makefile owns the list of families and hands it to every
; pass, so no second copy of it lives here (docs/test-cli.md).
(def wide-patterns (get opts :wide))
(def wide-timeout-ms (or (get opts :wide-timeout) test-timeout-ms))

(defn wide-path? [path]
  (not (empty? (filter (fn [p] (string/contains? path p)) wide-patterns))))

(defn budget-for [path]
  (if (wide-path? path) wide-timeout-ms test-timeout-ms))

; `--budget` answers and exits, ahead of the store: the answer follows from the
; flags alone, and a query must leave no run row behind.
(if (get opts :budget)
  (begin
    (each f in (get opts :paths)
      (println (budget-for f) " " f))
    (os/exit 0))
  nil)

; The store is the state directory, which survives a reboot, unless the command
; line names a file (docs/test-store.md).
(def db (or (get opts :db) (string (state-dir) "/elle-tests.db")))

; The CAS lives beside the session DB: <db-dir>/cas/<hash>. Created up front so
; cas-put can write into it. `scratch-dir` holds the per-(form × tier)
; stdout/stderr redirect files (written + slurped + deleted by each worker; the
; directory is disposable).
(assign cas-dir (string (path/parent db) "/cas"))
(assign scratch-dir (string (path/parent db) "/scratch"))

(if (get opts :reset)
  (begin
    (if (file-exists? db) (file/delete db) nil)
    (if (file-exists? cas-dir) (file/delete-dir cas-dir) nil)
    (if (file-exists? scratch-dir) (file/delete-dir scratch-dir) nil)
    (os/exit 0))
  nil)

(file/mkdir-all cas-dir)
(file/mkdir-all scratch-dir)

(def conn (sqlite:open db))
(ensure-schema conn)
(ensure-case-schema conn)

(if (get opts :promote) (do-promote conn opts) nil)

; --import merges another store's runs into this one and exits. It records no
; run of its own: nothing ran here (docs/test-store.md).
(if (get opts :import)
  (begin
    (do-import conn (get opts :import))
    (sqlite:close conn)
    (os/exit 0))
  nil)

; --query / --summary: inspect an existing session DB and exit (never re-run).
(if (get opts :query)
  (begin
    (run-query conn (get opts :query))
    (sqlite:close conn)
    (os/exit 0))
  nil)
(if (get opts :summary)
  (let [rid (latest-run-id conn)]
    (if rid (print-summary conn rid) (eprintln "elle test: no runs in " db))
    (sqlite:close conn)
    (os/exit 0))
  nil)

(warn-if-truncated conn)

; The run's build is the runner's own: the key the rig's `elle/build` answers,
; read through `eval` because a user build has no such primitive and the
; runner compiles under both. Every child of --isolate is this executable, so
; the key holds for them; a child under --host is another program, and the
; run has no build (docs/ratchet.md).
(assign
  run-build
  (if host-program
    nil
    (let [[ok? key] (protect (eval '(elle/build)))]
      (if ok? key nil))))

; Every ledger under tests/ledger in the working directory, as the run's build
; sees it, keyed by producer; loaded once, because a run reads a ledger and
; only --repin writes one. A run with no build loads none.
(assign
  ledgers
  (if (and run-build (file/exists? "tests/ledger"))
    (ledger:load-dir "tests/ledger" run-build)
    @{}))

; The build an adopted row names: none on the reference build, whose rows
; carry no :build, and the run's build anywhere else, so a reading never pins
; another build (docs/ratchet.md).
(assign adopting-build (if (= run-build ledger:reference-build) nil run-build))

(when (and (get opts :repin) (nil? run-build)) (refuse-repin-without-build))

; n_selected, the code state and the pid land at insert, and everything else
; about the row is written at completion. So an unfinished run's row still says
; how much work was planned and which commit, worktree and machine it was
; planned on. It also names the process to ask whether it is still working.
(def ident (run-identity))
(sqlite:exec conn
             "INSERT INTO run (tiers, n_selected, git_commit, git_dirty, tree_hash, worktree, boot_fingerprint, elle_version, build_profile, host, argv, run_key, pid, build) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)"
             [(if isolate-flags "process" (tiers-str active-tiers))
              (+ (length (get opts :paths)) (length (get opts :eval)))
              (get ident :commit) (get ident :dirty) (get ident :tree)
              (get ident :worktree) (get ident :boot) (get ident :version)
              (get ident :profile) (get ident :host) (get ident :argv)
              (get ident :key) (get ident :pid) (get ident :build)])
(def run-id (last-rowid conn))

; The run's wall time starts at its insert, so it covers every file and
; nothing of the summary (docs/test-cost.md).
(def run-t0 (clock/monotonic))

(defn run-cost-now []
  "What the run has cost so far, in the order the run columns bind it: the
   wall time since insert in ms, then from sys/rusage the process's peak in
   KiB and its user and kernel CPU time in ms. The process runs every worker,
   the JIT's thread and the I/O pool, so the rusage covers them all."
  (let [u (sys/rusage)]
    [(integer (* 1000 (- (clock/monotonic) run-t0))) (get u :max-rss-kb)
     (/ (get u :user-us) 1000) (/ (get u :sys-us) 1000)]))

; One file boundary: write the cost so far into the run row. The OOM killer
; leaves no chance to write at death, so a run that dies keeps the reading
; its last finished file took (docs/test-cost.md).
(defn cost-mark [conn run-id]
  (sqlite:exec conn
               "UPDATE run SET wall_ms = ?1, max_rss_kb = ?2, cpu_user_ms = ?3, cpu_sys_ms = ?4 WHERE id = ?5"
               [...(run-cost-now) run-id]))

; What the runner's own heap reads before the first file. Every later reading
; is taken at a file boundary and charged to the file that boundary closes
; (docs/test-gauges.md).
(def gauge-prev (gauge-baseline))

(defn charge-skips-from? [statuses i n]
  "Whether every one of STATUSES from index I to N is a skip."
  (or (= i n)
      (and (= (get statuses i) :skip) (charge-skips-from? statuses (+ i 1) n))))

(defn charge-skipped-every-tier? [statuses]
  "Whether a file's STATUSES say it skipped on every tier. An index walk, so
   the answer allocates nothing inside a charge's window."
  (let [n (length statuses)]
    (and (> n 0) (charge-skips-from? statuses 0 n))))

; Run FILE in-process a second time, and record what that run left live on the
; runner's heap. The window opens after the first run's rows are written and
; closes once the second run's are, so it holds the second run alone. A run
; that skipped on every tier records nothing (docs/test-gauges.md). Its
; statuses are read down to a boolean before the window closes, so the list
; is not live at the reading. Each end reads `arena/count` alone: a table of
; every gauge would charge the file its entries.
(defn charge-file [conn run-id file]
  (let [before (arena/count)
        skipped (charge-skipped-every-tier?
                  (parameterize ((*form-budget-ms* (budget-for file)))
                    (process-file conn run-id file)))
        after (arena/count)]
    (unless skipped (record-charge conn run-id file (- after before)))))

; Run every file/eval for its side effect: each writes its result rows to the DB.
; We do NOT aggregate the returned status lists in memory — for a large corpus
; that built a list one recursive `flat` per file deep and blew the VM's call
; depth. The tally is a GROUP BY over the rows we just wrote (the DB is the
; source of truth anyway), so it is independent of corpus size.
(each f in (get opts :paths)
  (parameterize ((*form-budget-ms* (budget-for f)))
    (handing-cases conn run-id f
                   (fn []
                     (if isolate-flags
                       (process-file-isolated conn run-id f isolate-flags)
                       (process-file conn run-id f)))))
  (when charging (charge-file conn run-id f))
  (when isolate-flags (record-residue conn run-id f))
  (gauge-mark conn run-id gauge-prev f)
  (window-gauge-mark conn run-id f)
  (cost-mark conn run-id))
(each e in (get opts :eval)
  (process-eval conn run-id e)
  (gauge-mark conn run-id gauge-prev "<eval>")
  (window-gauge-mark conn run-id "<eval>")
  (cost-mark conn run-id))

(def nfail (count-status conn run-id :fail))
(def npass (count-status conn run-id :pass))
(def nskip (count-status conn run-id :skip))
(def ndiverge (count-status conn run-id :diverge))
(def ntimeout (count-status conn run-id :timeout))
(def nbad-readings (count-gating-readings conn run-id))

; Counters, the final cost and finished_at land in ONE statement: the
; completion stamp. A run row without it was killed mid-flight and reads as
; truncated everywhere (docs/test-runner.md).
(sqlite:exec conn
             "UPDATE run SET n_pass = ?1, n_fail = ?2, n_skip = ?3, n_diverge = ?4, n_timeout = ?5, wall_ms = ?6, max_rss_kb = ?7, cpu_user_ms = ?8, cpu_sys_ms = ?9, finished_at = datetime('now') WHERE id = ?10"
             [npass nfail nskip ndiverge ntimeout ...(run-cost-now) run-id])
; Always render the run: the tally, plus every problem row with its reason — so
; you read results here, not by hand-writing SQLite (use --query to drill in).
(print-summary conn run-id)
; `--repin` moves the ledgers after the run is recorded, so the rows keep the
; verdicts the run earned against the ledger as it was (docs/test-cli.md).
(when (get opts :repin) (repin-ledgers))
(sqlite:close conn)
; Gate exit: zero iff no form failed, no tier diverged, nothing timed out, and
; every judged reading is ok. A skip is fine; a timeout (a test that never
; finished) gates non-zero, and so does a reading past its bound
; (docs/ratchet.md).
(os/exit (if (or (> nfail 0) (> ndiverge 0) (> ntimeout 0) (> nbad-readings 0))
           1
           0))
