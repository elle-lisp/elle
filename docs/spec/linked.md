# A linked call, in Datalog

<!-- audited: 2026-12-02 -->

How a call through an immutable binding reads the signature of the function it holds, stamped once the binding is known, in Datalog.

[Signatures](signature.md) holds the Linked call rule in words.
[Indirect](indirect.md) holds the Call to a parameter rule and `passing`, which
copies each signature fact of a function to a name, and
[call](call.md) reads each signature fact by the callee's name.

| Fact | Holds when |
|------|------------|
| `links(v, g)` | the instance is stamped where `v` is known, and `v` holds the function `g`: an immutable binding, or a constant field of the immutable value one holds |

## The rules

| Rule | Datalog |
|------|---------|
| Linked call | `s(v, …) :- links(v, g), s(g, …).` for each signature fact `s`: `stored`, `returned`, `itself`, `fresh`, `borrows`, `through`, `borrower`, `owning` and `removes` |
| Linked call | `s([:typed v t], …) :- links(v, g), s([:typed g t], …).` where `g` is a native that declares by type |
| Linked call | `links(x, f) :- capture(x, k, a), passes(x, f).` for the instance of the closure `k` that step `a` makes |

`m:f` reads the field `:f` out of `m`, as `(get m :f)` does. A call through it
is a call through a value, as is a call to a closure that another compilation
unit made. Where `m` is an immutable binding to an immutable value, that value
is known before the code that calls through it runs. A closure that captures
`m` is stamped when it is made, and the body that binds `m` from the binding
on, when `m` receives its value. The link reads the signature that the code of
`g` carries, wherever `g` was compiled.

A parameter that its function does not declare mutable is an immutable
binding. In an instance stamped for the signature of the function a call site
passes there, the parameter holds a function of that signature
([indirect](indirect.md)). So a closure that captures the parameter is stamped
with a link to that signature, where the closure is made.

A function whose call is linked has a signature that its links decide. A call
to it names the instance stamped for its links, so its callers link it in turn.
Each release lies in an instance stamped before the instance runs, so no
release reads a tag ([the principles](principles.md)).

A linked call runs the instance that the closure value holds for the call's
choice, as a call to a parameter does ([indirect](indirect.md)). The link
names those instances, as the site that passes a closure does
([the region IR](ir.md)).

No link names a mutable binding, whose cell a step may change, or a field of a
mutable container. Nor does one name a value that a call returns where no
binding holds it. A call through any of these is a call whose callee's
signature the compiler cannot read. A field that holds no function gives no
link, and the call errors when it runs, before it hands anything over.

In `wrap`, the closure `lw` captures the parameter `g` and calls it. Where a
call site passes `sized` as `g`, `lw` holds a link from `g` to `sized`, so its
`r` is fresh. Where a call site passes `head`, `r` is read out of `x`. Where no
call site passes a function there, `lw` holds no link, and its call reads no
signature.

In `lm`, the field value `mf` is linked. Where it holds `sized`, whose result
is fresh, the fiber holds `r` and the store moves it. Where it holds `head`,
`r` is read out of `x`, and with no link the call reads no signature. In `ln`,
a link to `note` of [stored](stored.md) stores `x` into `journal`, and `lo`,
which calls `ln`, stores `y` there too. In `lt`, a link to `first` reads the
declaration for the list `x`. In `lr`, a link to `drop1` of
[owning](owning.md) removes out of `a`, so `x` is refused
([removing](removing.md)):

