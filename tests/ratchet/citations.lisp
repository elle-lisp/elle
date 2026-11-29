(elle/epoch 19)
# audited: 2026-11-29
# The lines of source that cite a section of a document, read against tests/ledger/citations.lisp.
# tests/ratchet/overview.md
#
# git grep reads the files git tracks under the working directory, which is the
# repository root, as it is for every path the runner takes.

(def r ((import "std/ratchet")))

# A text reads the same on every build, and the row is one build's.
(unless (= (elle/build) "jit-uring-linux-x86_64")
  (error {:error :gated
          :reason (string "the rig is " (elle/build)
                          ", and the row is jit-uring-linux-x86_64's")}))

# The pattern is built here, so this file does not count itself.
(def pattern (string ".md " "§"))

# git grep -c prints PATH:COUNT for each file that matches, and exits 1 when
# none does.
(def run (subprocess/system "git" ["grep" "-c" "-F" pattern "--" ":!*.md"]))
(assert (or (= (get run :exit) 0) (= (get run :exit) 1))
        (string "git grep exits 0 or 1: " (get run :stderr)))

(def @lines 0)
(each row in (string/split (get run :stdout) "\n")
  (unless (empty? row)
    (let [fields (string/split row ":")]
      (assign lines (+ lines (parse-int (get fields (- (length fields) 1))))))))

(r:read "lines of source citing a section of a document" :lines lines)
