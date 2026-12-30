(elle/epoch 22)
; audited: 2026-12-29
; ffi/callback counts the closure it holds at its own seam, and ffi/callback-free gives that count back.
; docs/impl/region/effects.md
;
; tests/lang/ffi-callback-lifetime.lisp pins what a program sees. This file
; pins the two faces of the count.
;
; - The use-after-free face: the sidecar arms guardfree, so a read of a freed
;   closure faults even where the page still holds the old bytes. The module
;   below reads its signature as an upvalue, so the solver has no region pair to
;   key an incref on. A `bind` at file level is inlined, which names the pair and
;   hides the fault.
; - The leak face: where the solver CAN name the pair, a compile-time incref
;   has no release to balance it. The counter-factual grew about two regions
;   for each callback made and freed: the closure and the state it captures.

(def sig (ffi/signature :int []))

(defn bind [f]
  (ffi/callback sig f))

; ── The closure as an owned parameter ─────────────────────────────────
(defn module []
  (def own-sig (ffi/signature :int []))
  (defn bind-own [f]
    (ffi/callback own-sig f))
  (defn make-own [n]
    (let [state @{:n n}]
      (bind-own (fn [] state:n))))
  {:make make-own :sig own-sig})

(def m (module))
(def held @[])
(each i in (range 100)
  (push held (m:make i)))
(var i 0)
(while (< i 100)
  (assert (= (ffi/call (get held i) m:sig) i)
          "the closure is intact (not a freed-page read)")
  (ffi/callback-free (get held i))
  (assign i (+ i 1)))

; ── Leak face ─────────────────────────────────────────────────────────
(defn make [n]
  (let [state @{:n n}]
    (bind (fn [] state:n))))

(defn delta [thunk n]
  ; One warmup run absorbs one-time setup regions.
  (thunk 200)
  (let [before (arena/region-count)]
    (thunk n)
    (- (arena/region-count) before)))

(defn literal [n]
  "The closure and the signature meet in one function."
  (var k 0)
  (while (< k n)
    (let [state @{:n k}
          cb (ffi/callback sig (fn [] state:n))]
      (assert (= (ffi/call cb sig) k) "literal callback")
      (ffi/callback-free cb))
    (assign k (+ k 1))))

(defn parameter [n]
  (var k 0)
  (while (< k n)
    (let [cb (make k)]
      (assert (= (ffi/call cb sig) k) "parameter callback")
      (ffi/callback-free cb))
    (assign k (+ k 1))))

(def cell @[nil])
(defn one-shot [n]
  "Each callback frees itself while it runs."
  (var k 0)
  (while (< k n)
    (let [state @{:n k}]
      (put cell 0
           (bind (fn []
                   (ffi/callback-free (get cell 0))
                   state:n))))
    (assert (= (ffi/call (get cell 0) sig) k) "one-shot callback")
    (assign k (+ k 1))))

(defn refused [n]
  "A callback ffi/callback refuses holds nothing."
  (var k 0)
  (while (< k n)
    (let [state @{:n k}
          [ok? _] (protect (bind (fn [_] state:n)))]
      (assert (not ok?) "the arity is refused"))
    (assign k (+ k 1))))

; Discriminator: a callback never freed holds its regions, so the gauge MUST
; climb. If it does not, the verdicts below are void.
(def kept @[])
(defn grow [n]
  (var k 0)
  (while (< k n)
    (push kept (make k))
    (assign k (+ k 1))))

(let [grow-slope (delta grow 1000)]
  (assert (< 900 grow-slope)
          (string "gauge dead: unfreed callbacks grew only " grow-slope
                  " regions over 1000")))
(each [name thunk] in [["literal" literal] ["parameter" parameter]
                       ["one-shot" one-shot] ["refused" refused]]
  (let [slope (delta thunk 1000)]
    (assert (< slope 100)
            (string name " callbacks leak: growth " slope " over 1000 cycles"))))
(each cb in kept
  (ffi/callback-free cb))

(println "region-ffi-callback-closure-uaf: ok")
