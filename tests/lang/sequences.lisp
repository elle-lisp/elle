(elle/epoch 22)
; audited: 2026-12-06
; range, last, butlast, take, drop, rest, reverse, append, concat and fold answer each sequence kind as documented.
; docs/stdlib.md

; ── range ─────────────────────────────────────────────────────────────
(assert (= (range 5) [0 1 2 3 4]) "range end")
(assert (= (range 2 5) [2 3 4]) "range start end")
(assert (= (range 0 10 3) [0 3 6 9]) "range step")
(assert (= (range 5 0 -1) [5 4 3 2 1]) "range negative step")
(assert (= (range 0) []) "range empty")
(assert (= (range 5 5) []) "range start=end")
(def [ok _] (protect (range 0 10 0)))
(assert (not ok) "range zero step")

; ── last ──────────────────────────────────────────────────────────────
(assert (= (last [1 2 3]) 3) "last array")
(assert (= (last (list 1 2 3)) 3) "last list")
(assert (= (last "abc") "c") "last string")
(def [ok _] (protect (last [])))
(assert (not ok) "last empty array errors")
(def [ok _] (protect (last 42)))
(assert (not ok) "last rejects non-sequence")

; ── butlast ───────────────────────────────────────────────────────────
(assert (= (butlast [1 2 3]) [1 2]) "butlast array")
(assert (= (butlast (list 1 2 3)) (list 1 2)) "butlast list")
(assert (= (butlast [1]) []) "butlast single")
(assert (= (butlast []) []) "butlast empty")

; ── take ──────────────────────────────────────────────────────────────
(assert (= (take 2 (list 1 2 3)) (list 1 2)) "take 2")
(assert (= (take 0 (list 1 2 3)) ()) "take 0")
(assert (= (take 5 (list 1 2 3)) (list 1 2 3)) "take more than length")
(assert (= (take 0 ()) ()) "take 0 empty")
(def [ok _] (protect (take -1 (list 1 2))))
(assert (not ok) "take negative errors")

; ── drop ──────────────────────────────────────────────────────────────
(assert (= (drop 1 (list 1 2 3)) (list 2 3)) "drop 1")
(assert (= (drop 0 (list 1 2 3)) (list 1 2 3)) "drop 0")
(assert (= (drop 5 (list 1 2 3)) ()) "drop more than length")
(assert (= (drop 0 ()) ()) "drop 0 empty")
(def [ok _] (protect (drop -1 (list 1 2))))
(assert (not ok) "drop negative errors")

; ── rest keeps the kind ───────────────────────────────────────────────
(assert (list? (rest (list 1 2))) "rest preserves list type: (list 1 2)")
(assert (list? (rest (list 1 2 3))) "rest preserves list type: (list 1 2 3)")
(assert (array? (rest [1 2])) "rest preserves array type: [1 2]")
(assert (array? (rest [1 2 3])) "rest preserves array type: [1 2 3]")
(assert (array? (rest @[1 2])) "rest preserves array type: @[1 2]")
(assert (array? (rest @[1 2 3])) "rest preserves array type: @[1 2 3]")
(assert (string? (rest "hello")) "rest preserves string type: \"hello\"")
(assert (string? (rest "ab")) "rest preserves string type: \"ab\"")

; ── reverse ──────────────────────────────────────────────────────────
(assert (= (reverse (list 1 2 3)) (list 3 2 1)) "reverse list")
(assert (= (reverse ()) ()) "reverse empty list")
(assert (= (reverse [1 2 3]) [3 2 1]) "reverse array")
(assert (= (reverse []) []) "reverse empty array")
(assert (= (reverse "abc") "cba") "reverse string")
(assert (= (reverse "") "") "reverse empty string")
(assert (= (reverse (bytes 1 2 3)) (bytes 3 2 1)) "reverse bytes")
(assert (= (reverse (bytes)) (bytes)) "reverse empty bytes")
(let [ma (@array 1 2 3)]
  (def rev-ma (reverse ma))
  (assert (= rev-ma @[3 2 1]) "reverse @array"))
