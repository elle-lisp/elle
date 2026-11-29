(elle/epoch 19)
# audited: 2026-11-28
# match patterns take arrays, pairs, lists and structs apart, to any depth, and bind their parts.
# docs/match.md

# ── Arrays ──────────────────────────────────────────────────────────

(assert (= (match [1 2 3]
             [1 2 3] "exact"
             _ "no") "exact") "an array of literals matches an equal array")
(assert (= (match [10 20]
             [a b] (+ a b)
             _ 0) 30) "an array pattern binds each element")
(assert (= (match [1 2]
             [a b c] "three"
             [a b] "two"
             _ nil) "two") "an array pattern of another length does not match")
(assert (= (match 42
             [a b] "array"
             _ "other") "other") "an array pattern does not match a non-array")
(assert (= (match []
             [] "empty"
             _ "other") "empty")
        "the empty array pattern matches an empty array")
(assert (= (match [1 2 3 4]
             [a & rest] (length rest)
             _ 0) 3) "an array rest pattern binds the remaining elements")
(assert (= (match [1 [2 3]]
             [a [b c]] (+ a (+ b c))
             _ 0) 6) "array patterns nest")
(assert (= (match [1 [2 3]]
             [1 [2 3]] :exact
             [1 [2 _]] :partial
             [_ _] :any-pair
             _ :other) :exact)
        "the most specific nested array arm listed first wins")

# ── Array arms that overlap in length ───────────────────────────────

# The counter-factual: a switch that tested each array shape once took the
# first shape that fit the length, and dropped the arms of every other shape
# from that branch, so each of these answered the catch-all.
(assert (= (match [1 5 3]
             [_ 2 _] :two
             [a b & r] [a b r]
             _ :other) [1 5 [3]])
        "a fixed arm that fails gives way to a rest arm of its length")
(assert (= (match [1 5 3 4]
             [_ 2 _] :two
             [a & r] r
             _ :other) [5 3 4])
        "a rest arm takes an array longer than every fixed arm")
(assert (= (match [1 2 3 4]
             [a :sep b & more] :sep
             [a & more] [a more]
             _ :empty) [1 [2 3 4]])
        "a longer rest arm that fails gives way to a shorter one")
(assert (= (match [1 :sep 2]
             [a :sep b & more] [a b more]
             [a & more] :head
             _ :empty) [1 2 []]) "a rest arm takes the length it names")
(assert (= (match [1 2]
             [1 & r] :rest
             [_ _] :pair
             _ :other) :rest)
        "a rest arm before a fixed arm of one length keeps its turn")
(assert (= (match [9 2]
             [1 & r] :rest
             [_ _] :pair
             _ :other) :pair) "a fixed arm after a rest arm that fails answers")
(assert (= (match @[1 5 3]
             @[_ 2 _] :two
             @[a & r] [a (type-of r) (length r)]
             _ :other) [1 :@array 2])
        "@array arms that overlap in length are tried in order")
(assert (= (match [1 2 3]
             [_ 9 _] :nine
             [a & r] when
             (= a 1) [:guarded r]
             _ :other) [:guarded [2 3]])
        "a guarded rest arm is tried at a length a fixed arm names")

# A rest may itself be a pattern. One of the parent's kind names more
# elements, and a list never matches the array a rest binds.
(assert (= (match [1 2 3]
             [_ 9 _] :nine
             [a & [b c]] [a b c]
             _ :other) [1 2 3])
        "a rest that is an array pattern matches the elements after the first")
(assert (= (match [1 2 3 4]
             [_ 9 _ _] :nine
             [a & [b & r]] [a b r]
             _ :other) [1 2 [3 4]]) "a rest pattern may hold a rest of its own")
(assert (= (match [1 2]
             [_ 9] :nine
             [a & (or [b] [b _])] [a b]
             _ :other) [1 2]) "a rest may be an or-pattern")
(assert (= (match [1 2]
             [_ 9] :nine
             [a & (b)] :list
             _ :other) :other)
        "a list pattern never matches the rest of an array")

# A guard that may suspend compiles the match arm by arm. Both lowerings
# answer the same.
(defn pick-array [v ok?]
  (match v
    [_ 2 _] when
    (ok? v) :two
    [a b & r] [a b r]
    _ :other))

(assert (= (pick-array [1 5 3] (fn [_] true)) [1 5 [3]])
        "beside a guard that may suspend, a rest arm takes a fixed arm's length")

# ── Pairs and lists ─────────────────────────────────────────────────

(assert (= (match (pair 1 2)
             (h . t) (+ h t)
             _ 0) 3) "a pair pattern binds the head and the tail")
