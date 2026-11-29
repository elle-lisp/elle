(elle/epoch 18)
# audited: 2026-11-29
# Every syntax operation is named under syntax/ and has no second name, eight older ones are gone, and an older file reads the old names of the rest.
# docs/macros/syntax.md
#
# The file stays at epoch 18, and is committed past the hook, because the
# source rewrite to 19 renames the quoted old names below. The migration a load
# runs keeps them as written.

# ── each operation, by its name ──────────────────────────────────────

(defmacro head-kind (form)
  (syntax/kind (get (syntax/children form) 0)))
(assert (= (head-kind (f 1)) :symbol)
        "syntax/kind and syntax/children read a call's head")

(defmacro first-value (form)
  (syntax/e (get (syntax/children form) 0)))
(assert (= (first-value (42 x)) 42) "syntax/e unwraps an atom")

(assert (= (syntax/->datum (syntax/<-datum nil '(a b))) '(a b))
        "syntax/<-datum and syntax/->datum carry a datum there and back")

# ── no second name ───────────────────────────────────────────────────

(def old-names
  ['syntax->datum 'datum->syntax 'syntax-e 'syntax-pair? 'syntax-list?
   'syntax-symbol? 'syntax-keyword? 'syntax-nil? 'syntax->list 'syntax-first
   'syntax-rest 'meta/syntax->datum 'meta/datum->syntax 'meta/syntax-e
   'meta/syntax-pair? 'meta/syntax-list? 'meta/syntax-symbol?
   'meta/syntax-keyword? 'meta/syntax-nil? 'meta/syntax->list 'meta/syntax-first
   'meta/syntax-rest])

(each old in old-names
  (assert (not (first (protect (eval old)))) (string old " has no binding")))

# ── the operations syntax/kind and syntax/children replace ───────────

(def gone
  ['syntax/->list 'syntax/first 'syntax/rest 'syntax/pair? 'syntax/list?
   'syntax/symbol? 'syntax/keyword? 'syntax/nil?])

(each name in gone
  (assert (not (first (protect (eval name)))) (string name " has no binding")))

# ── an older file ────────────────────────────────────────────────────

(defn migrated [source]
  "The forms SOURCE holds, migrated from the epoch it declares, as data."
  (map syntax/->datum (compile/read-forms source "<test>")))

(assert (= (migrated "(elle/epoch 18)\n(meta/syntax-e (syntax-e x))")
           '((syntax/e (syntax/e x))))
        "an epoch 18 file reads the bare and the meta/ names")

(assert (= (migrated "(elle/epoch 18)\n(syntax-first (meta/syntax-pair? x))")
           '((syntax-first (meta/syntax-pair? x))))
        "an operation that went has no rule, and keeps its old name")

(def old-macro
  "(elle/epoch 18)
   (defmacro unwrap (form) (syntax-e form))
   (unwrap 42)")
(assert (= ((get (get (compile/whole-module old-macro "<test>") 0) 1)) 42)
        "a macro an epoch 18 file defines still expands")

(def gone-macro
  "(elle/epoch 18)
   (defmacro head (form) (list 'quote (syntax-first form)))
   (head (f 1))")
(let [[ok? err] (protect (compile/whole-module gone-macro "<test>"))]
  (assert (not ok?) "a macro that calls an operation that went fails")
  (assert (string/contains? (get err :message)
                            "undefined variable: syntax-first")
          "the compile names the old operation as an undefined variable"))
