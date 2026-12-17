(elle/epoch 22)
; audited: 2026-12-17
; Denying :fs stops each call that resolves a path, and the denial names the call.
; docs/signals/capabilities.md
; tests/lang/caps-fs.lisp

(def root (file/mktempdir))

(defn denied-primitive-name [body]
  (let [f (fiber/new body |:fs :error| :deny |:fs|)]
    (fiber/resume f)
    (assert (= (fiber/status f) :paused) "a filesystem syscall is denied")
    (get (fiber/value f) :primitive)))

(assert (= "path/exists?" (denied-primitive-name (fn [] (path/exists? root))))
        "path/exists? reaches the filesystem and is denied")
(assert (= "path/cwd" (denied-primitive-name (fn [] (path/cwd))))
        "path/cwd reaches the filesystem and is denied")
(assert (= "path/canonicalize"
           (denied-primitive-name (fn [] (path/canonicalize root))))
        "path/canonicalize reaches the filesystem and is denied")

; Each call that sets permissions, owners or times, makes a link or an entry,
; or reads a link, a filesystem or an access right resolves its path, so the
; denial stops it and names it. Counterfactual: a call declared without :fs
; runs here, and mktemp leaves a file in the temp root.
(each [name thunk] [["file/chmod" (fn [] (file/chmod root 0o700))]
                    ["file/chown" (fn [] (file/chown root nil nil))]
                    ["file/lchown" (fn [] (file/lchown root nil nil))]
                    ["file/set-times" (fn [] (file/set-times root :modified 0))]
                    ["file/truncate" (fn [] (file/truncate root 0))]
                    ["file/symlink"
                     (fn [] (file/symlink root (path/join root "s")))]
                    ["file/readlink" (fn [] (file/readlink root))]
                    ["file/link" (fn [] (file/link root (path/join root "l")))]
                    ["file/mkfifo" (fn [] (file/mkfifo (path/join root "f")))]
                    ["file/create-new"
                     (fn [] (file/create-new (path/join root "n")))]
                    ["file/statvfs" (fn [] (file/statvfs root))]
                    ["file/mktemp" (fn [] (file/mktemp))]
                    ["path/readable?" (fn [] (path/readable? root))]
                    ["path/writable?" (fn [] (path/writable? root))]
                    ["path/executable?" (fn [] (path/executable? root))]]
  (assert (= name (denied-primitive-name thunk))
          (string name " is denied under :deny |:fs|")))

(file/delete-dir-all root)
(println "caps-fs-calls: OK")
