(elle/epoch 22)
; audited: 2026-12-05
; A walk over a mutable collection its body changes reads the length on every step.
; docs/loops.md

;; each: a push in the body is visited.
(let [queue @[1 2 3]
      seen @[]]
  (each x in queue
    (when (= x 1) (push queue 9))
    (push seen x))
  (assert (= (freeze seen) [1 2 3 9]) "each: a pushed element is visited"))

;; each: a shrink ends the walk, and no position past the end is read. The old
;; walk read the length once and saw 1 nil nil.
(let [a @[1 2 3]
      seen @[]]
  (each x in a
    (push seen x)
    (when (= x 1)
      (pop a)
      (pop a)))
  (assert (= (freeze seen) [1]) "each: a shrink ends the walk"))

(let [s @"abc"
      seen @[]]
  (each g in s
    (pop s)
    (push seen g))
  (assert (= (freeze seen) ["a" "b"]) "each: an @string the body pops"))

(let [b (thaw (bytes 1 2 3))
      seen @[]]
  (each x in b
    (pop b)
    (push seen x))
  (assert (= (freeze seen) [1 2]) "each: an @bytes the body pops"))

;; map, filter and mapcat read the length the same way. Each runs twice: over a
;; base the compiler proves an @array, and over a parameter it cannot prove, so
;; the fused loop and the stdlib call are held to one answer.
(defn map-over [f xs]
  (map f xs))
(defn filter-over [p xs]
  (filter p xs))
(defn mapcat-over [f xs]
  (mapcat f xs))

(let [a @[1 2 3 4]]
  (assert (= (freeze (map (fn [x]
                            (pop a)
                            x) a)) [1 2]) "map: a proven base"))
(let [a @[1 2 3 4]]
  (assert (= (freeze (map-over (fn [x]
                                 (pop a)
                                 x) a)) [1 2]) "map: a parameter"))
(let [a @[1 2 3 4]]
  (assert (= (freeze (filter (fn [x]
                               (pop a)
                               true) a)) [1 2]) "filter: a proven base"))
(let [a @[1 2 3 4]]
  (assert (= (freeze (filter-over (fn [x]
                                    (pop a)
                                    true) a)) [1 2]) "filter: a parameter"))
(let [a @[1 2 3 4]]
  (assert (= (freeze (mapcat (fn [x]
                               (pop a)
                               [x]) a)) [1 2]) "mapcat: a proven base"))
(let [a @[1 2 3 4]]
  (assert (= (freeze (mapcat-over (fn [x]
                                    (pop a)
                                    [x]) a)) [1 2]) "mapcat: a parameter"))

(let [a @[1 2 3]]
  (assert (= (freeze (map (fn [x]
                            (when (< (length a) 5) (push a 0))
                            x) a)) [1 2 3 0 0])
          "map: a pushed element is visited"))
(let [a @[1 2 3]]
  (assert (= (freeze (map-over (fn [x]
                                 (when (< (length a) 5) (push a 0))
                                 x) a)) [1 2 3 0 0])
          "map: a pushed element is visited through a parameter"))
(let [s @"abc"]
  (assert (= (freeze (map-over (fn [g]
                                 (pop s)
                                 g) s)) ["a" "b"])
          "map: an @string the function pops"))

;; An @string walk keeps a byte offset (docs/loops.md): a pushed grapheme is
;; visited, and map and filter move the offset as each does.
(let [s @"ab"
      seen @[]]
  (each g in s
    (when (= g "a") (push s "👋🏽"))
    (push seen g))
  (assert (= (freeze seen) ["a" "b" "👋🏽"])
          "each: a grapheme pushed onto an @string is visited"))
(let [s @"👋🏽bcd"]
  (assert (= (freeze (map-over (fn [g]
                                 (when (= g "b") (put s 0 "a"))
                                 g) s)) ["👋🏽" "b"])
          "map: a grapheme that shrank ahead of the offset ends the walk early"))
(let [s @"abc"]
  (assert (= (freeze (filter-over (fn [g]
                                    (when (= g "b") (put s 0 "👋🏽"))
                                    true) s)) ["a" "b" "b" "c"])
          "filter: a grapheme that grew ahead of the offset is read twice"))
(let [s @"👋🏽bc"]
  (assert (= (freeze (map-over (fn [g]
                                 (when (= g "👋🏽") (put s 0 "a"))
                                 g) s)) ["👋🏽" "b" "c"])
          "map: a put on the grapheme being visited leaves the rest of the walk alone"))
