(elle/epoch 19)
# audited: 2026-11-29
# A closure sent to a worker answers meta/origin there, because its defining span crosses with its code object.
# docs/impl/send/walk.md
#
# meta/origin may answer nil where an implementation keeps no span, so this is
# an implementation test. The counter-factual is a copy that rebuilds a code
# object from its fields and leaves the span behind: the worker answers nil.

(defn here []
  1)
(def origin (meta/origin here))
(assert (not (nil? origin)) "the spawning thread knows where `here` was defined")
(assert (= origin (sys/join (sys/spawn-vm (fn [] (meta/origin here)))))
        "the worker answers the same span for the closure it received")
