(elle/epoch 22)
; audited: 2026-12-20
; The reclamation counters a program reads: each moves at its event, reading them allocates nothing, and the forest counters close.
; docs/impl/region/diagnostics.md
;
; The counterfactual: a counter stuck at zero reclaims exactly as well as a
; live one, so only a reading that must move can tell them apart.

(include-file "opaque/value.lisp")

(def counters
  [arena/region-frees arena/page-frees arena/object-frees arena/one-page-frees
   arena/empty-frees arena/one-object-frees arena/few-object-frees
   arena/many-object-frees arena/adopts arena/adopts-into-empty
   arena/owned-frees arena/owned-free-pages arena/owned-free-objects
   arena/owned-one-page-frees arena/rescues arena/rescue-survivors
   arena/extracts arena/reparents arena/detaches arena/attaches arena/owned])

(defn forest-closes? []
  (let [ended (+ (arena/owned-frees) (arena/rescues) (arena/extracts))]
    (= (arena/adopts) (+ ended (arena/owned)))))

(assert (forest-closes?)
        "adopts = owned-frees + rescues + extracts + owned after the stdlib load")

; Every argument is a counter read, so all five readings are taken before the
; `+` runs and nothing can free between them.
(defn sizes-close? []
  (= (arena/region-frees)
     (+ (arena/empty-frees) (arena/one-object-frees) (arena/few-object-frees)
        (arena/many-object-frees))))

(assert (sizes-close?)
        "the object buckets partition region-frees after the stdlib load")
(assert (> (arena/region-frees) 0)
        "the stdlib load freed regions, so the partition is not vacuous")

; ── every counter is an integer, and reading one allocates nothing ────
(each c in counters
  (assert (int? (c)) "every counter answers an integer"))

(defn read-all []
  (each c in counters
    (c)))

; The objects minted, not the objects live: a reading mints nothing, while an
; unrelated value can free between two samples of the live count.
(def minted-before (arena/total-allocs))
(read-all)
(assert (= (arena/total-allocs) minted-before)
        "reading every counter mints no object")

; ── a push into a local container: one adoption, freed with its owner ──
; The array is built from an argument that comes through `opaque`, so no fold
; can read it, and the call builds one. An array of constants is built once per
; unit and held at its root, and a push of it adopts nothing, even where a graft
; writes the constant in.
(defn keep-one [x]
  (let [c (@array)]
    (push c (array x 2))
    nil))

(def unknown (opaque (length counters)))
(def adopts (arena/adopts))
(def owned-frees (arena/owned-frees))
(def owned (arena/owned))
(keep-one unknown)
(assert (= (arena/adopts) (+ adopts 1))
        "the push adopts the value into the container")
(assert (= (arena/owned-frees) (+ owned-frees 1))
        "the container's drop frees the value")
(assert (= (arena/owned) owned) "nothing is left owned")
(assert (forest-closes?) "the forest counters close after the drop")

; ── a call result freed by its count: region, object and page frees ────
; Each string is over 8 bytes: a shorter one lives in its value, and frees no
; region at all.
(defn churn [n]
  (var i 0)
  (while (< i n)
    (string "churned-" i)
    (assign i (+ i 1))))

(def region-frees (arena/region-frees))
(def object-frees (arena/object-frees))
(def page-frees (arena/page-frees))
(def one-page-frees (arena/one-page-frees))
(churn 100)
(assert (>= (- (arena/region-frees) region-frees) 100)
        "each discarded string's region is counted as it frees")
(assert (>= (- (arena/object-frees) object-frees) 100) "and each one's object")
(assert (>= (- (arena/page-frees) page-frees) 100) "and each one's page")
(assert (>= (- (arena/one-page-frees) one-page-frees) 100)
        "a small string's region holds one page, and frees as a one-page free")
(assert (sizes-close?) "the object buckets still partition region-frees")

(println "arena-reclaim-counters: ok")
