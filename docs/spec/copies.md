# Steps run once per state

<!-- audited: 2026-12-01 -->

Hand-built units in which the split runs the steps after a join once per state, each checked against the release rules.

[Split](split.md) holds the Split per state rule, [release](release.md) and
[states](states.md) hold the Join clauses, and release holds the releases each
unit checks.

In `j2` of [release](release.md), `a` holds `b` on the edge from step 3 and the
fiber holds it on the edge from step 4. So step 5 has a copy for each, and `b`
is released after the copy the fiber holds it in. The loop in `l` enters its
head with `v` held by the fiber, and comes back with `v` held by `acc`. So the
split peels the first pass, and `v` is released on the exit from that pass
alone.

In `kv` of [Hand-over at last use](handover.md), `r` is read out of `v` on one
path and handed `w` on the other, and `r` is released in the copy that holds
`w`. In `lv`, each pass after the first hands `x` a fresh value, so the head
has a copy for the first pass and one for the rest. In `bk2` and `l4` of
[recur](recur.md), and `ck` of [closure](closure.md), each value is in one
state in each copy.

In `nest`, the outer loop stores `v` into `acc`, and the inner loop reads it.
The first pass gives the inner loop's back edge two states, so that edge
stays in its copy, and the inner loop runs once in each copy of the outer one.
In `pp`, `a` is stored on one arm and kept on the other, and the join hands it
to `x`. So `x` waits for the round that splits `a`, and is split in the round
after. In `mc`, `b` is stored into `a` on one inner arm and into `e` on the
other. The edge out of their join carries `a` and `e`, which is one state, so
`b` does not wait.

In `pa`, `r` is a new array on one path and the parameter `a` on the other, and
in `fa` it is the free name `g` on the other. The copy where `r` is `a` or `g`
holds no owner, so `r` is released in the other copy alone. In `pj`, `t` is
such a value, and a jump hands it to `x`. The edge into the use of `x` carries
the fiber beside `:itself`, so `x` waits for the round that splits `t`, as `x`
waits in `pp`.

`j` of [release](release.md) has no value in two states, so the split leaves
its facts as they are, and a fact the split does not know stops it:

