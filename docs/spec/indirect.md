# A call to a parameter, in Datalog

<!-- audited: 2026-12-01 -->

How a call to a parameter reads the signature its call site passes, as Datalog that runs on proof.

[Signatures](signature.md) holds the Call to a parameter rule in words, and
[call](call.md) reads each signature fact by the callee's name.

| Fact | Holds when |
|------|------------|
| `passes(x, f)` | the instance is stamped where a call site passes, as its parameter `x`, a function whose signature is that of `f` |

## The rules

| Rule | Datalog |
|------|---------|
| Call to a parameter | `s(x, …) :- passes(x, f), s(f, …).` for each signature fact `s`: `stored`, `returned`, `itself`, `fresh`, `borrows`, `through`, `borrower`, `owning` and `removes` |
| Call to a parameter | `passes(x, f) :- passes(h, f).` where the call site passes the caller's parameter `h` as `x`, and the caller's instance holds `passes(h, f)` |
| Call to a parameter | `s([:typed x t], …) :- passes(x, f), s([:typed f t], …).` where `f` is a native that declares by type |

A call to `x` then reads the signature of `f` under the rules of
[call](call.md), [return](return.md) and [borrows](borrows.md). A call site
that passes no function there stamps no instance, and a call through a value
that no parameter holds is refused. The verifier refuses a call to a parameter
too, until the call names its choice ([refused](refused.md)).

Where `f` declares by type, a call to `x` names `[:typed x t]`, as a call to
`f` names `[:typed f t]` ([the callees](callees.md)), `t` the type proven of
its first argument. In `mf`, `x` is a list that `mf` makes, so where a call
site passes `first`, `r` is read out of `x`, and `x` is released after the use
of `r`.

The call runs the instance that the closure value holds for the call's choice,
under the Closure called rule ([signatures](signature.md)). So `lends(x, i)`
holds where `lends(f, i)` does, and [Sink](sink.md) and
[Owner not passed](owner.md) read it as they read the `lends` of a callee the
call names by its code ([the region IR](ir.md)).

In `mp`, the shape of `map`, the call's result is stored into `acc`. Where a
call site passes `sized`, whose result is fresh, the fiber holds `r` and the
store moves it. Where a call site passes `head`, whose result is borrowed from
its parameter, `r` is read out of `x`, so the store into `acc` would be refused
under the Store inside a unit rule. `acc` therefore borrows `r`
([borrowing](borrowing.md)), and the result of `mp` is a borrowing container.
In `tk`, a call site passes `bw` of [owning](owning.md), whose result is a
borrowing container, so the result `r` of `g` is one too, and the pop reads
`e` out of it.

In `apx`, a call site that passes `note` from [stored](stored.md) makes `apx`
store `x` into `journal`. `outer` passes its own parameter `h` to `apx`, so
where a call site passes `note` to `outer`, `outer` names the instance of
`apx` that holds `passes(g, note)`, and stores `y` into `journal` too.

In `ap`, the call at step 1 calls the parameter `g`, and it is the last use of
`a`. Where a call site passes `count-up` of [sink](sink.md), which lends its
parameter, the call sinks `a`, and `ap` holds no release for it. Where a call
site passes `keep-first`, which lends nothing, the call lends `a`, and `ap`
releases `a` on the edge after the call.

In `ap2`, the call lends `h`, read out of `xs`, at the last use of `xs`. Where
a call site passes `count-up`, the call passes `xs` as the owner of `h`, and
`ap2` holds no release for it:

