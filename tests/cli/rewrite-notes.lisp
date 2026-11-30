(elle/epoch 20)
## audited: 2026-11-30
## `elle rewrite` names each def the epoch 17 rule leaves, and each forward read the epoch 18 rule refuses.
## tests/cli/overview.md
## docs/epochs/bodies.md

(include-file "../runner/lib/harness.lisp")

(with-temp-dir dir
  (def @n 0)

  (defn dry-run [source &opt files]
    "Write SOURCE as old.lisp in a directory of its own, with each of FILES,
     a name and its text, beside it, and run `elle rewrite --dry-run` on it.
     Answer the run, the file's path as :path, and its text after as :after."
    (assign n (+ n 1))
    (let [home (path/join dir (string "case-" n))]
      (file/mkdir-all home)
      (each [name text] (or files [])
        (write-fixture home name text))
      (let [path (write-fixture home "old.lisp" source)
            r (elle-run ["rewrite" "--dry-run" path])]
        (assert (= r:exit 0) (string "a note is no error; stderr: " r:err))
        (put (put r :path path) :after (slurp path)))))

  (defn silent [source what &opt files]
    (let [r (dry-run source files)]
      (assert (empty? r:err) (string what ": " r:err))))

  # A read before the form reaches the def, so the rule neither moves it into
  # a let nor assigns it.
  (eprintln "scenario: a def the rule leaves is named by line and column")
  (let [source "(elle/epoch 16)\n(defn f [c]\n  (g x)\n  (when c (def x 1)))\n"
        r (dry-run source)]
    (assert (string/contains? r:err (string r:path ":4:11"))
            (string "the note names the def where it stands: " r:err))
    (assert (= r:after source) "a dry run writes nothing"))

  (eprintln "scenario: a def the rule moves is not named")
  (silent "(elle/epoch 16)\n(defn f [c] (when c (def x 1) (g x)))\n"
          "a moved def needs no note")

  (eprintln "scenario: a forward read is named by line and column")
  (let [source "(elle/epoch 17)\n(def f (fn [] (g)))\n(def g (fn [] 1))\n(f)\n"
        r (dry-run source)]
    (assert (and (string/contains? r:err (string r:path ":2:16"))
                 (string/contains? r:err "'g'"))
            (string "the note names the read where it stands: " r:err))
    (assert (= r:after source) "a dry run writes nothing"))

  # The counter-factual named the read in the included file at the include.
  (eprintln "scenario: a read inside a macro call or an include is not named")
  (silent "(elle/epoch 17)\n(defn f [] (g))\n(defn g [] 1)\n(f)\n"
          "the rule reads no part of a macro call")
  (silent "(elle/epoch 17)\n(include-file \"lib.lisp\")\n(def gun (fn [n] n))\n(shoot)\n"
          "the rule reads no included file"
          [["lib.lisp" "(def shoot (fn [] (gun 1)))\n"]]))

(eprintln "all rewrite-notes scenarios passed")
