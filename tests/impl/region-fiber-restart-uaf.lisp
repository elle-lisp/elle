(elle/epoch 22)
; audited: 2026-12-14
; A restart delivers into an error park, and owes what the raise site left unfunded: the soundness face.
; docs/impl/region/park.md
;
; A fiber stopped on an error parks just past the raising call. The restart
; value takes that call's result, and the continuation releases it like any
; result. An `error` raise is an `Emit`, whose continuation funds its own
; release of the value. Every other raise produces no result, so the delivery
; must mint. That is a primitive, an instruction, a callee, a raise in a
; replayed frame, an injected refusal over a denial park, and a child's error
; that stops its parent at the parent's `fiber/resume`. Without the mint the
; continuation would release a reference the resumer still owns, and the value
; would die under every holder that outlives the restart.
;
; Each face restarts with a FRESH string, keeps it in the fiber's result, and
; compares it against an equal string built afterwards. Where the freed page
; was recycled the compare fails on any run; where it was not, the read is
; stale but mapped, so the sidecar arms guardfree, which unmaps the page and
; faults on it. The sidecar also turns the graft off, so the callee faces raise
; in a callee rather than in a body grafted into the fiber's own.
; The `emit` and abort-at-a-yield faces need no delivery mint and
; are the controls: the same program, one path already funded. The leak face
; is tests/impl/region-fiber-restart.lisp.
;
; Each restart string ends in the 10 bytes `-heap-elem`, so it runs over 8
; bytes: a shorter string lives in its value and has no page to free
; (docs/impl/inline.md).

; The restart answers the `get` inside the callee, which hands the value back
; as its result, so the callee face delivers into a `Call` site.
(defn raise-now []
  (let [v (get nil :x)]
    v))
(defn yield-then-get []
  (yield 1)
  [:inner (get nil :x)])

(defn check [out s]
  (if (= (get out 1) s) 1 0))

; ── a primitive raises in the body ────────────────────────────────────
(defn face-primitive [i]
  (let [f (fiber/new (fn [] [:got (get nil :x)]) |:error|)]
    (fiber/resume f)
    (check (fiber/resume f (string "prim" i "-heap-elem"))
           (string "prim" i "-heap-elem"))))

; ── an instruction raises in the body ─────────────────────────────────
(defn face-instruction [i]
  (let [f (fiber/new (fn [] [:got (first nil)]) |:error|)]
    (fiber/resume f)
    (check (fiber/resume f (string "instr" i "-heap-elem"))
           (string "instr" i "-heap-elem"))))

; ── a primitive raises in tail position ───────────────────────────────
(defn face-tail [i]
  (let [f (fiber/new (fn [] (get nil :x)) |:error|)]
    (fiber/resume f)
    (if (= (fiber/resume f (string "tail" i "-heap-elem"))
           (string "tail" i "-heap-elem"))
      1
      0)))

; ── a callee raises on the fiber's first run ──────────────────────────
(defn face-callee [i]
  (let [f (fiber/new (fn [] [:got (raise-now)]) |:error|)]
    (fiber/resume f)
    (check (fiber/resume f (string "callee" i "-heap-elem"))
           (string "callee" i "-heap-elem"))))

; ── a replayed frame raises ───────────────────────────────────────────
(defn face-replayed [i]
  (let [f (fiber/new (fn [] [:got (yield-then-get)]) |:yield :error|)]
    (fiber/resume f)
    (fiber/resume f)
    (check (get (fiber/resume f (string "replay" i "-heap-elem")) 1)
           (string "replay" i "-heap-elem"))))

; ── a refusal over a denial park ──────────────────────────────────────
(defn face-refused [i]
  (let [f (fiber/new (fn [] [:got (file/stat "/nonexistent-refused")])
                     |:fs :error| :deny |:fs|)]
    (fiber/resume f)
    (fiber/refuse f :no)
    (check (fiber/resume f (string "refused" i "-heap-elem"))
           (string "refused" i "-heap-elem"))))

; ── a child's error stops its parent at the parent's fiber/resume ─────
(defn face-escaped [i]
  (let [p (fiber/new (fn []
                       (let [c (fiber/new (fn [] (error :boom)) |:yield|)]
                         [:parent (fiber/resume c)])) |:error|)]
    (fiber/resume p)
    (check (fiber/resume p (string "escaped" i "-heap-elem"))
           (string "escaped" i "-heap-elem"))))

; ── controls: an emit park, funded by its continuation ────────────────
(defn control-emit [i]
  (let [f (fiber/new (fn [] [:got (error :boom)]) |:error|)]
    (fiber/resume f)
    (check (fiber/resume f (string "emit" i "-heap-elem"))
           (string "emit" i "-heap-elem"))))

(defn control-abort [i]
  (let [f (fiber/new (fn [] [:got (yield 1)]) |:yield :error|)]
    (fiber/resume f)
    (fiber/abort f :stop)
    (check (fiber/resume f (string "abort" i "-heap-elem"))
           (string "abort" i "-heap-elem"))))

; ── drive: a fresh subject each iteration; an early free faults on it ─

(def faces
  [control-emit control-abort face-primitive face-instruction face-tail
   face-callee face-replayed face-refused face-escaped])

(defn drive [reps]
  (let [counts @[0 0 0 0 0 0 0 0 0]]
    (var i 0)
    (while (%lt i reps)
      (let [@k 0]
        (while (%lt k 9)
          (put counts k (+ (get counts k) ((get faces k) i)))
          (assign k (%add k 1))))
      (assign i (%add i 1)))
    (freeze counts)))

(def reps 400)
(let [r (drive reps)]
  (assert (= (get r 0) reps)
          "control: an emit restart mis-read (harness broken)")
  (assert (= (get r 1) reps)
          "control: an abort restart mis-read (harness broken)")
  (assert (= (get r 2) reps)
          "primitive raise: restart value freed under the body")
  (assert (= (get r 3) reps)
          "instruction raise: restart value freed under the body")
  (assert (= (get r 4) reps) "tail raise: restart value freed under the result")
  (assert (= (get r 5) reps) "callee raise: restart value freed under the body")
  (assert (= (get r 6) reps)
          "replayed raise: restart value freed under the body")
  (assert (= (get r 7) reps) "refusal: restart value freed under the body")
  (assert (= (get r 8) reps)
          "escaped error: restart value freed under the parent"))

(println "region-fiber-restart-uaf: ok")
