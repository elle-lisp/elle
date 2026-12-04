# Signatures and calls

<!-- audited: 2026-12-01 -->

What a function's signature says about each parameter and about its result, and how a call reads it.

[The ownership rules](ownership.md) cover every form but a call and a return.
[The memory model](memory.md) defines an owner, a borrow and a move.

## The signature

Each function has an inferred signature ([the principles](principles.md)). A
call to a known binding reads the callee's signature.

A parameter has one of these modes:

| Mode | The callee | The call |
|------|------------|----------|
| Borrowed | reads the value and keeps nothing | lends the value for the call |
| Sunk | holds the release of the value | passes a value its fiber owns, at that value's last use |
| Returned | hands the value to its result | reads the result as the argument itself, or as an alias of it |
| Stored | stores the value into a named place | moves the value to that place |

The fiber owns a sunk value throughout. The mode says which function's code
holds the release.

A result has one of these kinds, and a fresh result may also borrow:

| Kind | Meaning |
|------|---------|
| Fresh | the call made the value, and the caller's fiber owns it |
| Itself | the value is one parameter's argument, which the callee returns on every path and does not store |
| Alias of a parameter | the value is borrowed from that argument's owner |
| Borrow through a free name | the value is borrowed from an owner the function reaches through a free name |
| Taken out of a place | the callee took the value out of a parameter, a capture or a definition, and the caller's fiber owns it |

A free name is a name the function does not bind: a module-level definition
or a capture. The closure that `make` returns, in the examples after the rules,
reads an element through one.

The inner function does not bind `arr`, so `arr` is a free name of it.
`(get arr 0)` borrows the element from `arr`. The inner function returns that
borrow, so its result is a borrow through `arr`, and it is neither fresh nor an
alias of a parameter. `arr` is a capture, so under the Free-name borrow rule
the result borrows from the closure itself.

## The rules

| Rule | Statement |
|------|-----------|
| Call | A call reads the callee's signature for each argument: a borrowed parameter lends the value for the call, a stored parameter moves it to the place the signature names, and a returned parameter hands it to the result. |
| Stored parameter | A parameter is stored where, owned by the fiber on entry, each chain of its owners and hand-overs at each return reaches another parameter, a free name, or a returned value the fiber holds. |
| One place | A function whose parameter is stored into two places is refused. |
| Free-name store | A call that stores an argument into a definition makes that definition a free name of the caller, and a function that stores a parameter into one of its captures stores it into itself. |
| Free-name borrow | A call whose result borrows through a definition makes that definition a free name of the caller, and a function whose result borrows through one of its captures borrows from itself. |
| Borrowed capture | A result that borrows through a capture its closure borrows is borrowed from that capture's owner, and the site that made the closure names that owner. A result that reads through a capture the closure owns borrows from the closure, and so does one whose site cannot name the owner. |
| Returned itself | Where a callee returns one parameter itself on every path and does not store it, a call at that argument's last use hands it to the result. |
| Return | A returned value the call made, or borrowed from a container the call made, makes the result fresh; a value borrowed from a parameter makes it an alias of that parameter; and a value borrowed through a free name makes it a borrow from that owner. |
| Fresh result that borrows | A fresh result may also borrow from a parameter, or from an owner the function reaches through a free name; the signature names each one, and that owner's release waits for the result's last use. |
| Nothing stranded | At a return, each live value the fiber holds is the returned value or a container the returned value dies with, and a function that leaves another is refused. |
| Group borrows | The rounds derive borrows with the other result facts; in each round, a call into the group waits as the round before's borrows facts say, under the Fresh result that borrows rule. |
| Pending member | A call into a member that returned nothing in the round before is a call that does not return, as in the first round. |
| Group stores | A group derives stored in steps: each step reruns the rounds with the stored facts of the step before and keeps each fact it derives again, and the first step stores each argument of a call into the group in an unnamed place. A fact still unnamed when the steps stop belongs to a member that never returns, and is dropped. |
| Sink | A parameter the callee neither stores nor returns is lent or sunk, by the call site's choice: a call sinks a value its fiber owns where the call is that value's last use, and the callee's code then releases it at its last use. |
| Aliased arguments | A call sinks an argument at its last use even where another argument of the same call borrows from it; the instance the call names says which parameters borrow from the sunk one, and the callee's code releases the sunk parameter at the last use of it and of each of them. |
| Owner not passed | Where a call passes borrows of a value and not the value, and the call is that value's last use, the call sinks the value as an extra argument of the instance it names, and the callee's code releases it at the last use of the parameters that borrow from it. |
| Closure called | A closure value holds an instance of its code for each choice a call through it makes, and the site that passes the closure names those instances. Sink, Aliased arguments and Owner not passed cover the closure being called as they cover an argument. |
| Borrowing result | A function's result is borrowing where it returns a borrowing container, and a call to it then gives a borrowing container. |
| Owning parameter | A parameter is owning where the callee removes from it, crosses it, takes it where a borrowing container is refused, or stores into it a value it made; a call refuses a borrowing container there. |
| Taken result | Where a callee returns a value it took out of a parameter, a capture or a definition, the call is a removal out of the argument, the callee or that definition. The caller's fiber owns the result, and the Removal waits rule holds its release. |
| Removing call | Where a callee keeps a value it takes out of a parameter, a capture or a definition, the callee's code holds that value's release. The call refuses each value that borrowed from the unit of the argument, the callee or that definition, and is live after the call. |

