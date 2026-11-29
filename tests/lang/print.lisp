(elle/epoch 19)
# audited: 2026-11-29
# println, print and their stderr twins write their arguments, respect a rebound *stdout*, and print an improper pair with its dot.
# docs/stdlib.md

# ── println / print ──────────────────────────────────────────────────

(println "hello from println")
(print "no newline: ")
(println "after print")
(println)

# ── eprintln / eprint ────────────────────────────────────────────────

(eprintln "this goes to stderr")
(eprint "stderr no newline: ")
(eprintln "after eprint")

# ── multiple args ────────────────────────────────────────────────────

(println "count: " 42 " done")
(eprintln "error code: " 99)

# ── *stdout* rebinding ──────────────────────────────────────────────

(with-temp-dir dir
  (let [path (path/join dir "redirect.txt")
        out (port/open path :write)]
    (parameterize ((*stdout* out))
      (println "captured line")
      (println (pair 1 2)))
    (port/close out)
    (assert (= (file/read path) "captured line\n(1 . 2)\n")
            "println respects *stdout* rebinding, and prints a pair's dot")))

# ── an improper pair ─────────────────────────────────────────────────

# A pair whose tail is not a list prints the tail after a dot, so
# `(pair 1 2)` and `(list 1 2)`, which are not equal, never print alike.
# `string`, `string/format` and the REPL print the same text.
(assert (= (string (pair 1 2)) "(1 . 2)") "a pair prints its dot")
(assert (not (= (string (pair 1 2)) (string (list 1 2))))
        "an improper pair and a list print apart")
(assert (= (string (pair 1 (pair 2 3))) "(1 2 . 3)")
        "a longer improper list prints one dot, before its tail")
(assert (= (string (pair (pair 1 2) 3)) "((1 . 2) . 3)")
        "a pair in the head prints its own dot")
(assert (= (string (list 1 (pair 2 3))) "(1 (2 . 3))")
        "a proper list holding a pair prints no dot of its own")
(assert (= (string (pair 1 2)) (string/format "{}" (pair 1 2)))
        "string and string/format print a pair alike")

(println "all print tests passed")
