(elle/epoch 19)
# audited: 2026-11-28
# Each cause claims the mismatched names of a census row that it explains, and the tally counts them.
# tools/glean/census.md
#
# The counter-factuals: noise from another function of the unit, a hand call
# whose callee glean calls by a closure constant, a judged or a returning row
# that stopped, a value made on a line of f's own, an alloc whose glean call is
# to a native, and a slot's name that the source writes. A census that let any
# of them claim a name would hide the name, so w, v, x and kept keep the causes
# below, and c and r stay unclaimed when the row that drops them stops. A
# census that read only compound glean names as unnamed would leave val, the
# name of a slot the source never writes, as a grafted callee's slot is,
# unclaimed beside the unnamed p.

(def {:claims claims :tally tally} ((import "../../tools/glean/causes")))

(defn h []
  nil)

# Hand facts: f makes x at 0 and k at 1, and calls g at 3 with u, h at 4 with
# v, and at 6 a callee the unit holds no function of.
(def fence
  {:name 'f
   :doc "a claim"
   :source "(defn f [] (def kept nil) nil)"
   :check (fn [] true)
   :facts {:alloc [[:x 0] [:k 1]]
           :call [[:n :g 3] [:m :h 4] [:o :elsewhere 6]]
           :arg [[:u 0 3] [:v 0 4]]}})

# Glean's facts: the hoisted literal passes into t, x is made by @array, k by
# a call of the closure make, the closure constant 0 is h, [:reg 7] is made on
# f's line 1 and [:reg 8] on line 9, g's line, and [:reg 8] passes into z. The
# use of r names it, so r is no unnamed hand name.
(def answer
  {:functions [{:id 0
                :name 'f
                :marks {}
                :facts {:pass [[[:capture 0] 't 3] [[:reg 8] 'z 2]]
                        :alloc [[[:reg 7] 0] [[:reg 8] 1]]
                        :call [['x "@array" 2] [[:reg 9] [:fn 0] 5] ['k 'make 5]]
                        :use [['u 1] ['v 1] ['w 1] ['c 1] ['r 1]]}}]
   :closures [h]})

(def unit
  [{:id 0
    :name 'f
    :slots ['t 'x nil 'val 'kept]
    :captures [:synthetic]
    :blocks [{:label 0
              :instrs [{:kind :const :dst 7 :value nil :at [1 1]}  # 0
                       {:kind :const :dst 8 :value nil :at [9 4]}]  # 1
              :term {:kind :return :value 8}}]}  # 2
   {:id 1
    :name 'g
    :slots []
    :captures []
    :blocks [{:label 0
              :instrs [{:kind :const :dst 0 :value nil :at [9 1]}]  # 0
              :term {:kind :return :value 0}}]}])  # 1

(def noise
  [{:cause :constructor :id 0 :point 2 :values ['x]}
   {:cause :unruled :id 0 :point 2 :values ['x]}
   {:cause :hoisted :id 0 :point nil :values [[:capture 0]]}
   {:cause :unruled :id 1 :point 0 :values ['w]}])

(def raw
  {:document "d"
   :name 'f
   :marks {}
   :released {:hand [:x :t :n :u :q :w :v :k :r] :glean [[:reg 7] [:reg 8] :z]}
   :refused {:hand [:c :p] :glean [:val :kept]}})

# The judged row drops c, and the returning row drops r.
(def judged (put raw :refused {:hand [:p] :glean [:val :kept]}))
(def returned
  (put raw
       :released {:hand [:x :t :n :u :q :w :v :k] :glean [[:reg 7] [:reg 8] :z]}))
(def judges {:captures judged :returning returned})
(def stop {:document "d" :name 'f :error "boom"})

(defn claim [judgment side value causes]
  "The claim on VALUE, on SIDE of JUDGMENT in f's row, by CAUSES."
  {:document "d"
   :name 'f
   :judgment judgment
   :side side
   :value value
   :causes causes})

(def expected
  [(claim :released :hand :x |:constructor :unruled|)
   (claim :released :hand :t |:hoisted|)
   (claim :released :hand :n |:grafted :unnamed|)
   (claim :released :hand :u |:grafted|) (claim :released :hand :q |:unnamed|)
   (claim :released :hand :w ||) (claim :released :hand :v ||)
   (claim :released :hand :k |:closure-result|)
   (claim :released :hand :r |:returning|)
   (claim :released :glean [:reg 7] |:unnamed|)
   (claim :released :glean [:reg 8] |:grafted :unnamed|)
   (claim :released :glean :z |:grafted|) (claim :refused :hand :c |:captures|)
   (claim :refused :hand :p |:unnamed|) (claim :refused :glean :val |:unnamed|)
   (claim :refused :glean :kept ||)])

(def got (claims fence answer unit noise raw judges))
(assert (= (length got) (length expected)) "one claim for each name of the row")
(each i in (range (length expected))
  (assert (= (get got i) (get expected i))
          (string "claim " i " names the causes that explain it")))

(def stopped
  (claims fence answer unit noise raw {:captures stop :returning stop}))
(assert (= (get stopped 12) (claim :refused :hand :c ||))
        "a judged row that stopped claims nothing for the captures")
(assert (= (get stopped 8) (claim :released :hand :r ||))
        "a returning row that stopped claims nothing for returning")
(assert (empty? (claims fence answer unit noise stop judges))
        "a row that stopped holds no name to claim")

(assert (= (tally got)
           {:claimed {:constructor 1
                      :hoisted 1
                      :unruled 1
                      :error-path 0
                      :grafted 4
                      :unnamed 6
                      :captures 1
                      :returning 1
                      :closure-result 1}
            :alone {:constructor 0
                    :hoisted 1
                    :unruled 0
                    :error-path 0
                    :grafted 2
                    :unnamed 4
                    :captures 1
                    :returning 1
                    :closure-result 1}
            :shared 3
            :unclaimed [(get expected 5) (get expected 6) (get expected 15)]})
        "the tally counts each cause's claims, those it makes alone, the shared, and the rest")

(println "glean-causes: ok")
