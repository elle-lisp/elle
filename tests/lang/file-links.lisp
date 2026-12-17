(elle/epoch 22)
; audited: 2026-12-15
; file/symlink, file/readlink and file/link: what each makes or reads, and the path each error names.
; docs/io/files.md

(def {:fails-with fails-with :names-path names-path} ((import "./file/check")))

(with-temp-dir dir
  (let [target (path/join dir "target")
        soft (path/join dir "soft")
        hard (path/join dir "hard")
        missing (path/join dir "missing")]
    (file/write target "hello")

    ; ── file/symlink and file/readlink ────────────────────────────────
    (assert (= (file/symlink target soft) true) "symlink answers true")
    (assert (= (file/readlink soft) target) "readlink answers the target")
    (assert (get (file/lstat soft) :is-symlink) "the link is a symlink")
    (assert (= (file/read soft) "hello") "a read goes through the link")
    (let [relative (path/join dir "relative")]
      (file/symlink "../elsewhere/x" relative)
      (assert (= (file/readlink relative) "../elsewhere/x")
              "the target is kept as it was written, and need not exist")
      (assert (not (path/exists? relative)) "a dangling link names nothing"))
    (names-path soft (fn [] (file/symlink target soft)))
    (names-path (path/join missing "link")
                (fn [] (file/symlink target (path/join missing "link"))))
    (names-path target (fn [] (file/readlink target)))
    (names-path missing (fn [] (file/readlink missing)))
    (fails-with :type-error (fn [] (file/symlink 42 soft)))
    (fails-with :type-error (fn [] (file/symlink target 42)))
    (fails-with :type-error (fn [] (file/readlink 42)))
    (fails-with :arity-error (fn [] (apply file/readlink [soft soft])))

    ; ── file/link ─────────────────────────────────────────────────────
    (assert (= (file/link target hard) true) "link answers true")
    (assert (= (get (file/stat target) :nlinks) 2) "two names, one file")
    (assert (= (get (file/stat hard) :inode) (get (file/stat target) :inode)))
    (file/append hard " world")
    (assert (= (file/read target) "hello world")
            "a write through one name shows in the other")
    (file/delete target)
    (assert (= (file/read hard) "hello world")
            "the file outlives its first name")
    (names-path missing (fn [] (file/link missing (path/join dir "to"))))
    (names-path hard (fn [] (file/link hard soft)))
    (fails-with :type-error (fn [] (file/link hard 42)))))
