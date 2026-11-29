(elle/epoch 19)
# audited: 2026-11-29
# A parameter and the standard streams cross a spawn, and a file port refuses the spawn, saying it cannot send.
# docs/threads.md
# docs/test-runner.md
#
# Anything that calls `println` closes over the `*stdout*` parameter, so a
# closure that refused every parameter could not reach a worker at all. A
# parameter crosses with its id, because resolution is by id, and a standard
# stream that is its default arrives as the worker's own.

# 1) A plain parameter survives the boundary: its default is readable, a
#    `parameterize` inside the worker rebinds it, and the binding is restored.
(def p (parameter 42))
(let [r (os/join (os/spawn-vm (fn []
                                [(p)
                                 (parameterize ((p 99))
                                   (p)) (p)])))]
  (assert (= r [42 99 42])
          (string "expected [42 99 42] (default/rebound/restored), got " r)))

# 2) A closure that closes over a parameter through a captured helper still
#    sends — the parameter is reached transitively, not just at top level.
(defn read-p []
  (p))
(let [r (os/join (os/spawn-vm (fn [] (read-p))))]
  (assert (= r 42) (string "captured-helper parameter read expected 42, got " r)))

# 3) The standard streams are parameters whose default is a stdio port; sending
#    such a closure exercises BOTH parameter-send and stdio-port reconstruction.
#    (No I/O here — a bare os/spawn worker has no scheduler; this only checks the
#    values cross the boundary intact.)
(let [r (os/join (os/spawn-vm (fn [] [(parameter? *stdout*) (port? (*stdout*))])))]
  (assert (= r [true true])
          (string "*stdout* must cross as a parameter holding a port, got " r)))

# 4) A file or socket port does not cross: its fd is owned and meaningless in
#    another VM. The spawn fails with a :thread-error that says it cannot send,
#    the word the test runner's in-process fallback reads (docs/test-runner.md).
(def scratch (file/mktempdir))
(def neg-file (path/join scratch "send-param-neg.out"))
(def fp (port/open neg-file :write))
(let [[ok? err] (protect (os/spawn-vm (fn [] (port? fp))))]
  (assert (not ok?) "spawning a closure capturing a file port must fail")
  (assert (= (get err :error) :thread-error) "the refusal is a :thread-error")
  (assert (string/contains? (get err :message) "cannot send")
          (string "the refusal says it cannot send, got " err)))
(port/close fp)
(file/delete-dir-all scratch)
