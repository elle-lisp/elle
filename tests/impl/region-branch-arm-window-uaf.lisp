(elle/epoch 22)
; audited: 2026-12-14
; Re-anchoring a release out of a branch arm frees nothing early, on any arm.
;
; docs/impl/region/window.md
;
; This file is the soundness complement of region-branch-arm-window.lisp. The
; window moves a region's single release from inside one arm to the branch's
; consuming node. A release moved LATER can only over-keep, but only while the
; frame holds the region alone when it runs, and only while the arm reaches the
; anchor. Each way that fails faults here. Each is a shape the admission must
; DECLINE, a boundary must stop, or a counted edge must survive.
;
; The shapes: the arm hands the value to a container, a closure or its caller,
; so a second holder exists that the moved release must leave standing. Where
; that holder crosses a frontier no counted edge covers, the admission refuses
; the window. The arm re-allocates per iteration of a nested loop, so one release
; cannot cover N. The arm's releases belong to another frame. The arm parks a
; fiber that resolves the region through its own activation map after the branch.
;
; One binding owns a region's release ROUTE: the one whose init allocated it. An
; arm that walks the subject with a reassigned CURSOR leaves that route alone, so
; the window admits the subject. The cursor hands back values inside the
; subject's own region, so the moved release must still follow every read of
; them. That pair is driven on both arms, beside the store shape the admission
; must refuse.
;
; A branch one of whose arms leaves through a frame-replacing callee is admitted
; like any other. The relocation replicates the anchored release ahead of that
; arm's call, or the exemption leaves it to the callee that took the argument
; over. So the escape refusals are driven over that branch shape too. The
; narrowing asks which regions a value route can NAME, so the same branch is
; driven over a subject the BINDER allocated, beside the store refusal.
;
; The RETURN facet is admitted, and its two placements fault differently. The
; merge release must follow the returning arm's own mint. A replica ahead of a
; capturing tail callee must leave that callee's counted edge standing. Both are
; driven, beside the shape whose sibling callee funds nothing.
;
; An arm is a conditional POSITION, so a `cond`'s clause tests and an `and`/`or`
; tail are arms too. The `w-cond` and `w-or-short` witnesses drive both sides of
; that decomposition with the subject read after the form. `w-cond-store` drives
; the escape refusal the same reading must still make.
;
; Every witness reads the subject's HEAP contents after the branch, through a
; chain long enough that an over-early free faults rather than reading stale but
; still-mapped bytes. A fresh subject per iteration keeps region ids churning so
; a freed region is recycled under the reader. Each string ends in the 10 bytes
; `-heap-elem`, so it runs over 8 bytes and is a heap link in that chain: a
; shorter string lives in its value (docs/impl/inline.md).

; ── witnesses: a value live-in to a branch survives its later use ─────────────

; (a) the branch's value IS the subject, read after the branch. Every arm names
; it, so the moved release must land after the read that consumes the branch.
(defn w-result (i t)
  (let [r (match t
            :a (list (string "p" i "-heap-elem") i)
            :b (list (string "q" i "-heap-elem") i)
            _ (list (string "r" i "-heap-elem") i))]
    (length (first r))))

; (b) the arm STORES the subject into a container that outlives the frame, and it
; is read back out afterwards. The store's incref is what the moved release must
; balance against — releasing the frame's reference is correct, freeing the
; stored value is not.
(def @sink @[])
(defn w-store (v t)
  (match t
    :a (push sink v)
    :b (push sink v)
    _ 0)
  (length (get sink (%sub (length sink) 1))))

; (c) the arm RETURNS the subject while a later sibling holds the `decref_point`:
; the caller's read must see it alive, so the moved release must land after the
; return mint, not before it.
(defn w-return-inner (v t)
  (match t
    :a v
    :b (first v)
    _ v))
(defn w-return (v t)
  (length (first (w-return-inner v t))))

; (d) the arm hands the subject to a CLOSURE that is called in place. The window
; admits the holder — the funnel counted the env's hold when the closure was built
; — so the release does move to the merge, and what must stand is that count: the
; closure reads through `v` after it.
(defn w-capture (v t)
  (let [f (match t
            :a
              (fn () (length (first v)))
            :b
              (fn () (length (first v)))
            _ (fn () 0))]
    (f)))

