(elle/epoch 22)
; audited: 2026-12-14
; A container owns a view as a member and releases the source once, and never adopts the source of an escaping view.
; docs/impl/region/effects.md
; docs/impl/region/diagnostics.md
;
; The sidecar arms guardfree, so a read of a freed payload faults. Each view
; spans 12 bytes: a slice or rest of 8 bytes or fewer is an inline copy, not a
; view over its source (docs/impl/inline.md).
;
; A view is a header over its source's pages. For a slice the walk records the
; embed edge result ⊇ source for the ownership forest, and for a rest it
; records the result as a read out of the source. The forest counts the edge
; against external uniqueness and builds no subtree from it. A container
; therefore owns a view as an ordinary member, and the source stays Shared,
; released by the view's recorded edge at the container's drop. A container
; that owns the source of an escaping view never adopts the source: the edge
; leaves the container's subtree.
;
; The counter-factual, by shape. With the source released twice at the
; container's drop, the owning shapes fault at the read after the container
; dies. With the embed edge dropped from the uniqueness scan, the forest
; adopts the source into the container in the escaping shapes. The read does
; not fault there: the view's recorded edge into the source makes the source
; externally referenced at the container's drop, and the drop-time rescue
; returns it to Counted. The rescue is the symptom, so these shapes pin
; `arena/rescues` unchanged across the call.

; A container owns the string view; the source outlives the container.
(let [s (string/repeat "ab" 2048)]
  (let [c (@array)
        v (slice s 2 14)]
    (push c v)
    (assert (= (get c 0) "abababababab") "the string view reads from its owner"))
  (assert (= (slice s 0 4) "abab")
          "the string source reads after the container that owned its view died"))

; A container owns the bytes view; the source outlives the container.
(let [b (bytes (string/repeat "z" 4096))]
  (let [c (@array)
        v (slice b 2 14)]
    (push c v)
    (assert (= (get c 0) (bytes (string/repeat "z" 12)))
            "the bytes view reads from its owner"))
  (assert (= (slice b 0 2) (bytes 122 122))
          "the bytes source reads after the container that owned its view died"))

; A container owns the string source; the view escapes the container's scope.
(defn string-view-of-owned [n]
  (let [c (@array)
        s (string/repeat "ab" n)
        v (slice s 2 14)]
    (push c s)
    v))

(def rescues-before-string-view (arena/rescues))
(assert (= (string-view-of-owned 2048) "abababababab")
        "a string view outlives the container that owned its source")
(assert (= (arena/rescues) rescues-before-string-view)
        "the container never adopts the source of an escaping string view, so its drop rescues nothing")

; A container owns the bytes source; the view escapes the container's scope.
(defn bytes-view-of-owned [n]
  (let [c (@array)
        b (bytes (string/repeat "z" n))
        v (slice b 2 14)]
    (push c b)
    v))

(def rescues-before-bytes-view (arena/rescues))
(assert (= (bytes-view-of-owned 4096) (bytes (string/repeat "z" 12)))
        "a bytes view outlives the container that owned its source")
(assert (= (arena/rescues) rescues-before-bytes-view)
        "the container never adopts the source of an escaping bytes view, so its drop rescues nothing")

; A container owns the source and a string over it; the string escapes.
(defn string-over-owned [n]
  (let [c (@array)
        b (bytes (string/repeat "q" n))
        t (string (slice b 0 12))]
    (push c b)
    t))

(def rescues-before-string-over (arena/rescues))
(assert (= (string-over-owned 4096) (string/repeat "q" 12))
        "a string over owned bytes outlives the container")
(assert (= (arena/rescues) rescues-before-string-over)
        "the container never adopts the source of an escaping string, so its drop rescues nothing")

; A container owns the rest of a string; the source outlives the container.
(let [s (string/repeat "ab" 2048)]
  (let [c (@array)
        v (rest s)]
    (push c v)
    (assert (= (slice (get c 0) 0 3) "bab") "the rest view reads from its owner"))
  (assert (= (slice s 0 4) "abab")
          "the string source reads after the container that owned its rest died"))

; A container owns the string source; its rest escapes the container's scope.
(defn rest-of-owned [n]
  (let [c (@array)
        s (string/repeat "ab" n)
        v (rest s)]
    (push c s)
    v))

(def rescues-before-rest (arena/rescues))
(assert (= (slice (rest-of-owned 2048) 0 3) "bab")
        "the rest of a string outlives the container that owned its source")
(assert (= (arena/rescues) rescues-before-rest)
        "the container never adopts the source of an escaping rest, so its drop rescues nothing")

; A walk steps a binding by rest until twelve graphemes are left, and the last
; rest escapes. Each step replaces a view with a view over the same source.
(defn tail-of [n]
  (let [@t (string/repeat "ab" n)]
    (while (> (string/size-of t) 12) (assign t (rest t)))
    t))

(assert (= (tail-of 2048) "abababababab")
        "the last rest of a walk outlives every view the walk dropped")

(println "region-view-owner-uaf: ok")
