(elle/epoch 19)
# audited: 2026-11-29
# A rest name a `match` binds holds a built collection, so its region takes a release on every path the tree takes.
#
# docs/impl/region/anchors.md
#
# The `let` and parameter shapes of the same release, and the controls that
# show a row's rate is the built collection and nothing else, are
# tests/impl/region-rest-pattern-slice.lisp.
#
# THE COUNTER-FACTUAL the (wa) and (wb) rows catch. A decision tree binds one
# rest name at several leaves: an arm a wider array case takes as well as its
# own, or each alternative of an or-pattern. A leaf that parked its collection
# in a slot of its own left the release reading another leaf's slot, so the
# collection the path built stranded on every call.
#
# THE BOUNDARY the (z) row holds. A `match` builds a nested struct rest once per
# access path rather than once per sub-pattern. The row reads the FULL rate, so
# a change that reaches it fails here.

(def window 400)

(def arr [1 2 3 4 5])
(def rec {:a 1 :b 2 :c 3 :d 4})

(include-file "gauge/window.lisp")

# subjects ─────────────────────────────────────────────────────────────────────

# (c) `match` reads the pattern the same way `let` does — the decision tree
# loads the rest name by an access path ending in the slice.
(defn c-match-rest-unread []
  (match arr
    [x y & r] x))

(defn d-match-rest-read []
  (match arr
    [x y & r] (length r)))

(defn f-match-struct-rest []
  (match rec
    {:a x & r} (length r)))

# (w) a nested array rest in a `match`. The decision tree folds `& [p q]` into
# its parent, so `p` and `q` are elements of the scrutinee and no collection is
# built.
(defn w-match-nested-rest []
  (match arr
    [x y z & [p q]] x))

# (wa) a rest arm that a wider array case takes: `arr` holds five elements, so
# the case is the fixed arm's, and the rest arm's leaf there binds `r`.
(defn wa-match-rest-wider-case []
  (match arr
    [_ 9 _ _ _] :nine
    [x y & r] (length r)
    _ 0))

# (wb) an or-pattern whose two alternatives bind one rest name.
(defn wb-match-or-rest []
  (match arr
    (or [1 & r] [2 _ & r]) (length r)
    _ 0))

# baseline ─────────────────────────────────────────────────────────────────────
#
# The shape the release does not reach, stated as a row so a change that
# reaches it fails here and sends the author to docs/impl/region/anchors.md.

# (z) a nested struct rest in a `match`. The decision tree loads each name by
# walking its own access path, and re-runs the `StructRest` step on every path
# through the rest. So the count is a fact about the tree rather than about the
# pattern.
(defn z-match-nested-struct-rest []
  (match rec
    {:a x & {:b bb}} (+ x bb)))

# measurement ──────────────────────────────────────────────────────────────────

(def d-c (measure-regions c-match-rest-unread 20 window))
(def d-d (measure-regions d-match-rest-read 20 window))
(def d-f (measure-regions f-match-struct-rest 20 window))
(def d-w (measure-regions w-match-nested-rest 20 window))
(def d-wa (measure-regions wa-match-rest-wider-case 20 window))
(def d-wb (measure-regions wb-match-or-rest 20 window))
(def d-z (measure-regions z-match-nested-struct-rest 20 window))

(println "region-rest-match over " window " iters (region deltas):")
(println "  c match-rest-unread " d-c)
(println "  d match-rest-read   " d-d)
(println "  f match-struct-rest " d-f)
(println "  w match-nested      " d-w)
(println "  wa match-wider-case " d-wa)
(println "  wb match-or-rest    " d-wb)
(println "  z match-struct-nest " d-z " (baseline)")

(assert (%lt d-c 40)
        (concat "an unread `match` rest name strands its collection, delta="
                (number->string d-c)))
(assert (%lt d-d 40)
        (concat "a read `match` rest name strands its collection, delta="
                (number->string d-d)))
(assert (%lt d-f 40)
        (concat "a `match` struct rest name strands its collection, delta="
                (number->string d-f)))
(assert (%lt d-w 40)
        (concat "a `match` nested array rest builds a collection, delta="
                (number->string d-w)))
(assert (%lt d-wa 40)
        (concat "a `match` rest arm a wider case takes strands its collection, "
                "delta=" (number->string d-wa)))
(assert (%lt d-wb 40)
        (concat "an or-pattern's rest name strands its collection, delta="
                (number->string d-wb)))
# The baseline reads the FULL rate — one region per iteration at least. A row
# that drops below it means the shape is covered now, which
# docs/impl/region/anchors.md says it is not. Repair the document and move the
# row up to a subject.
(assert (>= d-z window)
        (concat "baseline: a `match` nested struct rest rebuilds per access path, "
                "delta=" (number->string d-z)))

(println "region-rest-match: ok")
