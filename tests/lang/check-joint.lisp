(elle/epoch 22)
; audited: 2026-12-11
; std/check on the published shrinking challenges whose smallest case needs several draws changed at once.
; docs/stdlib/check/shrink.md
;
; tests/lang/check-challenges.lisp says where the challenges come from and
; how a test names a smallest case. The counter-factual: a shrinker that
; edits one draw or one run of elements at a time stops at each replayed
; start here. Lowering one of two equal values ends the duplicate, and
; deleting one inner array of a split start passes.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def seeds (range 3))

(defn shrunk [g prop seed]
  "The value a run of PROP over G from SEED shrinks to."
  (get (check:run g prop :depth 0 :seed seed) :value))

(defn replayed [g prop choices]
  "The value the case that CHOICES make shrinks to, under PROP over G."
  (get (check:run g prop :choices choices) :value))

(defn flat [xss]
  "The elements of each array of XSS, in order."
  (fold concat [] xss))

(def ints (check:array-of (check:int -1000 1000) 10))

; ── large union list ──────────────────────────────────────────────────
; One inner array of five takes seven choices, and five of one take eleven.
(def lists (check:array-of ints 10))
(defn under-5? [xss]
  (< (length (apply set (flat xss))) 5))

(each seed in seeds
  (assert (= [[0 1 -1 2 -2]] (shrunk lists under-5? seed))
          (string "large union list, seed " seed ": one array of five")))
(assert (= [[0 1 -1 2 -2]] (replayed lists under-5? [5 1 0 1 1 1 2 1 3 1 4]))
        "large union list: five arrays of one join")

; ── nested lists ──────────────────────────────────────────────────────
; Each element draws once, from a bound of 1, so a second inner array costs
; a length choice more.
(def zeros (check:array-of (check:array-of (check:int 0 0) 20) 20))
(defn at-most-10? [xss]
  (<= (length (flat xss)) 10))
(def eleven [[0 0 0 0 0 0 0 0 0 0 0]])

(each seed in seeds
  (assert (= eleven (shrunk zeros at-most-10? seed))
          (string "nested lists, seed " seed ": one array of eleven")))
(assert (= eleven (replayed zeros at-most-10? [2 6 0 0 0 0 0 0 5 0 0 0 0 0]))
        "nested lists: two arrays join")

; ── deletion ──────────────────────────────────────────────────────────
(defn removed? [[xs i]]
  "Whether removing the first element equal to element I of XS removes that
   value from XS. Skip the case unless I is an index of XS."
  (check:assume (< i (length xs)))
  (let [x (get xs i)
        rest @[]
        @gone false]
    (each y in xs
      (if (and (not gone) (= y x)) (assign gone true) (push rest y)))
    (= 0 (count-of rest x))))

(def listed (check:tuple ints (check:int 0 10)))
(each seed in seeds
  (assert (= [[0 0] 0] (shrunk listed removed? seed))
          (string "deletion, seed " seed ": two zeros, and the first")))
(assert (= [[0 0] 0] (replayed listed removed? [2 999 999 0]))
        "deletion: [500 500] lowers both")

; ── difference ────────────────────────────────────────────────────────
; A random case almost never fails, so each test replays a far start.
(def positives (check:tuple (check:int 1 1000000) (check:int 1 1000000)))

(each [ok? start smallest what] in [[(fn [d] (not (= d 0))) [999999 999999]
                                     [10 10] "zero"]
                                    [(fn [d] (or (< d 1) (> d 4)))
                                     [999999 999996] [10 6] "small"]
                                    [(fn [d] (not (= d 1))) [999999 999998]
                                     [10 9] "one"]]
  (assert (= smallest
             (replayed positives (fn [[a b]] (or (< a 10) (ok? (abs (- a b)))))
                       start)) (string "difference must not be " what)))

; ── coupling ──────────────────────────────────────────────────────────
(defn no-two-cycle? [xs]
  "Whether no two indexes of XS each hold the other. Skip the case unless
   each element is an index of XS."
  (check:assume (all? (fn [v] (< v (length xs))) xs))
  (all? (fn [i]
          (let [j (get xs i)]
            (or (= i j) (not (= i (get xs j)))))) (range (length xs))))

(def indexes (check:array-of (check:int 0 10) 10))
(each seed in seeds
  (assert (= [1 0] (shrunk indexes no-two-cycle? seed))
          (string "coupling, seed " seed
                  ": two elements, each the other's index")))
(assert (= [1 0] (replayed indexes no-two-cycle? [3 0 2 1]))
        "coupling: [0 2 1] loses its 0 and lowers the rest")

; ── bound5 ────────────────────────────────────────────────────────────
; Two arrays must hold the values, and an empty array is a length choice of
; 0, so the last two arrays hold them. -1 is choice 2 and -32768 the last.
(defn sum16 [xs]
  "The sum of XS in 16-bit two's complement."
  (- (mod (+ (fold + 0 xs) 32768) 65536) 32768))

(def bounded
  (check:filter (fn [xs] (< (sum16 xs) 256))
                (check:array-of (check:int -32768 32767) 1)))

(each seed in seeds
  (assert (= [[] [] [] [-1] [-32768]]
             (shrunk (check:tuple bounded bounded bounded bounded bounded)
                     (fn [p] (< (sum16 (flat p)) 1280)) seed))
          (string "bound5, seed " seed ": -1 and -32768 in the last two")))

; ── calculator ────────────────────────────────────────────────────────
; A leaf at the depth limit draws its kind from a bound of 1, so a leaf
; takes two choices at every depth.
(defn expression [depth]
  "A generator of an integer, [:+ a b] or [:/ a b], nested at most DEPTH."
  (if (= depth 0)
    (check:one-of [(check:int -1000 1000)])
    (let [part (expression (- depth 1))]
      (check:one-of [(check:int -1000 1000)
                     (check:tuple (check:constant :+) part part)
                     (check:tuple (check:constant :/) part part)]))))

(defn zero-free? [e]
  "Whether no division in E has the literal 0 as its divisor."
  (or (int? e)
      (let [[op a b] e]
        (and (not (and (= op :/) (= b 0))) (zero-free? a) (zero-free? b)))))

(defn evaluate [e]
  "The value of E, where :/ divides integers."
  (if (int? e)
    e
    (let [[op a b] e]
      (if (= op :+) (+ (evaluate a) (evaluate b)) (/ (evaluate a) (evaluate b))))))

(defn evaluates? [e]
  "Whether E evaluates. Skip the case when E divides by the literal 0."
  (check:assume (zero-free? e))
  (evaluate e)
  true)

(each seed in seeds
  (assert (= [:/ 0 [:+ 0 0]] (shrunk (expression 4) evaluates? seed))
          (string "calculator, seed " seed ": 0 divided by 0 plus 0")))

(println "check-joint: all tests passed")
