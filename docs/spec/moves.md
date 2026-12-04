# Moves in the region IR

<!-- audited: 2026-12-02 -->

A design, not yet built: a Move is the one instruction of the region IR that changes the owner of a value.

[The region IR](ir.md) holds the instruction, and [the data form](form.md)
gives its fields. [The ownership rules](ownership.md) decide which programs
the language accepts, from the core forms. The IR states each change of owner
that the lowering makes, so [leek](../../src/leek/overview.md) runs it and
[the verifier](judgment.md) checks it against the rules, and leek infers no
owner.

## The instruction

| Form | Meaning |
|------|---------|
| `move v into c` | from this step on, the region of the container `c` owns the region of `v` |
| `move v` | from this step on, the fiber owns the region of `v` |

A step that makes a value gives the new value to the fiber, as the Unheld
value rule says. No other step changes an owner. A Move names a value by its
register, as a Release does. A Move of an immediate moves nothing, as a
Release of one frees nothing, so the lowering need not know whether a value
lives in a region. A Move to the fiber of a value the fiber owns changes
nothing.

## What the other steps leave to a Move

| Step | What it does to an owner |
|------|--------------------------|
| List, MakeArrayMut, MakeClosure, MakeCaptureCell | holds a pointer to each operand or capture, and owns none of them |
| A call that makes a fresh result | the result holds a pointer to each argument its signature stores into `:result`, and owns none of them |
| StoreCaptureCell, and a call whose signature stores a parameter into another | writes a pointer into the container, and moves nothing |
| Pop, and a StoreCaptureCell over a value | takes the pointer out of the container, and moves nothing |
| A jump to a block parameter | names the value anew, under the Recur rule, and changes no owner |

A container that holds a value it does not own borrows the value, and the
value's owner waits for the container's last use. That one statement covers
the Immutable capture rule, a mutable capture that is not late, and an
immutable value's operand under the Allocation operand rule.

So the lowering writes a Move for each store that the ownership rules derive:

- a Move into the new value for each operand that the Allocation operand rule
  stores;
- a Move into the closure for each capture that the Mutable capture rule
  stores, which is each capture that `late` derives ([captures](capture.md));
- a Move into the container after each call that stores a parameter into
  another, and into the result after each call that stores one into its fresh
  result ([calls](call.md));
- a Move to the fiber of each value that a removal takes out, under the
  Removal rule;
- the Moves of a crossing, as the section on a fiber below says.

A callee writes no Move of its own parameter. A parameter's owner is outside
the function, so its caller writes the Move that the callee's signature asks
for. A step that takes a value out, such as an overwrite, writes the value
into its out register ([the region IR](ir.md)), and the Move to the fiber
names that register.

## Where a Move stands

A Move follows the step whose store or removal it states, past only other
Moves. So no other step runs while a container holds a value that the rules
make its own and that its region does not own yet. A Move gives no use, as a
Release gives none ([the points](points.md)), because the step before it uses
the value and the container.

## Across a fiber

The fiber of a Move is the fiber that runs it. Under the Fiber value rule
([the ownership rules](ownership.md)), a Move into a fiber value gives its
value to that fiber, so no crossing needs an instruction of its own.

| Step | The Move the lowering writes |
|------|------------------------------|
| A resume that passes `v` to the fiber value `f` | `move v into f`, before the call |
| An emit, and the return of a fiber's body | none, because the fiber value owns what its fiber owns |
| A read that takes the payload `r` out of `f` | `move r`, after the read |
| A `fiber/new` of a closure `k` that the fiber owns | `move k into f`, after the call, as for any parameter stored into a fresh result |

The Move of a resume stands before the call, because the child may release
the value while the call runs. A `move r` of the payload that `f` holds takes
the payload out of `f`, so the refusal of a value still in the container that
owns it does not reach it. A read
that borrows the payload has no Move ([payload](payload.md)).

## What is refused

