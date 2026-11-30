(elle/epoch 19)
# audited: 2026-11-29
# A binding pattern and a parameter list are not expanded, so a list pattern headed by a macro's name binds that name.
# docs/destructuring.md
#
# The counter-factual is an expander that walks a pattern as code. It
# expands (when w) to an if form, which no pattern takes, so most forms
# below fail to compile. It expands (-> a) to a, which compiles and binds
# the whole value to a.

# ── let and letrec ──────────────────────────────────────────────────

(assert (= (let [(when w) (list 1 2)]
             [when w]) [1 2])
        "a let list pattern headed by a macro's name binds that name")
(assert (= (let [[(unless u)] [(list 1 2)]]
             [unless u]) [1 2]) "so does one nested in an array pattern")
(assert (= (let [{:k (when w)} {:k (list 1 2)}]
             w) 2) "and one inside a struct pattern")
(assert (= (let [(-> a) (list 1 2)]
             a) 2) "a pattern that would expand to a name binds as a list")
# elle fmt writes a bindings list as an array, so the list form is a string.
(assert (= (eval (read "(let (when 1) when)")) 1)
        "a bindings list written as a list headed by a macro's name")
(assert (= (letrec [(when w) (list 1 2)]
             [when w]) [1 2]) "a letrec list pattern")
(assert (= (let [v (when true 5)]
             (unless false v)) 5) "a let value and body expand")
(assert (= (letrec [f (fn [] (when true 7))]
             (unless false (f))) 7) "a letrec value and body expand")

# ── def and var ─────────────────────────────────────────────────────

(defn def-pattern []
  (def (when w) (list 1 2))
  [when w])
(assert (= (def-pattern) [1 2]) "a def list pattern")

(defn var-pattern []
  (var (unless u) (list 1 2))
  (assign u 3)
  [unless u])
(assert (= (var-pattern) [1 3]) "a var list pattern")

(defn def-value []
  (def d (when true 6))
  d)
(assert (= (def-value) 6) "a def value expands")

# ── fn and defn ─────────────────────────────────────────────────────

(assert (= ((fn (when w) [when w]) 1 2) [1 2])
        "a parameter list written as a list headed by a macro's name")
(assert (= ((fn [(unless u)] [unless u]) (list 1 2)) [1 2])
        "a list pattern parameter headed by a macro's name")
(assert (= ((fn [a &opt (when w)] [a when w]) 0 (list 1 2)) [0 1 2])
        "an optional parameter's pattern")
(defn defn-pattern [(when w)]
  [when w])
(assert (= (defn-pattern (list 1 2)) [1 2])
        "a defn parameter, which defn hands to fn")
(assert (= ((fn [x]
              "Doc."
              (when true x)) 4) 4) "a fn body expands")

# ── A macro that binds ──────────────────────────────────────────────

(assert (= (let [@acc @[]]
             (each (when w) in [(list 1 2)]
               (push acc [when w]))
             (get acc 0)) [1 2])
        "each hands its pattern to a binding form unexpanded")
