(elle/epoch 22)
; audited: 2026-12-02
; Each unit in which the fiber comes to hold a value no step makes runs under leek with no verdict.
; docs/spec/taken.md
; src/leek/overview.md
;
; The counter-factuals: without its Move of r, `taken` draws :stale and
; :twice, because the release of f frees the payload the fiber still uses;
; without the Move of k into f, the maker leaves k unreached. A unit added to
; taken.md and run nowhere here fails the last assertion.

(def {:leek leek} ((import "../../src/leek/leek")))
(def {:units units} ((import "../../docs/spec/taken.md")))

(def ran @[])

(defn unit [name]
  "The unit NAME, which this file then counts as run."
  (push ran name)
  (get units name))

(defn runs [unit args result what]
  "Assert that leek runs UNIT on ARGS to RESULT with no signal and no verdict."
  (def answer (leek unit args))
  (assert (= [result nil []]
             [(get answer :result) (get answer :signal) (get answer :verdicts)])
          what))

(runs (unit :claimed) [] 0 "claimed")
(runs (unit :cell) [] nil "cell")
(runs (unit :taken) [] 0 "taken")
(runs (unit :kept) [] 0
      "kept, whose o holds the nil a fiber value holds before its first resume")
(runs (unit :replaced) [] 0 "replaced")

(assert (= (->array (sort (keys units)))
           (->array (sort (distinct (freeze ran)))))
        "each unit of taken.md runs here")

(println "leek-taken: ok")