[The region IR](ir.md) says what an instance is. [Calls in Datalog](call.md)
writes the Call and Returned itself rules, and [return](return.md) the Return
rule. [Stored](stored.md) derives the Stored mode under the Stored parameter
rule, and [place](place.md) writes the callee's side of that rule and the One
place target. [Free](free.md) writes the Free-name store rule, and
[through](through.md) the Free-name borrow rule. [Results that
borrow](borrows.md) writes the Fresh result that borrows rule, generalized
there to every result but a parameter itself.
[Group](group.md) writes the Group borrows rule, and [recursion](recursion.md)
the Pending member rule. [Steps](steps.md) writes the Group stores rule.
[Itself](itself.md) derives the Itself kind. [Sink](sink.md) writes the Sink
rule, where a parameter that a result borrows from counts as returned.
[Aliased arguments](aliased.md) writes the Aliased arguments rule, and
[Owner not passed](owner.md) the Owner not passed rule. [Owning](owning.md)
writes the Borrowing result and Owning parameter rules, and
[removing](removing.md) the Removing call rule, and [stranded](stranded.md)
the Nothing stranded rule. No document writes the Closure called rule, the
Taken result rule or the Borrowed capture rule as Datalog yet.

Under the Borrowed capture rule, a function that returns such a result of a
closure it was passed borrows from what that closure borrows, and its signature
says so of the parameter. Each site up the chain of calls reads the borrow the
same way, until the site that made the closure names the owners. So the result
of `walk` in [indirect](indirect.md) borrows from its list, and each
continuation is sunk into the next call.

A callee keeps a value it takes out where a return hands back another value:
the callee releases the value, stores it or passes it on. The Taken result
rule holds where every return hands back a value taken out of one place
([the principles](principles.md)). So `(defn take [q] (pop q))` hands the
popped value to its caller. A value the caller read out of the queue before
the call may be that value, so the caller releases the result after that
value's last use.

`drop1` of [owning](owning.md) pops and returns nil, so it keeps the popped
value and releases it. A call to `drop1` refuses a value read out of the
argument's unit that is live after the call, since no wait in the caller can
move the callee's release ([the ownership rules](ownership.md)).

A fresh result that borrows is what `keep-first` returns. The pair is new, and
its head is borrowed from the owner of `xs`, so that owner waits for `r`. A
function that makes `xs` itself and returns `(keep-first xs)` is refused under
the Nothing stranded rule: no signature names a value the function made, and a
read borrows, so the result cannot hold `xs`.

A sunk argument is what `count-up` receives. The array's last use is inside
the callee, so the callee's code releases it there and the caller holds no
release.

Under the Closure called rule, the instance that takes its own closure sunk
holds that closure's release, and places it after the last use of what the
instance reads out of its captures. So `(k (pair a b))` in tail position leaves
no release after the call where the function passed as `k` lends its
parameter. A call in tail position to a closure the function made leaves none
where the closure's code returns no borrow through its captures.

In `(g x (first x))` the second argument borrows from the first, and in
`(reduce f (first xs) (rest xs))` the call passes two borrows of `xs` and not
`xs`. Where either call is the owner's last use, the Aliased arguments rule
and the Owner not passed rule place its release in the callee. The examples run
as the fences here:

```lisp
(fn []
  (def {:example example} ((import "../spec.md")))

  (defn make []
    (def arr @[@[1]])
    (fn [] (get arr 0)))
  (defn keep-first [c] (pair (first c) ()))
  (defn count-up [a] (+ (length a) 1))
  (defn three [] (count-up (array 1 2)))

  {:fences [(example 'read-first :doc "The closure reads the element of arr."
              :check (fn [] (def read-first (make)) (= (get (read-first) 0) 1)))
            (example 'keep-first :doc "The new pair holds the first element of xs."
              :check (fn [] (def xs (list [1 2] [3 4])) (= (first (keep-first xs)) [1 2])))
            (example 'count-up :doc "The callee reads the array it was handed."
              :check (fn [] (= (three) 3)))]})
```

