(elle/epoch 22)
; audited: 2026-12-30
; One value stored into two cells outlives the overwrite in either, under --trace=guardfree.
; docs/impl/region/bindings.md
;
; Each cell counts its own store, and the producer's reference dies at the last
; store that takes the value. A release that lands before that store, or one
; that spends a cell's reference, unmaps a page a read below still needs.
;
; Each face runs many times so that region ids recycle: a stale read then meets
; a page of another generation.

(defn repeat-face [face]
  (var i 0)
  (while (< i 200)
    (face)
    (assign i (+ i 1))))

;; ── 1. The kept value outlives every later overwrite of the other cell ──
(defn keep-third [n]
  (var kept nil)
  (var last nil)
  (var i 0)
  (while (< i n)
    (let [v @[i]]
      (assign last v)
      (when (= i 2) (assign kept v)))
    (assign i (+ i 1)))
  [(get kept 0) (get last 0)])

(repeat-face (fn []
               (assert (= (keep-third 6) [2 5])
                       "each cell holds the value it stored last")))

;; ── 2. The conditional store comes first ────────────────────────────────
(defn keep-then-last [n]
  (var kept nil)
  (var last nil)
  (var i 0)
  (while (< i n)
    (let [v @[i]]
      (when (= i 2) (assign kept v))
      (assign last v))
    (assign i (+ i 1)))
  [(get kept 0) (get last 0)])

(repeat-face (fn []
               (assert (= (keep-then-last 6) [2 5])
                       "the order of the two stores decides nothing")))

;; ── 3. The name is read after both cells let the value go ───────────────
(defn read-after [n]
  (var kept nil)
  (var last nil)
  (var total 0)
  (var i 0)
  (while (< i n)
    (let [v @[i]]
      (assign last v)
      (when (= i 2) (assign kept v))
      (assign last nil)
      (assign kept nil)
      (assign total (+ total (get v 0))))
    (assign i (+ i 1)))
  total)

(repeat-face (fn []
               (assert (= (read-after 6) 15)
                       "the value's own name still reads it")))

;; ── 4. One cell feeds the other ─────────────────────────────────────────
(defn feed [n]
  (var from nil)
  (var to nil)
  (var i 0)
  (while (< i n)
    (when (= (rem i 3) 0) (assign from @[i]))
    (assign to from)
    (assign i (+ i 1)))
  [(get from 0) (get to 0)])

(repeat-face (fn []
               (assert (= (feed 6) [3 3])
                       "a value read out of one cell survives in the other")))

;; ── 5. The caller reads the kept value ──────────────────────────────────
(defn return-kept [n]
  (var kept nil)
  (let [@last nil
        @i 0]
    (while (< i n)
      (let [v @[i]]
        (assign last v)
        (assign i (+ i 1))
        (when (= i 3) (assign kept v)))))
  kept)

(repeat-face (fn []
               (let [kept (return-kept 6)]
                 (assert (= (get kept 0) 2) "the kept value reaches the caller"))
               (assert (nil? (return-kept 2)) "no pass stored a value to keep")))

;; ── 6. A yield parks the frame between the two stores ───────────────────
(defn park-between [n]
  (var kept nil)
  (var last nil)
  (var i 0)
  (while (< i n)
    (let [v @[i]]
      (assign last v)
      (yield i)
      (when (= i 2) (assign kept v)))
    (assign i (+ i 1)))
  [(get kept 0) (get last 0)])

(repeat-face (fn []
               (let [f (fiber/new (fn [] (park-between 4)) |:yield|)]
                 (var answer nil)
                 (while (not= (fiber/status f) :dead)
                   (assign answer (fiber/resume f)))
                 (assert (= answer [2 3]) "both values survive the park"))))

(println "region-cell-two-stores-uaf: ok")