| Move | Why |
|------|-----|
| `move v into c` where the fiber does not own `v` | only the owner can move a value |
| `move v into c` where `c` is an immediate | an immediate holds nothing |
| `move v into c` where the region of `v` owns the region of `c`, or `v` is `c` | the chain of owners would close a cycle |
| `move v` where `v` is still in the container that owns it | the container would hold a value it neither owns nor borrows |

A container that holds a pointer to itself, or to a value its own region
already owns, needs no Move. The Store inside a unit rule accepts it as it
stands.

## The facts

| Form | Facts |
|------|-------|
| `move v into c` | `move(v, c, p)` |
| `move v` | `move(v, :fiber, p)` |

A Move gives no `store` and no `remove`. Those facts come from the step the
Move follows ([the facts](facts.md)), as the rules derive them from the steps
alone, and the rule below checks each Move against them.

## Stated move

The rules change an owner at a store of a value the fiber holds, and at each
removal. The store is each fact the verifier reads after its passes
([the verifier](verifier.md)): a late capture's store and each operand the
Allocation operand rule stores or shares are in it, and a back store and a
store into a borrowing container are not. An immediate has no owner, so it
needs no Move.

| Rule | Statement |
|------|-----------|
| Stated move | Each change of owner the rules derive is refused unless a Move states it after its step, past only other Moves, and each Move that states none is refused. |

| Rule | Datalog |
|------|---------|
| Stated move | `moves(v, c, p) :- store(v, c, p), owned(v, :fiber, p).` |
| Stated move | `moves(v, :fiber, p) :- remove(v, c, p).` |
| Stated move | `moves(v, :fiber, p) :- payload(v, f, p), not read(v, f, p).` |
| Stated move | `due(v, c, p, q) :- moves(v, c, p), next(p, q).` |
| Stated move | `due(v, c, p, r) :- due(v, c, p, q), move(w, d, q), next(q, r).` |
| Stated move | `unmoved(v, c, p) :- moves(v, c, p), not stated(v, c, p).` where `stated(v, c, p) :- due(v, c, p, q), move(v, c, q).` |
| Stated move | `stray(v, c, q) :- move(v, c, q), not awaited(v, c, q).` where `awaited(v, c, q) :- due(v, c, p, q).` |

A removal gives its value to the fiber whatever held it, so a Move follows
each removal. Where the fiber held the value already, that Move changes
nothing. A read that takes a payload out ([payload](payload.md)) is a removal
too, though [replace](replace.md) names a take at a resume as a value the
resume makes.

