(elle/epoch 23)
; audited: 2026-12-30
; Probes for fn-local containers, returned and captured accumulators, and the element a walk stores.
; docs/impl/region/diagnostics.md
; docs/impl/region/bindings.md
; docs/impl/region/window.md
;
; ── Persistent fn-local containers ────────────────────────────────────
; The container is `def`'d fn-local INSIDE the run-block (the faithful shape — a
; captured let-local or module binding takes a different region path) and reused
; across the block's ops. `push-outer` reclaims (rate 0): a block-local
; accumulator is freed at the block's return, because the `push` wrapper strands
; none of its owned-param reference.
;
; `push-accum` is the same accumulator fed the per-op `map` scratch, and it
; reclaims for the reason that scratch does. `map` dispatches through a `cond`
; whose later clause TESTS hold the collection's one release, and a clause test
; is a conditional position as a clause body is (docs/impl/region/window.md). It
; maps `wrap-add`, whose `block` body declines loop fusion, so the real stdlib
; `map` runs on a per-op scratch. The collection names the op's index, so every
; op builds its own, and the allocation row holds the probe to building it. A
; control at 0.
;
; `struct-outer` is the fn-local reassign-1-slot control: a loop-carried cell whose
; content is re-minted every iteration, bounded by the overwrite and demise pair.
; `string-outer`/`append-outer` are CLOSED controls for the shape the
; `stdlib-concat` gauge reads: each iteration's `concat`/`append` returns
; `push-all`'s accumulator parameter, and the branch-arm window anchors its
; release where every arm reaches it. Their rate is flat per iteration, never
; accumulator growth, so a rise here is a per-call strand.
(println "── folded suite: persistent containers ──")
(r:drive "put-overwrite"
         (fn [b]
           (if (%int? b)
             (let []
               (def @s @{:key 0})
               (def @j 0)
               (while (%lt j b)
                 (put s :key (string "v" j))
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "set-array"
         (fn [b]
           (if (%int? b)
             (let []
               (def @a @[(string "i")])
               (def @j 0)
               (while (%lt j b)
                 (put a 0 (string "v" j))
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "put-struct"
         (fn [b]
           (if (%int? b)
             (let []
               (def @s @{:data nil})
               (def @j 0)
               (while (%lt j b)
                 (put s :data {:iter j})
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "roster"
         (fn [b]
           (if (%int? b)
             (let []
               (def @tr @{:pnl 0 :trades 0 :label ""})
               (def @j 0)
               (while (%lt j b)
                 (put tr :pnl (%add j 100))
                 (put tr :trades (%add j 1))
                 (put tr :label (string "t-" j))
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "put-outer"
         (fn [b]
           (if (%int? b)
             (let []
               (def @s @{:x 0})
               (def @j 0)
               (while (%lt j b)
                 (put s :x (string "v" j))
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "push-outer"
         (fn [b]
           (if (%int? b)
             (let []
               (def @acc @[])
               (def @j 0)
               (while (%lt j b)
                 (push acc {:x j})
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "push-accum"
         (fn [b]
           (if (%int? b)
             (let []
               (def @acc @[])
               (def @j 0)
               (while (%lt j b)
                 (push acc (map wrap-add [j 2 3]))
                 (assign j (%add j 1))))
             (error :block-not-int))) :on [r:objects r:allocs])
(r:drive "struct-outer"
         (fn [b]
           (if (%int? b)
             (let []
               (def @last nil)
               (def @j 0)
               (while (%lt j b)
                 (assign last {:x j})
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "string-outer"
         (fn [b]
           (if (%int? b)
             (let []
               (def @s "")
               (def @j 0)
               (while (%lt j b)
                 (assign s (concat s "x"))
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "append-outer"
         (fn [b]
           (if (%int? b)
             (let []
               (def @acc [])
               (def @j 0)
               (while (%lt j b)
                 (assign acc (append acc [j]))
                 (assign j (%add j 1))))
             (error :block-not-int))))

; ── The loop-carried accumulator a function RETURNS ───────────────────
; `loop-acc-return` builds a list by reassigning a local across a `while` and
; hands it back; `recur-acc-return` computes the same list by threading the
; accumulator as a parameter to a self-recursive binding. Same value, same
; allocations, one difference: which construct carries the accumulator, so the
; pair prices the rewrite a programmer would otherwise have to make.
;
; The returned binding takes the 1-slot-container model. Each value the loop
; displaces dies at the overwrite, and the final content leaves with the caller.
; The `Return`'s mint pays for the caller's reference, and the cell's content
; drop, emitted after that mint, releases the cell's. Withhold the container
; half, and only its producer's one release protects each stored value. The
; returned-region extension drags that release out to the `Return`, where it
; names whatever the producer's ANF slot holds LAST, so every earlier value
; strands, one region per trip.
;
; Neither probe cares whether the accumulated values are self-referential: a
; cons chain and a fresh string per iteration read alike. Neither is about
; closure capture, which the `capture-acc-*` pair below reads.
(defn loop-acc-return-shape [n]
  (def @acc ())
  (def @i 0)
  (while (%lt i n)
    (assign acc (pair i acc))
    (assign i (%add i 1)))
  acc)
(def recur-acc-return-step
  (fn [i n acc]
    (if (%lt i n) (recur-acc-return-step (%add i 1) n (pair i acc)) acc)))
(defn recur-acc-return-shape [n]
  (recur-acc-return-step 0 n ()))
(r:rate "loop-acc-return" (fn [j] (length (loop-acc-return-shape 4))))
(r:rate "recur-acc-return" (fn [j] (length (recur-acc-return-shape 4))))

; ── The walk's element, stored through a name of the walk's own ────────
; `loop-acc-return` above accumulates a value its own body allocated. A walk
; stores something else: an ELEMENT of a collection, and it arrives through a
; name the walk binds. `each` expands to `(let [p (get seq idx)] BODY)`. That
; name is the store's FEEDER, so the cell keeps the container model, and each
; element's producer reference dies at the store that took it
; (docs/impl/region/bindings.md).
;
; `walk-feeder-return` hands the last element back and `walk-feeder-discard`
; drops it, and they must stay a PAIR. Only the returned one reaches the
; `Return`'s mint. Only the discarded one leaves the cell's scope node alone to
; place the content drop. The collection type picks the `each` arm, so the
; latest store sits inside an arm the walk need not take
; (docs/impl/region/bindings.md). Controls at 0: the elements live in the
; call-result region of a `Fresh` native, so a regression strands the whole
; collection, one region and two objects per entry.
(def @feeder-table @{:a 1 :b 2 :c 3})
(defn walk-feeder-return-shape []
  (def @u nil)
  (each p in (pairs feeder-table)
    (assign u p))
  u)
(defn walk-feeder-discard-shape []
  (def @u nil)
  (each p in (pairs feeder-table)
    (assign u p))
  nil)
(r:rate "walk-feeder-return" (fn [j] (length (walk-feeder-return-shape))))
(r:rate "walk-feeder-discard" (fn [j] (walk-feeder-discard-shape)))

; ── The captured mutable accumulator — the shape a builder is WRITTEN in ──
; Every container probe above drives its accumulator from a bare `while` in the
; same scope. The everyday builder does not: it names the walk, and that helper
; CAPTURES the mutable accumulator it fills. Both realizations are here, because
; they take different region paths. `capture-acc-letrec` closes a local `letrec`
; helper over `out`, a capture cell plus a closure per call. `capture-acc-while`
; closes a plain `let`-bound `fn` over it. Both must be bounded on the SAME terms
; as the uncaptured form, or a builder is leak-free only when its author threads
; the accumulator through parameters instead.
;
; `thread-acc-param` is that parameter-threaded alternative, kept beside them as
; the discriminator. Were the captured forms to regress, this one would stay at 0,
; and the difference would be the cost of the rewrite. Controls at 0. The payload
; is a heap string per push, so a stranded accumulator shows as element growth
; and not merely one region.
(def thread-acc-driver
  (fn [out i n]
    (when (%lt i n)
      (push out (string "e" i))
      (thread-acc-driver out (%add i 1) n))))
(r:drive "capture-acc-letrec"
         (fn [b]
           (if (%int? b)
             (let []
               (def @j 0)
               (while (%lt j b)
                 (let [out @[]]
                   (letrec [go (fn [i]
                                 (when (%lt i 4)
                                   (push out (string "e" i))
                                   (go (%add i 1))))]
                     (go 0))
                   (length out))
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "capture-acc-while"
         (fn [b]
           (if (%int? b)
             (let []
               (def @j 0)
               (while (%lt j b)
                 (let [out @[]
                       fill (fn [n]
                              (def @i 0)
                              (while (%lt i n)
                                (push out (string "e" i))
                                (assign i (%add i 1))))]
                   (fill 4)
                   (length out))
                 (assign j (%add j 1))))
             (error :block-not-int))))
(r:drive "thread-acc-param"
         (fn [b]
           (if (%int? b)
             (let []
               (def @j 0)
               (while (%lt j b)
                 (let [out @[]]
                   (thread-acc-driver out 0 4)
                   (length out))
                 (assign j (%add j 1))))
             (error :block-not-int))))
