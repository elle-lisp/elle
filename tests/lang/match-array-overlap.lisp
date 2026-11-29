(elle/epoch 19)
# audited: 2026-11-29
# Array arms that overlap in length are tried in order, and a rest arm takes every length from the one it names up.
# docs/match.md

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
