(elle/epoch 22)
; audited: 2026-12-20
; std/check: the bytes and structs their generators make, how each shrinks, and the arguments the generators of data refuse.
; docs/stdlib/check/data.md
; docs/stdlib/check/arguments.md
;
; The counter-factual: a struct that draws its keys in another order makes
; the same struct from choice 0, so the replay here names the key that takes
; the first choice. One byte in 256 is 255 with no edge, so the sample counts
; how often 255 comes and does not ask only that it comes.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

(def digit (check:int 0 9))
(def wide (check:int 0 1000))

(defn replayed [choices g]
  "The value G makes from a replay of CHOICES."
  (g ((source:replay choices) :draw)))

; ── bytes ─────────────────────────────────────────────────────────────
(assert (= [(bytes)] (check:enumerate (check:bytes 4) 0))
        "bytes: the simplest holds no byte")
(assert (= [(bytes 0 0)] (check:enumerate (check:bytes 4 :min 2) 0))
        "bytes with :min: that many zeros")
(assert (= [(bytes) (bytes 0) (bytes 1) (bytes 0 0)]
           (check:enumerate (check:bytes 2) 2))
        "bytes draws a length, then each byte")
(assert (= (bytes 7 255) (replayed [2 7 255] (check:bytes 3)))
        "a byte's choice is its value")

(let [all (check:sample (check:bytes 8 :min 2) :seed 4 :count 200)
      @top 0]
  (each b in all
    (assert (= :bytes (type-of b)) "a sampled value is immutable bytes")
    (assert (and (<= 2 (length b)) (<= (length b) 8))
            "sampled bytes keep their length from :min to max")
    (each i in (range (length b))
      (when (= 255 (get b i)) (assign top (+ top 1)))))
  ; One byte in 256 is 255 by its choice alone: about 4 of these thousand.
  (assert (> top 20) "255 is an edge of each byte"))

(each seed in (range 5)
  (let [r (check:run (check:bytes 8)
                     (fn [b]
                       (all? (fn [i] (<= (get b i) 100)) (range (length b))))
                     :depth 0 :seed seed)]
    (assert (= (bytes 101) (r :value))
            (string "seed " seed ": bytes shrink to the one byte that fails"))
    (assert (= [1 101] (r :choices)) "a length of 1, then the byte")))

; ── struct ────────────────────────────────────────────────────────────
(def point (check:struct {:x digit :on (check:bool)}))
(assert (= [{:x 0 :on false}] (check:enumerate point 0))
        "struct: each part's simplest")
(assert (= |{:x 0 :on false} {:x 1 :on false} {:x 0 :on true}|
           (apply set (check:enumerate point 1)))
        "struct draws one value for each key")
(assert (= 3 (length (check:enumerate point 1))) "and makes each case once")
(assert (= [{}] (check:enumerate (check:struct {}) 3))
        "a shape of no keys makes the empty struct")
(assert (= :struct (type-of (replayed [] (check:struct @{:x digit}))))
        "a mutable shape makes an immutable struct")

(let [shape {:x digit :y digit}
      order (->array (keys shape))]
  (assert (= (from-pairs [[(get order 0) 1] [(get order 1) 0]])
             (replayed [1 0] (check:struct shape)))
          "struct draws its keys in the order (keys shape) gives them"))

(each seed in (range 5)
  (let [r (check:run (check:struct {:x wide :y wide})
                     (fn [p] (or (< (p :x) 500) (< (p :y) 3))) :depth 0
                     :seed seed)]
    (assert (= {:x 500 :y 3} (r :value))
            (string "seed " seed ": each part of a struct shrinks"))))

(let [r (check:run (check:struct {:x wide :y wide}) (fn [p] (< (p :x) 500))
                   :explain 10)]
  (assert (= [{:x 500 :y 0} [[:y]]] [(r :value) (r :free)])
          "a free part of a struct is named by its key"))

; ── arguments ─────────────────────────────────────────────────────────
(defn nested [t]
  (check:array-of t 3))

(each [name f why] in [["bytes" (fn [] (check:bytes 2 :min 3))
                        "bytes refuses a :min above max"]
                       ["bytes" (fn [] (check:bytes -1)) "and a max below 0"]
                       ["bytes" (fn [] (check:bytes "x"))
                        "and a max that is not an integer"]
                       ["struct" (fn [] (check:struct [digit]))
                        "struct refuses a shape that is not a struct"]
                       ["struct" (fn [] (check:struct {:a 3}))
                        "and a value that is not a function"]
                       ["unique" (fn [] (check:unique 3 2))
                        "unique refuses a g that is not a function"]
                       ["unique" (fn [] (check:unique digit 2 :min 3))
                        "and a :min above max"]
                       ["set-of" (fn [] (check:set-of 3 2))
                        "set-of refuses a g that is not a function"]
                       ["set-of" (fn [] (check:set-of digit 2 :min 3))
                        "and a :min above max"]
                       ["recursive" (fn [] (check:recursive 3 nested 2))
                        "recursive refuses a leaf that is not a function"]
                       ["recursive" (fn [] (check:recursive digit 3 2))
                        "and an extend that is not a function"]
                       ["recursive" (fn [] (check:recursive digit nested -1))
                        "and a depth below 0"]
                       ["recursive" (fn [] (check:recursive digit (fn [_] 3) 1))
                        "and an extend that returns no function"]]
  (let [err (raises f)]
    (assert (= :argument-error (err :error)) why)
    (assert (string/starts-with? (err :message) (string name ": "))
            (string "the message names " name))))

; ── no capability, and the submodule ──────────────────────────────────
(let [all (check:tuple (check:bytes 3) point (check:unique digit 3)
                       (check:set-of digit 3) (check:recursive digit nested 2))
      r (check:run all (fn [_] true) :trials 20 :deny |:io :exec :ffi :ambient|)]
  (assert (r :passed) "the generators of data need no capability"))

(assert (= (check:enumerate (check:bytes 2) 2) (run:enumerate (data:bytes 2) 2))
        "the data submodule makes what the module makes")

(println "check-data: all tests passed")
