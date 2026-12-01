# Split per state, in Datalog

<!-- audited: 2026-12-01 -->

How the steps after a join where a value is live in two states run once per state, as Datalog that runs on proof.

[Release](release.md) and [states](states.md) hold the Join clauses that find a
value live in two states, and [the ownership rules](ownership.md) state the
Split per state rule in words. One state per name
([the principles](principles.md)) decides it.

| Derived | Holds when |
|---------|------------|
| `region(v, q)` | a path from a step where a Join clause refuses `v` reaches `q`, and `v` is live at each step of the path |
| `join(q)` | more than one step leads to `q` |
| `entering(v, e, q)` | the edge from `e` to `q` enters the region of `v` from outside it, or enters a join inside it |
| `state(v, e, q, s)` | on the edge from `e` to `q`, the set `s` holds each owner of `v`, and `:itself` where a path to the edge leaves `v` a parameter or free name itself |
| `two(s)` | the set `s` holds the fiber beside a container or `:itself` |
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
| Split per state | `state(v, e, q, s) :- entering(v, e, q).` where `s` holds each `o` of `owned(v, o, [:into e q])`, and `:itself` where `same(v, x, [:into e q])` holds ([states](states.md)), and `[:into e q]` is a step on the edge that does nothing |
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
`[:split 5 [:a]]`. On a path where `b` is a parameter or free name itself, no
owner fact names it, so its state is `:itself` alone, and its copy is
`[:split 5 [:itself]]`. An edge that carries the fiber beside `:itself` carries
two states, as one that carries the fiber beside a container does. Each fact names its step
last, but `next` names two, and `param`, `immutable`, `immediate`, `free`,
`captured` and `passes` name none. A fact the split does not know stops it.

The split runs in rounds, one value each. Each round runs the Join clauses on
the facts the last round left, and splits a value that no round has split and
that does not wait. A value waits where an edge enters its region in two
states, as where a jump hands it a value in two states. Once a round splits
that value, a later round splits the value that waited. The rounds stop at the
first round that finds no value to split. The facts name finitely many values,
and the split adds none, so the rounds stop. Every other rule reads the facts
of the last round. So the Join clauses refuse only a value whose paths enter
one copy in two states.

The state of a value on an edge depends on which jumps hand it over, and on
which captures are late. So the split reads the facts after the first passes of
[captures](capture.md) and [Hand-over at last use](handover.md). The verifier
splits nothing: a lowering copies the steps itself, so a value the region IR
leaves in two states at a join is refused ([the verifier](verifier.md)).

[Copies](copies.md) holds a unit for each shape the split runs once per state:

