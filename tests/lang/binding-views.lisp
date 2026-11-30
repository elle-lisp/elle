(elle/epoch 19)
# audited: 2026-11-29
# A let, var, def or fn pattern reads a syntax object through its view, and each name binds the node its place holds.
# docs/macros/syntax.md
#
# Most subjects are built at run time with syntax/<-datum, so every tier runs
# them. The macros at the end run the same rule inside a transformer, where the
# nodes carry spans and the caller's scopes. The counter-factual for each is a
# pattern that reads the node itself, which signals "expected list, got
# syntax" before any name binds.

(defn node [datum]
  (syntax/<-datum nil datum))

# ── let ─────────────────────────────────────────────────────────────

(assert (= (let [(f a b) (node (list 'f 1 2))]
             [(syntax/e f) (syntax/e a) (syntax/e b)]) ['f 1 2])
        "a list pattern reads a list node, one name per child")

(assert (= (let [[a b] (node [1 2])]
             [(syntax/e a) (syntax/e b)]) [1 2])
        "an array pattern reads an array node")

(assert (= (let [{:r r} (node {:r 5 :x 0})]
             (syntax/e r)) 5)
        "a struct pattern reads a struct node by datum key")

(assert (= (let [x (node 'x)]
             (type-of x)) :syntax) "a bare name binds the node itself")

(assert (= (let [(h c) (node (list (list 'a 'b) 'c))]
             [(type-of h) (syntax/kind h)]) [:syntax :list])
        "a name at a compound place binds the node, not its view")

(assert (= (let [((a b) c) (node (list (list 1 2) 3))]
             (map syntax/e [a b c])) [1 2 3])
        "a nested pattern reads each node it steps into")

(assert (= (let [(_ & args) (node (list 'f 1 2 3))]
             [(type-of args) (length args) (type-of (first args))])
           [:list 3 :syntax])
        "a list rest binds a list of the remaining children")

(assert (= (let [[a & more] (node [1 2 3])]
             [(type-of more) (length more) (syntax/e (get more 0))])
           [:array 2 2])
        "an array rest binds an array of the remaining children")

(assert (= (let [{:a _ & others} (node {:a 1 :b 2})]
             [(length others) (syntax/e (get others :b))]) [1 2])
        "a struct rest binds a struct of the keys the pattern does not name")

(assert (= (let [(x (y z)) (list (node 1) (node (list 'a 'b)))]
             (syntax/e z)) 'b) "the nodes inside a plain list read the same way")

(assert (= (let [(a b) (list 1 2)]
             [a b]) [1 2]) "a plain value destructures as data")

(let [[ok? err] (protect (let [[a] (node (list 1))]
                           a))]
  (assert (not ok?) "a node the pattern does not fit signals")
  (assert (= (get err :error) :type-error) "the signal is a :type-error")
  (assert (string/contains? (get err :message) "expected array, got list")
          "the error names the kind of the view, not syntax"))

# ── def and var ─────────────────────────────────────────────────────

(def (dh & dt) (node (list 'g 7 8)))
(assert (= [(syntax/e dh) (length dt)] ['g 2]) "def destructures a node")

(var [va vb] (node [1 2]))
(assign va 9)
(assert (= [va (syntax/e vb)] [9 2])
        "var destructures a node into mutable names")

# ── fn ──────────────────────────────────────────────────────────────

(defn head-name [(h & _)]
  (syntax/e h))
(assert (= (head-name (node (list 'f 1))) 'f) "a parameter pattern reads a node")

(defn opt-head [&opt (h & _)]
  (if (nil? h) :none (syntax/e h)))
(assert (= [(opt-head) (opt-head (node (list 'f)))] [:none 'f])
        "an &opt pattern reads a node, and binds nil where the call leaves it out")

# ── Inside a transformer ────────────────────────────────────────────

(defmacro swap-let (call)
  (let [(f a b) call]
    `(,f ,b ,a)))
(assert (= (swap-let (- 1 10)) 9) "a transformer destructures its argument")

(defmacro second-arg (call)
  (let [(_ _ b) call]
    b))
(let [y 7]
  (assert (= (second-arg (f x y)) 7)
          "a bound node keeps the caller's scopes, so it resolves to the caller's binding"))

(defmacro arg-line (call)
  (let [(_ a) call]
    (get (syntax/span a) :line)))
(assert (= (arg-line (f 1)) (get (meta/location) :line))
        "a bound node keeps its span")

(defmacro pair-keys (form)
  (let [{:a a :b b} form]
    `(list ,a ,b)))
(assert (= (pair-keys {:a (+ 1 2) :b 4}) (list 3 4))
        "a struct pattern reads a struct argument")
