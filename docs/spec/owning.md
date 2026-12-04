# Borrowing across a call, in Datalog

<!-- audited: 2026-12-01 -->

How a borrowing result and an owning parameter carry a container's class across a call, as Datalog that runs on proof.

[Signatures](signature.md) state the Borrowing result and Owning parameter
rules in words, [borrowing](borrowing.md) the class they carry, and
[view](view.md) the refusals a call reads them for.

| Fact | Holds when |
|------|------------|
| `borrower(f)` | the result of `f` is a borrowing container |
| `owning(f, i)` | `f` reads its parameter `i` as an owning container |

| Derived | Holds when |
|---------|------------|
| `named(x, y)` | the parameter `x` reaches the name `y`: itself, a block parameter it is handed to, or the result of a call that returns it itself |
| `received(v)` | a parameter reaches the name `v` |

## The rules

| Rule | Datalog |
|------|---------|
| Borrowing result | `borrower(f) :- return(v, p), borrowing(v).` |
| Borrowing result | `borrowing(r) :- call(r, f, p), borrower(f).` |
| Owning parameter | `named(x, x) :- param(x, i).` |
| Owning parameter | `named(x, y) :- named(x, w), pass(w, y, p).` |
| Owning parameter | `named(x, r) :- named(x, w), call(r, f, p), arg(w, i, p), itself(f, i).` |
| Owning parameter | `received(v) :- named(x, v).` |
| Owning parameter | `owning(f, i) :- param(x, i), named(x, y), refused(y, p).` where `refused` is the Borrowing in view rule's, with `borrowing(y)` read as `named(x, y)` |
| Owning parameter | `owning(f, i) :- param(x, i), named(x, y), remove(v, y, p).` and the same for `cross(y, p)` |
| Owning parameter | `owning(f, i) :- param(x, i), named(x, y), store(v, y, p), owned(v, :fiber, p), not received(v).` |

A call's result is a borrowing container where its callee returns one, so the
caller's rules read the class the callee's rules derived. `borrower` reads
`borrowing` after the rounds of [borrowing](borrowing.md).

A callee reads each parameter as an owning container. A removal from it takes
the value, and the callee refuses nothing the Borrowing in view rule would
refuse for a borrowing container. So a parameter is owning where the callee
removes from it, crosses it, takes it where that rule refuses a borrowing
container, or stores into it a value it made. A call refuses a borrowing
container at an owning parameter ([view](view.md)).

A store into a parameter of a value the callee received as another parameter
is the caller's own store, under the Call rule, so the caller borrows the
value where the container is borrowing. A store of a value the callee made
would put a value the container owns beside its borrows, so it makes the
parameter owning.

No native's parameter is owning. A native that takes a value out of an
argument gives the caller a removal of its own ([signatures](signature.md)).
A stored or a crossing mode gives the caller a store or a crossing of its own
in the same way. A callee that returns what it takes out still reads the
parameter as owning, since its caller releases the result.

`bw` returns `a`, which borrows from `coll`, so its result is a borrowing
container. In `take`, the result `r` of `bw` is one too, so the pop reads `e`
out of it, and nothing releases `e`.

`drop1` removes from `a`, `sp` stores `a` into `w`, and `yp` crosses with `a`,
so each one's parameter is owning. `fill1` stores a fresh array into `acc`, so
`acc` is owning, and `keep1` stores its parameter `x` into `acc`, so `acc` is
not. Nor is it in an instance that sinks `x`, where the fiber owns `x`. In
`rd`, `acc` takes a value read out of `coll`, which `rd` did not make, so `acc`
is not owning.

In `gv`, `a` is borrowing and the parameter of `drop1` is owning, so the call
is refused. In `hd`, the result of `head` is an alias of its argument, which may
be the argument under another name, so the call is refused. Where `head`
returns its argument itself, the call is accepted. It is also accepted where
the result of `head` is fresh, as the copy `%push-array` returns is: a new
value is never the argument under another name:

