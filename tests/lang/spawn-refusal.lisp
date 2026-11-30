(elle/epoch 19)
# audited: 2026-11-29
# A refused spawn is a :send-error, a refused result a :thread-error with :cause :unsendable, and neither is read from a message.
# docs/threads.md
# docs/impl/send/walk.md
#
# A program and the test runner tell a refusal from a worker's own failure by
# the error alone. The counter-factual is a refusal that is a :thread-error
# like any other, told apart only by the words of its message.

# ── the spawn refuses before any thread starts ──────────────────────

(def a-fiber (fiber/new (fn [] 1) 0))
(let [[ok? err] (protect (sys/spawn-vm (fn [] a-fiber)))]
  (assert (not ok?) "a closure over a fiber cannot cross")
  (assert (= (get err :error) :send-error) "the spawn raises a :send-error")
  (assert (string? (get err :message)) "and says what it refused"))

# ── a result that cannot cross ends the join ────────────────────────

(let [h (sys/spawn-vm (fn [] (fiber/new (fn [] 1) 0)))
      [ok? err] (protect (sys/join h))]
  (assert (not ok?) "a fiber cannot come back from a worker")
  (assert (= (get err :error) :thread-error) "the worker ran, so the join fails")
  (assert (= (get err :cause) :unsendable) "and its cause is the refused result")
  (assert (= :unsendable (get (sys/thread-state h) 0))
          "the handle's state names the refusal"))

# ── a worker that raises has no such cause ──────────────────────────

(let [h (sys/spawn-vm (fn [] (error {:error :boom :message "boom"})))
      [ok? err] (protect (sys/join h))]
  (assert (= (get err :error) :thread-error) "a raising worker fails its join")
  (assert (nil? (get err :cause)) "and nothing refused a send")
  (assert (= :failed (get (sys/thread-state h) 0))
          "the handle's state is a plain failure"))