## A callee the compiler cannot read

A call whose callee's signature the compiler cannot read is refused, whatever
it passes. That covers a closure read from a mutable binding or a mutable
container, a closure that a call returns where no binding holds it, and an eval
that passes an environment.

Each native declares its signature, as a later section says, and a call to a
native with no declaration is refused. Every plugin primitive is refused until
the plugin ABI carries a signature.

## A linked call

`m:f` is `(get m :f)`, so a call through it is a call through a value, as is a
call to a closure that another compilation unit made. An immutable binding is
known before the code that calls through it runs, so the call reads the
signature of what the binding holds.

| Rule | Statement |
|------|-----------|
| Linked call | A call through an immutable binding, or through a constant field of the immutable value it holds, reads the signature of the function there. The instance is stamped when a closure that captures the binding is made, or, in the body that binds it, when the binding receives its value. |

A function whose call is linked has a signature its links decide, so its
callers link it in turn. [Linked](linked.md) writes the rule.

## A call to a parameter

A function that calls a parameter, or passes one where its callee calls it, is
polymorphic in that parameter. Its signature and its releases depend on the
function that a call site passes there.

| Rule | Statement |
|------|-----------|
| Call to a parameter | A call to a parameter reads the signature of the function that the call site passes there; where the call site passes its own parameter, its own call sites choose. |

Each call site whose argument there is known names the instance stamped for
that argument's signature, and never for the function
([the region IR](ir.md)). An argument that does not fit draws the refusal the
rules give that instance, and a call site that passes a value whose signature
the compiler cannot read is refused. Where a call site passes a
native that declares by type, the call to the parameter reads the declaration
for the type proven of its argument there, as a call to the native does. So
`(map first xs)` is refused unless the instance proves the element's type.

The call to the parameter runs the instance that the closure value holds for
the call's choice, under the Closure called rule. [Indirect](indirect.md)
writes the Call to a parameter rule.

## A native's signature

A native's body is not Elle, so no rule reads it, and the native declares its
signature instead. A native holds no release, so no parameter of one is sunk.

| Rule | Statement |
|------|-----------|
| Native modes | A native's spec signature gives each parameter one mode: borrowed, stored into a place, returned, copied, crosses (passed to another fiber) or resumed (a fiber the call resumes). |
| Native result | A native's result has one kind: immediate, fresh, alias, itself, taken, or the payload of one parameter; a returned parameter is what an alias or a fresh result borrows from, and itself names exactly one returned parameter. |
| Native copy | A native whose fresh result holds what a parameter holds declares that parameter copied, and its call is a copy of the argument under the Copy rule. |
| Native takes | A native declares the parameter it takes a value out of. The call is a removal out of that argument in the caller: the value lands in the call's result where the native returns it, and in the call's `:out` register otherwise. |
| Native mutable result | A native's fresh result is immutable unless the native declares it mutable, and only a fresh result is declared mutable. |
| Mutable result borrows nothing | A fresh mutable result borrows from no parameter, so its native returns none. |
| Native places | A native stores a parameter into another parameter, `[:param j]`, or into its fresh result, `:result`; a native that stores into anything else has no declaration. |
| Native rest | A declaration has a rest mode exactly when the native's arity has no fixed count, and lists one mode per fixed parameter; a unit test holds every declaration to its native's arity. |
| Native by type | A native that dispatches on the type of its first argument declares a signature for each type it runs, and a call reads the one for the type proven of that argument. |

A crossing parameter moves its value to another fiber, as an emit does
([crossing](crossing.md)), and a payload result is what the fiber value holds
([payload](payload.md)). An immediate result holds no heap value.
`fiber/resume` declares its fiber resumed, its value crossing, and its result
the payload of its fiber, and `fiber/value` declares the same result.

`pop` returns the value it takes out, so its result is taken. `put` and `del`
take out a value that no result holds, so each such call carries an out
register ([the region IR](ir.md)). `%freeze` and `%thaw` copy their argument.

A native that dispatches runs the method its argument's traits name, and a value
with traits of its own may run a closure there. So only the step that makes a
value proves its type: that value carries its type's default traits, whose
method a declaration describes ([the callees](callees.md)). A call whose
argument has no proven type has no declaration, and is refused. `first`
declares by type, and `rest`, `length` and `get` declare nothing, so a call to
one is refused.

## Not written yet

- The declaration of each native that takes a value out or copies, and the
  facts that [the callees](callees.md) read from one.
