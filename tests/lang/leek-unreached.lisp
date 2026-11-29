(elle/epoch 19)
# audited: 2026-11-29
# Leek gives :unreached for a region nothing reaches that is not freed, where the last register lets go of it, once.
# src/leek/overview.md
#
# The counter-factuals: a leek that checked at the exit with no root would
# report the region a function returns. A leek that checked at the exit alone
# would report the first pass's y in `again` at the exit, not where the second
# pass writes over it, and a leek that reported a region at each check would
# report it twice.

(include-file "leek/helpers.lisp")

# a is read and never freed, so nothing reaches it at the exit.
(def dropped
  (function [(make-block 0
                         [(array-of 0 [])  # 0  a, region 0
                          (length-of 1 0)]  # 1
                         (ret 1))]))  # 2
(expect-run (leek [dropped]) 0
            [{:verdict :unreached :at [nil 2] :region 0 :made [nil 0]}]
            "a region left unfreed at the exit")

(def dropped-twin
  (function [(make-block 0 [(array-of 0 []) (length-of 1 0) (release 0)] (ret 1))]))
(expect-run (leek [dropped-twin]) 0 [] "a region freed after its last read")

# The result reaches m, and m owns x.
(def returned
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [0])  # 1  m, region 1
                          (move-of 0 :into 1)]  # 2  m owns x
                         (ret 1))]))  # 3
(expect-run (leek [returned]) [:heap 1] [] "the result and what it owns")

# Each pass makes y into register 2. The second pass writes over the first
# pass's y, and the exit lets go of the second's.
(def again
  (function [(make-block 0
                         [(const-of 0 true)]  # 0
                         {:kind :jump :target 1 :args [0]})  # 1
             (make-block 1
                         [(array-of 2 [])  # 2  y
                          (const-of 3 false)]  # 3
                         {:kind :branch  # 4
                          :cond 1
                          :then-label 1
                          :then-args [3]
                          :else-label 2} :params [1])
             (make-block 2
                         [(const-of 4 nil)]  # 5
                         (ret 4))]))  # 6
(expect-run (leek [again]) nil
            [{:verdict :unreached :at [nil 2] :region 0 :made [nil 2]}
             {:verdict :unreached :at [nil 6] :region 1 :made [nil 2]}]
            "a region a loop writes over, and the last pass's at the exit")

(def again-twin
  (function [(make-block 0 [(const-of 0 true)] {:kind :jump :target 1 :args [0]})
             (make-block 1 [(array-of 2 []) (release 2) (const-of 3 false)]
                         {:kind :branch
                          :cond 1
                          :then-label 1
                          :then-args [3]
                          :else-label 2} :params [1])
             (make-block 2 [(const-of 4 nil)] (ret 4))]))
(expect-run (leek [again-twin]) nil [] "a loop that frees what each pass makes")

(println "leek-unreached: ok")