; (d2) the same capture, by a closure the frame HANDS BACK — it outlives this
; activation and carries `v` with it, on the funnel's counted edge. The release
; moves to the branch like any other, and that edge is what the caller's later
; invocation reads through.
(defn w-escaping (v t)
  (match t
    :a
      (fn () (length (first v)))
    :b
      (fn () (length (first v)))
    _ (fn () 0)))
(defn w-escaping-read (v t)
  ((w-escaping v t)))

; (e) a nested LOOP inside the arm: each iteration allocates its own value and
; reads it. Releasing those at the branch's merge instead would free one region
; for eight allocations, every earlier iteration's value recycled under the next
; read.
(defn w-loop (i t)
  (match t
    :a
      (begin
        (var k 0)
        (var n 0)
        (while (%lt k 8)
          (let [x (list (string "l" i "-" k "-heap-elem") k)]
            (assign n (%add n (length (first x)))))
          (assign k (%add k 1)))
        n)
    :b 1
    _ 2))

; (e2) a nested loop that only READS a live-in subject. Its release is anchored at
; the loop NODE, which the lowerer emits after the loop, so the window admits it —
; the boundary is the loop's body, not the loop itself. The subject is read again
; after the branch, so a release moved to the merge must still land behind that
; read. Driven on both arms: the looping one, whose release moved, and the sibling
; one, which runs the moved release on a path the in-arm release never reached.
(defn w-loop-read (v t)
  (%add (match t
          :a (length (first v))
          _
            (begin
              (var k 0)
              (while (%lt k 4)
                (first v)
                (assign k (%add k 1)))
              k)) (length (first v))))

; (e3) the same loop-reading shape whose sibling arm STORES the subject into a
; container outliving the frame. The store is an escape facet, so the admission
; refuses the region and the in-arm release stands; the read back out must find it.
(defn w-loop-read-store (v t)
  (match t
    :a (push sink v)
    _
      (begin
        (var k 0)
        (while (%lt k 4)
          (first v)
          (assign k (%add k 1)))
        k))
  (length (get sink (%sub (length sink) 1))))

; (e4) a value BORN inside an arm, with the branch driven through a DIFFERENT arm.
; The window must decline it, because the allocation is what puts the value in a
; slot. A path that skips the arm never stores that slot, so a release at the
; merge would load whatever it holds and free that. `w-loop-read` above, whose arm
; only ALIASES a live-in value, is the row this distinction keeps apart from it.
(defn w-born-in-arm (i t)
  (match t
    :a
      (let [x (list (string "y" i "-heap-elem") i)]
        (length (first x)))
    _ 0))

; (e5) the arm walks the live-in subject with a reassigned CURSOR, and the subject
; is read again after the branch. The release's route is the subject's own slot,
; which no `assign` repoints, so the window admits it. The cursor's walk hands
; back values living inside the subject's region, so a release moved to the merge
; must still land behind the post-branch read. Driven on both arms: the walking one,
; whose release moved, and the sibling one, which runs the moved release on a path
; the in-arm release never reached.
(defn w-cursor (v t)
  (%add (match t
          :a (length (first v))
          _
            (begin
              (def @cur v)
              (def @n 0)
              (while (pair? cur)
                (assign n (%add n (length (first cur))))
                (assign cur (rest cur)))
              n)) (length (first v))))

; (e6) the same walk whose sibling arm STORES the subject into a container that
; outlives the frame. The store is an escape facet, so the admission refuses the
; region however the walking arm reassigns its cursor; the read back out must find
; it.
(defn w-cursor-store (v t)
  (match t
    :a (push sink v)
    _
      (begin
        (def @cur v)
        (def @n 0)
        (while (pair? cur)
          (assign n (%add n 1))
          (assign cur (rest cur)))
        n))
  (length (get sink (%sub (length sink) 1))))

; (e7) the arm binds the live-in subject through a holder whose init may build a
; new value, and the subject is read again after the branch. The holder allocated
; none of the subject's region, so the window admits it, and the moved release
; must land behind both post-branch reads. Driven on both arms.
(defn w-arm-holder (v t)
  (let [r (match t
            :a (first v)
            _
              (let [s (match (type-of v)
                        :list v
                        _ (list v))]
                (first s)))]
    (%add (length r) (length (first v)))))

