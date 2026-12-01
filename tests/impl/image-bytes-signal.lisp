(elle/epoch 20)
# audited: 2026-11-30
# A closure that names a declared signal is refused by image/encode, because the signal's bit is this process's own.
# docs/impl/send/bytes.md
# docs/impl/image/sealing.md
#
# Declaring a signal changes the registry for the whole process, so this
# refusal has a file of its own. The counter-factual: bytes that carried the
# bit would raise another signal, or none, in the process that decodes them.

(signal :image-bytes-beat)

(defn beat []
  (emit :image-bytes-beat 1))

(let [[ok? err] (protect (image/encode beat))]
  (assert (not ok?) "a closure over a declared signal was encoded")
  (assert (= (get err :error) :image-error) "the refusal is no :image-error")
  (assert (= (get err :cause) :unsendable)
          "the refusal names no unsendable value"))

(assert (= ((image/decode (image/encode (fn [] 1)))) 1)
        "a closure that names no declared signal still crosses")
