# A removal inside a call, in Datalog

<!-- audited: 2026-11-30 -->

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

## Not written yet

- A callee that returns what it removes. Its call could remove the result out
  of the argument, so the Removal rule's waits would hold in the caller, as
  they hold for a `pop` inside one function.
- The rounds of a group for `removes`, as [steps](steps.md) writes them for
  `stored`.
