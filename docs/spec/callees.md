# The callees of the region IR

<!-- audited: 2026-12-01 -->

How a call of the region IR names its callee, and the facts a native callee's signature gives at the call.

[The facts](facts.md) gives the rest of each step's facts, and
[call](call.md) reads `call` and `arg` beside the callee's signature.

## Callees

A call names its callee by what wrote the callee's register:

| The register's writer | The callee |
|-----------------------|------------|
| a ValueConst of a native | the native's name in `compile/primitives` |
| a ValueConst of a native that declares by type | `[:typed f t]`, `f` the native's name and `t` the type proven of the call's first argument, or nil |
| a ValueConst of a closure | `[:constant k]`, the closure constant `k` of the unit, numbered in order of first sight and compared with `identical?` |
| a MakeClosure of the closure id `c` | `[:closure c]` |
| a LoadSelf in the function whose closure id is `c` | `[:closure c]` |
| anything else | the register |

The closure constants are numbered across the unit, so two functions that call
one constant name it alike.

## A proven type

A register's type is proven where its writer makes the value, which carries the
default traits of its type ([signatures](signature.md)):

| The register's writer | The type |
|-----------------------|----------|
| a List | `:list` |
| a MakeArrayMut | `:@array` |

No other writer proves a type. A native or a closure may return a value that
carries traits of its own.

## A call

A call gives `call(d, f, p)`, `f` its callee, and `arg(y, i, p)` for each
argument `y` at position `i`. A native callee also gives the facts of
[its signature](signature.md), read at the call: its `:spec`, or for
`[:typed f t]` the signature its `:by-type` holds for `t`. A resumed
parameter gives `resume(y, p)`, a crossing parameter `cross(y, p)`, and a
payload result `payload(d, y, p)`. A fresh result gives `alloc(d, p)`, and a
fresh immutable result also gives `immutable(d)` and `operand(y, d, p)` for
each argument at a returned parameter. A parameter stored into a place gives
`store(y, c, p)`, `c` the argument `j` for `[:param j]` or `d` for `:result`.
A copied parameter gives `copy(y, d, p)`. A parameter the native takes a value
out of gives `remove(v, y, p)`, `v` being `d` for a taken result and the call's
`:out` register for any other.

A native's declaration also gives the signature rows that [call](call.md)
reads under the callee's name, where no fact above covers them. They are
`returned(f, i)` for each returned parameter of an alias result, and
`itself(f, i)` for an itself result. The verifier reads these rows from the
declaration, so no claim names a native ([the verifier](verifier.md)).

## The module

