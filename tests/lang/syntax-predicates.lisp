(elle/epoch 19)
# audited: 2026-11-29
# syntax/e and syntax/->datum answer for syntax objects, and every macro argument is a syntax object, an atom included.
# docs/macros/syntax.md

# ── Syntax objects built at run time ─────────────────────────────────

# syntax/<-datum takes a context and a datum. A nil context gives the
# object no span and no scopes.
(def syn-int (syntax/<-datum nil 42))
(def syn-bool (syntax/<-datum nil true))
(def syn-str (syntax/<-datum nil "hello"))
(def syn-sym (syntax/<-datum nil 'foo))
(def syn-nil (syntax/<-datum nil nil))
(def syn-list2 (syntax/<-datum nil (list 1 2)))

# ── syntax-e ──

# Atoms: unwrap to plain value
(assert (= (syntax/e syn-int) 42) "syntax-e: int unwraps")
(assert (= (syntax/e syn-bool) true) "syntax-e: bool unwraps")
(assert (= (syntax/e syn-nil) nil) "syntax-e: nil unwraps")
(assert (= (syntax/e syn-str) "hello") "syntax-e: string unwraps")
(assert (= (syntax/e syn-sym) 'foo) "syntax-e: a symbol unwraps")

# A compound node answers one level as data: the collection read gives for
# it, with each child still a syntax object.
(defn read-one [src]
  (first (compile/read-forms src "<predicates>")))

(let [v (syntax/e syn-list2)]
  (assert (= (type-of v) :list) "syntax-e: a list node answers a list")
  (assert (= (length v) 2) "syntax-e: one value per child")
  (assert (= (map type-of v) (list :syntax :syntax))
          "syntax-e: each child of a list node stays a syntax object"))

(assert (= (type-of (syntax/e (syntax/<-datum nil [1 2]))) :array)
        "syntax-e: an array node answers an array")
(assert (= (type-of (syntax/e (read-one "@[1 2]"))) :@array)
        "syntax-e: a mutable array node answers a mutable array")
(assert (= (type-of (syntax/e (read-one "|a b|"))) :set)
        "syntax-e: a set node answers a set")

(let [v (syntax/e (syntax/<-datum nil {:r 5}))]
  (assert (= (type-of v) :struct) "syntax-e: a struct node answers a struct")
  (assert (= (type-of (get v :r)) :syntax)
          "syntax-e: a struct node's value stays a syntax object under its datum key"))

(let [v (syntax/e (read-one "@{:a 1}"))]
  (assert (= (type-of v) :@struct)
          "syntax-e: a mutable struct node answers a mutable struct")
  (assert (= (syntax/e (get v :a)) 1) "syntax-e: its value is the child node"))

(let [v (syntax/e (read-one "'x"))]
  (assert (= (type-of v) :list) "syntax-e: a quote node answers a list")
  (assert (= (first v) 'quote)
          "syntax-e: the list's head is the plain symbol quote")
  (assert (= (syntax/kind (get v 1)) :symbol)
          "syntax-e: the quoted form stays a syntax object"))

# Error: non-syntax argument
(let [[ok? _] (protect ((fn () (syntax/e 42))))]
  (assert (not ok?) "syntax-e: non-syntax errors"))
(let [[ok? _] (protect ((fn () (syntax/e :foo))))]
  (assert (not ok?) "syntax-e: plain keyword errors"))

# ── Macro arguments ──────────────────────────────────────────────────

# Every argument arrives at a macro as a syntax object: a symbol, a compound
# form, and an atom (nil, a boolean, a number, a string or a keyword).
# The trap: a false or nil argument is a syntax object, and so truthy. A body
# that tests the literal unwraps it with syntax-e.

(defmacro arg-type [x]
  (type-of x))
(assert (= (arg-type 42) :syntax) "an int argument is a syntax object")
(assert (= (arg-type "s") :syntax) "a string argument is a syntax object")
(assert (= (arg-type :k) :syntax) "a keyword argument is a syntax object")

(defmacro truthy? [x]
  (if x true false))
(assert (truthy? false) "a false argument is truthy")
(assert (truthy? nil) "a nil argument is truthy")

(defmacro unwrapped-truthy? [x]
  (if (syntax/e x) true false))
(assert (not (unwrapped-truthy? false)) "an unwrapped false argument is falsy")
(assert (not (unwrapped-truthy? nil)) "an unwrapped nil argument is falsy")
(assert (unwrapped-truthy? 0) "an unwrapped 0 argument is truthy")

(defmacro left-out? [&opt x]
  (nil? x))
(assert (left-out?) "an &opt parameter the call leaves out is plain nil")
(assert (not (left-out? nil)) "an &opt parameter the call gives is syntax")

# ── syntax->datum ────────────────────────────────────────────────────

(defmacro get-datum [x]
  (syntax/->datum x))
(assert (= (get-datum 42) 42) "syntax->datum strips a macro argument")
(assert (= (syntax/->datum 42) 42) "syntax->datum answers a plain value as is")
