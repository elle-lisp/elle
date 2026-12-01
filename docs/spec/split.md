# Split per state, in Datalog

<!-- audited: 2026-12-01 -->

How the steps after a join where a value is live in two states run once per state, as Datalog that runs on proof.

[Release](release.md) holds the Join clause that finds a value live in two
states, and [the ownership rules](ownership.md) state the Split per state rule
in words. One state per name ([the principles](principles.md)) decides it.

| Derived | Holds when |
|---------|------------|
| `region(v, q)` | a path from a step where the Join clause refuses `v` reaches `q`, and `v` is live at each step of the path |
| `join(q)` | more than one step leads to `q` |
| `entering(v, e, q)` | the edge from `e` to `q` enters the region of `v` from outside it, or enters a join inside it |
| `state(v, e, q, s)` | on the edge from `e` to `q`, the owners of `v` are the set `s` |
| `two(s)` | the set of owners `s` holds the fiber and a container |
| `routed(v, p, q, t)` | the edge from `p` to `q`, inside the region of `v`, enters the copy of step `q` for the state `t` |
| `copy(v, q, s)` | a path reaches the copy of step `q` for the state `s` of `v` |
| `waits(v)` | an edge enters the region of `v` from outside it in two states |

## The rules

| Rule | Datalog |
|------|---------|
| Split per state | `region(v, q) :- refused(v, q).` |
| Split per state | `region(v, q) :- region(v, p), next(p, q), live(v, q).` |
| Split per state | `entering(v, e, q) :- next(e, q), region(v, q), not region(v, e).` |
| Split per state | `entering(v, e, q) :- next(e, q), region(v, e), region(v, q), join(q).` |
| Split per state | `state(v, e, q, s) :- entering(v, e, q).` where `s` holds each `o` of `owned(v, o, [:into e q])`, and `[:into e q]` is a step on the edge that does nothing |
| Split per state | `copy(v, q, s) :- entering(v, e, q), not region(v, e), state(v, e, q, s).` |
| Split per state | `routed(v, p, q, t) :- entering(v, p, q), region(v, p), state(v, p, q, t), not two(t).` |
| Split per state | `copy(v, q, s) :- copy(v, p, s), next(p, q), region(v, q), not routed(v, p, q, t).` |
| Split per state | `copy(v, q, t) :- copy(v, p, s), routed(v, p, q, t).` |
| Split per state | `waits(v) :- entering(v, e, q), not region(v, e), state(v, e, q, s), two(s).` |

The split replaces each step `q` of the region with the step `[:split q s]`
for each `copy(v, q, s)`, and each copy holds every fact of `q`. An edge that
enters the region from outside goes to the copy of its state. An edge inside
the region into a join goes to the copy of its state where the first pass
gives that edge one state. Where the first pass gives it two, the edge carries
the states that the copies keep apart, so it stays in its copy, as does every
other edge inside the region. An edge out of the region leaves each copy for
the step it led to.

A state is the owners in order, so the copy of step 5 where `a` holds `b` is
`[:split 5 [:a]]`. Each fact names its step last, but `next` names two, and
`param`, `immutable`, `immediate`, `free`, `captured` and `passes` name none.
A fact the split does not know stops it.

The split runs in rounds, one value each. Each round runs the Join clause on
the facts the last round left, and splits a value that no round has split and
that does not wait. A value waits where an edge enters its region in two
states, as where a jump hands it a value in two states. Once a round splits
that value, a later round splits the value that waited. The rounds stop at the
first round that finds no value to split. The facts name finitely many values,
and the split adds none, so the rounds stop. Every other rule reads the facts
of the last round. So the Join clause refuses only a value whose paths enter
one copy in two states.

The state of a value on an edge depends on which jumps hand it over, and on
which captures are late. So the split reads the facts after the first passes of
[captures](capture.md) and [Hand-over at last use](handover.md). The verifier
splits nothing: a lowering copies the steps itself, so a value the region IR
leaves in two states at a join is refused ([the verifier](verifier.md)).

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
The first pass gives the inner loop's back edge both states, so that edge
stays in its copy, and the inner loop runs once in each copy of the outer one.
In `pp`, `y` is stored on one arm and kept on the other, and the join hands it
to `v`. So `v` waits for the round that splits `y`, and is split in the round
after. `j` of [release](release.md) has no value in two states, so the split
leaves its facts as they are:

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

  (defn split [facts & waits]
    "FACTS with the steps after each join where a value is live in two states run once per
     state, under the Split per state rule and each of WAITS."
    facts)

  (defn at [q s] "The copy of step Q for the state S, a sorted array of owners." [:split q s])

  (defn accepts [want & waits]
    "A check that once the split under WAITS has run, no value is in two states, and the
     releases are WANT."
    (fn [facts]
      (def all (split facts ...waits))
      (def owned (ownership all))
      (and (empty? (two-states all owned (liveness all owned ...waits)))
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
       :check (accepts [[:b (at 9 [:fiber]) 10] [:a 10 11] [:e 10 11]]))])

  {:split split :fences fences})
```

## Not written yet

- A result in two states, whose steps after the join lie in the caller
  ([states](states.md)).
- A value that is a parameter or a free name itself on one path, which no owner
  fact names.
