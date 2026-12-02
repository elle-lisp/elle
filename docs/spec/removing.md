# A removal inside a call, in Datalog

<!-- audited: 2026-12-01 -->

How a call removes what its callee removes out of an argument, and refuses a value that may be removed and is live after it.

[Signatures](signature.md) state the Removing call rule in words, and
[call](call.md) the other facts a call gives. [Removal](removal.md) holds the
waits for a removal inside one function and derives `unit`, `ref` and `lives`.
[Return](return.md) derives `is`, [datalog](datalog.md) `dies`, and
[liveness](liveness.md) `live-as`.

| Derived | Holds when |
|---------|------------|
| `takes(y, p)` | step `p` removes a value out of `y`: a removal, or a call under the rules here |
| `under(y, z, p)` | `y` is `z` itself, or at step `p` the region of `y` dies with a value that is `z` itself |
| `removes(f, t)` | `f` removes a value out of the place `t`, or out of a value under it |
| `inside(y, p)` | the call at `p` removes a value out of `y`, or out of a value under `y`, and holds no release for it |

A place is one of [call](call.md): `[:param i]`, `[:free n]` or `:closure`.
The fresh result is no place here, because the caller holds nothing in it
before the call.

## The rules

| Rule | Datalog |
|------|---------|
| Removing call | `takes(y, p) :- remove(v, y, p).` and `takes(y, p) :- inside(y, p).` |
| Removing call | `under(y, z, p) :- is(y, z).` and `under(y, z, p) :- dies(y, w, p), is(w, z).` |
| Removing call | `removes(f, [:param i]) :- takes(y, p), under(y, x, p), param(x, i).` |
| Removing call | `removes(f, [:free n]) :- takes(y, p), under(y, n, p), free(n), not captured(n).` |
| Removing call | `removes(f, :closure) :- takes(y, p), under(y, n, p), captured(n).` |
| Removing call | `inside(z, p) :- call(r, f, p), arg(z, j, p), removes(f, [:param j]).` |
| Removing call | `inside(n, p) :- call(r, f, p), removes(f, [:free n]).` and `free(n)` |
| Removing call | `inside(f, p) :- call(r, f, p), removes(f, :closure).` |
| Removing call | `refused(x, p) :- inside(y, p), unit(x, y, p), next(p, q), live-as(x, q).` |
| Removing call | `refused(c, p) :- inside(y, p), unit(e, y, p), ref(e, c), next(p, q), lives(c, q).` |

A function removes out of its parameter where a step of it, or a call it makes,
removes out of the parameter or out of a value under it. So a function that
passes its parameter to a function that removes out of it removes out of it
too. A removal out of a capture is a removal out of the closure, as a store
into one is ([free](free.md)). A removal out of a definition makes that
definition a free name of the caller.

A callee that keeps what it removes releases it at its last use there, or
hands it on, and no wait in the caller can move that release. Each value in the
unit of the argument at the call may be the one removed, or lie under it
([removal](removal.md)). The Borrow before release rule therefore refuses each
such value that is live after the call. It also refuses each container that
refers to one, under the Internal reference rule, while that container lives.