```lisp
(fn []
  (def {:fence fence :fence-of fence-of :calling calling} ((import "../spec.md")))
  (def {:steps steps :ownership ownership :refusals refusals} ((import "./datalog.md")))
  (def {:calls calls} ((import "./call.md")))
  (def {:after-calls after-calls} ((import "./borrows.md")))
  (def stored ((import "./stored.md")))
  (def {:stored-of stored-of} stored)
  (def {:sinks sinks :sunk-judged sunk-judged :lends lends} ((import "./sink.md")))
  (def {:extras extras :owner-judged owner-judged} ((import "./owner.md")))
  (def {:releases releases} ((import "./release.md")))
  (def {:removal removal} ((import "./removal.md")))
  (def {:operand operand} ((import "./liveness.md")))
  (def {:classed classed} ((import "./borrowing.md")))

  (def ap (fence 'ap :doc "A call through g lends a, so ap releases a after the call."
    :source "(defn ap [g]
  (def a (array 1 2))         ; 0  a is made
  (g a)                       ; 1  a is lent to g
  nil)                        ; 2  the exit"
    :facts {:next  (steps 2)
            :param [[:g 0]]
            :alloc [[:a 0]]
            :call  [[:n :g 1]]
            :arg   [[:a 0 1]]
            :use   [[:g 1] [:a 1]]}
    :check (fn [ap] (and (empty? ((sinks ap lends) :pass)) (= [[:a 1 2]] (sunk-judged ap lends))))))

  (def ap2 (fence 'ap2 :doc "A call through g passes no owner, so ap2 releases xs after the call."
    :source "(defn ap2 [g]
  (def xs (list @[1] @[2]))   ; 0  xs is made
  (def h (first xs))          ; 1  h is read out of xs
  (g h)                       ; 2  h is lent to g, and xs is not passed
  nil)                        ; 3  the exit"
    :facts {:next  (steps 3)
            :param [[:g 0]]
            :alloc [[:xs 0]]
            :read  [[:h :xs 1]]
            :call  [[:n :g 2]]
            :arg   [[:h 0 2]]
            :use   [[:xs 1] [:g 2] [:h 2]]}
    :check (fn [ap2] (and (empty? (extras ap2 lends)) (= [[:xs 2 3]] (owner-judged ap2 lends))))))

  (defn passing [sigs x f]
    "SIGS with each signature fact of F, or of F at a type, read as a fact of the parameter X,
     under the Call to a parameter rule."
    (defn as-x [g]
      (cond (= g f) x
            (and (array? g) (= :typed (get g 0)) (= f (get g 1))) [:typed x (get g 2)]
            true nil))
    ; A :fresh or a :borrower row is a callee's name, and every other row starts with one.
    (defn passed [k row]
      (if (has? |:fresh :borrower| k)
        (as-x row)
        (let [y (as-x (first row))] (when y [y ...(rest row)]))))
    ; s(x, ...) :- passes(x, f), s(f, ...).
    ; s([:typed x t], ...) :- passes(x, f), s([:typed f t], ...).
    (struct ...(mapcat (fn [k]
                       (def rows (get sigs k))
                       [k (concat rows (filter (fn [r] (not (nil? r))) (map (fn [row] (passed k row)) rows)))])
                     (->array (keys sigs)))))

  (defn refused-under [facts sigs]
    "The stores the Store inside a unit rule refuses in FACTS, after calls under SIGS."
    (def after ((after-calls sigs) facts))
    (refusals after (ownership after)))

  (def msigs {:fresh [:sized] :returned [[:head 0]]})

  (def mp (fence 'mp :doc "A fresh result moves into acc, and acc borrows a result borrowed from x."
    :source "(defn mp [f x]
  (def acc @[])               ; 0  acc is made
  (def r (f x))               ; 1  x is lent to f, and r is its result
  (push acc r)                ; 2  r is stored into acc
  acc)                        ; 3  acc is returned   4  the exit"
    :facts {:next   (steps 4)
            :param  [[:f 0] [:x 1]]
            :alloc  [[:acc 0]]
            :built  [[:acc 0]]
            :call   [[:r :f 1]]
            :arg    [[:x 0 1]]
            :store  [[:r :acc 2]]
            :use    [[:f 1] [:x 1] [:acc 2] [:r 2]]
            :return [[:acc 3]]}
    :check (fn [mp]
             (def at-head (passing msigs :f :head))
             (def after ((after-calls at-head) mp))
             (def c (classed after at-head))
             (and (empty? (refused-under mp (passing msigs :f :sized)))
                  (= [[:r :x 1]] (after :read))
                  (empty? (refusals c (ownership c)))
                  (= [[:r :acc 2]] (c :borrow))))))

  (def tk (fence 'tk :doc "Where a call site passes bw, the result of g is a borrowing container, so the pop reads e out of it."
    :source "(defn tk [g coll]
  (def r (g coll))            ; 0  r is the result of g
  (def e (pop r))             ; 1  e is read out of r
  (length e)                  ; 2  e is used
  (length r))                 ; 3  r is used   4  the exit"
    :facts {:next   (steps 4)
            :param  [[:g 0] [:coll 1]]
            :call   [[:r :g 0]]
            :arg    [[:coll 0 0]]
            :remove [[:e :r 1]]
            :use    [[:g 0] [:coll 0] [:r 1] [:e 2] [:r 3]]}
    :check (fn [tk]
             (def at-bw (passing {:fresh [:bw] :borrower [:bw]} :g :bw))
             (= [[:e :r 1]] ((classed ((after-calls at-bw) tk) at-bw) :read)))))

  (def nsigs {:stored (stored-of :note ((fence-of stored 'note) :facts))})

  (def apx (fence 'apx :doc "Where a call site passes note, apx stores x into journal."
    :source "(defn apx [g x] (g x) nil)  ; 0  x is passed to g   1  z is returned   2  the exit"
    :facts {:next [[0 1] [1 2]] :param [[:g 0] [:x 1]] :call [[:n :g 0]] :arg [[:x 0 0]]
            :use [[:g 0] [:x 0]] :return [[:z 1]]}
    :check (fn [apx]
             (= [[:apx 1 [:free :journal]]] (stored-of :apx (calls apx (passing nsigs :g :note)))))))

  (def outer (fence 'outer :doc "outer passes h to apx, so where a call site passes note, outer stores y into journal."
    :source (calling [apx] "(defn outer [h y] (apx h y) nil)  ; 0  y is passed to apx   1  z is returned   2  the exit")
    :facts {:next [[0 1] [1 2]] :param [[:h 0] [:y 1]] :call [[:n :apx 0]]
            :arg [[:h 0 0] [:y 1 0]] :use [[:h 0] [:y 0]] :return [[:z 1]]}
    :check (fn [outer]
             ; passes(h, note) in outer's instance, and passes(g, h) at its call site.
             (def at-outer (passing nsigs :h :note))
             (def at-apx {:stored (stored-of :apx (calls apx:facts (passing at-outer :g :h)))})
             (= [[:outer 1 [:free :journal]]] (stored-of :outer (calls outer at-apx))))))

  (def fsigs {:returned [[[:typed :first :list] 0]]})

  (def mf (fence 'mf :doc "Where a call site passes first, r is read out of the list x that mf makes."
    :source "(defn mf [f]
  (def x (list (array 1)))    ; 0  x is made
  (def r (f x))               ; 1  x is lent to f, and r is its result
  (length r))                 ; 2  r is used   3  the exit"
    :facts {:next  (steps 3)
            :param [[:f 0]]
            :alloc [[:x 0]]
            :call  [[:r [:typed :f :list] 1]]
            :arg   [[:x 0 1]]
            :use   [[:f 1] [:x 1] [:r 2]]}
    :check (fn [mf]
             (def after ((after-calls (passing fsigs :f :first)) mf))
             (and (= [[:r :x 1]] (after :read))
                  (= [[:x 2 3]] (releases after (ownership after) removal operand))))))

  {:passing passing :fences [ap ap2 mp tk apx outer mf]})
```

## Not written yet

- The rules of [the region IR](ir.md) that say who stamps an instance, as
  Datalog. A function that passes a new closure to itself runs their rounds,
  as `walk` does:
  `(defn walk [xs k] (if (empty? xs) (k nil) (walk (rest xs) (fn [v] (k (pair (first xs) v))))))`.
