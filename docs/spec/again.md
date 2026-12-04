# Made again while live, in Datalog

<!-- audited: 2026-11-30 -->

How a step that makes a value again while the value it made before is still live is refused, as Datalog that runs on proof.

[Liveness](liveness.md) holds `live`, and [the ownership rules](ownership.md)
state the rule in words. [Made anew](anew.md) ends each hold on the value made
before.

| Derived | Holds when |
|---------|------------|
| `refused(v, p)` | step `p` makes `v` while the value it made before is live |
| `made(v, p)` | step `p` makes `v`, takes it out, or reads it out of a container made again |
| `makes(c, q)` | step `q` gives the name `c` a value that the value before does not hold |
| `path(p, q)` | a path of steps leads from step `p` to step `q` |

## The rule

| Rule | Datalog |
|------|---------|
| Made again while live | `refused(v, p) :- made(v, p), live(v, p).` |
| Made again while live | `made(v, p) :- alloc(v, p).` and `made(v, p) :- remove(v, c, p).` |
| Made again while live | `made(v, p) :- read(v, c, p), path(p, q), makes(c, q), path(q, p).` |
| Made again while live | `makes(c, q) :- made(c, q).` |
| Made again while live | `makes(c, q) :- pass(y, c, q), not owned(y, c, q).` |
| Made again while live | `path(p, q) :- next(p, q).` and `path(p, r) :- path(p, q), next(q, r).` |

The refusal is a target ([the judgment](judgment.md)). A jump makes no value
here: the new value it hands over may be read out of the old one, which then
rightly stays live, as in a walk down a list.

A read makes a value only where a path from the read back to it makes the
container again. The value read on the pass before then lies in the old
container, so one name would hold values of two owners. Out of a container that
no pass makes again, each pass reads a value of the same owner, and the name
keeps one state ([the principles](principles.md)). A jump that hands the
container a value read out of it makes nothing, since that value keeps the old
one's owner under the Recur rule ([datalog](datalog.md)). [Kept](kept.md) holds
a unit for each way a pass reads out of a container.

In `lb`, each pass makes `m`, reads `h` out of it and hands `y`, which borrows
`h`, back to `x`. The next pass uses `x` after it makes `m` again, so the old
`m` is live where the new one is made. `ga` builds a list whose new pair holds
the old one and borrows from this pass's `parts`.

