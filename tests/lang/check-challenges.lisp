(elle/epoch 22)
; audited: 2026-12-24
; std/check on the published shrinking challenges that edits of one draw or one run of elements solve.
; docs/stdlib/check/shrink.md
;
; The challenges are those of github.com/jlink/shrinking-challenge. Each
; names its smallest counterexample in its own library's order, and each test
; here names the smallest case in the order docs/stdlib/check/shrink.md
; defines. A seeded run skips the enumeration, so the shrinker starts from a
; case the seed decides. A replay starts it from a case far from the smallest.
;
; tests/lang/check-joint.lisp holds the challenges that need several draws
; changed at once.

(def check ((import "std/check")))

(defn shrunk [g prop seed]
  "The value a run of PROP over G from SEED shrinks to."
  (get (check:run g prop :depth 0 :seed seed) :value))

(defn replayed [g prop choices]
  "The value the case that CHOICES make shrinks to, under PROP over G."
  (get (check:run g prop :choices choices) :value))

(def ints (check:array-of (check:int -1000 1000) 10))

; ── reverse ───────────────────────────────────────────────────────────
(defn palindrome? [xs]
  (= xs (reverse xs)))

(each seed in (range 3)
  (assert (= [0 1] (shrunk ints palindrome? seed))
          (string "reverse, seed " seed ": two elements, 0 first")))
(assert (= [0 1] (replayed ints palindrome? [2 1999 2000]))
        "reverse: [1000 -1000] lowers both")

; ── distinct ──────────────────────────────────────────────────────────
(defn under-3? [xs]
  (< (length (apply set xs)) 3))

(each seed in (range 3)
  (assert (= [0 1 -1] (shrunk ints under-3? seed))
          (string "distinct, seed " seed ": the three simplest integers")))
(assert (= [0 1 -1] (replayed ints under-3? [5 2000 1999 2000 7 1999]))
        "distinct: five elements leave the three simplest, in order")

(println "check-challenges: all tests passed")
