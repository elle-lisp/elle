(elle/epoch 19)
# audited: 2026-12-01
# compile/kinds names every kind compile/lir gives, and the spec's facts and glean each know every one of them.
# docs/spec/form.md
# docs/spec/facts.md
# tools/glean/overview.md
#
# facts-of and glean meet the kinds of compiled programs in the census alone,
# which no gate runs, and their own tests feed hand-built units. So a kind the
# lowerer gains with no rule in either reaches neither, until the census stops
# every fence whose program holds it. The counter-factual: a facts-of or a
# glean with no arm for one kind compiled programs give passes every other
# test, and fails here, naming that kind.
#
# The trap: a module that spells a kind as a keyword teaches the instance
# that spelling when it is imported, and facts.md and glean spell each kind.
# So each kind's spelling is checked before the first import. A compile/kinds
# that minted with Value::keyword passed that check after the imports, and
# printed most kinds as a hash before them.

(def kinds (compile/kinds))
(each k in kinds
  (assert (not (string/starts-with? (string k) "#<"))
          (string "compile/kinds spells " k)))

(def {:facts-of facts-of} ((import "../../docs/spec/facts.md")))
(def {:function function :make-block make-block}
  ((import "../../docs/spec/points.md")))
(def {:known? known?} ((import "../../tools/glean/kinds")))

(def named (set ;kinds))

(assert (all? keyword? kinds) "compile/kinds answers keywords")
(assert (= (length kinds) (length (distinct kinds)))
        "compile/kinds names each kind once")
(each k in [:return :jump :branch :emit :unreachable :call :syntax-view
            :struct-has-key]
  (assert (has? named k) (string "compile/kinds names " k)))

# A function that destructures through a syntax view and tests a struct's key.
(def unit
  (compile/lir "(defn f [x] (match x [a b] a {:k k} k _ nil))" "<compile-kinds>"))
(each fun in unit
  (each b in (get fun :blocks)
    (each node in (concat (get b :instrs) [(get b :term)])
      (assert (has? named (get node :kind))
              (string "compile/kinds names " (get node :kind)
                      ", which compile/lir gives")))))

# One node of each kind, carrying every field some kind reads: each register
# field names the parameter in register 0, and each label names block 1.
(def fields
  {:dst 1
   :src 0
   :pair 0
   :cell 0
   :value 0
   :head 0
   :tail 0
   :lhs 0
   :rhs 0
   :obj 0
   :key 0
   :val 0
   :func 0
   :args [0]
   :elements [0]
   :captures [0]
   :closure-id 0
   :index 0
   :expr 0
   :env 0
   :array 0
   :source 0
   :string 0
   :bytes 0
   :pairs [0]
   :parent 0
   :child 0
   :members [0]
   :region-id 0
   :slot 0
   :route 0
   :region 0
   :target 1
   :cond 0
   :then-label 1
   :else-label 1
   :resume-label 1
   :signal |:yield|
   :op :add
   :proof :unproven
   :exclude-keys []
   :template "t"})

(def terminators |:return :jump :branch :emit :unreachable|)

(defn one-of [kind]
  "A function whose block 0 holds a node of KIND after the Param of register 0."
  (def node (merge fields {:kind kind}))
  (def param {:kind :param :dst 0 :index 0})
  (def ret {:kind :return :value 0})
  (function [(if (has? terminators kind)
               (make-block 0 [param] node)
               (make-block 0 [param node] ret)) (make-block 1 [] ret)] :params 1))

(each kind in kinds
  (def [ok? _] (protect (facts-of [(one-of kind)] [])))
  (assert ok? (string "facts-of gives the facts of " kind ", or its refusal"))
  (assert (known? kind) (string "glean knows " kind)))

(println "compile-kinds: ok")
