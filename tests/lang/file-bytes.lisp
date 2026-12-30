(elle/epoch 22)
; audited: 2026-12-29
; file/write-bytes and file/append-bytes: the bytes each leaves in a file, the content each refuses, and where each stops.
; docs/io/files.md
;
; The trap: opening a file to write truncates it. A call that checked its
; content after the open would raise the right error and leave an empty file,
; so each refusal below reads the file back.

(def {:fails-with fails-with :names-path names-path} ((import "./file/check")))

(with-temp-dir dir
  (let [f (path/join dir "f")
        missing (path/join dir "missing" "f")]
    ; Every byte value, so a call that decoded or translated any would show.
    (let [every (apply bytes (range 256))]
      (assert (= (file/write-bytes f every) true) "write-bytes answers true")
      (assert (= (file/read-bytes f) every) "each byte value comes back")
      (assert (= (file/append-bytes f (bytes 255 0)) true)
              "append-bytes answers true")
      (assert (= (file/read-bytes f) (concat every (bytes 255 0)))
              "an append adds to the end"))

    (file/write-bytes f (bytes 1 2 3))
    (assert (= (file/read-bytes f) (bytes 1 2 3)) "a write replaces the file")
    (file/append-bytes f (@bytes 4))
    (assert (= (file/read-bytes f) (bytes 1 2 3 4)) "an append takes @bytes")
    (file/write-bytes f (@bytes 5 6))
    (assert (= (file/read-bytes f) (bytes 5 6)) "a write takes @bytes")
    (file/append-bytes f (bytes))
    (assert (= (file/read-bytes f) (bytes 5 6)) "no bytes append nothing")
    (file/write-bytes f (bytes))
    (assert (= (file/size f) 0) "no bytes write an empty file")

    (let [made (path/join dir "made")]
      (file/append-bytes made (bytes 7))
      (assert (= (file/read-bytes made) (bytes 7)) "an append makes the file"))

    ; ── What each refuses ─────────────────────────────────────────────
    (file/write f "kept")
    (each [name call] in [["file/write-bytes" file/write-bytes]
                          ["file/append-bytes" file/append-bytes]]
      (each content in ["text" 42 nil [1 2]]
        (let [err (fails-with :type-error (fn [] (call f content)))]
          (assert (string/contains? (get err :message) name)
                  (string "the error names " name))
          (assert (string/contains? (get err :message) "expected bytes")
                  "and what it takes")))
      (fails-with :type-error (fn [] (call 42 (bytes 1))))
      (names-path missing (fn [] (call missing (bytes 1))))
      (assert (= (file/read f) "kept")
              (string "a refused " name " writes nothing"))

      ; A denied capability stops the call at its binary open.
      (let [child (fiber/new (fn [] (call f (bytes 1))) |:io :error| :deny |:io|)]
        (fiber/resume child)
        (assert (= (get (fiber/value child) :primitive) "port/open-bytes")
                (string "a denied " name " names port/open-bytes"))))

    ; The text calls refuse bytes in turn.
    (fails-with :type-error (fn [] (file/write f (bytes 1))))
    (fails-with :type-error (fn [] (file/append f (bytes 1))))
    (assert (= (file/read f) "kept") "and leave the file as it was")))
