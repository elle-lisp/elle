(elle/epoch 22)
; audited: 2026-12-05
; A watcher reports a new file, a write to an existing file, and nothing
; below a path watched without :recursive, each naming the path it saw.

; ── Setup ───────────────────────────────────────────────────────────────
; Watch a fresh subdir of a scratch temp dir — no stale state to clear,
; and the whole tree is removed at the end.
(def scratch (file/mktempdir))
(def dir (path/join scratch "watched"))
(create-directory dir)

(defn names? [events suffix]
  "Whether an event in EVENTS names a path that ends in SUFFIX."
  (any? (fn [e] (string/ends-with? (get e :path) suffix)) events))

(defn seen-within [w suffix]
  "Read batches from W until an event names a path ending in SUFFIX.
   Answers the batches read before it, or nil after 5 seconds. An earlier
   write can leave a batch behind, so the first batch need not hold it."
  (ev/timeout 5
              (fn []
                (def before @[])
                (block :seen
                  (forever
                    (let [events (watch-next w)]
                      (when (names? events suffix) (break :seen (freeze before)))
                      (push before events)))))))

; ── Basic: create file, receive event ───────────────────────────────────
(def w (watch))
(watch-add w dir)

; Spawn writer and watcher concurrently
(def writer
  (ev/spawn (fn []
              (ev/sleep 0.1)
              (spit (string dir "/a.txt") "hello"))))

(def watcher (ev/spawn (fn [] (watch-next w))))

(def events (ev/join watcher))
(ev/join writer)

(assert (not (empty? events)) "got events")
; FSEvents can join a file's creation and its first write into one event.
(assert (contains? |:create :modify| (get (first events) :kind))
        "event is create or modify")

; ── Second event: create another file ──────────────────────────────────
(def writer2
  (ev/spawn (fn []
              (ev/sleep 0.1)
              (spit (string dir "/b.txt") "world"))))

(def watcher2 (ev/spawn (fn [] (watch-next w))))

(def events2 (ev/join watcher2))
(ev/join writer2)

(assert (not (empty? events2)) "got second event")

; ── A write to an existing file names that file ────────────────────────
; The trap: a watch that hears only a directory's entries sees a new file
; and misses this write. kqueue on macOS did; this check failed there.
(def writer3
  (ev/spawn (fn []
              (ev/sleep 0.1)
              (spit (string dir "/a.txt") "changed"))))

(def seen3 (seen-within w "/a.txt"))
(ev/join writer3)

(assert (not (nil? seen3))
        "a write to an existing file gives an event naming it")

(watch-close w)

; ── A watch that is not recursive stays at its own entries ─────────────
; FSEvents watches every path recursively, so the watcher drops what lies
; deeper. A write below the path must not be reported; the write after it,
; at the path's own level, ends the wait.
(def flat (path/join scratch "flat"))
(create-directory flat)
(create-directory (path/join flat "sub"))

(def w2 (watch))
(watch-add w2 flat {:recursive false})

(def writer4
  (ev/spawn (fn []
              (ev/sleep 0.1)
              (spit (string flat "/sub/deep.txt") "below")
              (ev/sleep 0.1)
              (spit (string flat "/top.txt") "level"))))

(def seen4 (seen-within w2 "/top.txt"))
(ev/join writer4)

(assert (not (nil? seen4)) "a write at the path's own level is reported")
(assert (not (any? (fn [events] (names? events "/deep.txt")) seen4))
        "a write below a path watched without :recursive is not reported")

; ── Close and cleanup ──────────────────────────────────────────────────
(watch-close w2)
(file/delete-dir-all scratch)