```lisp
(fn []
  (def {:fence fence :fence-of fence-of :calling calling} ((import "../spec.md")))
  (def {:steps steps :ownership ownership :refusals refusals} ((import "./datalog.md")))
  (def {:calls calls} ((import "./call.md")))
  (def {:after-calls after-calls} ((import "./borrows.md")))
  (def {:passing passing} ((import "./indirect.md")))
  (def stored ((import "./stored.md")))
  (def {:stored-of stored-of} stored)
  (def {:removing-refusals removing-refusals} ((import "./removing.md")))

  (defn linking [sigs links]
    "SIGS with each signature fact of the function each value of LINKS holds read as a fact
     of that value, under the Linked call rule."
    ; s(v, ...) :- links(v, g), s(g, ...).  s([:typed v t], ...) :- links(v, g), s([:typed g t], ...).
    (reduce (fn [acc v] (passing acc v (get links v))) sigs (keys links)))

  (defn links-at [maker passes k]
    "The links of the closure K that MAKER makes: a struct from each parameter K captures to
     the function that PASSES, a struct, holds for it, under the Linked call rule."
    ; links(x, f) :- capture(x, k, a), passes(x, f).
    (def links @{})
    (each cap in (get maker :capture [])
      (def x (get cap 0))
      (when (and (= k (get cap 1)) (has? passes x))
        (put links x (get passes x))))
    (freeze links))

  (def msigs {:fresh [:sized] :returned [[:head 0]]})

  (def lm (fence 'lm :doc "A link to sized makes r fresh, a link to head reads r out of x, and no link reads nothing."
    :source "(def m {:f (fn [c] (get c 0))})
(defn lm [x]
  (def acc @[])               ; 0  acc is made
  (def r (m:f x))             ; 1  x is lent to mf, and r is its result
  (push acc r)                ; 2  r is stored into acc
  acc)                        ; 3  acc is returned   4  the exit"
    :facts {:next   (steps 4)
            :param  [[:x 0]]
            :alloc  [[:acc 0]]
            :built  [[:acc 0]]
            :call   [[:r :mf 1]]
            :arg    [[:x 0 1]]
            :store  [[:r :acc 2]]
            :use    [[:x 1] [:acc 2] [:r 2]]
            :return [[:acc 3]]}
    :check (fn [lm]
             (defn after [links] ((after-calls (linking msigs links)) lm))
             (def sized (after {:mf :sized}))
             (and (= [[:acc 0] [:r 1]] (sized :alloc))
                  (empty? (refusals sized (ownership sized)))
                  (= [[:r :x 1]] ((after {:mf :head}) :read))
                  (empty? ((after {}) :read))))))

  (def wrapped "(defn wrap [g]
  (defn lw [x]                ; wrap 0  lw is made, and captures g
    (def acc @[])             ; lw 0  acc is made
    (def r (g x))             ; lw 1  x is lent to g, and r is its result
    (push acc r)              ; lw 2  r is stored into acc
    acc)                      ; lw 3  acc is returned   lw 4  the exit
  lw)                         ; wrap 1  lw is returned   wrap 2  the exit")

  (def wrap (fence 'wrap :doc "Where a call site passes sized as g, the closure lw links g to sized, and no other closure does."
    :source wrapped
    :facts {:next [[0 1] [1 2]] :param [[:g 0]] :alloc [[:lw 0]] :capture [[:g :lw 0]]
            :return [[:lw 1]]}
    :check (fn [wrap]
             (and (= {:g :sized} (links-at wrap {:g :sized} :lw))
                  (= {} (links-at wrap {} :lw))
                  (= {} (links-at wrap {:g :sized} :other))))))

  (def lw (fence 'lw :doc "A link from the captured g to sized makes r fresh, a link to head reads r out of x, and no link reads nothing."
    :source wrapped
    :facts {:next     (steps 4)
            :param    [[:x 0]]
            :free     [:g]
            :captured [:g]
            :alloc    [[:acc 0]]
            :built    [[:acc 0]]
            :call     [[:r :g 1]]
            :arg      [[:x 0 1]]
            :store    [[:r :acc 2]]
            :use      [[:x 1] [:acc 2] [:r 2]]
            :return   [[:acc 3]]}
    :check (fn [lw]
             (defn after [passes]
               ((after-calls (linking msigs (links-at wrap:facts passes :lw))) lw))
             (def sized (after {:g :sized}))
             (and (= [[:acc 0] [:r 1]] (sized :alloc))
                  (empty? (refusals sized (ownership sized)))
                  (= [[:r :x 1]] ((after {:g :head}) :read))
                  (empty? ((after {}) :read))))))

  (def nsigs {:stored (stored-of :note ((fence-of stored 'note) :facts))})

  (def ln (fence 'ln :doc "A link to note stores x into journal."
    :source "(def journal @[])
(def m {:log (fn [x] (push journal x))})
(defn ln [x] (m:log x) nil)   ; 0  x is passed to ml   1  z is returned   2  the exit"
    :facts {:next [[0 1] [1 2]] :param [[:x 0]] :call [[:n :ml 0]] :arg [[:x 0 0]]
            :use [[:x 0]] :return [[:z 1]]}
    :check (fn [ln] (= [[:ln 0 [:free :journal]]]
                       (stored-of :ln (calls ln (linking nsigs {:ml :note})))))))

  (def lo (fence 'lo :doc "lo calls ln, which a link to note stores through, so lo stores y into journal."
    :source (calling [ln] "(defn lo [y] (ln y) nil)  ; 0  y is passed to ln   1  z is returned   2  the exit")
    :facts {:next [[0 1] [1 2]] :param [[:y 0]] :call [[:n :ln 0]] :arg [[:y 0 0]]
            :use [[:y 0]] :return [[:z 1]]}
    :check (fn [lo]
             (def at-ln {:stored (stored-of :ln (calls ln:facts (linking nsigs {:ml :note})))})
             (= [[:lo 0 [:free :journal]]] (stored-of :lo (calls lo at-ln))))))

  (def lt (fence 'lt :doc "A link to first reads the declaration for the list x, so r is read out of x."
    :source "(def m {:hd first})
(defn lt []
  (def x (list (array 1)))    ; 0  x is made
  (def r (m:hd x))            ; 1  x is lent to mh, and r is its result
  (length r))                 ; 2  r is used   3  the exit"
    :facts {:next  (steps 3)
            :alloc [[:x 0]]
            :call  [[:r [:typed :mh :list] 1]]
            :arg   [[:x 0 1]]
            :use   [[:x 1] [:r 2]]}
    :check (fn [lt]
             (def fsigs {:returned [[[:typed :first :list] 0]]})
             (= [[:r :x 1]] (((after-calls (linking fsigs {:mh :first})) lt) :read)))))

  (def lr (fence 'lr :doc "A link to drop1 removes out of a, so x, used after the call, is refused."
    :source "(def m {:drop (fn [a] (pop a) nil)})
(defn lr []
  (def a @[@[1]])             ; 0  a is made
  (def x (get a 0))           ; 1  x is read out of a
  (m:drop a)                  ; 2  a is passed to md
  (length x))                 ; 3  x is used   4  the exit"
    :facts {:next (steps 4) :alloc [[:a 0]] :read [[:x :a 1]] :call [[:r :md 2]]
            :arg [[:a 0 2]] :use [[:a 1] [:a 2] [:x 3]]}
    :check (fn [lr]
             (def dsigs {:removes [[:drop1 [:param 0]]]})
             (= [[:x 2]] (removing-refusals lr (linking dsigs {:md :drop1}))))))

  {:linking linking :links-at links-at :fences [wrap lw lm ln lo lt lr]})
```

## Not written yet

- The name [the data form](form.md) gives a linked callee. Until it has one,
  the verifier refuses a call through a register ([refused](refused.md)), as it
  refuses a call to a parameter until that call names its choice
  ([verifier](verifier.md)).
- A stamp at run time, and the verifier's check of each stamp after the flip.
- The link's stamp of the function its binding holds, for each choice a call
  through the binding makes, as Datalog.
- A fact that says a binding is mutable. The clause for a captured parameter
  reads each parameter as immutable until the facts hold one.
