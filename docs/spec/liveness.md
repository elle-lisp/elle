# Liveness in Datalog

<!-- audited: 2026-12-01 -->

The rules that keep a value live until its last use, and the waits that keep it live longer, as Datalog that runs on proof.

[Datalog](datalog.md) holds the facts and the rules of who owns each value,
and [the ownership rules](ownership.md) state each rule in words.
[Release](release.md) releases a value on the edge where it stops being live.

| Derived | Holds when |
|---------|------------|
| `live(v, p)` | a step from `p` on uses `v`, or a value that `v` holds |
| `carries(x, y, p)` | at step `p`, the block parameter `x` holds the value a jump handed it as `y` |
| `live-as(v, p)` | `v` is live at step `p`, or a value that carries `v` is |
| `reached(v, p)` | `v` is live-as at step `p`, or a container that holds `v` or a value that carries `v` is reached |

## The rules

| Rule | Datalog |
|------|---------|
| Unheld value | `live(v, p) :- use(v, p).` |
| Unheld value | `live(v, p) :- next(p, q), live(v, q), not defined(v, p).` where `defined` is `alloc`, `read`, `remove` or `pass` |
| Recur | `live(y, p) :- pass(y, x, p).` |
| Container waits | `live(c, p) :- live-as(v, p), owned(v, c, p).` where `c` is a container |
| Allocation operand | `live(x, p) :- share(x, v, a), reached(v, p).` |
| [Borrowing container](borrowing.md) | `live(x, p) :- borrowed(x, c, p), reached(c, p).` |
| Waits follow a hand-over | `carries(x, y, q) :- pass(y, x, p), next(p, q).` |
| Waits follow a hand-over | `carries(x, y, q) :- carries(x, y, p), next(p, q).` |
| Waits follow a hand-over | `live-as(v, p) :- live(v, p).` |
| Waits follow a hand-over | `live-as(y, p) :- carries(x, y, p), live-as(x, p).` |
| Waits follow a store | `reached(v, p) :- live-as(v, p).` |
| Waits follow a store | `reached(v, p) :- owned(v, c, p), reached(c, p).` where `c` is a container |
| Waits follow a store | `reached(y, p) :- carries(x, y, p), reached(x, p).` |

A container stays live while a value it holds is live, up the chain of owners.

A rule that adds a wait adds a clause for `live`, so it must run inside the
same fixpoint. `liveness` therefore takes each such rule as a function. The
function adds its variables to the iteration, and returns what to run in each
round.

In `h`, step 5 is the last step that uses `a` itself. The value `f` is read
out of `e`, and `e` out of `a`, so `a` stays live until the use of `f` at step
7.

In `cu`, the capture is the last use of `a`, as [datalog](datalog.md) defines
`use`.

A jump hands a value to a block parameter at the value's last use, so the value
itself is dead after the jump, and a wait on it would end there. The parameter
carries the value on: `carries` follows each path from the jump, and `live-as`
holds the value while a parameter that carries it is live. The carry needs no
stop where the parameter is made again, because every jump to the parameter
enters its block at the same step, which follows the first jump too. The carry
does not stop where the value's own name is made again.

A value that a live container holds can still be used through the container,
so a wait on what the value borrows holds while the container is live.
`reached` follows each container that holds a value, up the chain of owners,
and each parameter that carries it. `liveness` hands each wait `live-as` as
`live-by` and `live-at`, and `reached` as `reach-by`. `live-as-of` and
`reached-of` give each relation alone.

The waits of Allocation operand, Immutable capture and Mutable capture
([capture](capture.md)), Borrow before release ([closure](closure.md)) and
Fresh result that borrows ([borrows](borrows.md)) read `reached`, and so does
Borrowing container, which `liveness` runs itself. Container
waits and Removal wait on a value's own uses, so they read `live-as`. Were
Container waits to read `reached`, a container that a live container holds
would stay live while it holds anything, and a loop that makes it again would
be refused. A value that may be the one a removal takes out is no longer in
the container if it is that value, so the container does not reach it.

Aliased arguments ([aliased](aliased.md)) and Owner not passed
([owner](owner.md)) wait on a lent parameter. Store inside a unit refuses each
store of a lent parameter into an owning container, so no container holds one.
A borrowing container that borrows one keeps it live under the Borrowing
container rule. So `reached` and `live-as` agree on a lent parameter, and each
of those waits reads `live-as`.

