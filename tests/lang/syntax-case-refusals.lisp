(elle/epoch 20)
# audited: 2026-12-01
# syntax-case refuses a malformed call, clause or pattern, and fails the compile at its node.
# docs/macros/syntax-case.md

(defn refusal [src]
  "The message of the compile error SRC draws."
  (let [[ok? err] (protect (compile/whole-module src "<test>"))]
    (assert (not ok?) (string "the compile refuses " src))
    (get err :message)))

(defn refuses? [src words]
  "Whether the compile of SRC fails with a message that holds WORDS."
  (string/contains? (refusal src) words))

(assert (refuses? "(syntax-case)" "Macro 'syntax-case' expects")
        "a call needs a syntax object")
(assert (refuses? "(syntax-case 1)"
                  "macro 'syntax-case': wants at least one clause")
        "a call needs a clause")

(def no-clause "macro 'syntax-case': a clause must be (pattern body...)")
(assert (refuses? "(syntax-case 1 42)" no-clause) "a clause is a list")
(assert (refuses? "(syntax-case 1 (x))" no-clause) "a clause has a body")
(assert (refuses? "(syntax-case 1 (x when true))" no-clause)
        "a guarded clause has a body")
(assert (refuses? "(syntax-case 1 'x)" no-clause) "a quoting form is no clause")

(def bad-literal "macro 'syntax-case': (literal sym) takes one symbol")
(assert (refuses? "(syntax-case 1 ((literal) 1))" bad-literal)
        "(literal) names no symbol")
(assert (refuses? "(syntax-case 1 ((literal 1) 1))" bad-literal)
        "(literal 1) names no symbol")
(assert (refuses? "(syntax-case 1 ((literal a b) 1))" bad-literal)
        "(literal a b) names two")

(assert (refuses? "(syntax-case 1 ([a] 1))"
                  "macro 'syntax-case': a pattern is _, a name, a literal, (literal sym) or a list")
        "an array is no pattern")
(assert (refuses? "(syntax-case 1 ((x x) x))"
                  "macro 'syntax-case': a clause names a pattern variable twice")
        "a clause binds a name once")

# Counter-factual: each name below passed to match as written reads as part
# of the pattern, so (a & b) would match a list of one or more.
(def marker
  "macro 'syntax-case': no pattern variable is named &, &rest, . or or")
(each src in ["(syntax-case 1 ((a & b) a))" "(syntax-case 1 ((a &rest b) a))"
              "(syntax-case 1 ((a . b) a))" "(syntax-case 1 ((or a) a))"
              "(syntax-case 1 (or 1))"]
  (assert (refuses? src marker) src))

(assert (refuses? "(syntax-case 1 (_ 1) (2 2))" "unreachable match arm 2")
        "a clause that earlier clauses cover fails the compile")
