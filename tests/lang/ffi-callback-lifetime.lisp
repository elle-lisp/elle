(elle/epoch 22)
; audited: 2026-12-29
; A callback holds its closure until ffi/callback-free, however the closure reached ffi/callback.
; docs/ffi/callbacks.md
;
; The trap: the program keeps the pointer alone, as a program that hands a
; handler to a toolkit does. The counter-factual holds the closure only where
; ffi/callback sees the closure and the signature in one function. A closure
; that arrives through a parameter is then freed under C, and the call reads
; whatever took its place. Each case fills the freed slots before it calls, so
; a stale read finds another object.

(def thunk (ffi/signature :int []))

(defn refill []
  "Allocate over any slot a premature free gave back."
  (let [churn @[]]
    (each i in (range 2000)
      (push churn @[i (string "churn string " i)]))
    (length churn)))

(defn call-later [cb]
  (refill)
  (ffi/call cb thunk))

;; ── a closure that arrives through a parameter ──────────────────────

(defn module [roots]
  (def sig (ffi/signature :int [:ptr]))
  (defn bind [handler]
    (let [cb (ffi/callback sig handler)]
      (push roots cb)
      cb))
  (defn embed []
    (let [state @{:answer 42}]
      (bind (fn [_] state:answer))))
  embed)

(def roots @[])
(def embed (module roots))
(def embedded (embed))
(refill)
(assert (= (ffi/call embedded (ffi/signature :int [:ptr]) nil) 42)
        "a closure bound through a parameter outlives the function that made it")
(ffi/callback-free embedded)
(assert (= (length roots) 1) "the program kept the pointer alone")

;; ── a closure the maker also stored ─────────────────────────────────

(defn bind [f]
  (ffi/callback thunk f))

(defn stored-before []
  (let [state @{:n 5}
        f (fn [] state:n)
        box @[]]
    (push box f)
    (let [cb (bind f)]
      (assert (= (length box) 1) "the box holds the closure")
      cb)))

(defn stored-after []
  (let [state @{:n 6}
        f (fn [] state:n)
        box @[]
        cb (bind f)]
    (push box f)
    (assert (= (length box) 1) "the box holds the closure")
    cb))

(def before (stored-before))
(def after (stored-after))
(assert (= (call-later before) 5) "the callback outlives a box filled before it")
(assert (= (call-later after) 6) "the callback outlives a box filled after it")
(ffi/callback-free before)
(ffi/callback-free after)

;; ── state, and a pointer freed twice ────────────────────────────────

(defn counter [start]
  (let [state @{:n start}]
    (bind (fn []
            (put state :n (+ state:n 1))
            state:n))))

(def tick (counter 41))
(assert (= (call-later tick) 42) "the callback keeps what its closure captured")
(assert (= (call-later tick) 43) "and keeps it between calls")
(ffi/callback-free tick)
(def [freed? err] (protect (ffi/callback-free tick)))
(assert (not freed?) "a callback is freed once")
(assert (= (get err :error) :ffi-error) "the second free is an ffi-error")

;; ── a callback that frees itself ────────────────────────────────────
;
; The trap: the free arrives while C is still inside the callback, so its
; closure, its signature and its code are all in use.

(def pending @[])
(defn once [value]
  (let [state @{:n value}]
    (push pending
          (bind (fn []
                  (ffi/callback-free (get pending 0))
                  (refill)
                  state:n)))))

(once 7)
(def one-shot (get pending 0))
(assert (= (ffi/call one-shot thunk) 7)
        "a callback that frees itself runs to its end")
(def [again? _] (protect (ffi/callback-free one-shot)))
(assert (not again?) "the free inside the callback counted")

;; ── a call inside a callback ────────────────────────────────────────
;
; The trap: both calls go through one signature value, and the outer call still
; reads it. The counter-factual writes to the signature on every call, which
; aborts the process inside C.

(def leaf (bind (fn [] 1)))
(def outer (bind (fn [] (+ 1 (ffi/call leaf thunk)))))
(assert (= (ffi/call outer thunk) 2)
        "a callback calls C through the signature that reached it")
(ffi/callback-free outer)
(ffi/callback-free leaf)

;; A callback that another call reaches is still running after that call ends.
(def outer-ptr @[])
(def inner
  (bind (fn []
          (ffi/callback-free (get outer-ptr 0))
          1)))
(defn nested [value]
  (let [state @{:n value}]
    (push outer-ptr
          (bind (fn []
                  (let [got (ffi/call inner thunk)]
                    (refill)
                    (+ got state:n)))))))
(nested 10)
(assert (= (ffi/call (get outer-ptr 0) thunk) 11)
        "a callback freed by a nested call runs to its end")
(ffi/callback-free inner)
