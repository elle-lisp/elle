(elle/epoch 22)
; audited: 2026-12-15
; file/create-new, file/mkfifo, file/truncate, file/statvfs, file/mktemp, and the modes file/mktempdir and file/copy give.
; docs/io/files.md

(def {:fails-with fails-with :names-path names-path :mode-of mode-of}
  ((import "./file/check")))

(with-temp-dir dir
  (let [missing (path/join dir "missing")]

    ; ── file/create-new ───────────────────────────────────────────────
    (let [lock (path/join dir "lock")]
      (assert (= (file/create-new lock) true) "create-new answers true")
      (assert (= (file/size lock) 0) "and makes an empty file")
      (names-path lock (fn [] (file/create-new lock)))
      (let [dangling (path/join dir "dangling")]
        (file/symlink missing dangling)
        (names-path dangling (fn [] (file/create-new dangling)))
        (assert (not (path/exists? missing))
                "a dangling symlink is something there, and nothing is made"))
      (fails-with :type-error (fn [] (file/create-new 42))))

    ; ── file/mkfifo ───────────────────────────────────────────────────
    (let [fifo (path/join dir "fifo")]
      (assert (= (file/mkfifo fifo) true) "mkfifo answers true")
      (assert (= (get (file/lstat fifo) :file-type) "other") "a fifo is no file")
      (names-path fifo (fn [] (file/mkfifo fifo)))
      (names-path (path/join missing "fifo")
                  (fn [] (file/mkfifo (path/join missing "fifo")))))

    ; ── file/truncate ─────────────────────────────────────────────────
    (let [f (path/join dir "cut")]
      (file/write f "0123456789")
      (assert (= (file/truncate f 4) true) "truncate answers true")
      (assert (= (file/read f) "0123") "and discards what lies past the length")
      (file/truncate f 6)
      (assert (= (file/size f) 6) "an extension grows the file")
      (assert (string/starts-with? (file/read f) "0123")
              "and keeps what was there")
      (fails-with :argument-error (fn [] (file/truncate f -1)))
      (fails-with :type-error (fn [] (file/truncate f "4")))
      (names-path missing (fn [] (file/truncate missing 0)))
      (names-path dir (fn [] (file/truncate dir 0))))

    ; ── file/statvfs ──────────────────────────────────────────────────
    (let [fs (file/statvfs dir)]
      (each key [:block-size :blocks :blocks-free :blocks-available :files
                 :files-free :files-available :name-max]
        (assert (integer? (get fs key)) (string key " is an integer"))
        (assert (>= (get fs key) 0) (string key " is never negative")))
      (assert (= (length (keys fs)) 9) "nine keys, and no others")
      (assert (> (get fs :block-size) 0))
      (assert (> (get fs :name-max) 0))
      (assert (<= (get fs :blocks-available) (get fs :blocks-free)
                  (get fs :blocks)))
      (assert (<= (get fs :files-free) (get fs :files)))
      (assert (= (get fs :readonly) false) "a temp root takes writes")
      (names-path missing (fn [] (file/statvfs missing))))

    ; ── file/copy keeps the source's permission bits ──────────────────
    (let [src (path/join dir "src")
          wide (path/join dir "wide")
          quiet (path/join dir "quiet")
          setuid (path/join dir "setuid")]
      (file/write src "data")
      (file/chmod src 0o777)
      (file/copy src wide)
      (assert (= (mode-of wide) 0o777) "the copy's bits are set past the umask")
      (file/chmod src 0o640)
      (file/copy src quiet)
      (assert (= (mode-of quiet) 0o640) "the copy takes the source's bits")
      (file/chmod src 0o4755)
      (assert (= (mode-of src) 0o4755) "the owner may set setuid")
      (file/copy src setuid)
      (assert (= (mode-of setuid) 0o755) "the copy leaves setuid behind"))))

; ── Temporary entries ─────────────────────────────────────────────────

(let [a (file/mktemp)
      b (file/mktemp)
      beside (file/mktempdir)]
  (assert (not (= a b)) "each temporary file has a name of its own")
  (assert (= (path/parent a) (path/parent beside))
          "under the temp root mktempdir uses")
  (assert (= (file/size a) 0) "an empty file")
  (assert (= (mode-of a) 0o600) "that only its owner reads and writes")
  (file/delete a)
  (file/delete b)
  (file/delete-dir beside)
  (fails-with :arity-error (fn [] (apply file/mktemp ["x"]))))

(with-temp-dir dir
  (assert (= (mode-of dir) 0o700) "a temporary directory is its owner's alone"))
