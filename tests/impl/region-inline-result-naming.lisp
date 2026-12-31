(elle/epoch 23)
; audited: 2026-12-30
; A call's result is named by the call's own region, so an inlined callee strands nothing in a branch.
; docs/impl/region/mechanism.md
;
; The region walk INLINES a resolvable lambda callee's body so the intrinsics
; buried inside it record their cross-region edges at the call site. The regions
; that walk yields belong to the CALLEE's activation, and the caller's binding for
; the result must not adopt them: it holds the call's own region, exactly as it
; does for an opaque callee.
;
; Adopting them makes the caller a nominal holder of a region it never allocates,
; and the `decref_point` machinery reads the fiction as fact. The shape that bites
; is a BRANCH whose arms reach one callee: the arm that allocates the region and
; the arm that merely names it through the inline are mutually exclusive, the
; structurally-latest use wins, and the single release is emitted on the path that
; never mints the region — while the allocating path emits none at all. One whole
; region per iteration, plus everything its free cascade would reclaim, is then
; held to fiber teardown.
;
; Each subject runs its own loop INLINE, because a thunk called per iteration
; would reclaim at the call boundary and read 0 whether or not the strand is
; there. The gauge is `arena/count` across one call, which must be bounded.
;
; The per-op rate for the `(let [f (fn () (fn () j))] ((f)))` shape is the
; oracle's `nested-closure` row (tests/impl/probe/direct.lisp).

(def window 2000)

(defn gauge (subject window)
  "Objects retained across one SUBJECT run of WINDOW iterations, after a warm run
   absorbs the one-time intercept."
  (subject 200)
  (def before (arena/count))
  (subject window)
  (%sub (arena/count) before))

; subjects ─────────────────────────────────────────────────────────────────────
; Each subject reaches its iteration count through a closure value, so the count
; arrives untyped; the allocation-free type test is what proves the loop's
; `%lt` operand without perturbing the gauge.

; (a) the canonical shape: a self-recursive local closure whose BASE arm allocates
; the result. The recursive arm inlines the same body, so it names the base arm's
; own result region — the sibling that wins the structurally-latest use.
(defn s-self-rec (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (letrec [go (fn (m)
                      (if (%int? m)
                        (if (%lt m 1) (list i i) (go (%sub m 1)))
                        (error :m-not-int)))]
          (go 1))
        (assign i (%add i 1))))
    (error :n-not-int)))

; (b) no recursion needed: two mutually exclusive arms reaching ONE local closure
; is enough for both arms' result bindings to name that closure's result region.
(defn s-two-arms-one-callee (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (let [mk (fn (z) (list z z))]
          (if (%lt i 0) (mk i) (mk 7)))
        (assign i (%add i 1))))
    (error :n-not-int)))

; (c) the mixed shape: one arm allocates in place, the other reaches the closure,
; so the two arms' results are distinct regions and only one of them is named
; across the boundary. It strands all the same — the class is the naming, not a
; symmetry between the arms.
(defn s-mixed-arms (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (let [mk (fn (z) (list z z))]
          (if (%lt i 0) (list i i) (mk 7)))
        (assign i (%add i 1))))
    (error :n-not-int)))

; (d) a closure RETURNED from an inlined callee: the caller's temp names the
; region the callee's body minted for the inner lambda, so the closure and its env
; ride the same misplacement.
(defn s-nested-closure (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (let [f (fn () (fn () i))]
          ((f)))
        (assign i (%add i 1))))
    (error :n-not-int)))

; (e) the result carries a heap object graph, so the strand is the whole cascade
; the region's free would reclaim, not one cell.
(defn s-heap-result (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (let [mk (fn (z) (list (string "a" z) (string "b" z)))]
          (if (%lt i 0) (mk i) (mk 7)))
        (assign i (%add i 1))))
    (error :n-not-int)))

; controls ─────────────────────────────────────────────────────────────────────
; Already-bounded shapes: with no branch there is only one holder to place the
; release, and a top-level `defn` callee is not inlined at all. A red subject
; above is the result naming, not the loop or the closure around it.

(defn c-single-call (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (let [mk (fn (z) (list z z))]
          (mk i))
        (assign i (%add i 1))))
    (error :n-not-int)))

(defn mk-top (z)
  (list z z))

(defn c-top-level-callee (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (if (%lt i 0) (mk-top i) (mk-top 7))
        (assign i (%add i 1))))
    (error :n-not-int)))

(defn c-branch-no-call (n)
  (if (%int? n)
    (let []
      (var i 0)
      (while (%lt i n)
        (if (%lt i 0) (list i i) (list 7 7))
        (assign i (%add i 1))))
    (error :n-not-int)))

(def self-rec-d (gauge s-self-rec window))
(def two-arms-d (gauge s-two-arms-one-callee window))
(def mixed-arms-d (gauge s-mixed-arms window))
(def nested-closure-d (gauge s-nested-closure window))
(def heap-result-d (gauge s-heap-result window))
(def single-call-d (gauge c-single-call window))
(def top-level-d (gauge c-top-level-callee window))
(def branch-no-call-d (gauge c-branch-no-call window))

(println "region-inline-result-naming deltas over " window " iters:")
(println "  self-rec " self-rec-d "  two-arms " two-arms-d "  mixed-arms "
         mixed-arms-d)
(println "  nested-closure " nested-closure-d "  heap-result " heap-result-d)
(println "  controls: single-call " single-call-d "  top-level " top-level-d
         "  branch-no-call " branch-no-call-d)

(include-file "gauge/window.lisp")

; Every leak in this class is at least one whole region per iteration, so a
; surviving strand reads >= 2000 over the window. 100 is slack for the one-time
; intercept.
(def bounded? (bounded-by 100))

(bounded? single-call-d "control: one call, no branch")
(bounded? top-level-d "control: a top-level callee is not inlined")
(bounded? branch-no-call-d "control: both arms allocate in place")

(bounded? self-rec-d "base-arm result stranded by the recursive arm's inline")
(bounded? two-arms-d
          "arm result stranded by the sibling arm's call to one callee")
(bounded? mixed-arms-d
          "call-arm result stranded beside an allocating sibling arm")
(bounded? nested-closure-d "returned closure stranded by the caller's naming")
(bounded? heap-result-d "heap result graph stranded by the caller's naming")

; Value preservation: naming the result differently must not change what runs.
(assert (= (let [mk (fn (z) (list z z))]
             (first (if (%lt 1 0) (mk 1) (mk 7)))) 7) "two-arm call result lost")
(assert (= (letrec [go (fn (m)
                         (if (%int? m)
                           (if (%lt m 1) (list 5 5) (go (%sub m 1)))
                           (error :m-not-int)))]
             (first (go 1))) 5) "self-recursive base-case result lost")
(assert (= (let [f (fn () (fn () 9))]
             ((f))) 9) "nested closure result lost")

(println "region-inline-result-naming: ok")
