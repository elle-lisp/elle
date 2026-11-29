(elle/epoch 19)
# audited: 2026-11-29
# A spawn copies a closure's graph whole: sharing, keys and traits cross, and every join of a thread answers one value.
# docs/threads.md
# docs/impl/send/spawn.md
#
# The counter-factual is a copy built object by object, which builds a second
# @array for a second reference, refuses a struct key that ranks by content,
# drops a trait table from a string or a closure, and builds a fresh value for
# every join.

# ── every join of one thread answers one value ──────────────────────

(let [h (sys/spawn-vm (fn [] @[1 2]))
      a (sys/join h)
      b (sys/join h)]
  (assert (%identical? a b) "two joins of one thread answer one value")
  (push a 3)
  (assert (= b @[1 2 3]) "a push through one join shows through the other"))

(let [h (sys/spawn-vm (fn [] @[:x]))
      c (with-traits h {:copy true})]
  (assert (%identical? (sys/join h) (sys/join c))
          "a with-traits copy of a handle joins the same value"))

# ── a message is a copy ─────────────────────────────────────────────

(let [arr @[1]]
  (assert (= 2
             (sys/join (sys/spawn-vm (fn []
                                       (push arr 9)
                                       (length arr)))))
          "the worker pushes onto its own copy")
  (assert (= arr @[1]) "and the spawner's @array is unchanged"))

# The worker waits for the spawner's go, so it reads the @array after the
# spawner has pushed onto its own.
(let [arr @[1]
      [tx rx] (chan)
      h (sys/spawn-vm (fn []
                        (while (= :empty (get (chan/recv rx) 0)) nil)
                        (length arr)))]
  (push arr 2)
  (chan/send tx :go)
  (assert (= 1 (sys/join h))
          "the spawner's later push is invisible to the worker"))

# ── sharing inside a message crosses with it ────────────────────────

(let [shared @[]
      add (fn [] (push shared 1))
      size (fn [] (length shared))]
  (assert (= 1
             (sys/join (sys/spawn-vm (fn []
                                       (add)
                                       (size)))))
          "two closures over one @array share it in the worker"))

(let [a @[]
      b a]
  (assert (= 1
             (sys/join (sys/spawn-vm (fn []
                                       (push a 1)
                                       (length b)))))
          "two captures of one @array are one @array in the worker"))

# ── a struct key that ranks by content crosses ──────────────────────

(let [k {(list 1 2) :pair (bytes 1 2) :bytes |1| :set {:a 1} :struct}]
  (assert (= [:pair :bytes :set :struct]
             (sys/join (sys/spawn-vm (fn []
                                       [(get k (list 1 2)) (get k (bytes 1 2))
                                        (get k |1|) (get k {:a 1})]))))
          "a struct keyed by a pair, bytes, a set and a struct crosses"))

# ── a user trait table crosses on every variant ─────────────────────

(let [s (with-traits "text" {:tag :string})
      c (with-traits (fn [] 1) {:tag :closure})]
  (assert (= :string (get (sys/join (sys/spawn-vm (fn [] (traits s)))) :tag))
          "a user table on a string crosses")
  (assert (= :closure (get (sys/join (sys/spawn-vm (fn [] (traits c)))) :tag))
          "a user table on a closure crosses"))

# ── a declared signal means the same in every thread ────────────────

(signal :spawn-copy/beat)
(assert (sys/join (sys/spawn-vm (fn []
                                  (let [f (fiber/new
                                            (fn [] (emit :spawn-copy/beat 5))
                                            |:spawn-copy/beat|)]
                                    (fiber/resume f)
                                    (fiber/signaled? f :spawn-copy/beat)))))
        "a closure that emits a declared signal raises it by name in the worker")
