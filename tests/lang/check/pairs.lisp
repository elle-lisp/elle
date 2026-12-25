(elle/epoch 22)
; audited: 2026-12-25
; What the tests of the pairs of edges share: an integer draw, its edges, and the pairs that some rows do not hold.
; docs/stdlib/check/pairs.md
; tests/lang/overview.md

(def n (check:int -1000 1000))
(def ends [-1000 0 1000])

(defn unmet [rows i xs j ys]
  "Each [x y] of XS and YS that no row of ROWS holds at I and at J."
  (let [held (apply set (map (fn [row] [(get row i) (get row j)]) rows))]
    (filter (fn [p] (not (contains? held p)))
            (fold (fn [acc x] (concat acc (map (fn [y] [x y]) ys))) [] xs))))

(defn called-with [g & opts]
  "What a property that passes is called with, in order, in a run of G at
   depth 0."
  (let [seen @[]]
    (check:run g
               (fn [v]
                 (push seen v)
                 true) :depth 0 ...opts)
    (freeze seen)))