The two loops differ in what a lowering could do. In `lb`, the value handed
back borrows only from the `m` of its own pass. So the old `m` could travel the
back edge as one extra owner, and be released in the next pass after the last
use of `x`. In `ga`, the handed pair holds the old `acc`, which borrows from
the `parts` before it, so the final `acc` reaches every `parts` made so far.
After k passes, k owners must stay alive, and a block parameter names one
value. Holding them would take a count of owners at run time, or a merge of
each `parts` into one region:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership} ((import "./datalog.md")))
  (def {:liveness liveness :operand operand} ((import "./liveness.md")))

  (defn cycles [facts]
    "The set of [p q] where step q lies on a path from step p back to p."
    (def next-r (proof:relation (get facts :next)))
    (def it (proof:iteration))
    (def path (proof:variable it "path"))   ; path(p, q) as [q p]
    ; path(p, q) :- next(p, q).
    (proof:extend path (map (fn [[p q]] [q p]) (get facts :next)))
    (while (proof:changed? it)
      ; path(p, r) :- path(p, q), next(q, r).
      (proof:from-join path path next-r (fn [q p r] [r p])))
    (def pairs (proof:elements (proof:complete path)))
    (def paths (set ...pairs))
    ; path(p, q), path(q, p).
    (set ...(filter (fn [[q p]] (contains? paths [p q])) pairs)))

  (defn made-in [facts owned]
    "made(v, p) as a relation of [v p], from the OWNED that ownership returns."
    (def around (cycles facts))
    (def held (set ...(map (fn [[p [v o]]] [v o p]) owned)))
    (def reads (proof:relation (map (fn [[v c p]] [c [v p]]) (get facts :read []))))
    (def it (proof:iteration))
    (def made (proof:variable it "made"))     ; made(v, p) as [v p]
    (def makes (proof:variable it "makes"))   ; makes(c, q) as [c q]
    ; made(v, p) :- alloc(v, p).  made(v, p) :- remove(v, c, p).
    (proof:extend made (concat (get facts :alloc []) (map (fn [[v c p]] [v p]) (get facts :remove []))))
    ; makes(c, q) :- pass(y, c, q), not owned(y, c, q).
    (proof:extend makes (map (fn [[y c q]] [c q])
                             (filter (fn [[y c q]] (not (contains? held [y c q]))) (get facts :pass []))))
    (while (proof:changed? it)
      ; makes(c, q) :- made(c, q).
      (proof:from-map makes made (fn [cq] cq))
      ; made(v, p) :- read(v, c, p), path(p, q), makes(c, q), path(q, p).
      (proof:from-leapjoin made makes [(proof:extend-with reads (fn [[c q]] c))
                                       (proof:value-filter (fn [[c q] [v p]] (contains? around [p q])))]
                           (fn [_ vp] vp)))
    (proof:complete made))

  (defn made-again [facts owned live-r]
    "refused(v, p) as [v p], under the Made again while live rule, from the OWNED that ownership
     returns and the relation LIVE-R that liveness returns."
    ; refused(v, p) :- made(v, p), live(v, p).
    (proof:elements (proof:join (proof:map (made-in facts owned) (fn [vp] [vp true]))
                                (proof:map live-r (fn [vp] [vp true])) (fn [vp _ _] vp))))

  (defn again [facts]
    (def owned (ownership facts))
    (made-again facts owned (liveness facts owned operand)))

  (def lb (fence 'lb :doc "m and h are made again while the old ones are live."
    :source "(defn lb [c]
  (def i (pair 0 ()))         ; 0  i is made
  (def @x i)                  ; 1  i jumps to x
  (while true                 ; 2  the loop head
    (let [m @[@[1]]           ; 3  m is made
          h (get m 0)         ; 4  h is read out of m
          y (pair h ())]      ; 5  y is made, with h as an operand
      (length (first x))      ; 6  x is used, and the test
      (if c (assign x y)      ; 7  y jumps to x
          (break))))          ; 8  the exit path
  nil)                        ; 9  the exit"
    :facts {:next      [[0 1] [1 2] [2 3] [3 4] [4 5] [5 6] [6 7] [7 2] [6 8] [8 9]]
            :alloc     [[:i 0] [:m 3] [:y 5]]
            :read      [[:h :m 4]]
            :operand   [[:h :y 5]]
            :immutable [:i :y]
            :pass      [[:i :x 1] [:y :x 7]]
            :use       [[:m 4] [:h 5] [:x 6]]}
    :check (fn [lb] (= [[:m 3] [:h 4]] (again lb)))))

  (def ga (fence 'ga :doc "Under a growing list, parts and h are made again while live."
    :source "(defn ga [c]
  (def e (pair 0 ()))         ; 0  e is made
  (def @acc e)                ; 1  e jumps to acc
  (while true                 ; 2  the loop head
    (let [parts @[@[1]]       ; 3  parts is made
          h (get parts 0)     ; 4  h is read out of parts
          n (pair h acc)]     ; 5  n is made, with h and acc as operands
      (if c (assign acc n)    ; 6  the test   7  n jumps to acc
          (break))))
  (length acc))               ; 8  acc is used   9  the exit"
    :facts {:next      [[0 1] [1 2] [2 3] [3 4] [4 5] [5 6] [6 7] [7 2] [6 8] [8 9]]
            :alloc     [[:e 0] [:parts 3] [:n 5]]
            :read      [[:h :parts 4]]
            :operand   [[:h :n 5] [:acc :n 5]]
            :immutable [:e :n]
            :pass      [[:e :acc 1] [:n :acc 7]]
            :use       [[:parts 4] [:h 5] [:acc 5] [:acc 8]]}
    :check (fn [ga] (= [[:parts 3] [:h 4]] (again ga)))))

  (def walk (fence 'walk :doc "A value a jump hands over is not made again."
    :source "(defn walk []
  (def @xs (list 1 2 3))      ; 0  xs is made
  (while (pair? xs)           ; 1  the loop head   2  xs is used
    (assign xs (rest xs)))    ; 3  ys is read out of xs   4  ys jumps to xs
  nil)                        ; 5  the exit path   6  the exit"
    :facts {:next [[0 1] [1 2] [2 3] [3 4] [4 1] [2 5] [5 6]] :alloc [[:xs 0]]
            :read [[:ys :xs 3]] :pass [[:ys :xs 4]] :use [[:xs 2] [:xs 3]]}
    :check (fn [walk] (empty? (again walk)))))

  {:made-again made-again :again again :fences [lb ga walk]})
```
