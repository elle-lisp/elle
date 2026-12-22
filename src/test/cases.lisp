(elle/epoch 22)
; audited: 2026-12-13
;; elle test — the failing cases std/check reports: the table, the cases a file is handed as it runs, and the cases a passing file lets go.
;; docs/test-cases.md
;; docs/stdlib/check/store.md
;;
;; A fragment of one module (see store.lisp).

(defn ensure-case-schema [conn]
  "Create check_case, the table of the failing cases std/check reports."
  (sqlite:exec conn
               "CREATE TABLE IF NOT EXISTS check_case (id INTEGER PRIMARY KEY, file TEXT, origin TEXT, choices TEXT, found_run INTEGER, seen_run INTEGER, retired_run INTEGER)"))

; The word, and the space after it, that open the line std/check reports a
; case on (docs/stdlib/check/store.md).
(def case-marker "check-case ")

(defn reported-case [line]
  "The [origin choices] a check-case LINE reports, CHOICES as JSON text, or
   nil when LINE is no such line. A line that opens with the word but holds no
   such object is output a program printed, not a report."
  (when (string/starts-with? line case-marker)
    (let [[ok? c] (protect (json/parse (slice line (length case-marker)
                                         (length line))))]
      (when (and ok? (struct? c) (string? (get c "origin"))
                 (array? (get c "choices")))
        [(get c "origin") (json/serialize (get c "choices"))]))))

(defn record-cases [conn run-id file text]
  "Keep each case TEXT reports for FILE. A live row of the same origin and
   choices is seen again by the run, and any other case adds a live row."
  (each line in (string/split (or text "") "\n")
    (when-let [[origin choices] (reported-case line)]
      (let [hit (sqlite:query conn
                              "SELECT id FROM check_case WHERE file = ?1 AND origin = ?2 AND choices = ?3 AND retired_run IS NULL"
                              [file origin choices])]
        (if (empty? hit)
          (sqlite:exec conn
                       "INSERT INTO check_case (file, origin, choices, found_run, seen_run) VALUES (?1,?2,?3,?4,?4)"
                       [file origin choices run-id])
          (sqlite:exec conn "UPDATE check_case SET seen_run = ?1 WHERE id = ?2"
                       [run-id (get (first hit) :id)]))))))

(defn live-cases [conn file]
  "FILE's live cases as the text (vm/config :check-cases) holds, or nil when
   it has none."
  (let [rows (sqlite:query conn
                           "SELECT origin, choices FROM check_case WHERE file = ?1 AND retired_run IS NULL ORDER BY id"
                           [file])]
    (unless (empty? rows)
      (json/serialize (map (fn [r]
                             {:origin r:origin :choices (json/parse r:choices)})
                           rows)))))

; The file an --isolate child reads its file's cases from while the file runs,
; and nil otherwise. child.lisp's child-argv names it.
(def @case-file nil)

(defn file-passed? [conn run-id file]
  "Whether FILE has results in the run, and every one of them passed."
  (let [r (get (sqlite:query conn
                             "SELECT count(*) AS n, sum(result.status = 'pass') AS ok FROM result JOIN form ON form.hash = result.form_hash WHERE result.run_id = ?1 AND form.file = ?2"
                             [run-id file]) 0)]
    (and (> r:n 0) (= r:n r:ok))))

(defn handing-cases [conn run-id file thunk]
  "Run THUNK, which runs FILE, with FILE's live cases handed to it. The text
   is set on this VM, which each worker inherits, and written to a scratch
   file for an --isolate child. When every result of FILE in the run passed,
   each case FILE was handed and the run did not report again leaves the
   store."
  (let [text (live-cases conn file)]
    (if (nil? text)
      (thunk)
      (let [path (string scratch-dir "/" run-id "_" (hash file) ".cases.json")]
        (file/write path text)
        (vm/config-set :check-cases text)
        (assign case-file path)
        (defer
          (begin
            (vm/config-set :check-cases nil)
            (assign case-file nil)
            (file/delete path))
          (thunk))
        (when (file-passed? conn run-id file)
          (sqlite:exec conn
                       "UPDATE check_case SET retired_run = ?1 WHERE file = ?2 AND retired_run IS NULL AND seen_run < ?1"
                       [run-id file]))))))