; (f) a nested LAMBDA inside the arm, called repeatedly: its body's releases
; belong to the closure's activation. Hoisting one to the enclosing branch would
; release a region resolved against the wrong frame's slot.
(defn w-lambda (i t)
  (match t
    :a
      (let [f (fn (j)
                (let [x (list (string "m" i "-" j "-heap-elem") j)]
                  (length (first x))))]
        (%add (f 1) (f 2)))
    :b 1
    _ 2))

; (g) the arm PARKS a fiber that resolves the subject through its own activation
; map, and the fiber is resumed after the branch has released. This is the
; uncounted-borrow hazard the per-arm route cannot discharge; the moved release
; must still leave the parked frame's view alive.
(defn w-park (v t)
  (let [f (match t
            :a
              (fiber/new (fn ()
                           (yield (length (first v)))
                           (length (first v))) |:yield|)
            :b
              (fiber/new (fn () (length (first v))) |:yield|)
            _ (fiber/new (fn () 0) |:yield|))]
    (fiber/resume f)
    (fiber/resume f)))

; (h) an arm that leaves through a frame-replacing TAIL CALL, with a sibling arm
; naming the same parameter. The window anchors such a branch and the relocation
; covers the frame-exiting arm, so both paths must hold. The tail-calling arm hands
; its reference to the callee: the exemption keeps that release in the dead block,
; and the callee's owned-parameter release is the one that fires. The sibling arm
; takes the release the merge anchors.
(defn w-tail-callee (v)
  (length (first v)))
(defn w-tail (v t)
  (match t
    :a (length (first v))
    :b (w-tail-callee v)
    _ 0))

; (h2) the same branch with the falling-through arm STORING the subject into a
; container that outlives the frame. The store is an escape facet, so the admission
; refuses the region however the sibling arm ends — the read back out must find it.
(defn w-tail-store (v t)
  (match t
    :a (push sink v)
    :b (w-tail-callee v)
    _ 0)
  (length (get sink (%sub (length sink) 1))))

; (h3) the same branch with the falling-through arm RETURNING the subject, so the
; caller reads it after the callee's frame would have replaced this one. The return
; is an escape facet too, and the caller's read must see the value alive.
(defn w-tail-return-inner (v t)
  (match t
    :a v
    :b (w-tail-callee v)
    _ 0))
(defn w-tail-return (v t)
  (length (first (w-tail-return-inner v t))))

; (h6) the same frame-exiting branch over a subject the BINDER allocated with an
; inline `%`-opcode rather than a call result. The lowerer's default release names
; such a region by id, and the window admits it on the route the binder recorded.
; So the merge release fires where reading the region's class alone would emit
; nothing. What must stand is the counted env edge the allocation funnel took when
; the closure was built, since that closure reads the subject AFTER the branch.
(defn w-binder-capture (v t)
  (let [w (%pair v nil)
        f (fn () (length (first (first w))))]
    (match t
      :a
        (length (first (first w)))
      :b (w-tail-callee v)
      _ 0)
    (f)))

; (h7) the refusal the same admission must still make. The falling-through arm
; STORES the binder-allocated subject into a container that outlives the frame, so
; escape refuses the window however the sibling arm ends. The read back out must
; find it alive.
(defn w-binder-store (v t)
  (let [w (%pair v nil)]
    (match t
      :a (push sink w)
      :b (w-tail-callee v)
      _ 0))
  (length (first (first (get sink (%sub (length sink) 1))))))

; (h4) the RETURN facet admitted through a capturing frame exit — `push-all`'s
; shape. The running arm hands the subject back to the caller, and the sibling arm
; leaves through a local walker that reaches the subject only through its captured
; environment. The merge release must land after this arm's own return mint, or the
; caller reads a freed value. The sibling's replica must land before its `TailCall`
; without dropping the walker's counted edge, or the walker's own return of the
; subject faults. Both arms are driven.
(defn w-cap-return (v n)
  (if (%eq n 0)
    v
    (letrec [go (fn (i) (if (%lt i n) (go (%add i 1)) v))]
      (go 0))))
(defn w-cap-return-read (v n)
  (length (first (w-cap-return v n))))

