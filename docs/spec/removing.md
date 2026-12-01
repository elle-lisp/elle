# A removal inside a call, in Datalog

<!-- audited: 2026-12-01 -->

How a call removes what its callee removes out of an argument, and refuses a value that may be removed and is live after it.

[Signatures](signature.md) state the Removing call rule in words, and
[call](call.md) the other facts a call gives. [Removal](removal.md) holds the
waits for a removal inside one function and derives `ref` and `lives`.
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
| Removing call | `refused(x, p) :- inside(y, p), dies(x, y, p), next(p, q), live-as(x, q).` |
| Removing call | `refused(c, p) :- inside(y, p), dies(e, y, p), ref(e, c), next(p, q), lives(c, q).` |

A function removes out of its parameter where a step of it, or a call it makes,
removes out of the parameter or out of a value under it. So a function that
passes its parameter to a function that removes out of it removes out of it
too. A removal out of a capture is a removal out of the closure, as a store
into one is ([free](free.md)). A removal out of a definition makes that
definition a free name of the caller.

The callee releases what it removes at its last use there, or hands it on, and
no wait in the caller can move that release. A read names a new value, so each
value under the argument at the call may be the one removed
([removal](removal.md)). The Borrow before release rule therefore refuses each
such value that is live after the call. It also refuses each container that
refers to one, under the Internal reference rule, while that container lives.

`drop1` is the callee of [owning](owning.md), which pops out of its parameter.
`dig` pops out of an element of its parameter, and `onto` passes its parameter
to `drop1`, so each removes out of it. `pop-top` pops out of `stack`: out of
the closure where `stack` is a capture, and out of the definition where it is
not.

