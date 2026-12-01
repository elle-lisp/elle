# Macros: syntax-case

<!-- audited: 2026-12-01 -->

`syntax-case` matches a syntax object against patterns, and fails the compile at a clause it cannot read.

[syntax.md](syntax.md) states what a syntax object is, and how a pattern reads
one.

## Patterns and clauses

`syntax-case` matches a syntax object against patterns: `_`, a pattern
variable, a literal, `(literal sym)` for a symbol, or a list of patterns. A
literal matches an atom node of its value, at the top or inside a list. A
clause is `(pattern body...)` or `(pattern when guard body...)`, written as a
list or an array.

```lisp
(defmacro classify (stx)
  (syntax-case stx
    ((literal if) :an-if)
    (42 :forty-two)
    ((a 42) :ends-in-forty-two)
    ((a b) :a-pair)
    (_ :other)))

(assert (= (classify if) :an-if))
(assert (= (classify 42) :forty-two))
(assert (= (classify (x 42)) :ends-in-forty-two))
(assert (= (classify (x y)) :a-pair))
(assert (= (classify z) :other))
```

## A macro over match

`syntax-case` is a prelude macro. It writes each clause as an arm of a `match`
over the syntax object, and `(literal sym)` as `'sym`, so a transformer needs
no second form of pattern. A clause therefore matches as a pattern reads a
syntax object ([syntax.md](syntax.md)), and three rules of `match` apply
([match.md](../match.md)):

| Case | Result |
|------|--------|
| No clause matches | `:match-error`, which carries the value |
| A clause that earlier clauses already cover | A compile error |
| A list pattern meets a quoting form | The form matches as a list such as `(quote x)` |

The macro fails the compile at the node for a call with no clause, or for a
clause that is not a pattern and a body. It also refuses a pattern of any other
kind, such as an array, and a `(literal ...)` that holds anything but one
symbol. A clause may name a pattern variable once. A pattern variable may not
be named `&`, `&rest`, `.` or `or`, because `match` reads each of those as part
of a pattern.

```lisp
(defmacro quoted (stx) (syntax-case stx ((a b) (list 'quote a)) (_ :other)))
(assert (= (quoted 'x) 'quote) "a quoting form reads as (quote x)")

(let [[ok? err] (protect (syntax-case (syntax/<-datum nil 5) (1 :one)))]
  (assert (= [ok? (get err :error)] [false :match-error])))

(defn refusal [src]
  (let [[ok? err] (protect (compile/whole-module src "<doc>"))]
    (assert (not ok?) src)
    (get err :message)))
(assert (string/contains? (refusal "(syntax-case 1 ((x x) x))") "macro 'syntax-case'"))
(assert (string/contains? (refusal "(syntax-case 1 ((a & b) a))") "macro 'syntax-case'"))
(assert (string/contains? (refusal "(syntax-case 1 (_ 1) (2 2))") "unreachable"))
```