; (h5) the DECLINE the same admission carries: the sibling arm's callee neither
; names the accumulator nor captures it, so the branch keeps the baseline route. The
; accumulator is threaded through the recursion and read at the end. A release
; wrongly anchored at the merge, where this arm never arrives, would leave the
; recursion's own hand-over unbalanced in the other direction.
(def w-acc-walk
  (fn (i acc)
    (if (%lt i 0)
      acc
      (w-acc-walk (%sub i 1) (pair (string "w" i "-heap-elem") acc)))))

; (h8) the `cond` face: a clause TEST is a conditional position, so the subject's
; release can sit in a test no path but the later clauses' reaches. The window
; anchors it on the form's merge, which must land behind the post-`cond` read. The
; second test is always false. Driving t=0 takes the first body and skips that
; test, and any other t evaluates it and falls to the else. Each side of the
; decomposition is read after the form.
(defn w-cond (v t)
  (%add (cond
          (%eq t 0) 1
          (%lt (length (first v)) 0) 2
          3) (length (first v))))

; (h9) the escape refusal over the same form: the first clause's body stores the
; subject into a container outliving the frame, so the admission refuses the region
; and the in-arm release stands. The read back out must find it.
(defn w-cond-store (v t)
  (cond
    (%eq t 0) (push sink v)
    (%lt (length (first v)) 0) 2
    3)
  (length (get sink (%sub (length sink) 1))))

; (h10) the short-circuit face: `(or a b)` evaluates `b` only where `a` is falsy, so
; the subject's release can sit in a position the truthy path never runs. Driven on
; both paths, with the subject read after the form.
(defn w-or-short (v t)
  (%add (if (or t (%lt 0 (length (first v)))) 1 2) (length (first v))))

; (i) the `If` face, with the subject consumed after the branch.
(defn w-if (v c)
  (let [r (if c (first v) (last v))]
    (length r)))

; ── controls: the same reads through a single arm ─────────────────────────────
(defn c-plain (v)
  (length (first v)))

; ── drive: fresh subject each iteration; an over-early free faults on the read ─
(var i 0)
(var a 0)
(var b 0)
(var c 0)
(var d 0)
(var e 0)
(var f 0)
(var g 0)
(var h 0)
(var j 0)
(var k 0)
(var m 0)
(var p 0)
(var q 0)
(var r 0)
(var s 0)
(var t 0)
(var u 0)
(var v 0)
(var w 0)
(var x 0)
(var y 0)
(var z 0)
(var aa 0)
(var ab 0)
(var ac 0)
(var ad 0)
(var ae 0)
(var ag 0)
(var ah 0)
(var ai 0)
(var aj 0)
(var ak 0)
(var al 0)
(var am 0)
(while (%lt i 3000)
  (assign a (w-result i :a))
  (assign b (w-store (list (string "s" i "-heap-elem") i) :a))
  (assign c (w-return (list (string "c" i "-heap-elem") i) :a))
  (assign d (w-capture (list (string "d" i "-heap-elem") i) :a))
  (assign m (w-escaping-read (list (string "n" i "-heap-elem") i) :a))
  (assign e (w-loop i :a))
  (assign v (w-loop-read (list (string "v" i "-heap-elem") i) :a))
  (assign w (w-loop-read (list (string "w" i "-heap-elem") i) :z))
  (assign x (w-loop-read-store (list (string "x" i "-heap-elem") i) :a))
  (assign y (w-born-in-arm i :a))
  (assign z (w-born-in-arm i :z))
  ; Every element is a string: the walking arm measures each one it reaches.
  (assign
    aa
    (w-cursor (list (string "aa" i "-heap-elem") (string "aa2" i "-heap-elem"))
              :a))
  (assign
    ab
    (w-cursor (list (string "ab" i "-heap-elem") (string "ab2" i "-heap-elem"))
              :z))
  (assign ac (w-cursor-store (list (string "ac" i "-heap-elem") i) :a))
  (assign al (w-arm-holder (list (string "al" i "-heap-elem") i) :a))
  (assign am (w-arm-holder (list (string "am" i "-heap-elem") i) :z))
  (assign f (w-lambda i :a))
  (assign g (w-park (list (string "g" i "-heap-elem") i) :a))
  (assign h (w-tail (list (string "h" i "-heap-elem") i) :b))
  (assign p (w-tail (list (string "p" i "-heap-elem") i) :a))
  (assign q (w-tail-store (list (string "q" i "-heap-elem") i) :a))
  (assign r (w-tail-return (list (string "r" i "-heap-elem") i) :a))
  (assign aj (w-binder-capture (list (string "aj" i "-heap-elem") i) :a))
  (assign ak (w-binder-store (list (string "ak" i "-heap-elem") i) :a))
  (assign s (w-cap-return-read (list (string "s" i "-heap-elem") i) 0))
  (assign t (w-cap-return-read (list (string "t" i "-heap-elem") i) 2))
  (assign u (length (first (w-acc-walk 3 ()))))
  (assign ad (w-cond (list (string "ad" i "-heap-elem") i) 0))
  (assign ae (w-cond (list (string "ae" i "-heap-elem") i) 9))
  (assign ag (w-cond-store (list (string "ag" i "-heap-elem") i) 0))
  (assign ah (w-or-short (list (string "ah" i "-heap-elem") i) true))
  (assign ai (w-or-short (list (string "ai" i "-heap-elem") i) false))
  (assign
    j
    (w-if (list (string "j" i "-heap-elem") (string "jj" i "-heap-elem")) true))
  (assign k (c-plain (list (string "k" i "-heap-elem") i)))
  ; The sink is a module-level container by design (witness b stores into it);
  ; drain it so the driver's own retention stays flat.
  (assign sink @[])
  (assign i (%add i 1)))