```lisp
(fn []
  (def {:fence fence :fence-of fence-of :fence-from fence-from} ((import "../spec.md")))
  (def {:ownership ownership} ((import "./datalog.md")))
  (def {:liveness liveness :operand operand} ((import "./liveness.md")))
  (def release ((import "./release.md")))
  (def {:releases releases :two-states two-states} release)
  (def handover ((import "./handover.md")))
  (def {:handed-over handed-over} handover)
  (def {:removal removal} ((import "./removal.md")))
  (def {:captured captured :with-captures with-captures} ((import "./capture.md")))
  (def {:split split :at at} ((import "./split.md")))
  (def {:itself-from itself-from} ((import "./states.md")))

  (defn accepts [want & waits]
    "A check that once the split under WAITS has run, neither Join clause finds a value in two
     states, and the releases are WANT."
    (fn [facts]
      (def all (split facts ...waits))
      (def owned (ownership all))
      (def live-r (liveness all owned ...waits))
      (and (empty? (two-states all owned live-r))
           (empty? (itself-from all owned live-r))
           (= (set ...want) (set ...(releases all owned ...waits))))))

  (defn splits [module name doc want &named prep waits]
    "The fence NAME of MODULE, built here with the claim DOC: once PREP has run, it accepts
     WANT under WAITS."
    (fence-from module name :doc doc :check (comp (accepts want ...(or waits [])) (or prep identity))))

  (def recur-md ((import "./recur.md")))
  (def held (at 5 [:a]))
  (def free (at 5 [:fiber]))
  (def fences
    [(splits release 'j2 "b is released after the copy of step 5 that the fiber holds it in."
             [[:a held 6] [:a free 6] [:b free 6]])
     (splits release 'l "The first pass is peeled, and v is released on the exit from it alone."
             [[:v (at 2 [:fiber]) 5]])
     (splits handover 'kv "r is released in the copy where w is handed to it."
             [[:w 2 3] [:r (at 5 [:fiber]) 6] [:v 6 7]] :prep handed-over)
     (splits handover 'lv "x is released in the copy of the head for the passes after the first."
             [[:x (at 3 [:fiber]) 4] [:x (at 3 [:fiber]) 6] [:v 7 8]] :prep handed-over)
     (splits recur-md 'bk2 "r is released in the copy where the fresh b is handed to it."
             [[:r (at 5 [:fiber]) 6]])
     (splits recur-md 'l4 "The first pass is peeled: xs is released on the exit from it alone, and acc in each copy."
             [[:xs (at 7 [:fiber]) 8] [:acc (at 3 [:fiber]) (at 7 [:fiber])] [:acc (at 7 [:acc]) 8]])
     (splits ((import "./closure.md")) 'ck "k and r are released in each copy where the fiber holds them."
             [[:k (at 6 [:fiber]) (at 7 [:fiber])] [:k (at 7 [:k]) 8] [:r (at 7 [:fiber]) 8]]
             :prep with-captures :waits [removal operand captured])
     (fence-from release 'j :doc "With no value in two states, the split changes nothing."
                 :check (fn [facts] (= facts (split facts))))
     (fence 'mystery :doc "A fact the split does not know stops it."
            :facts (put ((fence-of release 'j2) :facts) :mystery [[:b 5]])
            :check (fn [facts] (not (get (protect (split facts)) 0))))
     (fence 'nest :doc "The inner loop runs once in each copy of the outer one, and v is released after the first."
       :source "(defn nest [xs]
  (def acc @[])        ; 0  acc is made
  (def v (array 1))    ; 1  v is made
  (each x in xs        ; 2  the outer loop head
    (each y in xs      ; 3  the inner loop head
      (length v))      ; 4  v is used
    (push acc v))      ; 5  v is stored into acc
  (length acc))        ; 6  acc is used
                       ; 7  the exit"
       :facts {:next  [[0 1] [1 2] [2 3] [3 4] [4 3] [3 5] [5 2] [2 6] [6 7]]
               :alloc [[:acc 0] [:v 1]]
               :store [[:v :acc 5]]
               :use   [[:v 4] [:v 5] [:acc 5] [:acc 6]]}
       :check (accepts [[:v (at 2 [:fiber]) 6] [:acc 6 7]]))
     ; The rounds take values in sort order, by name hash, and x sorts before a. So the
     ; split meets x first, which waits; were a met first, x would need no wait.
     (fence 'pp :doc "x waits for the split of a, and is released in the copy the fiber holds it in."
       :source "(defn pp [c]
  (def acc @[])           ; 0  acc is made
  (def a (array 1))       ; 1  a is made
  (when c (push acc a))   ; 2  the test   3  a is stored into acc
  (def @x a)              ; 4  a jumps to x
  (length x)              ; 5  x is used
  (length acc))           ; 6  acc is used
                          ; 7  the exit"
       :facts {:next  [[0 1] [1 2] [2 3] [2 4] [3 4] [4 5] [5 6] [6 7]]
               :alloc [[:acc 0] [:a 1]]
               :store [[:a :acc 3]]
               :pass  [[:a :x 4]]
               :use   [[:acc 3] [:a 3] [:x 5] [:acc 6]]}
       :check (accepts [[:x (at 5 [:fiber]) 6] [:acc 6 7]]))
     (fence 'mc :doc "Two containers on one edge are one state, so b is split, and released where the fiber holds it."
       :source "(defn mc [c d]
  (def a @[])                      ; 0  a is made
  (def e @[])                      ; 1  e is made
  (def b (array 1))                ; 2  b is made
  (if c                            ; 3  the test
    (if d (push a b) (push e b))   ; 4  the test   5  b is stored into a   6  into e   7  the join
    (length b))                    ; 8  b is used
  (length b)                       ; 9  b is used, where the paths join
  (+ (length a) (length e)))       ; 10  a and e are used   11  the exit"
       :facts {:next  [[0 1] [1 2] [2 3] [3 4] [4 5] [4 6] [5 7] [6 7] [3 8] [7 9] [8 9] [9 10] [10 11]]
               :alloc [[:a 0] [:e 1] [:b 2]]
               :store [[:b :a 5] [:b :e 6]]
               :use   [[:a 5] [:b 5] [:e 6] [:b 6] [:b 8] [:b 9] [:a 10] [:e 10]]}
       :check (accepts [[:b (at 9 [:fiber]) 10] [:a 10 11] [:e 10 11]]))
     (fence 'pa :doc "r is released in the copy where it is fresh, and not in the copy where it is a."
       :source "(defn pa [a c]
  (def r (if c         ; 0  the test
           (array 1)   ; 1  v is made   2  v is handed to r
           a))         ; 3  a is handed to r
  (length r))          ; 4  r is used
                       ; 5  the exit"
       :facts {:next  [[0 1] [1 2] [2 4] [0 3] [3 4] [4 5]]
               :param [[:a 0]]
               :alloc [[:v 1]]
               :pass  [[:v :r 2] [:a :r 3]]
               :use   [[:r 4]]}
       :check (accepts [[:r (at 4 [:fiber]) 5]]))
     (fence 'fa :doc "r is released in the copy where it is fresh, and not in the copy where it is g."
       :source "(def g @[])
(defn fa [c]
  (def r (if c         ; 0  the test
           (array 1)   ; 1  v is made   2  v is handed to r
           g))         ; 3  g is handed to r
  (length r))          ; 4  r is used
                       ; 5  the exit"
       :facts {:next  [[0 1] [1 2] [2 4] [0 3] [3 4] [4 5]]
               :free  [:g]
               :alloc [[:v 1]]
               :pass  [[:v :r 2] [:g :r 3]]
               :use   [[:r 4]]}
       :check (accepts [[:r (at 4 [:fiber]) 5]]))
     ; x sorts before t, so the rounds meet x first, as they do in pp.
     (fence 'pj :doc "x waits for the split of t, and is released in the copy where t is fresh."
       :source "(defn pj [a c]
  (def t (if c         ; 0  the test
           (array 1)   ; 1  v is made   2  v is handed to t
           a))         ; 3  a is handed to t
  (def @x t)           ; 4  t jumps to x
  (length x))          ; 5  x is used
                       ; 6  the exit"
       :facts {:next  [[0 1] [1 2] [2 4] [0 3] [3 4] [4 5] [5 6]]
               :param [[:a 0]]
               :alloc [[:v 1]]
               :pass  [[:v :t 2] [:a :t 3] [:t :x 4]]
               :use   [[:x 5]]}
       :check (accepts [[:x (at 5 [:fiber]) 6]]))])
  {:fences fences})
```
