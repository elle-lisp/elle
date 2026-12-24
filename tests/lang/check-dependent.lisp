(elle/epoch 22)
; audited: 2026-12-24
; std/check: the shrinks that lower a draw and delete the draws it decides, and that merge two elements into their sum.
; docs/stdlib/check/shrink.md
;
; The counter-factual: a shrinker that deletes a value alone leaves the count
; that chose it too high, and one that lowers the count alone drops the last
; value. Without these shrinks, each start and each seed here stops short of
; the case it names, except the two arrays that must keep both elements.
;
; The trap: a run can fail on a pair of edges before its first random case, and
; that case may need none of these shrinks. So a seed here names the random case
; itself.
;
; tests/lang/check-challenges.lisp says where the challenges come from.

(def check ((import "std/check")))
(include-file "check/parts.lisp")

(defn replayed [g prop choices]
  "The value the case that CHOICES make shrinks to, under PROP over G."
  (get (check:run g prop :choices choices) :value))

(defn random-start [g prop seed]
  "The choices of the first random case of G from SEED that PROP fails."
  (let [next-source (random:sources seed 100)]
    (each _ in (range 1100)
      (let [c (case:run-case g prop (next-source))]
        (when (c :failed-in) (break (c :choices)))))))

(defn shrunk [g prop seed]
  "The value that the first random case of G from SEED to fail shrinks to."
  (replayed g prop (random-start g prop seed)))

(defn from-example [g prop v]
  "The value the case of V shrinks to, under PROP over G."
  (get (check:run g prop :examples [v] :depth 0) :value))

(defn counted [g most]
  "A generator of a count from 1 to MOST, and then of that many values of G."
  (check:bind (check:int 1 most) (fn [n] (check:array-of g n :min n))))

(defn sum [xs]
  "The sum of XS."
  (fold + 0 xs))

; ── a count over values of one draw ───────────────────────────────────
(def digits (counted (check:int 0 99) 9))
(defn below-50? [xs]
  (all? (fn [x] (< x 50)) xs))

(each [choices where] in [[[2 0 0 0 70] "last"] [[2 0 70 0 0] "first"]]
  (assert (= [50] (replayed digits below-50? choices))
          (string "the values around a 70 that is " where " go")))

; Three values pass whatever they hold, so one value cannot go alone.
(assert (= [0 50]
           (replayed digits (fn [xs] (or (odd? (length xs)) (below-50? xs)))
                     [3 0 0 0 0 70])) "two values go with a count 2 lower")

; ── a count over values of several draws ──────────────────────────────
(def rows (counted (check:tuple (check:int 0 9) (check:int 0 9)) 4))
(defn low? [rs]
  (all? (fn [[_ b]] (< b 5)) rs))

(each choices in [[1 0 0 0 0 7] [3 0 0 0 0 0 0 0 0 7]]
  (assert (= [[0 5]] (replayed rows low? choices))
          "each row before the last goes whole"))

; ── two elements merged into their sum ────────────────────────────────
(def signed (check:array-of (check:int -5000 5000) 4))
(def positive (check:array-of (check:int 0 5000) 4))
(defn under-1000? [xs]
  (< (sum xs) 1000))

(assert (= [1000] (from-example signed under-1000? [1 999]))
        "a range across 0 merges into the sum of the choices plus 1")
(assert (= [1000] (from-example positive under-1000? [1 999]))
        "a range from 0 merges into the sum of the choices")
(assert (= [7 1000]
           (from-example signed
                         (fn [xs]
                           (or (not (= 7 (get xs 0 nil)))
                               (under-1000? (slice xs 1)))) [7 1 999]))
        "two elements behind another merge")

; A merge that ignored the least length would make [1000].
(assert (= [1 999]
           (from-example (check:array-of (check:int 0 5000) 4 :min 2)
                         under-1000? [1 999]))
        "an array at its least length keeps both elements")

; A merge that stopped the sum at the last choice would make [999].
(assert (= [500 501]
           (from-example (check:array-of (check:int 0 999) 4)
                         (fn [xs] (not (or (= xs [500 501]) (= xs [999]))))
                         [500 501]))
        "a sum that one draw cannot hold stays in two elements")

; ── length list ───────────────────────────────────────────────────────
(def listed (counted (check:int 0 1000) 100))
(defn below-900? [xs]
  (all? (fn [x] (< x 900)) xs))

(each seed in (range 1 9)
  (assert (= [900] (shrunk listed below-900? seed))
          (string "length list, seed " seed ": one element of 900")))

; ── binary heap ───────────────────────────────────────────────────────
; A heap is nil, or an array of its head, its left heap and its right heap.
; The size is a draw, and each half of it decides how deep the heap goes.
(defn heap-from [least size]
  "A generator of a heap whose head is LEAST or more, of SIZE at most."
  (if (= size 0)
    (check:constant nil)
    (check:one-of [(check:constant nil)
                   (check:bind (check:int least 2147483647)
                               (fn [head]
                                 (let [child (heap-from head (/ size 2))]
                                   (check:map (fn [[a b]] [head a b])
                                     (check:tuple child child)))))]
                  :weights [1 3])))

(def heaps (check:bind (check:int 0 20) (fn [size] (heap-from 0 size))))

(defn elements [heap]
  "The elements of HEAP, in no useful order."
  (if (nil? heap)
    []
    (let [[head a b] heap]
      (concat [head] (elements b) (elements a)))))

(defn merged [a b]
  "The heap of the elements of the heaps A and B."
  (cond
    (nil? a) b
    (nil? b) a
    (<= (get a 0) (get b 0))
      [(get a 0) (merged (get a 2) b) (get a 1)]
    true
      [(get b 0) (merged (get b 2) a) (get b 1)]))

(defn sorts? [heap]
  "Whether the head of HEAP and the elements of its merged children, which the
   challenge forgets to sort, are the elements of HEAP in order."
  (or (nil? heap)
      (let [[head a b] heap
            answer (concat [head] (elements (merged a b)))]
        (and (= answer (sort answer)) (= answer (sort (elements heap)))))))

(each seed in [1 5 7 14]
  (assert (= [0 nil [0 [0 nil nil] [1 nil nil]]] (shrunk heaps sorts? seed))
          (string "binary heap, seed " seed ": four elements")))

; ── bound5 ────────────────────────────────────────────────────────────
; tests/lang/check-joint.lisp holds it with arrays of at most one element.
; Here [1 32767] can stand where -32768 would, since its sum wraps to that.
(defn sum16 [xs]
  "The sum of XS in 16-bit two's complement."
  (- (mod (+ (sum xs) 32768) 65536) 32768))

(def bounded
  (check:filter (fn [xs] (< (sum16 xs) 256))
                (check:array-of (check:int -32768 32767) 10)))

(each seed in [51 53 58]
  (assert (= [[] [] [] [-1] [-32768]]
             (shrunk (check:tuple bounded bounded bounded bounded bounded)
                     (fn [xss] (< (sum16 (fold concat [] xss)) 1280)) seed))
          (string "bound5, seed " seed ": -1 and -32768 in the last two")))

(println "check-dependent: all tests passed")
