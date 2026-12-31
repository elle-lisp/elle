(elle/epoch 23)
; audited: 2026-12-30
; A heap value that restarts a wrapper's raise stays live wherever the raise's result goes, and is released once.
;
; docs/impl/typeinfer/facts.md
; docs/impl/region/bindings.md
;
; The sidecar arms guardfree, so a value released too early faults at its next
; read.
;
; A restart answers the wrapper's call, so its value takes the place of the
; number the op would have given. The compiler sees a raise in one arm and an op
; that allocates nothing in the other. So only the restart value's own count
; keeps it live, and only the binding that takes it releases it.
;
; The counter-factual: the op ran on past the raise over the operand it had
; refused, and the call answered 0 or nil. No heap value left a wrapper, and
; nothing here was read.
;
; Each restart value runs over 8 bytes, because a shorter string lives in its
; value and has no page to free (docs/impl/inline.md).

(defn heap-text [k]
  (string "restart-heap-elem-" k))

(def churn @[])

(defn restart-all [thunk k]
  "Restart each raise of THUNK with a fresh heap string, allocating over the
   pages a release could have returned. Answers [turns answer]."
  (let [f (fiber/new thunk |:error|)]
    (fiber/resume f)
    (var turn 0)
    (var answer nil)
    (while (= (fiber/status f) :paused)
      (assign answer (fiber/resume f (heap-text (+ (* 10 k) turn))))
      (push churn (string "churned-heap-elem-" turn))
      (assign turn (+ turn 1)))
    [turn answer]))

; ── the shapes a restart value lands in ─────────────────────────────

(defn returned [x]
  "The raise is the function's tail, so the restart value is what it returns."
  (+ (get x 0) 1))

(defn carried [start]
  "A loop's counter takes a restart value on each turn, and each displaces the last."
  (var i start)
  (var n 0)
  (while (%lt n 4)
    (assign i (+ i 1))
    (assign n (%add n 1)))
  i)

(defn walked [xs start]
  "A cursor that names the sequence itself on one path, as the one of `each` does."
  (let [@at (match (type-of xs)
              :list xs
              _ start)
        @n 0]
    (while (match (type-of xs)
             :list (pair? at)
             _ (%lt n 4))
      (match (type-of xs)
        :list (assign at (rest at))
        _ (assign at (+ at 1)))
      (assign n (%add n 1)))
    (string at "!")))

(defn drive [k]
  "Restart every shape once, and check that each answers its last restart value."
  (let [[turns answer] (restart-all (fn [] (returned [(heap-text k)])) k)]
    (assert (= turns 1) "one refused operand, one raise")
    (assert (= answer (heap-text (* 10 k))) "the restart value is returned"))
  (let [last (heap-text (+ (* 10 k) 3))]
    (let [[turns answer] (restart-all (fn [] (carried :no-number)) k)]
      (assert (= turns 4) "each turn refuses the value the last restart gave")
      (assert (= answer last) "the counter holds the last restart value"))
    (let [[turns answer] (restart-all (fn [] (walked [1 2 3] :no-number)) k)]
      (assert (= turns 4) "each step refuses the value the last restart gave")
      (assert (= answer (string last "!")) "the cursor holds the last value"))))

(defn drive-to [from to]
  (var k from)
  (while (< k to)
    (drive k)
    (while (not (empty? churn)) (pop churn))
    (assign k (+ k 1))))

; Churn region ids so a freed page is recycled onto a live region.
(drive-to 0 100)

(def before (arena/region-count))
(drive-to 100 400)
(def growth (- (arena/region-count) before))
(assert (< growth 50)
        (string "restart values leaked " growth " regions over 300 drives"))

(println "region-restart-value-uaf: ok")
