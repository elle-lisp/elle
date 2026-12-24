(elle/epoch 22)
; audited: 2026-12-23
; Rejected shrink candidates release their replay sources as the search runs.
; docs/stdlib/check/overview.md
;
; The elements all differ, so each deletion is another candidate. Equal
; elements would leave repeats, which the shrinker does not run.

(def check ((import "std/check")))
(def budget 400)
(def @calls 0)
(def @first-live 0)
(def @last-live 0)
(def elements (->array (range 1 46)))
(def result
  (check:run (check:array-of (check:int 0 99) 45)
             (fn [xs]
               (assign calls (+ calls 1))
               (assign last-live (arena/region-count))
               (when (= calls 1) (assign first-live last-live))
               (< (length xs) 45)) :choices [45 ...elements] :shrinks budget))

(assert (= (+ budget 2) calls)
        "the shrinker runs the full budget, and the shrunk case replays once")
(assert (= :property (result :failed-in)) "the property still fails")
(assert (= elements (result :value)) "no deletion keeps the failure")
(assert (= false (result :minimal)) "the budget stops the search")

; The first sample lacks the shrinker's active search. The margin covers
; that search and the current replay, but not a source per rejected case.
(def growth (- last-live first-live))
(assert (< growth 256)
        (string "live regions grew by " growth " during shrinking"))