(let [ms @"abc"]
  (def rev-ms (reverse ms))
  (assert (= (string rev-ms) "cba") "reverse @string"))
(let [mb (@bytes 1 2 3)]
  (def rev-mb (reverse mb))
  (assert (= rev-mb (@bytes 3 2 1)) "reverse @bytes"))
(assert (array? (reverse @[1 2])) "reverse preserves array type: @[1 2]")
(assert (array? (reverse @[1 2 3])) "reverse preserves array type: @[1 2 3]")
(def [ok _] (protect (reverse |1 2 3|)))
(assert (not ok) "reverse rejects set")
(def [ok _] (protect (reverse {:a 1})))
(assert (not ok) "reverse rejects struct")

; Reversing twice gives back the sequence.
(assert (= (reverse (reverse (list 1 2 3))) (list 1 2 3))
        "reverse involution: (list 1 2 3)")
(assert (= (reverse (reverse (list -5 0 7))) (list -5 0 7))
        "reverse involution: (list -5 0 7)")
(assert (= (reverse (reverse (list))) (list)) "reverse involution: empty list")
(assert (= (reverse (reverse [1 2 3])) [1 2 3]) "reverse involution: [1 2 3]")
(assert (= (reverse (reverse [-5 0 7])) [-5 0 7]) "reverse involution: [-5 0 7]")

; ── append ───────────────────────────────────────────────────────────
(assert (= (append (list 1 2) (list 3 4)) (list 1 2 3 4)) "append lists")
(assert (= (append () (list 1)) (list 1)) "append empty list left")
(assert (= (append (list 1) ()) (list 1)) "append empty list right")
(assert (= (append [1 2] [3 4]) [1 2 3 4]) "append arrays")
(assert (= (append [] [1]) [1]) "append empty array left")
(assert (= (append "ab" "cd") "abcd") "append strings")
(assert (= (append "" "x") "x") "append empty string left")
(assert (= (append (bytes 1 2) (bytes 3 4)) (bytes 1 2 3 4)) "append bytes")
(let [ma @[1 2]]
  (append ma @[3 4])
  (assert (= ma @[1 2 3 4]) "append @array mutates"))
(let [ms @"ab"]
  (append ms @"cd")
  (assert (= (string ms) "abcd") "append @string mutates"))
(let [mb (@bytes 1 2)]
  (append mb (@bytes 3 4))
  (assert (= mb (@bytes 1 2 3 4)) "append @bytes mutates"))
(assert (= (append |1 2| |2 3|) |1 2 3|) "append sets = union")
(assert (= (append {:a 1} {:b 2}) {:a 1 :b 2}) "append structs = merge")
(def [ok _] (protect (append 42 43)))
(assert (not ok) "append rejects non-collection")

; ── concat ───────────────────────────────────────────────────────────
(assert (= (concat [1 2]) [1 2]) "concat single arg")
(assert (= (concat [1 2] [3] [4 5]) [1 2 3 4 5]) "concat arrays")
(assert (= (concat "a" "b" "c") "abc") "concat strings")
(assert (= (concat (list 1) (list 2) (list 3)) (list 1 2 3)) "concat lists")
(assert (= (concat (list) (list 1 2)) (list 1 2)) "concat with empty list")
(let [a (list 1 2)
      b (concat a (list 3 4))]
  (assert (= [a b] [(list 1 2) (list 1 2 3 4)])
          "concat doesn't modify original lists"))

; ── fold / reduce ───────────────────────────────────────────────────
(assert (= (fold + 0 [1 2 3]) 6) "fold sum")
(assert (= (fold + 0 ()) 0) "fold empty")
(assert (= (reduce + 0 [1 2 3]) 6) "reduce sum (3-arg alias for fold)")
(assert (= (reduce + 0 ()) 0) "reduce empty returns init")
