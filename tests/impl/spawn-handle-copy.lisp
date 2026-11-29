(elle/epoch 19)
# audited: 2026-11-29
# A with-traits copy of a thread handle joins after the original's region is freed, because the copy counts its box.
# docs/impl/send/spawn.md
#
# The box that holds the joined result lies in the region of the handle that
# sys/spawn-vm answered, and that region is freed when copy-of returns. The
# counter-factual is a scan with no thread-handle arm: the copy counts no
# reference to the box's region, and the first join writes a freed box, which
# --trace=guardfree reports as a SIGSEGV.

(defn copy-of [thunk]
  (let [h (sys/spawn-vm thunk)]
    (with-traits h {:copy true})))

(def copy (copy-of (fn [] @[1 2])))
(def first-join (sys/join copy))
(assert (= first-join @[1 2]) "the copy joins the worker's result")
(assert (%identical? first-join (sys/join copy))
        "and every later join of the copy answers that one value")
