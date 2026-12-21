(elle/epoch 22)
; audited: 2026-12-20
; A send that holds a value's only reference moves the value's own region, and copies anything else.
; docs/impl/send/detach.md
;
; Each worker reads the page bytes its heap claims across one crossed send of
; a string one native built. A copy claims at least the string's bytes; a
; detach claims none for the message, only the small array the send answers.
;
; The counter-factual: a lowerer that offers a native nothing makes every send
; copy, so the moved rows claim as much as the copied one. The sidecar arms
; guardfree, so a read of a page the sender gave up faults, and turns the graft
; off, so the tail-position send stays a tail call.

(include-file "gauge/window.lisp")

(def size 900000)
(def small 100000)

(defn crossed [body]
  "Run BODY in a worker with the sender of a fresh channel, whose receiver
   stays here. Answer the worker's result and what the receiver reads."
  (let [[tx rx] (chan)
        got (sys/join (sys/spawn-vm (fn [] (body tx))))]
    [got (chan/recv rx)]))

; ── the send is the message's last use ───────────────────────────────

(let [[claimed [status m]] (crossed (fn [tx]
                                      (let [s (string/repeat "m" size)
                                            before (arena/page-bytes)]
                                        (chan/send tx s)
                                        (- (arena/page-bytes) before))))]
  (assert (< claimed small) "a moved message claims no copy")
  (assert (= status :ok) "the moved message arrives")
  (assert (= (length m) size) "with every byte"))

; ── the sender reads the message after the send ──────────────────────

(let [[claimed [status m]] (crossed (fn [tx]
                                      (let [s (string/repeat "c" size)
                                            before (arena/page-bytes)]
                                        (chan/send tx s)
                                        (let [after (arena/page-bytes)]
                                          (assert (= (length s) size)
                                            "the sender still reads its string")
                                          (- after before)))))]
  (assert (>= claimed size) "a message the sender still reads is copied")
  (assert (= status :ok) "the copy arrives")
  (assert (= (length m) size) "with every byte"))

; ── a send in tail position ──────────────────────────────────────────

(defn send-tail [tx s]
  "Send S on TX as this function's tail call."
  (chan/send tx s))

; The trap: a grafted call to send-tail puts the send in the worker's own body,
; where a non-tail send moves the message too. The sidecar turns the graft off,
; so the send stays send-tail's tail call.
(let [[claimed [status m]] (crossed (fn [tx]
                                      (let [s (string/repeat "t" size)
                                            before (arena/page-bytes)]
                                        (send-tail tx s)
                                        (- (arena/page-bytes) before))))]
  (assert (< claimed small) "a tail-position send moves its message")
  (assert (= status :ok) "the message arrives")
  (assert (= (length m) size) "with every byte"))

; ── a message whose part another call built ──────────────────────────

(let [[claimed [status m]] (crossed (fn [tx]
                                      (let [s (array (string/repeat "p" size))
                                            before (arena/page-bytes)]
                                        (chan/send tx s)
                                        (- (arena/page-bytes) before))))]
  (assert (>= claimed size) "an array whose element lies elsewhere is copied")
  (assert (= status :ok) "the copy arrives")
  (assert (= (length (get m 0)) size) "with every byte"))

; ── a worker's result, and a spawn's closure ─────────────────────────

(assert (= size
           (length (sys/join (sys/spawn-vm (fn [] (string/repeat "r" size))))))
        "a worker's fresh result arrives whole")

(let [n 41]
  (assert (= 42 (sys/join (sys/spawn-vm (fn [] (+ n 1)))))
          "a spawn's closure still crosses as a copy"))

; ── a channel that never crosses ─────────────────────────────────────

(defn round [tx rx]
  "Send a fresh heap string on a local channel as its last use, and receive it."
  (let [s (string/repeat "l" 100)]
    (chan/send tx s))
  (get (chan/recv rx) 1))

; The window reads the regions the sends leave, apart from what its own loop
; holds, which moves with how the compiler lays out the loop.
(let [[tx rx] (chan)]
  (assert (= 100 (length (round tx rx))) "a local send passes the value")
  (assert (= 0 (measure-regions (fn [] (round tx rx)) 3 100))
          "a local send that takes the move leaves no region behind"))
