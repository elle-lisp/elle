(elle/epoch 22)
; audited: 2026-12-16
; Report backing map growth while a module's converted rows are live.
; docs/impl/region/pagecache.md

(def convert
  ((fn []
     (defn convert [input cleanup]
       (defer
         (put cleanup 0 true)
         (->array (map (fn [r]
                         (let [m @{}]
                           (each k in (keys r)
                             (put m (string k) (get r k)))
                           (freeze m))) input))))
     convert)))

(def n (parse-int (or (get (sys/args) 0) "72000")))
(def input
  (->array (map (fn [i]
                  {:id i
                   :a 1
                   :b 2
                   :c 3
                   :d 4
                   :e 5
                   :f 6
                   :g 7
                   :h 8
                   :i 9
                   :j 10
                   :k 11
                   :l 12
                   :m 13
                   :n 14}) (range n))))

(let [cleanup @[false]
      before (arena/mapping-count)
      result (convert input cleanup)
      after (arena/mapping-count)
      delta (- after before)]
  (assert (get cleanup 0) "the module ran its cleanup")
  (assert (= (length result) n) "the result holds every converted row")
  (assert (= (get (get result (- n 1)) (string :id)) (- n 1))
          "the live result holds the string-keyed row")
  (println {:rows n
            :before before
            :after after
            :map-delta delta
            :maps-per-row (/ (float delta) (float n))}))