In `rz`, `x` is read out of `a` before the call to `drop1` and used after it,
so the call refuses `x`. Where nothing uses `x` after the call, nothing is
refused. In `rz2`, `z` is read out of `x`, so either may be the removed one. In
`ps`, `x` is read out of the definition `stack`, and in `pk` out of the
closure `k`, before a call that removes out of it. In `rf`, `c` refers to `e`,
which `d` holds, so `c` is refused while it lives, as `u` of
[removal](removal.md) waits. Where nothing reads `c` after the call, it still
lives while `w`, which it dies with, is used:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence :fence-of fence-of :fence-from fence-from :calling calling}
    ((import "../spec.md")))
  (def {:ownership ownership :steps steps} ((import "./datalog.md")))
  (def {:live-all live-all} ((import "./capture.md")))
  (def owning ((import "./owning.md")))

  (defn removes-of [f facts sigs]
    "removes(f, t) as [f t], under the Removing call rule, from the FACTS of F and the callees'
     SIGS."
    [])

  (defn removing-from [facts sigs owned live-r]
    "refused(x, p) as [x p], under the Removing call rule, from FACTS, the callees' SIGS, the
     OWNED that ownership returns and the relation LIVE-R that liveness returns."
    [])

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

  (def ps (fence 'ps :doc "x, read out of stack and live after a call that removes out of it, is refused."
    :source (calling [pop-top] "(defn ps []
  (def x (get stack 0))       ; 0  x is read out of stack
  (pop-top)                   ; 1  the call removes out of stack
  (length x))                 ; 2  x is used   3  the exit")
    :facts {:next (steps 3) :free [:stack] :read [[:x :stack 0]] :call [[:r :pop-top 1]]
            :use [[:stack 0] [:x 2]]}
    :check (fn [ps]
             (def psigs {:removes [[:pop-top [:free :stack]]]})
             (and (= [[:x 1]] (removing-refusals ps psigs))
                  (= [[:ps [:free :stack]]] (removes-of :ps (put ps :free []) psigs))))))

  (def pk (fence 'pk :doc "x, read out of k and live after a call that removes out of k, is refused."
    :source "(defn pk []
  (def s @[@[1]])             ; 0  s is made
  (def k (fn [& op]           ; 1  k is made, and captures s
    (if (empty? op) (get s 0) (pop s))))
  (def x (k))                 ; 2  x is read out of k
  (k :pop)                    ; 3  the call removes out of k
  (length x))                 ; 4  x is used   5  the exit"
    :facts {:next (steps 5) :alloc [[:s 0] [:k 1]] :capture [[:s :k 1]] :read [[:x :k 2]]
            :call [[:r :k 3]] :use [[:k 2] [:k 3] [:x 4]]}
    :check (fn [pk] (= [[:x 3]] (removing-refusals pk {:removes [[:k :closure]]})))))

  (def rz (fence 'rz :doc "x, read out of a and live after a call that removes out of a, is refused."
    :source (calling [drop1-fence] "(defn rz []
  (def a @[@[1]])             ; 0  a is made
  (def x (get a 0))           ; 1  x is read out of a
  (drop1 a)                   ; 2  a is passed to drop1
  (length x))                 ; 3  x is used   4  the exit")
    :facts {:next (steps 4) :alloc [[:a 0]] :read [[:x :a 1]] :call [[:r :drop1 2]]
            :arg [[:a 0 2]] :use [[:a 1] [:a 2] [:x 3]]}
    :check (fn [rz] (and (= [[:x 2]] (removing-refusals rz sigs))
                         (empty? (removing-refusals (put rz :use [[:a 1] [:a 2]]) sigs))
                         (empty? (removing-refusals rz {}))))))

  (def rz2 (fence 'rz2 :doc "Each value whose chain of owners reaches a may be the removed one."
    :source (calling [drop1-fence] "(defn rz2 []
  (def a @[@[@[1]]])          ; 0  a is made
  (def x (get a 0))           ; 1  x is read out of a
  (def z (get x 0))           ; 2  z is read out of x
  (drop1 a)                   ; 3  a is passed to drop1
  (length z))                 ; 4  z is used   5  the exit")
    :facts {:next (steps 5) :alloc [[:a 0]] :read [[:x :a 1] [:z :x 2]] :call [[:r :drop1 3]]
            :arg [[:a 0 3]] :use [[:a 1] [:x 2] [:a 3] [:z 4]]}
    :check (fn [rz2] (= |[:x 3] [:z 3]| (set ...(removing-refusals rz2 sigs))))))

  (def rf (fence 'rf :doc "A container that refers to a value the call may remove is refused while it lives."
    :source (calling [drop1-fence] "(defn rf []
  (def w @[])          ; 0  w is made
  (def c @[])          ; 1  c is made
  (push w c)           ; 2  c is stored into w
  (def d @[])          ; 3  d is made
  (push c d)           ; 4  d is stored into c
  (def x (array 1))    ; 5  x is made
  (push d x)           ; 6  x is stored into d
  (def e (get d 0))    ; 7  e is read out of d
  (push c e)           ; 8  e is stored into c, inside the unit
  (drop1 d)            ; 9  d is passed to drop1
  (def g (get c 1))    ; 10 g is read out of c
  (length g)           ; 11 g is used
  (length w))          ; 12 w is used
                       ; 13 the exit")
    :facts {:next  (steps 13)
            :alloc [[:w 0] [:c 1] [:d 3] [:x 5]]
            :read  [[:e :d 7] [:g :c 10]]
            :store [[:c :w 2] [:d :c 4] [:x :d 6] [:e :c 8]]
            :call  [[:r :drop1 9]]
            :arg   [[:d 0 9]]
            :use   [[:w 2] [:c 2] [:c 4] [:d 4] [:d 6] [:x 6] [:d 7] [:c 8] [:e 8] [:d 9]
                    [:c 10] [:g 11] [:w 12]]}
    :check (fn [rf]
             ; rf with no read of g: c dies with w, which is used at 12.
             (def unread (merge rf {:read [[:e :d 7]]
                                    :use (filter (fn [u] (not (contains? |[:c 10] [:g 11]| u)))
                                                 (rf :use))}))
             (and (= [[:c 9]] (removing-refusals rf sigs))
                  (= [[:c 9]] (removing-refusals unread sigs))))))

  {:removes-of removes-of :removing-from removing-from :removing-refusals removing-refusals
   :fences [drop1 dig onto pop-top ps pk rz rz2 rf]})
```

## Not written yet

- A callee that returns what it removes. Its call could remove the result out
  of the argument, so the Removal rule's waits would hold in the caller, as
  they hold for a `pop` inside one function.
- The rounds of a group for `removes`, as [steps](steps.md) writes them for
  `stored`.
