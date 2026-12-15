(elle/epoch 22)
; audited: 2026-12-15
; file/chmod, file/chown, file/lchown, file/set-times, the access probes, the :mode a new entry takes, and the process's IDs.
; docs/io/permissions.md

(def {:fails-with fails-with :names-path names-path :mode-of mode-of}
  ((import "./file/check")))

; ── The process's IDs ─────────────────────────────────────────────────

(assert (integer? (sys/uid)) "sys/uid answers an integer")
(assert (integer? (sys/gid)) "sys/gid answers an integer")
(assert (integer? (sys/euid)) "sys/euid answers an integer")
(assert (>= (sys/uid) 0) "a user ID is never negative")
(fails-with :arity-error (fn [] (apply sys/uid [1])))
(let [f (fiber/new (fn [] (sys/euid)) |:ambient :error| :deny |:ambient|)]
  (fiber/resume f)
  (assert (= (get (fiber/value f) :primitive) "sys/euid")
          "the IDs are ambient state"))

(with-temp-dir dir
  (let [p (path/join dir "file")
        link (path/join dir "link")
        missing (path/join dir "missing")]
    (file/write p "x")
    (file/symlink p link)

    ; ── file/chmod ────────────────────────────────────────────────────
    (assert (= (file/chmod p 0o640) true) "chmod answers true")
    (assert (= (mode-of p) 0o640) "chmod sets the bits exactly")
    (assert (= (file/chmod p 0o777) true))
    (assert (= (mode-of p) 0o777) "the umask does not touch a chmod")
    (assert (= (file/chmod link 0o600) true))
    (assert (= (mode-of p) 0o600) "chmod follows a symlink")
    (fails-with :argument-error (fn [] (file/chmod p 0o10000)))
    (fails-with :argument-error (fn [] (file/chmod p -1)))
    (fails-with :type-error (fn [] (file/chmod p "644")))
    (fails-with :type-error (fn [] (file/chmod 42 0o644)))
    (names-path missing (fn [] (file/chmod missing 0o644)))

    ; ── file/chown and file/lchown ────────────────────────────────────
    (assert (= (get (file/stat p) :uid) (sys/euid))
            "a new file belongs to the effective user")
    (assert (= (file/chown p (sys/euid) nil) true) "a file may stay its owner's")
    (assert (= (file/chown p nil nil) true) "nil leaves both IDs as they are")
    (assert (= (file/chown p nil (get (file/stat p) :gid)) true)
            "the owner may keep the group")
    (assert (= (file/lchown link nil (get (file/lstat link) :gid)) true))
    (let [dangling (path/join dir "dangling")]
      (file/symlink missing dangling)
      (assert (= (file/lchown dangling (sys/euid) nil) true)
              "lchown changes the link, which is there")
      (names-path dangling (fn [] (file/chown dangling (sys/euid) nil))))
    (fails-with :type-error (fn [] (file/chown p "me" nil)))
    (fails-with :type-error (fn [] (file/chown p nil "us")))
    (fails-with :argument-error (fn [] (file/chown p -1 nil)))
    (fails-with :argument-error (fn [] (file/chown p 4294967295 nil)))
    (fails-with :argument-error (fn [] (file/chown p nil 4294967296)))
    (names-path missing (fn [] (file/chown missing (sys/euid) nil)))
    (names-path missing (fn [] (file/lchown missing (sys/euid) nil)))

    ; ── file/set-times ────────────────────────────────────────────────
    (assert (= (file/set-times p :accessed 1000000000 :modified 1500000000.25)
               true))
    (assert (= (get (file/stat p) :accessed) 1000000000.0) "the access time")
    (assert (= (get (file/stat p) :modified) 1500000000.25)
            "the modification time, with its fraction")
    (file/set-times p :modified 1600000000)
    (assert (= (get (file/stat p) :accessed) 1000000000.0)
            "a key left out stays")
    (assert (= (get (file/stat p) :modified) 1600000000.0))
    (assert (= (file/set-times p) true) "no key changes nothing")
    (assert (= (get (file/stat p) :modified) 1600000000.0))
    (file/set-times link :modified 1700000000)
    (assert (= (get (file/stat p) :modified) 1700000000.0)
            "set-times follows a symlink")
    (fails-with :type-error (fn [] (file/set-times p :accessed "now")))
    (fails-with :argument-error (fn [] (file/set-times p :modified (/ 1.0 0.0))))
    (fails-with :argument-error (fn [] (file/set-times p :created 1)))
    (names-path missing (fn [] (file/set-times missing :modified 1)))

    ; ── The access probes ─────────────────────────────────────────────
    (file/chmod p 0o644)
    (assert (= (path/readable? p) true) "the owner reads 0o644")
    (assert (= (path/writable? p) true) "the owner writes 0o644")
    (assert (= (path/executable? p) false) "0o644 grants no execute bit")
    (file/chmod p 0o755)
    (assert (= (path/executable? p) true) "0o755 grants it")
    (assert (path/executable? dir) "a directory this process made is searchable")
    ; A privileged process reads and writes anything, so the refusals are
    ; this process's own only when it holds no privilege.
    (unless (= (sys/euid) 0)
      (file/chmod p 0o000)
      (assert (= (path/readable? p) false) "0o000 refuses a read")
      (assert (= (path/writable? p) false) "0o000 refuses a write")
      (file/chmod p 0o600))
    (each probe [path/readable? path/writable? path/executable?]
      (assert (= (probe missing) false) "a path it cannot reach answers false")
      (fails-with :type-error (fn [] (probe 42))))

    ; ── :mode on the calls that make an entry ─────────────────────────
    (let [d (path/join dir "private")]
      (assert (= (file/mkdir d :mode 0o700) true))
      (assert (= (mode-of d) 0o700) "mkdir takes its :mode"))
    (let [kept (path/join dir "kept")]
      (file/mkdir kept)
      (file/chmod kept 0o755)
      (assert (= (file/mkdir-all (path/join kept "a" "b") :mode 0o700) true))
      (assert (= (mode-of (path/join kept "a")) 0o700) "each directory it makes")
      (assert (= (mode-of (path/join kept "a" "b")) 0o700))
      (assert (= (mode-of kept) 0o755) "and none already there"))
    (let [plain (path/join dir "plain")
          wide (path/join dir "wide")]
      (file/mkdir plain)
      (file/mkdir wide :mode 0o777)
      (assert (= (mode-of plain) (mode-of wide))
              "a mkdir with no :mode takes 0o777 less the umask"))
    (let [made (path/join dir "made")
          opened (path/join dir "opened")]
      (file/create-new made)
      (port/close (port/open opened :write))
      (assert (= (mode-of made) (mode-of opened))
              "create-new with no :mode takes what port/open gives a file"))
    (let [f (path/join dir "lock")]
      (file/create-new f :mode 0o600)
      (assert (= (mode-of f) 0o600) "create-new takes its :mode"))
    (let [fifo (path/join dir "fifo")]
      (file/mkfifo fifo :mode 0o600)
      (assert (= (mode-of fifo) 0o600) "mkfifo takes its :mode"))
    (fails-with :type-error (fn [] (file/mkdir (path/join dir "c") :mode "rwx")))
    (fails-with :argument-error (fn []
                                  (file/mkdir (path/join dir "c") :mode 0o10000)))
    (fails-with :argument-error (fn [] (file/mkdir (path/join dir "c") :bogus 1)))
    (fails-with :argument-error (fn []
                                  (file/mkdir-all (path/join dir "c") :mode -1)))
    (assert (not (path/exists? (path/join dir "c")))
            "a refused mkdir makes nothing")))
