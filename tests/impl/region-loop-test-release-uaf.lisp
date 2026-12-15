(elle/epoch 22)
; audited: 2026-12-14
; A value a branch's test makes or reads survives its release wherever a name or a container takes it.
; docs/impl/region/lastuse.md
;
; A branch's test is its own last use, so its release runs before the branch
; chooses an arm. Each row hands the test's value somewhere that release could
; reach too early: to a name the arm reads, into a container read after the
; loop, or into a closure. The sidecar arms guardfree, so a release that frees
; a live value faults at the read. Each string ends in the 10 bytes
; `-heap-elem`, so it runs over 8 bytes: a shorter string lives in its value
; and has no page to free (docs/impl/inline.md).

(defn arm-reads-name [n]
  (let [s (string "a" n "-heap-elem")]
    (if s (string s "!") "")))

(defn and-test-arm-reads [n]
  (let [s (string "b" n "-heap-elem")]
    (if (and (> n 0) s) (string s "?") s)))

(defn cond-test-arm-reads [n]
  (let [s (string "c" n "-heap-elem")]
    (cond
      (and (> n 5) s) (string s "<")
      s (string s ">")
      "")))

(defn kept-from-test [n]
  (def acc @[])
  (var k 0)
  (while (and (< k n)
              (let [b (string "d" k "-heap-elem")]
                (push acc b)
                b))
    (assign k (inc k)))
  (freeze acc))

(defn captured-in-test [n]
  (def acc @[])
  (var k 0)
  (while (and (< k n)
              (let [b (string "e" k "-heap-elem")]
                (push acc (fn [] b))
                b))
    (assign k (inc k)))
  (map (fn [f] (f)) acc))

(defn element-kept [gs x]
  (def acc @[])
  (var k 0)
  (while (let [e (gs k)]
           (when (= e x)
             (push acc e)
             true))
    (assign k (inc k)))
  (freeze acc))

; A name a phi merges is read by a later branch's test and by a loop in its
; arm. Functionalization tests the merge with a node of its own, so the test's
; release cannot land past the arm while running before it.
(defn mk-sig [name]
  {:bits |:a| :propagates |(length name)|})
(def @mk-call mk-sig)

(defn merged-then-looped [name]
  (def @sig nil)
  (let [[ok? val] [true (mk-call name)]]
    (when ok? (assign sig val)))
  (when sig
    (let [items (->array (get sig :propagates))]
      (def @idx 0)
      (def @acc 0)
      (while (< idx (length items))
        (assign acc (+ acc (get items idx)))
        (assign idx (inc idx)))
      acc)))

(def @arm-call arm-reads-name)
(def @and-call and-test-arm-reads)
(def @cond-call cond-test-arm-reads)
(def @kept-call kept-from-test)
(def @captured-call captured-in-test)
(def @element-call element-kept)

(def @i 0)
(while (< i 200)
  (assert (= (arm-call 1) "a1-heap-elem!")
          "the arm reads the name its test read")
  (assert (= (and-call 2) "b2-heap-elem?")
          "the arm reads a name an and test handed on")
  (assert (= (cond-call 3) "c3-heap-elem>")
          "a later clause reads a name its test read")
  (assert (= (kept-call 3) ["d0-heap-elem" "d1-heap-elem" "d2-heap-elem"])
          "each value a test made survives in the container")
  (assert (= (captured-call 3) ["e0-heap-elem" "e1-heap-elem" "e2-heap-elem"])
          "each value a test made survives in a closure")
  (assert (= (element-call ["dash-heap-elem" "dash-heap-elem" "x-heap-elem"]
                           "dash-heap-elem") ["dash-heap-elem" "dash-heap-elem"])
          "each element a test read survives in the container")
  (assert (= (merged-then-looped "abc") 3)
          "a merged name survives the loop in the arm its test opened")
  (assign i (inc i)))

(println "region-loop-test-release-uaf: ok")
