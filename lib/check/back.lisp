(elle/epoch 22)
; audited: 2026-12-21
;; The way back of each generator of gen.lisp: a function of a value that answers the choices of a case that makes it, or nil.
;; docs/stdlib/check/reflect.md
;; docs/stdlib/check/overview.md
;;
;; Each function here takes what its generator took, and answers that
;; generator's way back. A way back answers every choice its generator draws
;; for the value, in order. So the choices of the parts of a value join end
;; to end, and no part reads the choices of the next. A way back compares
;; with `identical?`, so it answers for the value its generator makes and for
;; no mutable twin of it.

(fn [&named errors reflect]
  (defn joined [head n part]
    "The choices HEAD, then the choices (PART i) answers for each i below N
     in order, or nil once one of them is nil."
    (let [out (thaw head)
          @whole true
          @i 0]
      (while (and whole (< i n))
        (let [choices (part i)]
          (if (nil? choices)
            (assign whole false)
            (each c in choices
              (push out c))))
        (assign i (+ i 1)))
      (when whole (freeze out))))

  (defn choice-of-int [lo hi v]
    "The choice that names V, from LO to HI: the inverse of the int-of-choice
     of gen.lisp."
    (cond
      (>= lo 0) (- v lo)
      (<= hi 0) (- hi v)
      true
        (let [shorter (min hi (- lo))]
          (cond
            (> v shorter) (+ v shorter)
            (< v (- shorter)) (- shorter v)
            (> v 0) (- (* 2 v) 1)
            true (* 2 (- v))))))

  (defn constant [c]
    "No choice, for a value identical to C."
    (fn [v] (when (identical? v c) [])))

  (defn bool []
    "Choice 0 for false, and 1 for true."
    (fn [v]
      (cond
        (= v false) [0]
        (= v true) [1])))

  (defn int [lo hi]
    "The choice that names an integer from LO to HI."
    (fn [v] (when (and (int? v) (<= lo v) (<= v hi)) [(choice-of-int lo hi v)])))

  (defn element [xs]
    "The index of the first element of XS that is identical to the value."
    (fn [v]
      (let [i (find-index (fn [x] (identical? x v)) xs)]
        (when i [i]))))

  (defn one-of [gens]
    "The index of the first generator of GENS that makes the value, then that
     generator's choices."
    (fn [v]
      (each i in (range (length gens))
        (let [choices (reflect:reflect (get gens i) v)]
          (when choices
            (break (freeze (concat [i] choices))))))))

  (defn array-of [g min most]
    "The length of an immutable array of MIN to MOST values of G, less MIN,
     then the choices of each element."
    (fn [v]
      (when (and (= :array (type-of v)) (<= min (length v)) (<= (length v) most))
        (joined [(- (length v) min)] (length v)
                (fn [i] (reflect:reflect g (get v i)))))))

  (defn tuple [gens]
    "The choices of each part of an immutable array of one value of each
     generator of the array GENS."
    (fn [v]
      (when (and (= :array (type-of v)) (= (length v) (length gens)))
        (joined [] (length gens)
                (fn [i] (reflect:reflect (get gens i) (get v i)))))))

  (defn map-of [f g from]
    "The choices of (FROM v) in G, when F maps that value to one identical
     to v."
    (fn [v]
      (let [u (from v)
            choices (reflect:reflect g u)]
        (when (and choices (identical? (f u) v)) choices))))

  (defn bind [f g from]
    "The choices of (FROM v) in G, then the choices of v in the generator F
     answers for that value. F is not called when G does not make the value.
     Raise :argument-error when F answers a value that is not a function."
    (fn [v]
      (let [u (from v)
            choices (reflect:reflect g u)]
        (when choices
          (let [h (f u)]
            (errors:expect (fn? h) "bind" "f to return a function" h)
            (joined choices 1 (fn [_] (reflect:reflect h v))))))))

  (defn filter-of [pred g]
    "The choices of a value in G, when PRED keeps it. PRED sees only a value
     that G makes."
    (fn [v]
      (let [choices (reflect:reflect g v)]
        (when (and choices (pred v)) choices))))

  {:choice-of-int choice-of-int
   :constant constant
   :bool bool
   :int int
   :element element
   :one-of one-of
   :array-of array-of
   :tuple tuple
   :map map-of
   :bind bind
   :filter filter-of})
