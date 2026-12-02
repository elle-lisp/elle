(elle/epoch 22)
; audited: 2026-12-02
; A defmacro parameter list is a function's: a parameter may be a pattern, and the compiled transformer's arity decides a call's count.
; docs/macros.md
;
; The counter-factual is the old parser, which took a list of names and the
; &opt and & markers alone: it refused every pattern below as "macro parameter
; must be a symbol", and took &keys and &named as names.

(defn refused [src]
  "The error compiling SRC raises."
  (let [[ok? err] (protect (compile/whole-module src "<test>"))]
    (assert (not ok?) src)
    err))

(defn refusal [src]
  (get (refused src) :message))

(defn compiles? [src]
  (first (protect (compile/whole-module src "<test>"))))

; ── A parameter may be a pattern ────────────────────────────────────

(defmacro head-of ((h & _))
  (list 'quote h))
(assert (= (head-of (f 1 2)) 'f)
        "a list pattern parameter destructures its argument")

(defmacro pair-of ([a b])
  (list 'quote [a b]))
(assert (= (pair-of [x y]) ['x 'y]) "an array pattern parameter")

(defmacro radius ({:r r})
  r)
(assert (= (radius {:x 0 :r 5}) 5) "a struct pattern parameter")

(defmacro inner-head ((_ (op & _)))
  (list 'quote op))
(assert (= (inner-head (f (g 1))) 'g) "a nested pattern parameter")

(defmacro opt-head (a &opt (h & _))
  (if (nil? h) :none (list 'quote h)))
(assert (= [(opt-head 1) (opt-head 1 (g 2))] [:none 'g])
        "an &opt pattern binds nil where the call leaves it out")

(defmacro bump (@n)
  (begin
    (assign n (+ (syntax/e n) 1))
    n))
(assert (= (bump 1) 2) "a mutable parameter")

; ── The markers a function takes ────────────────────────────────────

(defmacro spread (a &opt b & more)
  (list 'quote [a b more]))
(assert (= [(spread 1) (spread 1 2 3 4)] [[1 nil ()] [1 2 '(3 4)]])
        "&opt and & sort the arguments as a function's do")

(assert (string/contains? (refusal "(defmacro k (&keys opts) 1)") "&keys")
        "defmacro refuses &keys")
(assert (string/contains? (refusal "(defmacro k (a &keys {:x x}) 1)") "&keys")
        "defmacro refuses an &keys pattern")
(assert (string/contains? (refusal "(defmacro k (a &named b) 1)") "&named")
        "defmacro refuses &named")

(assert (compiles? "(defmacro bad (1) 1)")
        "a list no call compiles is never compiled")
(assert (string/contains? (refusal "(defmacro bad (1) 1) (bad 2)")
                          "lambda parameter")
        "a list fn refuses fails the first call")

; ── The transformer's arity decides a call's count ──────────────────

(assert (string/contains? (refusal "(defmacro two (a b) a) (two 1)")
                          "Macro 'two' expects 2 arguments, got 1"))
(assert (string/contains? (refusal "(defmacro two (a b) a) (two 1 2 3)")
                          "Macro 'two' expects 2 arguments, got 3"))
(assert (string/contains? (refusal "(defmacro some (a & r) a) (some)")
                          "Macro 'some' expects at least 1 arguments, got 0"))
(assert (string/contains? (refusal "(defmacro opt (a &opt b) a) (opt 1 2 3)")
                          "Macro 'opt' expects 1-2 arguments, got 3"))
(assert (string/contains? (refusal "(defmacro pat ((a b)) a) (pat)")
                          "Macro 'pat' expects 1 arguments, got 0")
        "a pattern takes one argument")

; ── An arity error names its call ──────────────────────────────────
; The counter-factual raised the error with no span, so it named no line and
; no column, unlike every other compile error in the file.

(defn refused-at [src]
  (let [err (refused src)]
    [(get err :line) (get err :col)]))

(assert (= (refused-at "(println 1)\n  (when)") [2 3])
        "a prelude macro's arity error names its call")
(assert (= (refused-at "(defmacro two (a b) a)\n(println 1)\n  (two 1)") [3 3])
        "a user macro's arity error names its call")
