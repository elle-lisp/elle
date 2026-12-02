#!/usr/bin/env elle
(elle/epoch 22)
; audited: 2026-12-02
; Port edge cases: a zero-length read or write, a negative count, an empty file, and an empty HTTP body.
; docs/io.md

; Scratch dir for the file-port fixtures; removed in the teardown below.
(def scratch (file/mktempdir))

; ── Setup: TCP server ───────────────────────────────────────────────

(def listener (tcp/listen "127.0.0.1" 0))
(def port-num (parse-int (get (string/split (port/path listener) ":") 1)))

(def server-fiber
  (ev/spawn (fn []
              (forever
                (let [[ok? conn] (protect (tcp/accept listener))]
                  (unless ok? (break nil))
                  (ev/spawn (fn []
                              (defer
                                (protect (port/close conn))
                                (port/write conn "hello world")
                                (port/flush conn)
                                (ev/sleep 5)))))))))

(defn fresh-conn []
  (tcp/connect "127.0.0.1" port-num))

; ── port/read edge cases ────────────────────────────────────────────

; 1. port/read 0 on TCP → empty bytes, no hang
(println "  1. port/read 0 on TCP...")
(let [conn (fresh-conn)]
  (let [result (port/read conn 0)]
    (assert (= (length result) 0) "port/read 0 returns empty")
    (assert (bytes? result) "port/read 0 returns bytes"))
  ; The connection is still usable.
  (let [data (port/read conn 5)]
    (assert (= (string data) "hello") "port still usable after 0-read"))
  (port/close conn))
(println "  1. ok")

; 2. port/read 0 on file → empty bytes
(println "  2. port/read 0 on file...")
(def edge-path (path/join scratch "edge"))
(spit edge-path "abc")
(let [p (port/open edge-path :read)]
  (let [result (port/read p 0)]
    (assert (= (length result) 0) "file port/read 0 returns empty")
    (assert (bytes? result) "file port/read 0 returns bytes"))
  (let [data (port/read p 3)]
    (assert (= (string data) "abc") "file port still usable"))
  (port/close p))
(println "  2. ok")

; 3. port/read negative → error
(println "  3. port/read negative...")
(let [conn (fresh-conn)]
  (let [[ok? err] (protect (port/read conn (- 0 1)))]
    (assert (not ok?) "port/read -1 is error")
    (assert (= err:error :value-error) "port/read -1 error kind"))
  (port/close conn))
(println "  3. ok")

; ── port/write edge cases ───────────────────────────────────────────

; 4. port/write empty string → no-op, returns 0
(println "  4. port/write empty string...")
(let [conn (fresh-conn)]
  (let [n (port/write conn "")]
    (assert (= n 0) "port/write '' returns 0"))
  (port/flush conn)
  (let [data (port/read conn 5)]
    (assert (= (string data) "hello") "port/write '' is no-op"))
  (port/close conn))
(println "  4. ok")

; 5. port/write empty bytes → no-op, returns 0
(println "  5. port/write empty bytes...")
(let [conn (fresh-conn)]
  (let [n (port/write conn (bytes))]
    (assert (= n 0) "port/write empty bytes returns 0"))
  (port/flush conn)
  (let [data (port/read conn 5)]
    (assert (= (string data) "hello") "port/write empty bytes is no-op"))
  (port/close conn))
(println "  5. ok")

; ── port/read-line edge cases ───────────────────────────────────────

; 6. port/read-line on empty file → nil (EOF)
(println "  6. port/read-line on empty file...")
(def empty-path (path/join scratch "empty"))
(spit empty-path "")
(let [p (port/open empty-path :read)]
  (let [result (port/read-line p)]
    (assert (nil? result) "read-line on empty file is nil"))
  (port/close p))
(println "  6. ok")

; ── port/read-all edge cases ──────────────────────────────────────

; 7. port/read-all on empty file → empty string, not nil
(println "  7. port/read-all on empty file...")
(def empty2-path (path/join scratch "empty2"))
(spit empty2-path "")
(let [p (port/open empty2-path :read)]
  (let [result (port/read-all p)]
    (assert (not (nil? result)) "read-all on empty file is not nil")
    (assert (string? result) "read-all on empty file is string")
    (assert (= result "") "read-all on empty file is empty string"))
  (port/close p))
(println "  7. ok")

; 8. port/read-all on empty file (binary) → empty bytes, not nil
(println "  8. port/read-all on empty file (binary)...")
(def empty3-path (path/join scratch "empty3"))
(spit empty3-path "")
(let [p (port/open-bytes empty3-path :read)]
  (let [result (port/read-all p)]
    (assert (not (nil? result)) "read-all binary on empty file is not nil")
    (assert (bytes? result) "read-all binary on empty file is bytes")
    (assert (= (length result) 0) "read-all binary on empty file is empty"))
  (port/close p))
(println "  8. ok")

; ── HTTP empty body response ────────────────────────────────────────

; 9. HTTP response with Content-Length: 0 → no hang
(def http ((import "std/http")))
(def received @[])
(defn handler [request]
  (push received request:body)
  (http:respond 200 ""))

(def http-listener (tcp/listen "127.0.0.1" 0))
(def http-port (parse-int (get (string/split (port/path http-listener) ":") 1)))
(def http-url (string "http://127.0.0.1:" http-port "/test"))
(def http-server (ev/spawn (fn [] (http:serve http-listener handler))))

(println "  9. HTTP empty body response...")
(let [r (http:post http-url "payload")]
  (assert (= r:status 200) "HTTP 200 with empty body")
  (assert (= r:body (bytes)) "body is empty bytes"))
(println "  9. ok")

(ev/abort http-server)
(port/close http-listener)

; ── Teardown ────────────────────────────────────────────────────────

(ev/abort server-fiber)
(port/close listener)
(file/delete-dir-all scratch)

(println "")
(println "all port-edge-cases tests passed.")
