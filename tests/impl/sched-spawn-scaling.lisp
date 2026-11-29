(elle/epoch 19)
# audited: 2026-11-29
# Spawning and joining N fibers that are alive at once costs time linear in N.
# docs/scheduler.md
#
# Each completion took its fiber out of the run queue by scanning the whole
# queue, so with N fibers queued, N completions made N scans. The
# counter-factual read about four times the cost per doubling: spawning 2000
# took 12.8 times what spawning 500 took, where a linear cost reads 4. The
# bound, 8, sits between the two.
#
# `r:best-of` alternates the two sizes and keeps the smallest CPU time of
# each, so a round the machine ran slow does not count.

(def r ((import "std/ratchet")))

(defn spawn-and-join [n]
  "Spawn N fibers that are all alive at once, then join each."
  (fn []
    (def fibers @[])
    (def @k 0)
    (while (< k n)
      (push fibers (ev/spawn (fn [] (* k 2))))
      (assign k (+ k 1)))
    (each f in fibers
      (ev/join f))))

(def small 500)
(def large 2000)

(def [t-small t-large]
  (r:best-of 5 (spawn-and-join small) (spawn-and-join large)))
(def ratio (/ t-large (max t-small 0.000001)))

(println "sched-spawn-scaling: " small " fibers " t-small " s, " large
         " fibers " t-large " s, ratio " ratio)
(assert (< ratio 8.0)
        (string "four times the fibers costs about four times the time; it cost "
                ratio " times"))