In `stored`, the Move at step 3 states the store of `x` into `a`. In `two`, a
step stores both `x` and `y` into `a`, and the Move of `x` stands past the Move
of `y`; where another step stands between them, the Move of `x` states nothing.
In `shared`, an immutable list takes `x` as an operand, which moves it. In
`held`, `e` is read out of `c` and `i` is an immediate, so neither store
changes an owner, and a Move of `e` states none. In `removed`, the Move to the
fiber follows the pop, and a Move of `a` to the fiber follows no removal:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership :operands operands :fiber-held fiber-held :steps steps}
    ((import "./datalog.md")))

  (defn stated [facts owned]
    "The refusals of the Stated move rule for FACTS under OWNED: :unmoved [v c p] and :stray [v c q]."
    (def [share stores] (operands facts))
    (def fiber (set ...(proof:elements (fiber-held owned))))
    (def read (set ...(get facts :read [])))
    ; moves(v, c, p) :- store(v, c, p), owned(v, :fiber, p).  moves(v, :fiber, p) :- remove(v, c, p).
    ; moves(v, :fiber, p) :- payload(v, f, p), not read(v, f, p).
    (def moves (distinct (concat (filter (fn [[v c p]] (contains? fiber [v p])) (concat stores share))
                                 (map (fn [[v c p]] [v :fiber p]) (get facts :remove []))
                                 (map (fn [[v f p]] [v :fiber p])
                                      (filter (fn [t] (not (contains? read t))) (get facts :payload []))))))
    (def move (get facts :move []))
    (def at (set ...(map (fn [[v c q]] q) move)))
    (def it (proof:iteration))
    (def due (proof:variable it "due"))   ; [q [v c p]]
    ; due(v, c, p, q) :- moves(v, c, p), next(p, q).
    (proof:insert due (proof:join (proof:relation (map (fn [m] [(get m 2) m]) moves))
                                  (proof:relation (get facts :next [])) (fn [p m q] [q m])))
    ; due(v, c, p, r) :- due(v, c, p, q), move(w, d, q), next(q, r).
    (def past (proof:relation (filter (fn [[q r]] (contains? at q)) (get facts :next []))))
    (while (proof:changed? it)
      (proof:from-join due due past (fn [q m r] [r m])))
    (def dues (proof:elements (proof:complete due)))
    (def moved (set ...move))
    ; stated(v, c, p) :- due(v, c, p, q), move(v, c, q).  awaited(v, c, q) :- due(v, c, p, q).
    (def stated (set ...(map (fn [[q m]] m)
                             (filter (fn [[q [v c p]]] (contains? moved [v c q])) dues))))
    (def awaited (set ...(map (fn [[q [v c p]]] [v c q]) dues)))
    {:unmoved (filter (fn [m] (not (contains? stated m))) moves)
     :stray (filter (fn [m] (not (contains? awaited m))) move)})

  (defn gives [unmoved stray]
    "A check that the facts a fence holds draw UNMOVED and STRAY."
    (fn [facts]
      (def got (stated facts (ownership facts)))
      (and (= (sort unmoved) (sort (got :unmoved))) (= (sort stray) (sort (got :stray))))))

  (def push-facts {:next (steps 4) :alloc [[:a 0] [:x 1]] :store [[:x :a 2]]})
  (def stored (fence 'stored :doc "A store of a value the fiber holds is stated by the Move after it."
    :facts push-facts
    :check (fn [f] (and ((gives [] []) (merge f {:move [[:x :a 3]]}))
                        ((gives [[:x :a 2]] []) f)))))

  (def two (fence 'two :doc "A Move stands past the other Moves of its step, and past no other step."
    :facts {:alloc [[:x 0] [:y 1] [:a 2]] :operand [[:x :a 2] [:y :a 2]]}
    :check (fn [f] (and ((gives [] []) (merge f {:next (steps 5) :move [[:y :a 3] [:x :a 4]]}))
                        ((gives [[:x :a 2]] [[:x :a 5]])
                          (merge f {:next (steps 6) :move [[:y :a 3] [:x :a 5]]}))))))

  (def shared (fence 'shared :doc "An immutable value moves an operand the fiber holds."
    :facts {:next (steps 3) :alloc [[:x 0] [:l 1]] :immutable [:l] :operand [[:x :l 1]]}
    :check (fn [f] (and ((gives [] []) (merge f {:move [[:x :l 2]]}))
                        ((gives [[:x :l 1]] []) f)))))

  (def held (fence 'held :doc "A store of a value the fiber does not hold needs no Move, and a Move of it is refused."
    :facts {:next (steps 6) :param [[:c 0]] :read [[:e :c 1]] :alloc [[:a 2]] :immediate [:i]
            :store [[:e :a 3] [:i :a 4]]}
    :check (fn [f] (and ((gives [] []) f)
                        ((gives [] [[:e :a 5]]) (merge f {:move [[:e :a 5]]}))))))

  (def removed (fence 'removed :doc "A removal is stated by a Move to the fiber, and a Move to the fiber with no removal is refused."
    :facts {:next (steps 4) :alloc [[:a 0]] :remove [[:r :a 1]]}
    :check (fn [f] (and ((gives [] []) (merge f {:move [[:r :fiber 2]]}))
                        ((gives [[:r :fiber 1]] []) f)
                        ((gives [] [[:a :fiber 3]]) (merge f {:move [[:r :fiber 2] [:a :fiber 3]]}))))))

  {:stated stated :fences [stored two shared held removed]})
```

## Not written yet

- A Move into a free name that a callee stores into ([free](free.md)).
- The Move into a fiber value of a value a resume passes. The rules derive no
  store for it ([crossing](crossing.md)), so the Stated move rule checks none.