(assert (%gt k 0) "control: single-arm read mis-read (harness broken)")

(assert (%gt a 0) "branch result freed under the post-branch read")
(assert (%gt b 0) "arm value freed after being stored into a container")
(assert (%gt c 0) "arm value freed under the caller's read of the return")
(assert (> d 0) "arm value freed under the closure that captured it")
(assert (> m 0) "arm value freed under a closure that escaped holding it")
(assert (%gt e 0) "loop-body value freed under a later iteration's read")
(assert (%gt v 0)
        "live-in subject freed by the merge release its looping sibling admitted")
(assert (%gt w 0) "live-in subject freed by the release moved off its loop node")
(assert (%gt x 0)
        "stored subject freed though a sibling arm's loop only reads it")
(assert (%gt aa 0)
        "live-in subject freed by the merge release its walking sibling admitted")
(assert (%gt ab 0) "live-in subject freed under the cursor that walks it")
(assert (%gt ac 0)
        "stored subject freed though a sibling arm only walks it with a cursor")
(assert (%gt al 0)
        "live-in subject freed by the merge release a holder's sibling admitted")
(assert (%gt am 0) "live-in subject freed under the arm's holder")
(assert (%gt y 0) "value born in an arm freed under its own read")
(assert (= z 0) "value born in an arm ran its allocating arm on the other path")
(assert (%gt f 0) "lambda-body value released from the enclosing frame")
(assert (> g 0) "parked fiber's borrow freed by the moved release")
(assert (%gt h 0) "tail-call arm's own release lost to the merge")
(assert (%gt p 0)
        "arm value freed by the merge release a tail-calling sibling admitted")
(assert (%gt q 0)
        "stored arm value freed though a sibling arm leaves through a callee")
(assert (%gt r 0)
        "returned arm value freed though a sibling arm leaves through a callee")
(assert (%gt aj 0)
        "binder-allocated subject freed under the closure that captured it")
(assert (%gt ak 0)
        "stored binder-allocated subject freed though a sibling leaves the frame")
(assert (%gt s 0)
        "returned arm value freed by the merge release its capturing sibling admitted")
(assert (%gt t 0)
        "returned arm value freed by the replica ahead of a capturing tail callee")
(assert (%gt u 0)
        "threaded accumulator freed by a merge the recursive arm never reaches")
(assert (%gt ad 0)
        "live-in subject freed by the merge release a later cond TEST admitted")
(assert (%gt ae 0) "live-in subject freed by the release moved off a cond test")
(assert (%gt ag 0) "stored subject freed though only a later cond test names it")
(assert (%gt ah 0)
        "live-in subject freed by the merge release a short-circuited tail admitted")
(assert (%gt ai 0) "live-in subject freed by the release moved off an `or` tail")
(assert (%gt j 0) "`if` arm value freed under the post-branch read")

(println "region-branch-arm-window-uaf: ok")