`callee-of` names the callee of a call node, given the function, a struct from
each register to the node that writes it, and the unit's closure constants.
`native-name` answers the name of a native callee, `declared` its signature, or
nil, `native-rows` the `returned` and `itself` rows of a call to the callee `f`
with `n` arguments, and `call-facts` the facts of a call to `f`. `with-natives`
adds to the claims the rows of each native callee of a function's facts:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:native native} ((import "./form.md")))
  (def {:same? same?} ((import "./points.md")))

  (def natives (compile/primitives))

  (defn constant [constants v]
    "The index of the closure V in CONSTANTS, compared with identical?, appended at first sight."
    (def @k 0)
    (while (and (< k (length constants)) (not (identical? (get constants k) v)))
      (assign k (+ k 1)))
    (when (= k (length constants)) (push constants v))
    k)

  (defn proven [writer r]
    "The type that the writer of the register R proves, or nil."
    (match (get (get writer r {}) :kind)
      :list :list
      :make-array-mut :@array
      _ nil))

  (defn callee-of [fun writer constants node]
    "The callee of the call NODE of FUN, by the node WRITER names for its register; CONSTANTS grows."
    (def r (get node :func))
    (def w (get writer r {}))
    (def v (get w :value))
    (match (get w :kind)
      :value-const (cond
                     (native-fn? v)
                       (let [e (first (filter (fn [e] (identical? (get e :fn) v)) natives))]
                         (if (nil? (get e :by-type))
                           (get e :name)
                           [:typed (get e :name) (proven writer (get (get node :args []) 0))]))
                     (closure? v) [:constant (constant constants v)]
                     true r)
      :make-closure [:closure (get w :closure-id)]
      :load-self [:closure (get fun :id)]
      _ r))

  (defn native-name [f]
    "The native's name in the callee F, a name or [:typed name t], or nil."
    (cond (string? f) f
          (and (array? f) (= :typed (get f 0))) (get f 1)
          true nil))

  (defn declared [f]
    "The signature of the native callee F: its :spec, or for [:typed f t] its :by-type entry for t."
    (def name (native-name f))
    (def e (when name (first (filter (fn [e] (= (get e :name) name)) natives))))
    (cond (nil? e) nil
          (string? f) (get e :spec)
          true (get (or (get e :by-type) {}) (get f 2))))

  (defn native-rows [f n]
    "The returned and itself rows that the declaration of the callee F gives a call with N arguments."
    (def spec (declared f))
    (defn mode [i]
      (def params (get spec :params))
      (if (< i (length params)) (get params i) (get spec :rest)))
    (if (nil? spec)
      {:returned [] :itself []}
      ; returned(f, i) for each returned parameter of an alias result; itself(f, i) for an itself result.
      {:returned (if (= (get spec :result) :alias)
                   (freeze (->array (map (fn [i] [f i]) (filter (fn [i] (= (mode i) :returned)) (range n)))))
                   [])
       :itself (match (get spec :result) [:itself i] [[f i]] _ [])}))

  (defn with-natives [facts claims]
    "CLAIMS with the returned and itself rows that each native callee of FACTS declares."
    (def arity @{})
    (each [y i p] in (get facts :arg []) (put arity p (max (get arity p 0) (+ i 1))))
    (def rows (map (fn [[d f p]] (native-rows f (get arity p 0))) (get facts :call [])))
    (defn joined [k] (distinct (concat (get claims k []) ...(map (fn [r] (get r k)) rows))))
    (merge claims {:returned (joined :returned) :itself (joined :itself)}))

  (defn call-facts [f d args p]
    "The facts of the call at P to the callee F, with ARGS, whose result is D."
    (def facts @{})
    (defn add [k t] (if (has? facts k) (push (get facts k) t) (put facts k @[t])))
    (add :call [d f p])
    (each i in (range (length args)) (add :arg [(get args i) i p]))
    (defn signed [spec]
      (def result (get spec :result))
      (def immutable (and (= result :fresh) (not (get spec :mutable))))
      (each i in (range (length args))
        (let [y (get args i)
              params (get spec :params)]
          (match (if (< i (length params)) (get params i) (get spec :rest))
            :resumed (add :resume [y p])
            :crosses (add :cross [y p])
            :returned (when immutable (add :operand [y d p]))
            [:stored place] (add :store [y (if (= place :result) d (get args (get place 1))) p])
            _ nil)))
      (when (= result :fresh) (add :alloc [d p]))
      (when immutable (add :immutable d))
      (match result [:payload i] (add :payload [d (get args i) p]) _ nil))
    (def spec (declared f))
    (unless (nil? spec) (signed spec))
    (from-pairs (map (fn [[k v]] [k (freeze v)]) (pairs facts))))

  (def push-fn (get (native "%push-array-mut") :fn))
  (def one (fn [] 1))
  (def two (fn [] 2))
  (def names (fence 'names
    :doc "A native, a closure constant, a closure id and the function itself each name a callee; another register names itself, as does one no instruction writes; a native that declares by type names the type proven of its first argument."
    :facts ["%push-array-mut" [:constant 0] [:closure 4] [:closure 3] [:constant 1] 5 [:constant 0] 9
            [:typed "first" :list] [:typed "first" :@array] [:typed "first" nil]]
    :check (fn [want]
             (def writer {0 {:kind :value-const :value push-fn} 1 {:kind :value-const :value one}
                          2 {:kind :make-closure :closure-id 4} 3 {:kind :load-self}
                          4 {:kind :value-const :value two} 5 {:kind :param :index 0}
                          6 {:kind :value-const :value (get (native "first") :fn)}
                          7 {:kind :list :dst 7 :head 5 :tail 5} 8 {:kind :make-array-mut :dst 8 :elements []}})
             (def constants @[])
             (def calls (concat (map (fn [r] {:kind :call :func r :args []}) [0 1 2 3 4 5 1 9])
                                (map (fn [x] {:kind :call :func 6 :args [x]}) [7 8 5])))
             (= want (->array (map (fn [node] (callee-of {:id 3} writer constants node)) calls))))))

  (def call (fence 'call
    :doc "A call names its callee and arguments, and a native's signature, or its signature for a proven type, makes, resumes, crosses, hands over its payload, and stores into an argument or its result."
    :facts [{:call [[4 "%push-array-mut" 4]] :arg [[3 0 4] [2 1 4]] :store [[2 3 4]]}
            {:call [[5 "array" 5]] :arg [[1 0 5] [2 1 5]] :alloc [[5 5]] :immutable [5]
             :operand [[1 5 5] [2 5 5]]}
            {:call [[6 "fiber/resume" 6]] :arg [[7 0 6] [8 1 6]] :resume [[7 6]] :cross [[8 6]]
             :payload [[6 7 6]]}
            {:call [[9 "@array" 7]] :arg [[1 0 7]] :alloc [[9 7]] :store [[1 9 7]]}
            {:call [[10 [:closure 2] 8]] :arg [[1 0 8]]}
            {:call [[11 "%thaw" 9]] :arg [[1 0 9]] :alloc [[11 9]] :store [[1 11 9]]}
            {:call [[12 "fiber/new" 10]] :arg [[1 0 10] [2 1 10]] :alloc [[12 10]]
             :store [[1 12 10]]}
            {:call [[13 [:typed "first" :string] 11]] :arg [[1 0 11]] :alloc [[13 11]] :immutable [13]}
            {:call [[14 [:typed "first" :list] 12]] :arg [[1 0 12]]}
            {:call [[15 [:typed "first" nil] 13]] :arg [[1 0 13]]}]
    :check (fn [want]
             (def got [(call-facts "%push-array-mut" 4 [3 2] 4) (call-facts "array" 5 [1 2] 5)
                       (call-facts "fiber/resume" 6 [7 8] 6) (call-facts "@array" 9 [1] 7)
                       (call-facts [:closure 2] 10 [1] 8) (call-facts "%thaw" 11 [1] 9)
                       (call-facts "fiber/new" 12 [1 2] 10)
                       (call-facts [:typed "first" :string] 13 [1] 11)
                       (call-facts [:typed "first" :list] 14 [1] 12)
                       (call-facts [:typed "first" nil] 15 [1] 13)])
             (all? (fn [i] (same? (get want i) (get got i))) (range (length want))))))

  (def rows (fence 'rows
    :doc "An alias result gives returned for each returned parameter, an itself result gives itself, and a fresh result or a closure gives neither."
    :facts [{:returned [] :itself [["%push-array-mut" 0]]}
            {:returned [[[:typed "first" :list] 0]] :itself []}
            {:returned [["%first" 0]] :itself []}
            {:returned [] :itself [["insert" 0]]}
            {:returned [] :itself []}
            {:returned [] :itself []}
            {:returned [] :itself []}]
    :check (fn [want]
             (= want [(native-rows "%push-array-mut" 2) (native-rows [:typed "first" :list] 1)
                      (native-rows "%first" 1) (native-rows "insert" 3) (native-rows "array" 3)
                      (native-rows [:typed "first" :string] 1) (native-rows [:closure 2] 1)]))))

  {:callee-of callee-of :native-name native-name :declared declared :native-rows native-rows
   :with-natives with-natives :call-facts call-facts :fences [names call rows]})
```
