(elle/epoch 19)
# audited: 2026-11-29
# A syntax object is neither a collection nor a symbol: the list operations refuse one, and the list predicates answer false.
# docs/macros/syntax.md

(defn error-of [thunk]
  "The :error keyword THUNK signals, or nil when it answers."
  (let [[ok? err] (protect (thunk))]
    (if ok? nil (get err :error))))

# ── The list operations refuse a syntax object ───────────────────────

# Counter-factual: each operation read a list or array node as its
# children, so first answered the node f, length answered 3, and rest of
# an array node answered a list node. A call written in place compiles to
# the same primitive call as one through a value, so both are checked.
(def operations
  [["first" (fn [x] (first x))] ["rest" (fn [x] (rest x))]
   ["length" (fn [x] (length x))] ["empty?" (fn [x] (empty? x))]
   ["reverse" (fn [x] (reverse x))] ["append onto" (fn [x] (append x '(3)))]
   ["append" (fn [x] (append '(0) x))] ["first as a value" first]
   ["length as a value" length]])

(defn refused [node what]
  "Check that every operation signals :type-error for NODE."
  (each op in operations
    (assert (= (error-of (fn [] ((get op 1) node))) :type-error)
            (string (get op 0) " refuses " what))))

(refused (syntax/<-datum nil '(f 1 2)) "a list node")
(refused (syntax/<-datum nil [1 2]) "an array node")
(refused (syntax/<-datum nil ()) "an empty list node")
(refused (syntax/<-datum nil 'foo) "a symbol node")
(refused (syntax/<-datum nil 7) "an atom node")

# ── The list predicates answer false ─────────────────────────────────

# Counter-factual: each predicate converted the whole tree with
# syntax/->datum and answered for the datum.
(defn predicates [node]
  "What pair?, list? and symbol? answer for NODE."
  [(pair? node) (list? node) (symbol? node)])

(assert (= (predicates (syntax/<-datum nil '(f 1))) [false false false])
        "a list node is no pair and no list")
(assert (= (predicates (syntax/<-datum nil ())) [false false false])
        "an empty list node is no list")
(assert (= (predicates (syntax/<-datum nil 'foo)) [false false false])
        "a symbol node is no symbol")

# ── In a transformer ─────────────────────────────────────────────────

# A transformer reaches no definition of this file, so each one below
# spells out what it reads.
(defmacro first-error [form]
  (let [[ok? err] (protect (first form))]
    (if ok? :answered (get err :error))))
(assert (= (first-error (f 1)) :type-error)
        "first refuses a macro's list argument")

(defmacro tested [x]
  [(pair? x) (list? x) (symbol? x)])
(assert (= (tested (f 1)) [false false false])
        "a list argument is no pair and no list")
(assert (= (tested foo) [false false false]) "a symbol argument is no symbol")

# The node reads as data through syntax/e, and a & parameter is a list.
(defmacro head [form]
  (list 'quote (first (syntax/e form))))
(assert (= (head (f 1)) 'f) "first reads the list syntax/e answers")

(defmacro count-args [& args]
  (length args))
(assert (= (count-args a b c) 3) "length reads a & parameter")
