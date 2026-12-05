(elle/epoch 22)
; audited: 2026-12-05
; port/read on a pipe answers the bytes that have arrived, and port/read-exact waits for all of them.
; docs/io.md
;
; The child writes two bytes and then waits on its stdin for a reply, so no
; more bytes can come until this file replies. The counter-factual: a read
; that went on toward its count would wait for bytes the child sends only
; after the reply, and end at its :timeout.

(defn timed-out? [thunk]
  "True when `thunk` signals the :timeout error."
  (let [[ok? err] (protect (thunk))]
    (and (not ok?) (= (get err :error) :timeout))))

(let* [peer (subprocess/exec "/bin/sh"
                             ["-c"
                              "printf ab; read go; printf cd; read go; printf ef"])
       out (get peer :stdout)
       in (get peer :stdin)]
  (assert (= (bytes "ab") (port/read out 64 :timeout 5))
          "a read answers the bytes the peer sent before it waits")
  (port/write in "\n")
  (assert (= (bytes "c") (port/read out 1 :timeout 5))
          "a read answers no more than its count")
  (assert (= (bytes "d") (port/read out 64 :timeout 5))
          "and the next read the rest of what arrived")
  (assert (timed-out? (fn [] (port/read-exact out 2 :timeout 0.3)))
          "read-exact waits for its whole count")
  (port/write in "\n")
  (assert (= (bytes "ef") (port/read out 64 :timeout 5))
          "the bytes after the second reply")
  (assert (nil? (port/read out 64 :timeout 5)) "nil at the end of the stream")
  (subprocess/wait peer))

(with-temp-dir dir
  (let [path (path/join dir "ten.bin")]
    (file/write path "0123456789")
    (let [p (port/open-bytes path :read)]
      (assert (= (bytes "0123") (port/read p 4))
              "a regular file answers the count")
      (assert (= (bytes "456789") (port/read p 64))
              "or what is left before its end")
      (port/close p))))
