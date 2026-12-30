(elle/epoch 22)
;; audited: 2026-12-30
;; `elle rewrite` names each forward read the epoch 18 rule refuses, leaves that file as written, and exits 1.
;; tests/cli/overview.md
;; docs/epochs.md
;; docs/epochs/bodies.md
;;
;; The counter-factual: the tool named the read, stamped the current epoch on
;; the file and exited 0. The file then compiled under no epoch, and nothing
;; recorded the one its author wrote it for.

(include-file "../runner/lib/harness.lisp")

; `g` is read at 2:16, before its def.
(def forward "(elle/epoch 17)\n(def f (fn [] (g)))\n(def g (fn [] 1))\n(f)\n")
(def fixed "(elle/epoch 17)\n(def g (fn [] 1))\n(def f (fn [] (g)))\n(f)\n")

(with-temp-dir dir
  (def @n 0)

  (defn rewrite [flags source &opt files]
    "Write SOURCE as old.lisp in a directory of its own, with each of FILES,
     a name and its text, beside it, and run `elle rewrite FLAGS` on it.
     Answer the run, the file's path as :path, and its text after as :after."
    (assign n (+ n 1))
    (let [home (path/join dir (string "case-" n))]
      (file/mkdir-all home)
      (each [name text] (or files [])
        (write-fixture home name text))
      (let [path (write-fixture home "old.lisp" source)
            r (elle-run ["rewrite" ...flags path])]
        (put (put r :path path) :after (slurp path)))))

  (defn silent [source what &opt files]
    (let [r (rewrite ["--dry-run"] source files)]
      (assert (= r:exit 0) (string what ": exit " r:exit))
      (assert (empty? r:err) (string what ": " r:err))))

  (defn refused [flags source at what]
    "Require that the run names a read AT its place in SOURCE, changes nothing,
     claims no edit, and exits 1."
    (let [r (rewrite flags source)]
      (assert (string/contains? r:err (string r:path ":" at ": "))
              (string what ": the note names the read at " at ": " r:err))
      (assert (= r:exit 1) (string what ": exit " r:exit))
      (assert (= r:after source) (string what ": the file is now " r:after))
      (assert (empty? r:out) (string what ": no edit is claimed: " r:out))))

  ; The counter-factual named the def at 4:11, as one the epoch 17 rule left.
  (eprintln "scenario: a def outside a body is not named")
  (silent "(elle/epoch 16)\n(defn f [c]\n  (g x)\n  (when c (def x 1)))\n"
          "epoch 17 carries no rule to name it")

  (eprintln "scenario: a file with a forward read stays as written, in each mode")
  (each flags in [[] ["--check"] ["--dry-run"]]
    (refused flags forward "2:16" (string "elle rewrite " flags)))

  ; An edit before the read on its line moves the read in the rewritten text.
  (eprintln "scenario: a note points into the file as its author wrote it")
  (refused []
           "(elle/epoch 17)\n(def f (fn [] [syntax->datum g]))\n(def g 1)\n(f)\n"
           "2:30" "a renamed symbol before the read")

  ; The counter-factual made no edit here, so it dropped the note and exited 0.
  (eprintln "scenario: a file that declares no epoch, read under --from")
  (refused ["--from" "17"] "(def f (fn [] (g)))\n(def g (fn [] 1))\n(f)\n"
           "1:16" "elle rewrite --from 17")

  (eprintln "scenario: the author fixes the read, and the file is rewritten")
  (let [r (rewrite [] fixed)]
    (assert (= r:exit 0) (string "the fixed file: " r:err))
    (assert (string/starts-with? r:after
                                 (string "(elle/epoch " (elle/epoch) ")"))
            (string "the fixed file has the current tag: " r:after)))

  (eprintln "scenario: one refused file keeps no other file back")
  (let [other (write-fixture dir "other.lisp" fixed)
        r (rewrite [other] forward)]
    (assert (= r:exit 1) (string "one file is refused, so exit 1: " r:exit))
    (assert (= r:after forward) "the refused file stays as written")
    (assert (not (= (slurp other) fixed)) "the other file is rewritten"))

  (eprintln "scenario: elle fmt formats a refused file and keeps its tag")
  (let [path (write-fixture dir "fmt.lisp"
                            "(elle/epoch 17)\n(def f   (fn [] (g)))\n(def g (fn [] 1))\n(f)\n")
        r (elle-run ["fmt" path])]
    (assert (= r:exit 0) (string "elle fmt: " r:err))
    (assert (= (slurp path) forward)
            (string "the layout alone changes: " (slurp path))))

  ; The counter-factual named the read in the included file at the include.
  (eprintln "scenario: a read inside a macro call or an include is not named")
  (silent "(elle/epoch 17)\n(defn f [] (g))\n(defn g [] 1)\n(f)\n"
          "the rule reads no part of a macro call")
  (silent "(elle/epoch 17)\n(include-file \"lib.lisp\")\n(def gun (fn [n] n))\n(shoot)\n"
          "the rule reads no included file"
          [["lib.lisp" "(def shoot (fn [] (gun 1)))\n"]]))

(eprintln "all rewrite-notes scenarios passed")
