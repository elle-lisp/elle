(elle/epoch 22)
; audited: 2026-12-15
; The checks the file tests share: an error of one kind, an :io-error that names its path, and a path's permission bits.
; docs/io/files.md
; tests/lang/overview.md

(fn []
  (defn fails-with [kind thunk]
    "Run THUNK, and answer the error it signals after checking its KIND."
    (let [[ok? err] (protect (thunk))]
      (assert (not ok?) (string "expected an error of kind " kind))
      (assert (= (get err :error) kind) (string "the kind is " kind ": " err))
      err))

  (defn names-path [path thunk]
    "Run THUNK, which fails with :io-error, and check that its :path is PATH."
    (let [err (fails-with :io-error thunk)]
      (assert (= (get err :path) path) (string "the error names " path))))

  (defn mode-of [path]
    "The permission bits of what PATH names, through a symlink."
    (bit/and (get (file/stat path) :permissions) 0o7777))

  {:fails-with fails-with :names-path names-path :mode-of mode-of})
