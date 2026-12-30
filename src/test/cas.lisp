(elle/epoch 22)
; audited: 2026-12-30
;; elle test — the content-addressed store of artifacts beside the session DB,
;; and the asset rows that name what it holds.
;; docs/test-runner.md
;; docs/test-store.md
;;
;; A fragment of one module (see store.lisp).

; Artifacts live on disk under `cas-dir` (a sibling of the session DB),
; content-addressed and zstd-compressed; the DB stores only the
; hash/size/codec. Identical artifacts across forms, tiers, and runs dedup to
; one file. `cas-addr` reuses the SAME builtin hash the runner uses for form
; identity (64-bit, build-stable — all a disposable local cache needs;
; docs/test-runner.md holds the cross-machine upgrade path).
(defn cas-addr [content]
  (string (hash content)))

; Store CONTENT (a string) and return [addr size codec] for its asset row.
; `size` is the UNCOMPRESSED byte length (so SQL reasons about logical size and
; the codec can change without moving the artifact); the write is skipped when
; the addressed file already exists (dedup).
(defn cas-put [content]
  (let [addr (cas-addr content)
        path (string cas-dir "/" addr)
        size (length (bytes content))]
    (if (file-exists? path)
      nil
      (let [p (port/open-bytes path :write)]
        (port/write p (compress:zstd (bytes content)))
        (port/close p)))
    [addr size "zstd"]))

; --dump capture is off (docs/test-runner.md): no
; compile/dumps call, no dump asset rows, no CAS dump files. stdout/stderr
; capture is a separate path, capture-stdio, on the per-form execution.
(defn capture-dumps [src name]
  [])

; Insert one asset row (dump = [kind addr size codec]) for a result.
(defn insert-asset [conn result-id dump]
  (sqlite:exec conn
               "INSERT INTO asset (result_id, kind, hash, size, codec) VALUES (?1,?2,?3,?4,?5)"
               [result-id (get dump 0) (get dump 1) (get dump 2) (get dump 3)]))

(defn insert-assets [conn result-id dumps]
  (each d in dumps
    (insert-asset conn result-id d)))

; CAS-store a result's captured stdout/stderr (only when non-empty, so a silent
; test adds no asset rows) and record them as `stdout`/`stderr` assets.
(defn capture-stdio [conn result-id out-str err-str]
  (when (and out-str (> (length out-str) 0))
    (insert-asset conn result-id (concat ["stdout"] (cas-put out-str))))
  (when (and err-str (> (length err-str) 0))
    (insert-asset conn result-id (concat ["stderr"] (cas-put err-str)))))