`drop1` is the callee of [owning](owning.md), which pops out of its parameter.
`dig` pops out of an element of its parameter, and `onto` passes its parameter
to `drop1`, so each removes out of it. `pop-top` pops out of `stack`: out of
the closure where `stack` is a capture, and out of the definition where it is
not. [Removers](removers.md) holds the calls to them that the rule refuses:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence :fence-of fence-of :fence-from fence-from :calling calling}
    ((import "../spec.md")))
  (def {:ownership ownership :units units :fiber-held fiber-held :operands operands :steps steps}
    ((import "./datalog.md")))
  (def {:live-all live-all} ((import "./capture.md")))
  (def {:live-as-of live-as-of} ((import "./liveness.md")))
  (def {:is-of is-of :free-names free-names} ((import "./return.md")))
  (def {:call-args call-args :tag? tag?} ((import "./call.md")))
  (def owning ((import "./owning.md")))

  (defn taking [facts sigs]
    "FACTS with inside(y, p) as :inside [y p], and each free name a callee removes out of."
    (def removes (get sigs :removes []))
    (defn of [keep] (filter (fn [[f t]] (keep t)) removes))
    (def by-callee (proof:relation (map (fn [[r f p]] [f p]) (get facts :call []))))
    ; inside(z, p) :- call(r, f, p), arg(z, j, p), removes(f, [:param j]).
    (def at-param (proof:join (call-args facts)
                              (proof:relation (map (fn [[f [_ j]]] [[f j] true]) (of (fn [t] (tag? :param t)))))
                              (fn [_ [z r p] _] [z p])))
    ; inside(n, p) :- call(r, f, p), removes(f, [:free n]).  free(n).
    (def named (map (fn [[f [_ n]]] [f n]) (of (fn [t] (tag? :free t)))))
    (def at-free (proof:join by-callee (proof:relation named) (fn [f p n] [n p])))
    ; inside(f, p) :- call(r, f, p), removes(f, :closure).
    (def at-closure (proof:join by-callee (proof:relation (map (fn [[f t]] [f true]) (of (fn [t] (= t :closure)))))
                                (fn [f p _] [f p])))
    (merge facts {:inside (distinct (concat (proof:elements at-param) (proof:elements at-free)
                                            (proof:elements at-closure)))
                  :free   (distinct (concat (get facts :free [])
                                            (map (fn [[n p]] n) (proof:elements at-free))))}))

  (defn removes-of [f facts sigs]
    "removes(f, t) as [f t], under the Removing call rule, from the FACTS of F and the callees'
     SIGS."
    (def all (taking facts sigs))
    ; takes(y, p) :- remove(v, y, p).  takes(y, p) :- inside(y, p).
    (def takes (proof:relation (concat (map (fn [[v y p]] [[y p] true]) (get all :remove []))
                                       (map (fn [yp] [yp true]) (all :inside)))))
    (def is (is-of all))
    ; under(y, z, p) :- is(y, z).  under(y, z, p) :- dies(y, w, p), is(w, z).
    (def own (proof:join takes (proof:relation (units (ownership all))) (fn [_ _ w] [w true])))
    (def under (proof:join (proof:merge (proof:map takes (fn [[[y p] _]] [y true])) own) is
                           (fn [_ _ z] [z true])))
    (defn to [r g] (proof:elements (proof:join under r g)))
    (def [free captured] (free-names all))
    (distinct (concat (to (proof:relation (get all :param [])) (fn [_ _ i] [f [:param i]]))
                      (to free (fn [n _ _] [f [:free n]]))
                      (to captured (fn [_ _ _] [f :closure])))))

  (defn removing-from [facts sigs owned live-r]
    "refused(x, p) as [x p], under the Removing call rule, from FACTS, the callees' SIGS, the
     OWNED that ownership returns and the relation LIVE-R that liveness returns."
    (def all (taking facts sigs))
    (def dies (units owned))
    ; inside(y, p), dies(x, y, p), as [p x]
    (def may (proof:join (proof:relation (map (fn [yp] [yp true]) (all :inside)))
                         (proof:relation (map (fn [[[x p] y]] [[y p] x]) dies))
                         (fn [[y p] _ x] [p x])))
    (def as (set ...(proof:elements (live-as-of all live-r))))
    ; lives(c, q) :- live-as(c, q).  lives(c, q) :- dies(c, w, q), live-as(w, q).
    (def lives (union as (set ...(map (fn [[[c q] w]] [c q])
                                    (filter (fn [[[c q] w]] (contains? as [w q])) dies)))))
    ; ref(e, c) :- store(e, c, s), not owned(e, :fiber, s).
    (def ref (proof:antijoin (proof:relation (map (fn [[e c s]] [[e s] c]) (get (operands all) 1)))
                             (fiber-held owned) (fn [[e s] c] [e c])))
    (def refers (proof:join (proof:relation (map (fn [[p x]] [x p]) (proof:elements may))) ref
                            (fn [e p c] [p c])))
    (defn after [r live]
      "Each [v p] of R, a relation of [p v], where next(p, q) and LIVE holds [v q]."
      (def steps (proof:elements (proof:join r (proof:relation (get all :next)) (fn [p v q] [v p q]))))
      (map (fn [[v p q]] [v p]) (filter (fn [[v p q]] (contains? live [v q])) steps)))
    (distinct (concat
                ; refused(x, p) :- inside(y, p), dies(x, y, p), next(p, q), live-as(x, q).
                (after may as)
                ; refused(c, p) :- inside(y, p), dies(e, y, p), ref(e, c), next(p, q), lives(c, q).
                (after refers lives))))

  (defn removing-refusals [facts sigs]
    "refused(x, p) as [x p], under the Removing call rule, from FACTS and the callees' SIGS."
    (removing-from facts sigs (ownership facts) (live-all facts)))

  (def drop1-fence (fence-of owning 'drop1))
  (def sigs {:removes [[:drop1 [:param 0]]]})

  (def drop1 (fence-from owning 'drop1 :doc "drop1 removes out of its parameter."
    :check (fn [drop1] (= [[:drop1 [:param 0]]] (removes-of :drop1 drop1 {})))))

  (def dig (fence 'dig :doc "A removal out of an element of a is a removal out of a."
    :source "(defn dig [a]
  (def e (get a 0))           ; 0  e is read out of a
  (pop e)                     ; 1  r is taken out of e
  nil)                        ; 2  n is returned   3  the exit"
    :facts {:next (steps 3) :param [[:a 0]] :read [[:e :a 0]] :remove [[:r :e 1]]
            :use [[:a 0] [:e 1]] :immediate [:n] :return [[:n 2]]}
    :check (fn [dig] (= [[:dig [:param 0]]] (removes-of :dig dig {})))))

  (def onto (fence 'onto :doc "A function that passes b to drop1 removes out of b."
    :source (calling [drop1-fence] "(defn onto [b]
  (drop1 b)                   ; 0  b is passed to drop1
  nil)                        ; 1  n is returned   2  the exit")
    :facts {:next [[0 1] [1 2]] :param [[:b 0]] :call [[:r :drop1 0]] :arg [[:b 0 0]]
            :use [[:b 0]] :immediate [:n] :return [[:n 1]]}
    :check (fn [onto] (and (= [[:onto [:param 0]]] (removes-of :onto onto sigs))
                           (empty? (removes-of :onto onto {}))))))

  (def pop-top (fence 'pop-top
    :doc "A removal out of a capture is out of the closure, and out of a definition is out of it."
    :source "(def stack @[@[1]])
(defn pop-top []
  (pop stack)                 ; 0  r is taken out of stack
  nil)                        ; 1  n is returned   2  the exit"
    :facts {:next [[0 1] [1 2]] :free [:stack] :captured [:stack] :remove [[:r :stack 0]]
            :use [[:stack 0]] :immediate [:n] :return [[:n 1]]}
    :check (fn [pt] (and (= [[:pop-top :closure]] (removes-of :pop-top pt {}))
                         (= [[:pop-top [:free :stack]]]
                            (removes-of :pop-top (put pt :captured []) {}))))))

  {:removes-of removes-of :removing-from removing-from :removing-refusals removing-refusals
   :fences [drop1 dig onto pop-top]})
```

## Not written yet

- The Taken result rule of [signatures](signature.md). A callee that returns
  what it takes out gives its caller a removal of the result out of the
  argument. The Removal waits rule then holds in the caller, as it holds for a
  `pop` inside one function. The module here reads such a callee as one that
  keeps the value.
- The refusal of a value that borrows from the unit and is no member of it
  ([removal](removal.md)).
- The rounds of a group for `removes`, as [steps](steps.md) writes them for
  `stored`.
