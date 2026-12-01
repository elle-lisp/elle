# A linked call, in Datalog

<!-- audited: 2026-12-01 -->

How a call through an immutable binding reads the signature of the function it holds, stamped once the binding is known, as Datalog on proof.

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

`m:f` reads the field `:f` out of `m`, as `(get m :f)` does. A call through it
is a call through a value, as is a call to a closure that another compilation
unit made. Where `m` is an immutable binding to an immutable value, that value
is known before the code that calls through it runs. A closure that captures
`m` is stamped when it is made, and the body that binds `m` from the binding
on, when `m` receives its value. The link reads the signature that the code of
`g` carries, wherever `g` was compiled.

A function whose call is linked has a signature that its links decide. A call
to it names the instance stamped for its links, so its callers link it in turn.
Each release lies in an instance stamped before the instance runs, so no
release reads a tag ([the principles](principles.md)).

A linked call runs the instance its closure value is, as a call to a parameter
does, so it sinks nothing and passes no owner ([indirect](indirect.md)).

No link names a mutable binding, whose cell a step may change, or a field of a
mutable container. Nor does one name a value that a call returns where no
binding holds it. A call through any of these is a call whose callee's
signature the compiler cannot read. A field that holds no function gives no
link, and the call errors when it runs, before it hands anything over.

## Not written yet

- The name [the data form](form.md) gives a linked callee. Until it has one,
  the verifier refuses a call through a register that no Param writes
  ([refused](refused.md)), as it waits for the instance a call to a parameter
  names ([verifier](verifier.md)).
- A stamp at run time, and the verifier's check of each stamp after the flip.