(assert (= (match 42
             (h . t) "pair"
             _ "nope") "nope") "a pair pattern does not match a non-pair")
(assert (= (match (list 1 2)
             nil :nil
             (h . t) :pair
             _ :other) :pair) "a non-empty list is a pair")
(assert (= (match (list 1 2 3)
             (a & rest) a
             _ nil) 1) "a list rest pattern binds the first element")
(assert (= (match (list 1 2 3)
             (1 2) "two"
             (1 2 3) "three"
             _ nil) "three") "a list pattern matches only its own length")
(assert (= (match (list 1 2 3)
             (1 2 3) :exact
             (1 2 _) :prefix
             _ :other) :exact)
        "of two arms sharing a prefix, the exact one answers")
(assert (= (match (list 1 2 4)
             (1 2 3) :exact
             (1 2 _) :prefix
             _ :other) :prefix)
        "of two arms sharing a prefix, the one that fits answers")
(assert (= (match (list 1 (list 2 (list 3)))
             (1 (2 (3))) :deep
             (1 (2 _)) :medium
             (1 _) :shallow
             _ :none) :deep) "list patterns nest")

# ── Improper list patterns ──────────────────────────────────────────

(assert (= (match (pair 1 (pair 2 3))
             (a b . c) (list a b c)
             _ :no) (list 1 2 3)) "an improper list pattern binds its tail")
(assert (= (match (list 1 2 3 4 5)
             (a b c . d) (list a b c d)
             _ :no) (list 1 2 3 (list 4 5)))
        "an improper list pattern binds the rest of a longer list")
(assert (= (match (pair 1 2)
             (a . b) (list a b)
             _ :no) (list 1 2)) "a one-element improper pattern matches a pair")
(assert (= (match (list 1)
             (a b . c) :matched
             _ :no) :no)
        "an improper list pattern does not match a shorter list")

# ── Structs ─────────────────────────────────────────────────────────

(assert (= (match {:type :circle :radius 5}
             {:type :circle :radius r} r
             {:type :square :side s} s
             _ 0) 5)
        "a struct pattern matches on a literal value and binds another key")
(assert (= (match {:type :square :side 7}
             {:type :circle :radius r} r
             {:type :square :side s} s
             _ 0) 7) "a struct arm whose literal differs gives way to the next")

# ── Struct keys must be present ─────────────────────────────────────

(assert (= (match {:x 0}
             {:r r} [:has-r r]
             _ :no) :no)
        "a struct arm whose key is missing gives way to the next")
(assert (= (match {:x 0}
             {:r nil} :nil-r
             _ :no) :no) "a nil pattern does not match a missing key")
(assert (nil? (match {:r nil}
                {:r r} r
                _ :no)) "a key that holds nil is present")
(assert (= (match {:b 2}
             {:a a} [:a a]
             {:b b} [:b b]
             _ :no) [:b 2]) "each struct arm tests its own keys")
(assert (= (match {:a 1}
             {:a _ :b _} :both
             {:a a} a
             _ :no) 1)
        "a struct arm missing one of its keys gives way to the next")
(assert (first (protect (compile/whole-module
                          "(match {:z 1} {:a _} :a {} :any _ :no)"
                          "<match-structures>")))
        "an empty struct arm after an arm that names a key is reachable")
(assert (= (match {:db {}}
             {:db {:host h}} h
             _ :none) :none) "a nested struct arm needs its key")
(assert (= (match {:x 0}
             {:r r & more} more
             _ :no) :no) "a struct arm with a rest still needs its named keys")
(assert (= (match @{:x 0}
             @{:r r} [:has-r r]
             _ :no) :no)
        "an @struct arm whose key is missing gives way to the next")
(assert (nil? (match @{:r nil}
                @{:r r} r
                _ :no)) "an @struct key that holds nil is present")

# A guard that may suspend compiles the match arm by arm instead of as a
# decision tree, and that lowering tests each key too.

(defn pick-key [s ok?]
  (match s
    {:r r} when
    (ok? r) [:r r]
    {:r r} [:r-rejected r]
    @{:r r} when
    (ok? r) [:@r r]
    _ :no))

(assert (= (pick-key {:x 0} (fn [_] true)) :no)
        "beside a guard that may suspend, a struct arm needs its key")
(assert (= (pick-key {:r nil} (fn [_] true)) [:r nil])
        "beside a guard that may suspend, a key that holds nil is present")
(assert (= (pick-key {:r 1} (fn [_] false)) [:r-rejected 1])
        "beside a guard that may suspend, a failed guard gives way to the next arm")
(assert (= (pick-key @{:x 0} (fn [_] true)) :no)
        "beside a guard that may suspend, an @struct arm needs its key")
