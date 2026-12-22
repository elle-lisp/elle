(elle/epoch 22)
; audited: 2026-12-08
; std/check's form of a case: its replay, which of two forms is simpler, and each edit the walk and the shrinker name by draw.
; docs/stdlib/check/overview.md
;
; The counter-factual: an edit that changes the right draw at the wrong place
; still makes a form that replays, and the shrinker would keep many such
; cases. So each test names the choice every draw of the edited form answers.
;
; Each claim here holds whatever the form holds, so the bounds of every case
; stay the same under each edit but a deletion past the last draw.

(include-file "check/parts.lisp")

(defn replayed [g f]
  "[value choices record]: what G makes from a replay of the form F, the
   choice each of its draws answered, and the record of the replay."
  (let [src (form:replay f)
        v (g (src :draw))
        record ((src :record))]
    [v (record :choices) record]))

(defn record-of [g choices bounds]
  "The record of G's replay of the form whose draws answer CHOICES under
   BOUNDS."
  (get (replayed g (form:of-choices choices bounds)) 2))

(def three (fn [draw] [(draw 10) (draw 10) (draw 10)]))
(def digits (fn [draw] (draw (gen:int 0 9) 0 5)))
(def pairs (fn [draw] (draw (fn [d] [(d 10) (d 10)]) 0 4)))

; ── a form replays its choices ────────────────────────────────────────
(assert (= [1 2 3] (get (replayed three (form:of-choices [1 2 3] [10 10 10])) 1))
        "a form made of choices replays them")
(let [r (record-of three [4 0 9] [10 10 10])]
  (assert (= [4 0 9] (get (replayed three (form:of r)) 1))
          "and the form of a record replays the choices it recorded"))
(assert (= [7 0 0] (get (replayed three (form:of-choices [7] [10])) 1))
        "each draw past the end of a form answers 0")

; ── which of two forms is simpler ─────────────────────────────────────
(defn simpler? [a b]
  "Whether the form of choices A, under bounds of 10, is simpler than B's."
  (form:simpler? (form:of-choices a (map (fn [_] 10) a))
                 (form:of-choices b (map (fn [_] 10) b))))

(assert (simpler? [1 2 3] [1 3 0]) "smaller at the first choice that differs")
(assert (simpler? [9 9] [0 0 0]) "fewer draws of the same bounds")
(assert (not (simpler? [1 2 3] [1 2 3])) "a form is not simpler than itself")
(assert (not (simpler? [1 3 0] [1 2 3])) "nor than a smaller one")

; ── a deletion, and a changed choice ──────────────────────────────────
(let [r (record-of three [1 2 3] [10 10 10])]
  (assert (= [1 3 0] (get (replayed three (get (form:deletions r 1) 0)) 1))
          "deleting a draw moves each later choice up one draw")
  (assert (= [1 2 0] (get (replayed three (get (form:deletions r 2) 0)) 1))
          "and deleting the last leaves a 0 past the end")
  (assert (= [1 2 0] (get (replayed three (form:with-choice r 2 0)) 1))
          "a changed choice keeps every other draw")
  (assert (= [7 2 3] (get (replayed three (form:with-choice r 0 7)) 1))
          "at any draw"))

; ── elements: a run deleted, and two swapped ──────────────────────────
(let [r (record-of digits [4 5 6 7 8] [6 10 10 10 10])]
  (assert (= [[5 8] [2 5 8]]
             (slice (replayed digits (form:without-elements r 0 1 2)) 0 2))
          "deleting elements 1 and 2 writes the length 2 less")
  (assert (= [[] [0]]
             (slice (replayed digits (form:without-elements r 0 0 4)) 0 2))
          "and deleting every element leaves the empty array"))

(let [r (record-of digits [3 9 1 2] [6 10 10 10])]
  (assert (= [1 9 2] (get (replayed digits (form:swapped r [1 2] [2 3])) 0))
          "a swap of two spans puts the smaller first")
  (assert (nil? (form:swapped r [2 3] [3 4]))
          "and gives no form when the pair is already in order"))

(let [r (record-of pairs [2 5 6 1 2] [5 10 10 10 10])]
  (assert (= [[1 2] [5 6]] (get (replayed pairs (form:swapped r [1 3] [3 5])) 0))
          "a swap moves every draw of each span")
  (assert (= [[1 2]] (get (replayed pairs (form:without-elements r 0 0 1)) 0))
          "and a deletion every draw of each element"))

; ── the spans of generator calls ──────────────────────────────────────
; The counter-factual: a span that names its generator keeps the generator,
; and a generator can hold a function that holds the source's draw.
(let [src (form:replay (form:of-choices [1 2 3] [10 10 10]))
      d (fn [draw] (draw 10))
      e (fn [draw] (draw 10))
      both (fn [draw]
             [(source:invoke d draw) (source:invoke d draw)
              (source:invoke e draw)])]
  ((src :generate) both)
  (assert (= [[0 1] [1 2] [2 3] [0 3]] ((src :spans)))
          "a span holds the first draw of a call and the first after it, alone"))

(println "check-form: all tests passed")