```lisp
(fn []
  (def {:fence fence :fence-of fence-of :calling calling} ((import "../spec.md")))
  (def proof ((import "std/proof")))
  (def {:steps steps :ownership ownership :fiber-held fiber-held} ((import "./datalog.md")))
  (def {:released-all released-all} ((import "./capture.md")))
  (def {:after-calls after-calls} ((import "./borrows.md")))
  (def return ((import "./return.md")))
  (def {:classed classed :handed handed} ((import "./borrowing.md")))
  (def {:in-view in-view} ((import "./view.md")))
  (def {:instance instance} ((import "./sink.md")))

  (defn borrower-of [f facts]
    "borrower(f) as [f], under the Borrowing result rule, from the FACTS of F that classed answers."
    ; borrower(f) :- return(v, p), borrowing(v).
    (def borrowing (set ...(get facts :borrowing [])))
    (if (any? (fn [[v p]] (contains? borrowing v)) (get facts :return [])) [f] []))

  (defn owning-of [f facts sigs]
    "owning(f, i) as [f i], under the Owning parameter rule, from the FACTS of F and the callees' SIGS."
    ; named(x, y), from each parameter x.  received(v) :- named(x, v).
    (def named (map (fn [[x i]] [i (handed facts sigs |x|)]) (get facts :param [])))
    (def received (reduce union || (map (fn [[i n]] n) named)))
    (def fiber (set ...(proof:elements (fiber-held (ownership facts)))))
    (defn into [k n] (filter (fn [t] (contains? n (get t 1))) (get facts k [])))
    (defn owning? [n]
      ; refused(y, p), with borrowing(y) read as named(x, y).
      (or (nonempty? (in-view (put facts :borrowing (->array n)) sigs))
          ; remove(v, y, p) and cross(y, p).
          (nonempty? (into :remove n))
          (any? (fn [[y p]] (contains? n y)) (get facts :cross []))
          ; store(v, y, p), owned(v, :fiber, p), not received(v).
          (any? (fn [[v y p]] (and (contains? fiber [v p]) (not (contains? received v))))
                (into :store n))))
    (map (fn [[i n]] [f i]) (filter (fn [[i n]] (owning? n)) named)))

  (defn owns? [f] "A check that the fence F's parameter 0 is owning."
    (fn [facts] (= [[f 0]] (owning-of f facts {}))))

  (def bw (fence 'bw :doc "bw returns a borrowing container."
    :source "(defn bw [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  a)                          ; 3  a is returned   4  the exit"
    :facts {:next   (steps 4)
            :param  [[:coll 0]]
            :alloc  [[:a 0]]
            :built  [[:a 0]]
            :read   [[:x :coll 1]]
            :store  [[:x :a 2]]
            :use    [[:coll 1] [:a 2] [:x 2]]
            :return [[:a 3]]}
    :check (fn [bw] (= [:bw] (borrower-of :bw (classed bw {}))))))

  (def tsigs {:fresh [:bw] :borrower [:bw]})

  (def take (fence 'take :doc "The pop reads e out of the borrowing result of bw, so nothing releases e."
    :source (calling [bw] "(defn take [coll]
  (def r (bw coll))           ; 0  r is made
  (def e (pop r))             ; 1  e is read out of r
  (length e)                  ; 2  e is used
  (length r))                 ; 3  r is used   4  the exit")
    :facts {:next   (steps 4)
            :param  [[:coll 0]]
            :call   [[:r :bw 0]]
            :arg    [[:coll 0 0]]
            :remove [[:e :r 1]]
            :use    [[:coll 0] [:r 1] [:e 2] [:r 3]]}
    :check (fn [take]
             (defn under [sigs] (set ...(released-all (classed ((after-calls sigs) take) sigs))))
             (and (= |[:r 3 4]| (under tsigs))
                  (= |[:e 2 3] [:r 3 4]| (under {:fresh [:bw]}))))))

  (def drop1 (fence 'drop1 :doc "A parameter the callee removes from is owning."
    :source "(defn drop1 [a]
  (pop a)                     ; 0  r is taken out of a
  nil)                        ; 1  n is returned   2  the exit"
    :facts {:next [[0 1] [1 2]] :param [[:a 0]] :remove [[:r :a 0]] :use [[:a 0]]
            :immediate [:n] :return [[:n 1]]}
    :check (owns? :drop1)))

  (def sp (fence 'sp :doc "A parameter the callee stores is owning."
    :source "(defn sp [a]
  (def w @[])                 ; 0  w is made
  (push w a)                  ; 1  a is stored into w
  (length w))                 ; 2  n is returned   3  the exit"
    :facts {:next (steps 3) :param [[:a 0]] :alloc [[:w 0]] :built [[:w 0]] :store [[:a :w 1]]
            :use [[:w 1] [:a 1]] :immediate [:n] :return [[:n 2]]}
    :check (owns? :sp)))

  (def yp (fence 'yp :doc "A parameter that crosses is owning."
    :source "(defn yp [a]
  (yield a)                   ; 0  a crosses, and r is made
  nil)                        ; 1  n is returned   2  the exit"
    :facts {:next [[0 1] [1 2]] :param [[:a 0]] :alloc [[:r 0]] :cross [[:a 0]] :use [[:a 0]]
            :immediate [:n] :return [[:n 1]]}
    :check (owns? :yp)))

  (def fill1 (fence 'fill1 :doc "A parameter the callee stores a value it made into is owning."
    :source "(defn fill1 [acc]
  (push acc @[1])             ; 0  v is made   1  v is stored into acc
  acc)                        ; 2  acc is returned   3  the exit"
    :facts {:next (steps 3) :param [[:acc 0]] :alloc [[:v 0]] :built [[:v 0]]
            :store [[:v :acc 1]] :use [[:acc 1] [:v 1]] :return [[:acc 2]]}
    :check (owns? :fill1)))

  (def keep1 (fence 'keep1 :doc "acc, which takes a value keep1 received, is not owning, and x, which keep1 stores, is."
    :source "(defn keep1 [acc x]
  (push acc x)                ; 0  x is stored into acc
  acc)                        ; 1  acc is returned   2  the exit"
    :facts {:next [[0 1] [1 2]] :param [[:acc 0] [:x 1]] :store [[:x :acc 0]]
            :use [[:acc 0] [:x 0]] :return [[:acc 1]]}
    :check (fn [keep1] (and (= [[:keep1 1]] (owning-of :keep1 keep1 {}))
                            (= [[:keep1 1]] (owning-of :keep1 (instance keep1 [1]) {}))))))

  (def rd (fence 'rd :doc "acc, which takes a value rd did not make, is not owning."
    :source "(defn rd [acc coll]
  (push acc (get coll 0))     ; 0  x is read out of coll   1  x is stored into acc
  acc)                        ; 2  acc is returned   3  the exit"
    :facts {:next (steps 3) :param [[:acc 0] [:coll 1]] :read [[:x :coll 0]]
            :store [[:x :acc 1]] :use [[:coll 0] [:acc 1] [:x 1]] :return [[:acc 2]]}
    :check (fn [rd] (empty? (owning-of :rd rd {})))))

  (defn passed-to [g] "The facts of a unit that passes the borrowing a to G at step 3."
    {:next   (steps 5)
     :param  [[:coll 0]]
     :alloc  [[:a 0]]
     :built  [[:a 0]]
     :read   [[:x :coll 1]]
     :store  [[:x :a 2]]
     :call   [[:r g 3]]
     :arg    [[:a 0 3]]
     :use    [[:coll 1] [:a 2] [:x 2] [:a 3]]
     :return [[:r 4]]})

  (def gv (fence 'gv :doc "A borrowing container passed to an owning parameter is refused."
    :source (calling [drop1] "(defn gv [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (drop1 a))                  ; 3  a is passed to drop1   4  r is returned   5  the exit")
    :facts (passed-to :drop1)
    :check (fn [gv]
             (def sigs {:owning (owning-of :drop1 drop1:facts {})})
             (= [[:a 3]] (in-view (classed gv sigs) sigs)))))

  (def hd (fence 'hd :doc "A borrowing container passed where its alias is returned is refused, and where it is returned itself or the result is fresh it is not."
    :source (calling [(fence-of return 'head)] "(defn hd [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (head a))                   ; 3  a is passed to head   4  r is returned   5  the exit")
    :facts (passed-to :head)
    :check (fn [hd]
             (def alias {:returned [[:head 0]]})
             (def same (put alias :itself [[:head 0]]))
             (def fresh (put alias :fresh [:head]))
             (and (= [[:a 3]] (in-view (classed hd alias) alias))
                  (empty? (in-view (classed hd same) same))
                  (empty? (in-view (classed hd fresh) fresh))))))

  {:borrower-of borrower-of :owning-of owning-of
   :fences [bw take drop1 sp yp fill1 keep1 rd gv hd]})
```

## Not written yet

- The rounds of a group for `borrower` and `owning`, as [group](group.md)
  writes them for `borrows`.
