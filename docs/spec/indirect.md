# A call through a value, in Datalog

<!-- audited: 2026-11-30 -->

How a call to a parameter lends each argument and passes no owner, as Datalog that runs on proof.

[The region IR](ir.md) says which instance a closure value is.
[Sink](sink.md) and [Owner not passed](owner.md) each read `lends(f, i)`,
which holds only where `f` names a function whose parameters the rules read. A
value names no function, so a call through one sinks nothing and passes no
owner, and no clause of its own is needed. The caller then releases what it
passes. A call to a parameter is a target ([signatures](signature.md)), so the
facts here say only what the call lends. A call through a value that no
parameter holds is refused ([refused](refused.md)), so each unit here calls a
parameter.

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