```lisp
(fn []
  (def {:ownership ownership} ((import "./datalog.md")))
  (def {:liveness liveness} ((import "./liveness.md")))
  (def {:two-states two-states} ((import "./release.md")))
  (def {:itself-from itself-from :same-of same-of} ((import "./states.md")))
  (def proof ((import "std/proof")))

  (def unpointed |:param :immutable :immediate :free :captured :passes|)
  (def pointed |:alloc :read :store :remove :capture :pass :operand :use :return :call :arg
                :built :borrow :cross :payload :resume :moved|)

  (defn at [q s] "The copy of step Q for the state S, a sorted array." [:split q s])

  (defn region-of [next v refused live-r]
    "region(v, q) as a set of q, from REFUSED, the Join clause's [v p], and LIVE-R."
    (def it (proof:iteration))
    (def region (proof:variable it "region"))   ; [q true]
    (def step (proof:variable it "step"))       ; [q true]
    ; region(v, q) :- refused(v, q).
    (proof:extend region (map (fn [[w p]] [p true]) (filter (fn [[w p]] (= w v)) refused)))
    (def live-v (proof:relation (map (fn [[w q]] [q true])
                                     (filter (fn [[w q]] (= w v)) (proof:elements live-r)))))
    (while (proof:changed? it)
      ; region(v, q) :- region(v, p), next(p, q), live(v, q).
      (proof:from-join step region (proof:relation next) (fn [p _ q] [q true]))
      (proof:from-join region step live-v (fn [q _ _] [q true])))
    (set ...(map (fn [[q _]] q) (proof:elements (proof:complete region)))))

  (defn states-of [facts v entering]
    "state(v, e, q, s) as [[e q] s] for each edge of ENTERING, read at a step put on the edge."
    (def into (set ...entering))
    (def edged (put facts :next (mapcat (fn [[e q]] (if (contains? into [e q])
                                                      [[e [:into e q]] [[:into e q] q]]
                                                      [[e q]]))
                                        (get facts :next))))
    (def owned (ownership edged))
    ; same(v, x, [:into e q]), as the set of those steps.
    (def itself (set ...(map (fn [[[w p] x]] p)
                           (filter (fn [[[w p] x]] (= w v)) (proof:elements (same-of edged))))))
    (map (fn [[e q]]
           (def on [:into e q])
           [[e q] (sort (concat (map (fn [[p [w o]]] o)
                                     (filter (fn [[p [w o]]] (and (= w v) (= p on))) owned))
                                (if (contains? itself on) [:itself] [])))])
         entering))

  (defn two? [s] "two(s): whether the state S holds the fiber beside a container or :itself."
    (and (> (length s) 1) (any? (fn [o] (= o :fiber)) s)))

  (defn copied [facts in? state routes entries]
    "FACTS with each step for which IN? holds copied once per state that reaches it, from the
     states of the ENTRIES into the region and the ROUTES inside it; STATE reads an edge's."
    (def next (get facts :next))
    (def routed-edges (set ...(map (fn [[pq t]] pq) routes)))
    (def it (proof:iteration))
    (def copy (proof:variable it "copy"))   ; [q s]
    ; copy(v, q, s) :- entering(v, e, q), not region(v, e), state(v, e, q, s).
    (proof:extend copy (map (fn [[[e q] s]] [q s]) entries))
    ; copy(v, q, s) :- copy(v, p, s), next(p, q), region(v, q), not routed(v, p, q, t).
    (def flow (proof:relation (filter (fn [[p q]] (and (in? p) (in? q) (not (contains? routed-edges [p q]))))
                                      next)))
    ; copy(v, q, t) :- copy(v, p, s), routed(v, p, q, t).
    (def routed (proof:relation (map (fn [[[p q] t]] [p [q t]]) routes)))
    (while (proof:changed? it)
      (proof:from-join copy copy flow (fn [p s q] [q s]))
      (proof:from-join copy copy routed (fn [p s [q t]] [q t])))
    (def copies (proof:elements (proof:complete copy)))
    (defn copies-of [p] (map (fn [[q s]] s) (filter (fn [[q s]] (= q p)) copies)))
    (defn onto [p q s]
      "The step the edge from P to Q leads to out of the copy of P for S."
      (cond (not (in? q)) q
            (contains? routed-edges [p q]) (at q (state p q))
            (at q s)))
    (defn moved [t]
      "The tuple T, once for each copy of the step it names last."
      (def last (- (length t) 1))
      (def p (get t last))
      (if (in? p) (->array (map (fn [s] (put t last (at p s))) (copies-of p))) [t]))
    (def others (filter (fn [k] (not= k :next)) (->array (keys facts))))
    (put (struct ...(mapcat (fn [k] [k (if (contains? pointed k) (mapcat moved (get facts k)) (get facts k))])
                          others))
         :next (mapcat (fn [[p q]] (if (in? p)
                                     (->array (map (fn [s] [(at p s) (onto p q s)]) (copies-of p)))
                                     [[p (if (in? q) (at q (state p q)) q)]]))
                       next)))

  (defn split-value [facts v refused live-r]
    "FACTS with each step of the region of V copied once per state of V that reaches it, or nil
     where V waits."
    (def next (get facts :next))
    (def region (region-of next v refused live-r))
    (defn in? [p] (contains? region p))
    ; join(q) :- next(p1, q), next(p2, q), p1 ≠ p2.
    (def by-target (proof:relation (map (fn [[p q]] [q p]) next)))
    (def joins (set ...(map (fn [[q p1 p2]] q)
                          (filter (fn [[q p1 p2]] (not= p1 p2))
                                  (proof:elements (proof:join by-target by-target
                                                              (fn [q p1 p2] [q p1 p2])))))))
    ; entering(v, e, q) :- next(e, q), region(v, q), not region(v, e).
    ; entering(v, e, q) :- next(e, q), region(v, e), region(v, q), join(q).
    (def entering (filter (fn [[e q]] (and (in? q) (or (not (in? e)) (contains? joins q)))) next))
    (def states (states-of facts v entering))
    (defn state [e q] (get (first (filter (fn [[eq s]] (= eq [e q])) states)) 1))
    ; routed(v, p, q, t) :- entering(v, p, q), region(v, p), state(v, p, q, t), not two(t).
    (def routes (filter (fn [[[p q] t]] (and (in? p) (not (two? t)))) states))
    ; waits(v) :- entering(v, e, q), not region(v, e), state(v, e, q, s), two(s).
    (def entries (filter (fn [[[e q] s]] (not (in? e))) states))
    (if (any? (fn [[eq s]] (two? s)) entries) nil (copied facts in? state routes entries)))

  (defn split [facts & waits]
    "FACTS with the steps after each join where a value is live in two states run once per
     state, under the Split per state rule, the Join clauses and each of WAITS: one value each
     round."
    (each k in (keys facts)
      (assert (or (= k :next) (contains? pointed k) (contains? unpointed k))
              (string "the split knows no fact " k)))
    (def @now facts)
    (def @done ||)
    (def @going true)
    (while going
      (let [owned (ownership now)
            live-r (liveness now owned ...waits)
            refused (concat (two-states now owned live-r) (itself-from now owned live-r))
            left (filter (fn [[v p]] (not (contains? done v))) refused)
            tried (map (fn [v] [v (split-value now v left live-r)]) (distinct (sort (map first left))))
            ready (filter (fn [[v split]] split) tried)]
        (if (empty? ready)
          (assign going false)
          (begin (assign now (get (first ready) 1))
                 (assign done (union done (set (get (first ready) 0))))))))
    now)

  {:split split :at at :fences []})
```

## Not written yet

- A result in two states, whose steps after the join lie in the caller
  ([states](states.md)).
