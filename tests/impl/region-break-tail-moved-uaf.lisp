(elle/epoch 22)
; audited: 2026-12-14
; A replica at a break before a moving tail call frees nothing the callee, the caller or a container still reads.
; docs/impl/region/breakpoint.md
;
; Soundness complement of region-break-tail-moved.lisp. The break's replica
; releases the parameters the later tail call moves, on the path where the
; call never runs. Three ways it could be wrong, and each faults here under
; guardfree. It frees the value the break carries out. It runs on the
; fall-through as well, ahead of the callee that takes the value. It releases
; a value twice, so a container that still holds it reads a freed page.
;
; Every witness reads a string inside a struct after the call, so an early
; free faults rather than reading stale bytes. A fresh subject per iteration
; keeps region ids churning, so a freed region is recycled under the reader.
; Each string ends in the 10 bytes `-heap-elem`, so it runs over 8 bytes: a
; shorter one lives in its value, and the read would stop at the struct
; (docs/impl/inline.md).

; ── callees, bound mutable so no graft inlines the call ─────────────────────

(def @read-both (fn [x y] (+ (length x:k) (length y:k))))

(defn mk [tag i]
  {:k (string tag i "-heap-elem")})

; ── witnesses ────────────────────────────────────────────────────────────────

; (a) the break carries a parameter the fall-through would move. It is the
; returned value, so the replica must leave it alone.
(defn w-carry [a b n]
  (block (when (> n 0) (break a))
    (read-both a b)))

; (b) the fall-through hands both parameters to the callee, which reads them.
(defn w-fall [a b n]
  (block (when (> n 0) (break 0))
    (read-both a b)))

; (c) the break fires, and the caller's container still holds the argument.
(defn w-held [a b n]
  (block (when (> n 0) (break 1))
    (read-both a b)))

; ── drive: a fresh subject each iteration; an early free faults on the read ──
(def kept @[])
(var i 0)
(var a 0)
(var b 0)
(var c 0)
(while (< i 3000)
  (assign a (length (get (w-carry (mk "a" i) (mk "x" i) 1) :k)))
  (assign b (w-fall (mk "b" i) (mk "y" i) 0))
  (let [v (mk "c" i)]
    (push kept v)
    (w-held v (mk "z" i) 1))
  (assign c (length (get (get kept i) :k)))
  (assign i (inc i)))

(assert (> a 0) "the value the break carries was freed under the caller")
(assert (> b 0) "the fall-through's callee read a freed argument")
(assert (> c 0) "a value a container holds was freed by the break's replica")
(assert (= (length kept) 3000) "every subject stays in the container")
(assert (> (length (get (get kept 0) :k)) 0)
        "the first subject is still readable")

(println "region-break-tail-moved-uaf: ok")
