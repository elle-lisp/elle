(elle/epoch 19)
# audited: 2026-11-29
# A captured heap value handed to a worker survives the worker's own region churn and comes back intact across the join.
# docs/impl/send/spawn.md
#
# A worker attaches the closure and its captures as one receive region of its
# own heap, runs the body, seals the result into a parcel, then releases the
# receive region before it exits. If the body's allocation churn frees and
# recycles a region a still-live capture points into, or the result still
# references the receive region after the seal, the region-generation guard
# faults on the worker thread. catch_unwind turns the fault into a [:failed
# ...] join, so the equality assert below fails. Companion to
# spawn-config-region.lisp, which pins the SIG_QUERY-ambient facet; this pins
# the plain-allocation-churn facet.
#
# Light worker (sys/spawn-vm, primitives only) for most iterations so the churn
# is the cost, not init_stdlib; one heavy (sys/spawn) iteration covers the
# stdlib-loaded receive region as well.

(var ok 0)

# Light workers: capture a heap value, churn the worker heap, return the capture.
(var i 0)
(while (< i 12)
  (let [cap [(* i 7) (* i 11) (* i 13)]
        h (sys/spawn-vm (fn []
                          (var acc @[])
                          (var k 0)
                          (while (< k 64)
                            (assign acc (push acc (pair k k)))
                            (assign acc @[])
                            (assign k (+ k 1)))
                          cap))]
    (assert (= (sys/join h) [(* i 7) (* i 11) (* i 13)])
            "light-worker capture survived allocation churn")
    (assign ok (+ ok 1)))
  (assign i (+ i 1)))

# Heavy worker: same property with the stdlib-loaded receive region.
(let [cap {:a [1 2 3] :b "held"}
      h (sys/spawn (fn []
                     (var acc @[])
                     (var k 0)
                     (while (< k 64)
                       (assign acc (push acc (pair k k)))
                       (assign acc @[])
                       (assign k (+ k 1)))
                     cap))]
  (let [got (sys/join h)]
    (assert (= (get got :a) [1 2 3])
            "heavy-worker struct capture survived churn")
    (assert (= (get got :b) "held") "heavy-worker string capture survived churn")
    (assign ok (+ ok 1))))

(assert (= ok 13) "every spawned worker returned its capture intact")
(println "region-spawn-recycle: OK")
