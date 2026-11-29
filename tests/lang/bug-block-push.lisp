(elle/epoch 19)
# audited: 2026-11-29
# A mutable container a `block` defines, fills and returns stays whole after the block exits.
#
# The counter-factual: reading the block's own `def` as a binding from
# outside the block, which is safe to return, releases the container at
# the block's exit, while the caller still holds it.

# Basic case: block + def + push + return
(def r1
  (block (def a @[])
    (push a 1)
    a))
(assert (= (type r1) :@array) "r1 should be @array")
(assert (= (length r1) 1) "r1 length should be 1")
(assert (= (get r1 0) 1) "r1[0] should be 1")

# Multiple pushes
(def r2
  (block (def b @[])
    (push b :x)
    (push b :y)
    (push b :z)
    b))
(assert (= (length r2) 3) "r2 length should be 3")
(assert (= (get r2 2) :z) "r2[2] should be :z")

# Mutable struct
(def r3
  (block (def s @{})
    (put s :k 42)
    s))
(assert (= (type r3) :@struct) "r3 should be @struct")
(assert (= (get r3 :k) 42) "r3:k should be 42")

# An immediate returned from a block
(def r4
  (block (def x 42)
    x))
(assert (= r4 42) "r4 should be 42")

# The same shape in a let*
(def r5
  (let* [a @[]]
    (push a 1)
    a))
(assert (= (type r5) :@array) "r5 should be @array")
(assert (= (get r5 0) 1) "r5[0] should be 1")

(println "bug-block-push: PASS")