[Follow](follow.md) holds a unit for each wait that follows a value:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership :operands operands :steps steps} ((import "./datalog.md")))

  (defn defined-in [facts]
    "defined(v, p) as a relation of [v p]: alloc, read, remove or pass."
    (proof:relation (concat (get facts :alloc []) (map (fn [[v c p]] [v p]) (get facts :read []))
                            (map (fn [[v c p]] [v p]) (get facts :remove []))
                            (map (fn [[y x p]] [x p]) (get facts :pass [])))))

  (defn onward [facts from]
    "A relation of [[a p] b] for each step p a path reaches after a step of FROM, [p [a b]]."
    (def next-r (proof:relation (get facts :next)))
    (def it (proof:iteration))
    (def on (proof:variable it "on"))   ; [p [a b]]
    (proof:insert on (proof:join (proof:relation from) next-r (fn [p ab q] [q ab])))
    (while (proof:changed? it)
      (proof:from-join on on next-r (fn [p ab q] [q ab])))
    (proof:relation (map (fn [[p [a b]]] [[a p] b]) (proof:elements (proof:complete on)))))

  (defn carried [facts]
    "carries(x, y, p) as a relation of [[x p] y], under the Waits follow a hand-over rule."
    ; carries(x, y, q) :- pass(y, x, p), next(p, q).  carries(x, y, q) :- carries(x, y, p), next(p, q).
    (onward facts (map (fn [[y x p]] [p [x y]]) (get facts :pass []))))


  (defn holding [owned]
    "owned(v, c, p) for each container c, as a relation of [[c p] v], from the OWNED that
     ownership returns."
    (proof:relation (map (fn [[p [v o]]] [[o p] v]) (filter (fn [[p [v o]]] (not= o :fiber)) owned))))

  (defn reaching [it seed holds carrier]
    "[reached reach-by round]: reached(v, p) in the iteration IT as [[v p] true] and as [v p],
     under the Waits follow a store rule from SEED, live-as as [[v p] true], and a function
     that runs the rule's clauses once. HOLDS is what holding returns, CARRIER what carried does."
    (def reached (proof:variable it "reached"))
    (def reach-by (proof:variable it "reach-by"))
    [reached reach-by
     (fn []
       ; reached(v, p) :- live-as(v, p).
       (proof:from-map reached seed (fn [vp] vp))
       ; reached(v, p) :- owned(v, c, p), reached(c, p).
       (proof:from-join reached reached holds (fn [[c p] _ v] [[v p] true]))
       ; reached(y, p) :- carries(x, y, p), reached(x, p).
       (proof:from-join reached reached carrier (fn [[x p] _ y] [[y p] true]))
       (proof:from-map reach-by reached (fn [[[v p] _]] [v p])))])

  (defn liveness [facts owned & waits]
    "live(v, p) as a relation of [v p], under the Unheld value, Container waits, Recur, Waits
     follow a hand-over, Waits follow a store and Borrowing container rules, and the rules each
     of WAITS adds."
    (def [next use pass] (map (fn [k] (get facts k [])) [:next :use :pass]))
    (def by-target (proof:relation (map (fn [[p q]] [q p]) next)))
    (def defined (defined-in facts))
    (def held-by (proof:relation (map (fn [[p [v o]]] [[v p] o])
                                      (filter (fn [[p [v o]]] (not= o :fiber)) owned))))
    (def carrier (carried facts))
    (def it (proof:iteration))
    (def live (proof:variable it "live"))                 ; live(v, p) as [p v]
    (def live-at (proof:variable it "live-at"))           ; live-as(v, p) as [[v p] true]
    (def live-before (proof:variable it "live-before"))   ; [[v p] true]
    (def live-by (proof:variable it "live-by"))           ; live-as(v, p) as [v p]
    (def [reached reach-by reach] (reaching it live-at (holding owned) carrier))
    ; borrowed(x, c, q) :- borrow(x, c, p), next(p, q).  borrowed(x, c, r) :- borrowed(x, c, q), next(q, r).
    (def borrowed (onward facts (map (fn [[x c p]] [p [c x]]) (get facts :borrow []))))   ; [[c p] x]
    (def rounds (map (fn [w] (w facts owned it live live-by live-at reach-by)) waits))
    ; use(x, a) :- capture(x, k, a).  live(y, p) :- pass(y, x, p).
    (proof:extend live (map (fn [[v p]] [p v])
                            (concat use (map (fn [[x k a]] [x a]) (get facts :capture []))
                                    (map (fn [[y x p]] [y p]) pass))))
    (while (proof:changed? it)
      ; live(v, p) :- next(p, q), live(v, q), not defined(v, p).
      (proof:from-join live-before live by-target (fn [q v p] [[v p] true]))
      (proof:from-antijoin live live-before defined (fn [[v p] _] [p v]))
      ; live-as(v, p) :- live(v, p).  live-as(y, p) :- carries(x, y, p), live-as(x, p).
      (proof:from-map live-at live (fn [[p v]] [[v p] true]))
      (proof:from-join live-at live-at carrier (fn [[x p] _ y] [[y p] true]))
      ; live(c, p) :- live-as(v, p), owned(v, c, p).
      (proof:from-join live live-at held-by (fn [[v p] _ c] [p c]))
      (proof:from-map live-by live-at (fn [[[v p] _]] [v p]))
      (reach)
      ; live(x, p) :- borrowed(x, c, p), reached(c, p).
      (proof:from-join live reached borrowed (fn [[c p] _ x] [p x]))
      (each round in rounds (round)))
    (proof:relation (map (fn [[p v]] [v p]) (proof:elements (proof:complete live)))))

  (defn live-as-of [facts live-r]
    "live-as(v, p) as a relation of [v p], from the relation LIVE-R that liveness returns."
    (def carrier (carried facts))
    (def it (proof:iteration))
    (def as (proof:variable it "as"))   ; [[v p] true]
    (proof:extend as (map (fn [vp] [vp true]) (proof:elements live-r)))
    (while (proof:changed? it)
      ; live-as(y, p) :- carries(x, y, p), live-as(x, p).
      (proof:from-join as as carrier (fn [[x p] _ y] [[y p] true])))
    (proof:relation (map (fn [[vp _]] vp) (proof:elements (proof:complete as)))))

  (defn reached-of [facts owned live-r]
    "reached(v, p) as a relation of [v p], from the OWNED that ownership returns and the
     relation LIVE-R that liveness returns."
    (def it (proof:iteration))
    (def seed (proof:variable it "seed"))   ; live-as(v, p) as [[v p] true]
    (def [reached _ reach] (reaching it seed (holding owned) (carried facts)))
    (proof:extend seed (map (fn [vp] [vp true]) (proof:elements (live-as-of facts live-r))))
    (while (proof:changed? it) (reach))
    (proof:relation (map (fn [[vp _]] vp) (proof:elements (proof:complete reached)))))

  (defn live-steps [live-r v]
    "The steps at which V is live in LIVE-R, the relation liveness returns."
    (sort (map (fn [[w p]] p) (filter (fn [[w p]] (= w v)) (proof:elements live-r)))))

  (defn operand [facts owned it live live-by live-at reach-by]
    "The clause for live under the Allocation operand rule, for liveness."
    (def share-by (proof:relation (map (fn [[x v a]] [v x]) (get (operands facts) 0))))
    (fn []
      ; live(x, p) :- share(x, v, a), reached(v, p).
      (proof:from-join live reach-by share-by (fn [v p x] [p x]))))

  (def h (fence 'h :doc "A container stays live until the last use of a value it holds."
    :source "(defn h []
  (def a @[])          ; 0  a is made
  (def b @[])          ; 1  b is made
  (def c (array 1))    ; 2  c is made
  (push b c)           ; 3  c is stored into b
  (push a b)           ; 4  b is stored into a
  (def e (get a 0))    ; 5  e is read out of a
  (def f (get e 0))    ; 6  f is read out of e
  (length f))          ; 7  f is used
                       ; 8  the exit"
    :facts {:next  (steps 8)
            :alloc [[:a 0] [:b 1] [:c 2]]
            :read  [[:e :a 5] [:f :e 6]]
            :store [[:c :b 3] [:b :a 4]]
            :use   [[:b 3] [:c 3] [:a 4] [:b 4] [:a 5] [:e 6] [:f 7]]}
    :check (fn [h] (= [1 2 3 4 5 6 7] (live-steps (liveness h (ownership h)) :a)))))

  (def cu (fence 'cu :doc "The capture uses a."
    :source "(defn cu []
  (def a @[1])                ; 0  a is made
  (def k (fn [] (length a)))  ; 1  k is made, and captures a
  (k))                        ; 2  k is used   3  the exit"
    :facts {:next (steps 3) :alloc [[:a 0] [:k 1]] :capture [[:a :k 1]] :use [[:k 2]]}
    :check (fn [cu] (= [1] (live-steps (liveness cu (ownership cu)) :a)))))

  {:defined-in defined-in :carried carried :liveness liveness :live-as-of live-as-of
   :reached-of reached-of :live-steps live-steps :operand operand :fences [h cu]})
```
