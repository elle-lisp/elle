# A call to a parameter, in Datalog

<!-- audited: 2026-11-30 -->

How a call to a parameter reads the signature its call site passes, and lends each argument, as Datalog that runs on proof.

[Signatures](signature.md) holds the Call to a parameter rule in words, and
[call](call.md) reads each signature fact by the callee's name.

| Fact | Holds when |
|------|------------|
| `passes(x, f)` | the instance is stamped where a call site passes the function `f` as its parameter `x` |

## The rules

| Rule | Datalog |
|------|---------|
| Call to a parameter | `s(x, …) :- passes(x, f), s(f, …).` for each signature fact `s`: `stored`, `returned`, `itself`, `fresh`, `borrows` and `through` |
| Call to a parameter | `passes(x, f) :- passes(h, f).` where the call site passes the caller's parameter `h` as `x`, and the caller's instance holds `passes(h, f)` |

A call to `x` then reads the signature of `f` under the rules of
[call](call.md), [return](return.md) and [borrows](borrows.md). A call site
that passes no function there stamps no instance, and a call through a value
that no parameter holds is refused ([refused](refused.md)).

No clause derives `lends(x, i)`, which [Sink](sink.md) and
[Owner not passed](owner.md) each read. The call runs the instance its closure
value is ([the region IR](ir.md)), so it sinks nothing and passes no owner, and
the caller releases what it passes.

In `mp`, the shape of `map`, the call's result is stored into `acc`. Where a
call site passes `sized`, whose result is fresh, the fiber holds `r` and the
store moves it. Where a call site passes `head`, whose result is borrowed from
its parameter, `r` is read out of `x`, and the store is refused under the Store
inside a unit rule.

In `apx`, a call site that passes `note` from [stored](stored.md) makes `apx`
store `x` into `journal`. `outer` passes its own parameter `h` to `apx`, so
where a call site passes `note` to `outer`, `outer` names the instance of
`apx` that holds `passes(g, note)`, and stores `y` into `journal` too.

In `ap`, the call at step 1 calls the parameter `g`, and it is the last use of
`a`. `g` is the instance that takes no parameter sunk, so the call lends `a`,
and `ap` releases `a` on the edge after the call. In `ap2`, the call lends `h`,
read out of `xs`, at the last use of `xs`. The call passes no owner, so `ap2`
releases `xs` on the edge after the call:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:steps steps} ((import "./datalog.md")))
  (def {:sinks sinks :sunk-judged sunk-judged :lends lends} ((import "./sink.md")))
  (def {:extras extras :owner-judged owner-judged} ((import "./owner.md")))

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

  {:fences [ap ap2]})
```
