(elle/epoch 19)
# audited: 2026-11-29
# A channel on one thread passes the value itself, a crossed one passes a copy, and a receiver that crosses takes its buffer as copies.
# docs/threads.md
# docs/impl/send/channels.md
#
# The counter-factual is a channel that always passes the value itself: a
# worker's message dangles once the worker's heap is gone, a push after the
# send shows through on the far side, a refused value crosses anyway, and the
# home thread shares a message on a channel whose sender has left.

# ── a heap message outlives the worker that sent it ─────────────────

# The trap: a join can answer before the worker's heap tears down, so a read
# right after it can still find the worker's pages mapped. The sleep lets the
# worker finish its teardown, which turns a dangling read into a fault.
(let [[tx rx] (chan)]
  (sys/join (sys/spawn-vm (fn []
                            (chan/send tx (string "far" 1))
                            nil)))
  (ev/sleep 0.05)
  (assert (= [:ok "far1"] (chan/recv rx))
          "a worker's heap message outlives the worker"))

(let [rx (sys/join (sys/spawn-vm (fn []
                                   (let [[tx rx] (chan)]
                                     (chan/send tx (string "one" 1))
                                     (chan/send tx (string "two" 2))
                                     rx))))]
  (ev/sleep 0.05)
  (assert (= [:ok "one1"] (chan/recv rx))
          "a receiver that comes back takes its buffer with it")
  (assert (= [:ok "two2"] (chan/recv rx)) "in the order it was sent"))

# ── a queue filled before the spawn crosses with its receiver ───────

(let [[tx rx] (chan)]
  (chan/send tx (string "a" 1))
  (chan/send tx (string "b" 2))
  (let [h (sys/spawn-vm (fn []
                          (let [got @[]]
                            (while (< (length got) 3)
                              (let [m (chan/recv rx)]
                                (when (= :ok (get m 0)) (push got (get m 1)))))
                            got)))]
    (chan/send tx (string "c" 3))
    (assert (= @["a1" "b2" "c3"] (sys/join h))
            "the worker receives the queue in order, then what came after")))

# ── a channel that never crosses shares its messages ────────────────

(let [[tx rx] (chan)
      a @[1]]
  (chan/send tx a)
  (assert (%identical? a (get (chan/recv rx) 1))
          "a channel on one thread passes the value itself"))

# ── a refused crossing changes nothing ──────────────────────────────

(let [[tx rx] (chan)
      f (fiber/new (fn [] 1) 0)
      a @[2]]
  (chan/send tx f)
  (let [[ok? err] (protect (sys/spawn-vm (fn [] rx)))]
    (assert (not ok?) "a receiver whose buffer holds a fiber cannot cross")
    (assert (= (get err :error) :send-error) "the spawn raises a :send-error"))
  (chan/send tx a)
  (assert (%identical? f (get (chan/recv rx) 1)) "the fiber is still received")
  (assert (%identical? a (get (chan/recv rx) 1)) "and the channel still shares"))

# ── a crossed channel refuses what the move policy refuses ──────────

(let [[tx rx] (chan)]
  (sys/join (sys/spawn-vm (fn []
                            (chan/send tx 1)
                            nil)))
  (let [[ok? err] (protect (chan/send tx (fiber/new (fn [] 1) 0)))]
    (assert (not ok?) "a crossed channel cannot send a fiber")
    (assert (= (get err :error) :send-error) "the send raises a :send-error"))
  (assert (= [:ok 1] (chan/recv rx)) "the worker's message is there")
  (assert (= [:empty] (chan/recv rx)) "and the refused send enqueued nothing"))

# ── a crossed channel copies ────────────────────────────────────────

# The worker waits for the second message, so it reads the first after the
# sender has pushed onto its own @array.
(let [[tx rx] (chan)
      h (sys/spawn-vm (fn []
                        (let [got @[]]
                          (while (< (length got) 2)
                            (let [m (chan/recv rx)]
                              (when (= :ok (get m 0)) (push got (get m 1)))))
                          got)))
      a @[1]]
  (chan/send tx a)
  (push a 2)
  (chan/send tx 42)
  (let [got (sys/join h)]
    (assert (= (get got 0) @[1])
            "a push after the send is invisible to the receiver")
    (assert (= (get got 1) 42) "an immediate arrives as itself")))

# ── a sender that rides a message crosses its own channel ───────────

(let [[ta ra] (chan)
      [tb rb] (chan)
      h (sys/spawn-vm (fn []
                        (def @m (chan/recv ra))
                        (while (= :empty (get m 0)) (assign m (chan/recv ra)))
                        (chan/send (get (get m 1) 0) :hello)
                        nil))]
  (chan/send ta [tb])
  (sys/join h)
  (assert (= [:ok :hello] (chan/recv rb))
          "the sender delivers to its receiver on the first thread")
  (let [b @[3]]
    (chan/send tb b)
    (let [got (get (chan/recv rb) 1)]
      (assert (= got @[3]) "a message home on that channel arrives")
      (assert (not (%identical? got b))
              "as a copy, because its sender has crossed"))))
