(elle/epoch 20)
# audited: 2026-11-30
# A value crosses image/encode and image/decode in one process, and every refusal is an :image-error told by its :cause.
# docs/impl/send/bytes.md
# docs/impl/send/plan.md
#
# The bytes are an image locked to this build, so the claims are this
# implementation's. A refusal is read by its kind and its cause, never by its
# message. The fresh-process round trip is tests/cli/image-bytes.lisp.

(include-file "gauge/window.lisp")

(defn round-trip [v]
  "V encoded to bytes and decoded again."
  (image/decode (image/encode v)))

(defn cause-of [thunk]
  "The :cause of the :image-error that calling THUNK raises."
  (let [[ok? err] (protect (thunk))]
    (assert (not ok?) "the call raised nothing")
    (assert (= (get err :error) :image-error)
            (string "the call raised " (get err :error) ", not :image-error"))
    (get err :cause)))

# ── every row the bytes column admits ──────────────────────────────────────

(assert (bytes? (image/encode [1 2])) "an encode answers bytes")

(each v in [(list 1 "two" :three) "a string" (bytes 1 2 255) [1 [2 3] "four"]
            |1 2 "three"| {:a 1 "b" [2] 3 :c} 1.5 'a-symbol :a-keyword 42 nil]
  (assert (= (round-trip v) v) (string "the round trip of " v " differs")))

(let [s (syntax/<-datum nil '(a (b c) "d"))]
  (assert (= (syntax/->datum (round-trip s)) (syntax/->datum s))
          "a syntax object reads back its datum"))

# A parameter is its id, so a decoded boot parameter rebinds the original.
(let [p (round-trip *stdout*)]
  (assert (= (parameterize ((p :rebound))
               (*stdout*)) :rebound)
          "the decoded *stdout* is not the parameter the boot made"))

# Two closures that call each other hold each other through cells no code
# assigns, which the bytes column snaps.
(letrec [even (fn [n] (if (= n 0) true (odd (- n 1))))
         odd (fn [n] (if (= n 0) false (even (- n 1))))]
  (assert (= ((round-trip even) 10) true) "a decoded letrec closure runs"))

# The default of a boot parameter is a standard stream, which the decoding
# instance opens for itself.
(assert (port? ((round-trip (fn [] (*stdout*)))))
        "a decoded closure reads no port through *stdout*")

# ── determinism ────────────────────────────────────────────────────────────

(let [shared "shared"
      g [shared shared {:k shared} (list 1 2)]]
  (assert (= (image/encode g) (image/encode g))
          "two encodings of one graph differ"))

# ── refusals ───────────────────────────────────────────────────────────────

(def @counter 0)
(defn bump []
  (assign counter (+ counter 1)))

(each [label v] in [["a channel half" (get (chan) 0)] ["an @array" @[1 2]]
                    ["an @struct" @{:a 1}] ["a box" (box 1)]
                    ["a closure over an assigned binding" bump]
                    ["a parameter made after boot" (make-parameter 0)]
                    ["a set of closures" |(fn [] 1) (fn [] 2)|]
                    ["a fiber" (fiber/new (fn [] 1) 0)]]
  (assert (= (cause-of (fn [] (image/encode v))) :unsendable)
          (string label " is not refused as unsendable")))

# ── the lock ───────────────────────────────────────────────────────────────

# Byte 150 lies inside the fingerprint string, which follows the header's
# fixed fields. Flipping its low bit keeps it ASCII, so only the comparison
# can refuse it.
(def flipped
  (let [b (thaw (image/encode [1 2 3]))]
    (put b 150 (bit/xor (get b 150) 1))
    (freeze b)))

(assert (= (cause-of (fn [] (image/decode flipped))) :fingerprint)
        "another build's bytes are not refused by their fingerprint")

(def check (bounded-by 50))

(check (measure-regions (fn [] (protect (image/decode flipped))) 3 100)
       "a refused decode")

# ── lifetime ───────────────────────────────────────────────────────────────

(def heap-bytes (image/encode [1 "two" {:three 3}]))
(def immediate-bytes (image/encode 7))

(check (measure-regions (fn [] (image/decode heap-bytes)) 3 100)
       "a decode of a heap root")
(check (measure-regions (fn [] (image/decode immediate-bytes)) 3 100)
       "a decode of an immediate root")
(check (measure-regions (fn [] (round-trip {:a [1 2]})) 3 100)
       "an encode and a decode")

(assert (= (image/decode immediate-bytes) 7) "an immediate root reads back")
